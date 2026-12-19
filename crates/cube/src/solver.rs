//! Solveur « méthode débutant » (couche par couche) en 7 étapes.
//!
//! Le cube est tenu blanc en bas (D), jaune en haut (U), vert devant (F).
//!
//! 1. Croix blanche           — recherche optimale, arête par arête (tables BFS)
//! 2. Première couronne       — coins blancs insérés avec `R U R'` / `F' U' F`
//! 3. Deuxième couronne       — arêtes du milieu avec `U R U' R' U' F' U F`
//! 4. Croix jaune             — `F R U R' U' F'`
//! 5. Arêtes jaunes           — Sune `R U R' U R U2 R'`
//! 6. Placement coins jaunes  — `U R U' L' U R' U' L`
//! 7. Orientation coins jaunes — `R' D' R D` répété, coin par coin
//!
//! Les étapes 2 à 6 cherchent (IDDFS) la plus courte combinaison des algorithmes
//! de l'étape : la solution reste lisible, comme celle d'un humain.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::OnceLock;

use crate::cubie::*;
use crate::facelet::{corner_name, edge_name};
use crate::moves::{format_moves, parse_moves, simplify, Move};
use crate::nsolve::NStep;
use crate::search::{Macro, MacroSet};

/// Une sous-étape : placer une pièce, ou appliquer un algorithme.
#[derive(Clone, Debug)]
pub struct Step {
    /// Ce que l'on fait, ex. « Arête blanc-vert ».
    pub label: String,
    /// Les algorithmes utilisés, ex. « U' · R U R' ».
    pub algorithm: String,
    /// Les mouvements à jouer (simplifiés).
    pub moves: Vec<Move>,
}

#[derive(Clone, Debug)]
pub struct Stage {
    pub name: &'static str,
    pub goal: &'static str,
    pub steps: Vec<Step>,
}

impl Stage {
    pub fn moves(&self) -> Vec<Move> {
        self.steps.iter().flat_map(|s| s.moves.iter().copied()).collect()
    }

    pub fn move_count(&self) -> usize {
        self.steps.iter().map(|s| s.moves.len()).sum()
    }
}

#[derive(Clone, Debug)]
pub struct Solution {
    pub stages: Vec<Stage>,
}

impl Solution {
    pub fn moves(&self) -> Vec<Move> {
        self.stages.iter().flat_map(|s| s.moves()).collect()
    }

    pub fn move_count(&self) -> usize {
        self.stages.iter().map(|s| s.move_count()).sum()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SolveError {
    Invalid(CubeError),
    /// Cube N×N impossible à obtenir en tournant un vrai cube (message lisible).
    Impossible(String),
    Internal(String),
}

impl fmt::Display for SolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SolveError::Invalid(e) => write!(f, "cube invalide : {e}"),
            SolveError::Impossible(e) => write!(f, "cube impossible : {e}"),
            SolveError::Internal(e) => write!(f, "erreur interne du solveur : {e}"),
        }
    }
}

impl std::error::Error for SolveError {}

impl From<CubeError> for SolveError {
    fn from(e: CubeError) -> Self {
        SolveError::Invalid(e)
    }
}

pub const STAGE_COUNT: usize = 7;

const CROSS_EDGES: [usize; 4] = [DF, DR, DB, DL];
const FIRST_LAYER_CORNERS: [usize; 4] = [DFR, DLF, DBL, DRB];
const MIDDLE_EDGES: [usize; 4] = [FR, FL, BL, BR];

/// Crochet appelé au début de la croix jaune (`oll`) et des arêtes jaunes (`pll`) : il peut
/// corriger une parité de grand cube en modifiant `c`, et renvoie alors la sous-étape.
pub(crate) trait ParityHook {
    fn oll(&mut self, c: &mut CubieCube) -> Option<NStep>;
    fn pll(&mut self, c: &mut CubieCube) -> Option<NStep>;
}

/// Pas de parité : le 3×3 ordinaire.
pub(crate) struct NoParity;

impl ParityHook for NoParity {
    fn oll(&mut self, _: &mut CubieCube) -> Option<NStep> {
        None
    }
    fn pll(&mut self, _: &mut CubieCube) -> Option<NStep> {
        None
    }
}

/// Résout le cube et renvoie la solution découpée en étapes.
pub fn solve(cube: &CubieCube) -> Result<Solution, SolveError> {
    cube.verify()?;
    Ok(solve_with_hook(cube, &mut NoParity)?.0)
}

/// Comme `solve`, mais sans `verify` : l'arête retournée et la parité sont laissées au
/// crochet. Renvoie aussi les sous-étapes de parité, avec l'indice de l'étape de la
/// solution en tête de laquelle elles se placent.
pub(crate) fn solve_with_hook(
    cube: &CubieCube,
    hook: &mut dyn ParityHook,
) -> Result<(Solution, Vec<(usize, NStep)>), SolveError> {
    let mut c = *cube;
    let mut parity = Vec::new();
    let mut stages = vec![white_cross(&mut c), first_layer(&mut c, false)?, second_layer(&mut c)?];
    if let Some(step) = hook.oll(&mut c) {
        parity.push((stages.len(), step));
    }
    stages.push(yellow_cross(&mut c)?);
    if let Some(step) = hook.pll(&mut c) {
        parity.push((stages.len(), step));
    }
    stages.push(yellow_edges(&mut c)?);
    stages.push(yellow_corners_permute(&mut c, false)?);
    stages.push(yellow_corners_orient(&mut c)?);
    if !c.is_solved() {
        return Err(SolveError::Internal("le cube n'est pas résolu à la fin".into()));
    }
    Ok((Solution { stages }, parity))
}

// ---------------------------------------------------------------------------
// Objectifs intermédiaires

fn cross_done(c: &CubieCube) -> bool {
    CROSS_EDGES.iter().all(|&e| c.edge_solved(e))
}

fn first_layer_done(c: &CubieCube) -> bool {
    cross_done(c) && FIRST_LAYER_CORNERS.iter().all(|&k| c.corner_solved(k))
}

fn two_layers_done(c: &CubieCube) -> bool {
    first_layer_done(c) && MIDDLE_EDGES.iter().all(|&e| c.edge_solved(e))
}

fn top_edges_oriented(c: &CubieCube) -> bool {
    (0..4).all(|i| c.eo[i] == 0)
}

fn top_edges_placed(c: &CubieCube) -> bool {
    (0..4).all(|i| c.ep[i] as usize == i)
}

fn first_layer_corners_done(c: &CubieCube) -> bool {
    FIRST_LAYER_CORNERS.iter().all(|&k| c.corner_solved(k))
}

fn top_corners_placed(c: &CubieCube) -> bool {
    (0..4).all(|i| c.cp[i] as usize == i)
}

// ---------------------------------------------------------------------------
// Étape 1 : croix blanche

/// Clé d'un sous-ensemble d'arêtes : position et orientation de chacune.
fn edge_key(c: &CubieCube, tracked: &[usize]) -> u32 {
    tracked.iter().fold(0, |key, &e| {
        let p = c.edge_position(e);
        key * 24 + (p as u32 * 2 + c.eo[p] as u32)
    })
}

/// Distance exacte (en mouvements) de chaque configuration des arêtes suivies
/// jusqu'à leur place, par parcours en largeur depuis le cube résolu.
fn bfs_edges(tracked: &[usize]) -> HashMap<u32, u8> {
    let mut dist = HashMap::new();
    let mut queue = VecDeque::new();
    dist.insert(edge_key(&CubieCube::SOLVED, tracked), 0u8);
    queue.push_back((CubieCube::SOLVED, 0u8));
    while let Some((c, d)) = queue.pop_front() {
        for m in Move::all() {
            let n = c.with_move(m);
            let key = edge_key(&n, tracked);
            if let std::collections::hash_map::Entry::Vacant(slot) = dist.entry(key) {
                slot.insert(d + 1);
                queue.push_back((n, d + 1));
            }
        }
    }
    dist
}

/// `tables[k]` suit les k+1 premières arêtes de la croix (au plus 190 080 états).
fn cross_tables() -> &'static [HashMap<u32, u8>] {
    static TABLES: OnceLock<Vec<HashMap<u32, u8>>> = OnceLock::new();
    TABLES.get_or_init(|| (1..=4).map(|k| bfs_edges(&CROSS_EDGES[..k])).collect())
}

fn white_cross(c: &mut CubieCube) -> Stage {
    let tables = cross_tables();
    let mut steps = Vec::new();
    for k in 0..4 {
        let tracked = &CROSS_EDGES[..=k];
        let table = &tables[k];
        let mut moves = Vec::new();
        let mut d = table[&edge_key(c, tracked)];
        while d > 0 {
            let m = Move::all()
                .into_iter()
                .find(|&m| table[&edge_key(&c.with_move(m), tracked)] == d - 1)
                .expect("la table BFS garantit un mouvement qui rapproche");
            c.apply_move(m);
            moves.push(m);
            d -= 1;
        }
        steps.push(Step {
            label: format!("Arête {}", edge_name(CROSS_EDGES[k])),
            algorithm: if moves.is_empty() {
                "déjà en place".into()
            } else {
                "intuitif (chemin le plus court)".into()
            },
            moves,
        });
    }
    Stage {
        name: "Croix blanche",
        goal: "Placer les 4 arêtes blanches en bas, alignées avec les centres.",
        steps,
    }
}

// ---------------------------------------------------------------------------
// Outils communs aux étapes 2 à 6

fn rotations(algs: &[&str]) -> Vec<Macro> {
    (0..4)
        .flat_map(|k| algs.iter().map(move |a| Macro::rotated(a, k)))
        .collect()
}

fn macro_step(
    c: &mut CubieCube,
    set: &MacroSet,
    label: String,
    max_depth: usize,
    goal: &dyn Fn(&CubieCube) -> bool,
) -> Result<Step, SolveError> {
    let path = set
        .search(c, max_depth, goal)
        .ok_or_else(|| SolveError::Internal(format!("aucune solution trouvée pour « {label} »")))?;
    let mut moves = Vec::new();
    let mut names = Vec::new();
    for &i in &path {
        moves.extend_from_slice(&set.macros[i].moves);
        names.push(set.macros[i].name.clone());
    }
    c.apply_moves(&moves);
    Ok(Step {
        label,
        algorithm: if names.is_empty() { "déjà en place".into() } else { names.join(" · ") },
        moves: simplify(&moves),
    })
}

// ---------------------------------------------------------------------------
// Étape 2 : coins de la première couronne

/// `corners_only` : ignore croix et arêtes (le 2×2 n'en a pas).
pub(crate) fn first_layer(c: &mut CubieCube, corners_only: bool) -> Result<Stage, SolveError> {
    let mut macros = Macro::auf();
    macros.extend(rotations(&["R U R'", "R U' R'", "R U2 R'", "F' U F", "F' U' F", "F' U2 F"]));
    let set = MacroSet::new(macros);

    let mut steps = Vec::new();
    for k in 0..4 {
        let done = &FIRST_LAYER_CORNERS[..=k];
        let goal = |x: &CubieCube| {
            (corners_only || cross_done(x)) && done.iter().all(|&p| x.corner_solved(p))
        };
        let label = format!("Coin {}", corner_name(FIRST_LAYER_CORNERS[k]));
        steps.push(macro_step(c, &set, label, 6, &goal)?);
    }
    Ok(Stage {
        name: "Première couronne",
        goal: "Insérer les 4 coins blancs : la face blanche et la première couche sont finies.",
        steps,
    })
}

// ---------------------------------------------------------------------------
// Étape 3 : arêtes de la deuxième couronne

fn second_layer(c: &mut CubieCube) -> Result<Stage, SolveError> {
    let mut macros = Macro::auf();
    macros.extend(rotations(&["U R U' R' U' F' U F", "U' L' U L U F U' F'"]));
    let set = MacroSet::new(macros);

    let mut steps = Vec::new();
    for k in 0..4 {
        let done = &MIDDLE_EDGES[..=k];
        let goal = |x: &CubieCube| first_layer_done(x) && done.iter().all(|&e| x.edge_solved(e));
        let label = format!("Arête {}", edge_name(MIDDLE_EDGES[k]));
        steps.push(macro_step(c, &set, label, 5, &goal)?);
    }
    Ok(Stage {
        name: "Deuxième couronne",
        goal: "Placer les 4 arêtes de la couche du milieu.",
        steps,
    })
}

// ---------------------------------------------------------------------------
// Étape 4 : croix jaune

fn yellow_cross(c: &mut CubieCube) -> Result<Stage, SolveError> {
    let oriented: Vec<usize> = (0..4).filter(|&i| c.eo[i] == 0).collect();
    let shape = match oriented.as_slice() {
        [] => "Point → croix",
        [a, b] if (b - a) == 2 => "Ligne → croix",
        [_, _] => "L → croix",
        _ => "Croix déjà formée",
    };
    let mut macros = Macro::auf();
    macros.push(Macro::parse("F R U R' U' F'"));
    macros.push(Macro::parse("F U R U' R' F'"));
    let set = MacroSet::new(macros);
    let goal = |x: &CubieCube| two_layers_done(x) && top_edges_oriented(x);
    let step = macro_step(c, &set, shape.into(), 6, &goal)?;
    Ok(Stage {
        name: "Croix jaune",
        goal: "Orienter les arêtes du haut pour former une croix jaune.",
        steps: vec![step],
    })
}

// ---------------------------------------------------------------------------
// Étape 5 : permutation des arêtes jaunes

fn yellow_edges(c: &mut CubieCube) -> Result<Stage, SolveError> {
    let mut macros = Macro::auf();
    macros.extend(rotations(&["R U R' U R U2 R'"]));
    let set = MacroSet::new(macros);
    let goal = |x: &CubieCube| two_layers_done(x) && top_edges_oriented(x) && top_edges_placed(x);
    let step = macro_step(c, &set, "Aligner les arêtes avec les centres".into(), 6, &goal)?;
    Ok(Stage {
        name: "Arêtes jaunes",
        goal: "Permuter les arêtes jaunes pour qu'elles correspondent aux centres.",
        steps: vec![step],
    })
}

// ---------------------------------------------------------------------------
// Étape 6 : placement des coins jaunes

/// `corners_only` : ignore les arêtes ; ajoute U au jeu (parité impaire possible sur un 2×2).
pub(crate) fn yellow_corners_permute(c: &mut CubieCube, corners_only: bool) -> Result<Stage, SolveError> {
    let mut macros = if corners_only { Macro::auf() } else { Vec::new() };
    macros.extend(rotations(&["U R U' L' U R' U' L", "L' U R U' L U R' U'"]));
    let set = MacroSet::new(macros);
    let goal = |x: &CubieCube| {
        if corners_only {
            return first_layer_corners_done(x) && top_corners_placed(x);
        }
        two_layers_done(x) && top_edges_oriented(x) && top_edges_placed(x) && top_corners_placed(x)
    };
    let step = macro_step(c, &set, "Échanger les coins (3-cycle)".into(), 3, &goal)?;
    Ok(Stage {
        name: "Placement des coins jaunes",
        goal: "Mettre chaque coin jaune à sa place, même s'il est mal orienté.",
        steps: vec![step],
    })
}

// ---------------------------------------------------------------------------
// Étape 7 : orientation des coins jaunes

/// On garde le cube fixe et on amène chaque coin mal orienté en haut à droite
/// avec U. Pendant l'étape, `(R' D' R D)` dérange les couches du bas, qui se
/// remettent en place d'elles-mêmes quand tous les coins jaunes sont orientés.
pub(crate) fn yellow_corners_orient(c: &mut CubieCube) -> Result<Stage, SolveError> {
    let twist = parse_moves("R' D' R D R' D' R D").unwrap();
    let u = Move::new(crate::moves::Face::U, 1);
    let mut steps = Vec::new();
    let mut pending_u = 0u8;

    while (0..4).any(|i| c.co[i] != 0) {
        if c.co[URF] == 0 {
            c.apply_move(u);
            pending_u = (pending_u + 1) % 4;
            continue;
        }
        let mut moves = Vec::new();
        let mut names = Vec::new();
        if pending_u != 0 {
            let adjust = Move::new(u.face, pending_u);
            moves.push(adjust);
            names.push(adjust.to_string());
            pending_u = 0;
        }
        let piece = c.cp[URF] as usize;
        let mut reps = 0;
        while c.co[URF] != 0 {
            if reps == 2 {
                return Err(SolveError::Internal("coin jaune impossible à orienter".into()));
            }
            c.apply_moves(&twist);
            moves.extend_from_slice(&twist);
            reps += 1;
        }
        names.push(format!("({}) ×{}", format_moves(&twist[..4]), reps * 2));
        steps.push(Step {
            label: format!("Coin {}", corner_name(piece)),
            algorithm: names.join(" · "),
            moves,
        });
    }

    let mut adjust = 0u8;
    while !top_corners_placed(c) {
        if adjust == 4 {
            return Err(SolveError::Internal("face du haut impossible à aligner".into()));
        }
        c.apply_move(u);
        adjust += 1;
    }
    let total = (pending_u + adjust) % 4;
    if total != 0 {
        let m = Move::new(u.face, total);
        steps.push(Step {
            label: "Aligner la face du haut".into(),
            algorithm: m.to_string(),
            moves: vec![m],
        });
    }
    Ok(Stage {
        name: "Orientation des coins jaunes",
        goal: "Tourner chaque coin avec R' D' R D jusqu'à voir le jaune en haut, puis U.",
        steps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scramble::{random_scramble, Rng};

    fn check(scramble: &[Move]) {
        let start = CubieCube::from_moves(scramble);
        let sol = solve(&start).unwrap_or_else(|e| panic!("{e} pour {}", format_moves(scramble)));
        assert_eq!(sol.stages.len(), STAGE_COUNT);

        let checks: [fn(&CubieCube) -> bool; STAGE_COUNT] = [
            cross_done,
            first_layer_done,
            two_layers_done,
            |x| two_layers_done(x) && top_edges_oriented(x),
            |x| two_layers_done(x) && top_edges_oriented(x) && top_edges_placed(x),
            |x| two_layers_done(x) && top_edges_placed(x) && top_corners_placed(x),
            CubieCube::is_solved,
        ];
        let mut c = start;
        for (stage, ok) in sol.stages.iter().zip(checks) {
            c.apply_moves(&stage.moves());
            assert!(ok(&c), "étape « {} » non atteinte pour {}", stage.name, format_moves(scramble));
        }
        assert!(c.is_solved());
    }

    #[test]
    fn solves_solved_cube() {
        let sol = solve(&CubieCube::SOLVED).unwrap();
        assert_eq!(sol.move_count(), 0);
    }

    #[test]
    fn solves_superflip() {
        check(&parse_moves("U R2 F B R B2 R U2 L B2 R U' D' R2 F R' L B2 U2 F2").unwrap());
    }

    #[test]
    fn solves_random_scrambles() {
        let mut rng = Rng::new(2026);
        for _ in 0..60 {
            check(&random_scramble(&mut rng, 25));
        }
    }

    #[test]
    fn rejects_invalid_cube() {
        let mut c = CubieCube::SOLVED;
        c.co[0] = 1;
        assert_eq!(solve(&c).unwrap_err(), SolveError::Invalid(CubeError::CornerTwist));
    }
}

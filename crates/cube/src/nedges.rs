//! Les arêtes des grands cubes : appariement, puis deux dernières arêtes.
//!
//! Une **aile** est une moitié d'arête (deux facettes). Une arête est **appariée** quand
//! toutes ses ailes montrent la même paire de couleurs, dans le même sens. Chaque arête se
//! construit comme le fait un humain : on **prépare** par quelques tours de face (≤ 3) pour
//! placer les ailes à joindre, puis on joue « tranche · retourner · tranche inverse » : la
//! tranche intérieure (parallèle à la face tournée une seule fois par le retournement) amène
//! l'aile voisine, `R U R' F R' F' R` l'échange avec une aile de la rangée, la tranche
//! inverse remet les centres. Le retournement n'utilise que des faces extérieures : les
//! centres reviennent d'eux-mêmes. Chaque recherche a pour objectif de faire gagner une aile
//! à la meilleure arête libre (n'importe quelle place) sans désapparier les précédentes.
//!
//! Les deux dernières arêtes se font avec `Dw R F' U R' F Dw'` (tranche `Dw` adaptée à la
//! taille), et, pour N impair, la parité des arêtes quand une orbite reste croisée.

use crate::facelet::{edge_name, Color, EDGE_COLOR};
use crate::moves::Face;
use crate::nalgs::{edge_flip, l2e_layers, wing_swap};
use crate::ncenters::rotations;
use crate::ncube::{move_perm, wing_facelets_n, NCube, MAX_SIZE};
use crate::nmove::{format_nmoves, simplify_n, NMove};
use crate::nsearch::{NMacro, NMacroSet, Tracker};
use crate::nsolve::{NStage, NStep};
use crate::solver::SolveError;
use std::cell::OnceCell;
use std::collections::HashSet;

/// Couleur de la `k`-ième facette d'aile suivie.
type Get<'a> = &'a dyn Fn(usize) -> Color;
/// Objectif : lit l'état des ailes par `Get`.
type Goal<'a> = &'a dyn Fn(Get) -> bool;
type Pair = (Color, Color);

/// Arête UF dans l'ordre de `EDGE_FACELET`.
const UF: usize = 1;
/// Les arêtes qui s'apparient une à une (ordre de `EDGE_FACELET`) ; les deux autres restent.
const PAIRED_ONE_BY_ONE: usize = 10;
/// Profondeur maximale des tours de préparation.
const SETUP_DEPTH: usize = 3;

/// Suite de coups jouée d'un bloc après la préparation.
struct Finisher {
    moves: Vec<NMove>,
    name: String,
    /// `src[k]` : index suivi d'où vient la couleur qui arrive en `k`.
    src: Vec<u16>,
}

struct Edges {
    n: usize,
    /// Ailes par arête (N - 2).
    w: usize,
    /// Facettes d'ailes, arête par arête, aile par aile (deux facettes chacune).
    watched: Vec<usize>,
    /// Index suivi de chaque facette du cube (`u16::MAX` : non suivie).
    index: Vec<u16>,
    /// Tours de préparation : une face, 1 à 3 quarts.
    setup: NMacroSet,
    /// Retournements avec tranches : autour de l'axe vertical seulement, puis toutes orientations.
    vertical: Vec<Finisher>,
    anywhere: OnceCell<Vec<Finisher>>,
}

impl Edges {
    fn new(n: usize) -> Edges {
        let watched: Vec<usize> = wing_facelets_n(n).into_iter().flat_map(|(_, p)| p).collect();
        let mut index = vec![u16::MAX; 6 * n * n];
        for (k, &f) in watched.iter().enumerate() {
            index[f] = k as u16;
        }
        let turns = Face::ALL
            .into_iter()
            .flat_map(|f| (1..=3).map(move |t| NMacro::from_moves(n, vec![NMove::face_turn(f, t)])))
            .collect();
        let setup = NMacroSet::new(n, turns, &Tracker::new(watched.clone()));
        let mut edges = Edges { n, w: n - 2, watched, index, setup, vertical: Vec::new(), anywhere: OnceCell::new() };
        edges.vertical = edges.flip_finishers(false);
        edges
    }

    fn anywhere(&self) -> &[Finisher] {
        self.anywhere.get_or_init(|| self.flip_finishers(true))
    }

    fn finisher(&self, moves: Vec<NMove>, name: String) -> Finisher {
        let n = self.n;
        let mut perm: Vec<u16> = (0..6 * n * n).map(|i| i as u16).collect();
        for &m in &moves {
            let step = move_perm(n, m);
            for p in perm.iter_mut() {
                *p = step[*p as usize];
            }
        }
        let mut inv = vec![0u16; perm.len()];
        for (i, &p) in perm.iter().enumerate() {
            inv[p as usize] = i as u16;
        }
        let src = self.watched.iter().map(|&f| self.index[inv[f] as usize]).collect::<Vec<_>>();
        assert!(src.iter().all(|&s| s != u16::MAX), "ailes non stables par {name}");
        Finisher { moves, name, src }
    }

    fn read(&self, cube: &NCube) -> Vec<Color> {
        self.watched.iter().map(|&f| cube.get(f)).collect()
    }

    fn pair_of(&self, get: Get, e: usize, t: usize) -> Pair {
        let k = (e * self.w + t) * 2;
        (get(k), get(k + 1))
    }

    /// Nombre d'ailes de l'arête `e` qui s'accordent : celles qui montrent la paire de l'aile
    /// du milieu (N impair, qui ne bouge pas par rapport à l'arête) ou la paire la plus répandue.
    fn score(&self, get: Get, e: usize) -> usize {
        let w = self.w;
        let mut pairs = [(Color::U, Color::U); MAX_SIZE];
        for (t, p) in pairs.iter_mut().enumerate().take(w) {
            *p = self.pair_of(get, e, t);
        }
        let pairs = &pairs[..w];
        let count = |p: &Pair| pairs.iter().filter(|q| *q == p).count();
        if self.n % 2 == 1 {
            count(&pairs[w / 2])
        } else {
            pairs.iter().map(count).max().unwrap_or(0)
        }
    }

    fn paired(&self, get: Get, e: usize) -> bool {
        let first = self.pair_of(get, e, 0);
        (1..self.w).all(|t| self.pair_of(get, e, t) == first)
    }

    fn total(&self, get: Get) -> usize {
        (0..12).map(|e| self.score(get, e)).sum()
    }

    /// Cherche une préparation (≤ `SETUP_DEPTH` tours de face) puis, au plus, un des
    /// finisseurs d'un des niveaux (essayés dans l'ordre) qui atteignent `goal` ; applique le
    /// tout au cube et renvoie les coups et leur nom.
    fn improve(
        &self,
        cube: &mut NCube,
        goal: Goal,
        tiers: &[&[Finisher]],
        depth: usize,
    ) -> Option<(Vec<NMove>, String)> {
        for finishers in tiers {
            let reached = |state: &[Color]| {
                goal(&|k| state[k]) || finishers.iter().any(|f| goal(&|k| state[f.src[k] as usize]))
            };
            let Some(path) = self.setup.search(cube, depth, &reached) else { continue };
            let (mut moves, setup_name) = self.setup.apply_path(cube, &path);
            let mut names = if path.is_empty() { Vec::new() } else { vec![setup_name] };
            let state = self.read(cube);
            if !goal(&|k| state[k]) {
                let f = finishers.iter().find(|f| goal(&|k| state[f.src[k] as usize]))?;
                cube.apply_all(&f.moves);
                moves.extend_from_slice(&f.moves);
                names.push(f.name.clone());
            }
            return Some((moves, names.join(" · ")));
        }
        None
    }

    /// Comme [`Edges::improve`] mais « préparation · finisseur · préparation inverse » : les
    /// préparations (1 ou 2 tours de face) sont défaites, ce qui laisse en place les arêtes
    /// déjà appariées que la préparation déplace.
    fn improve_conjugated(
        &self,
        cube: &mut NCube,
        goal: Goal,
        finishers: &[Finisher],
    ) -> Option<(Vec<NMove>, String)> {
        let n = self.n;
        let state = self.read(cube);
        for setup in short_setups().into_iter().filter(|s| !s.is_empty()) {
            let (s, back) = (self.finisher(setup.clone(), String::new()), self.finisher(inverse_of(&setup), String::new()));
            let found = finishers.iter().find(|f| {
                goal(&|k| state[s.src[f.src[back.src[k] as usize] as usize] as usize])
            });
            if let Some(f) = found {
                let mut moves = s.moves.clone();
                moves.extend_from_slice(&f.moves);
                moves.extend_from_slice(&back.moves);
                cube.apply_all(&moves);
                let name = format!("{} · {} · {}", format_nmoves(n, &s.moves), f.name, format_nmoves(n, &back.moves));
                return Some((moves, name));
            }
        }
        None
    }

    /// Dernier recours des deux dernières arêtes : deux ailes d'une même orbite sont à
    /// échanger, dans des arêtes ou des places quelconques. On cherche (parcours en largeur sur
    /// la seule position des deux ailes) une suite A de tours de face et de retournements qui
    /// les amène face à face sur l'arête UF, puis on joue « A · échange d'ailes · A⁻¹ ». On
    /// essaie ainsi chaque paire d'ailes des arêtes non appariées jusqu'à un gain.
    fn improve_transported(&self, cube: &mut NCube, swaps: &[Finisher]) -> Option<(Vec<NMove>, String)> {
        let (n, w) = (self.n, self.w);
        let state = self.read(cube);
        let get = |k: usize| state[k];
        let total = self.total(&get);
        let loose: Vec<usize> = (0..12)
            .filter(|&e| !self.paired(&get, e))
            .flat_map(|e| (0..w).map(move |t| e * w + t))
            .collect();

        let mut macros: Vec<Finisher> = Face::ALL
            .into_iter()
            .flat_map(|f| (1..=3).map(move |t| NMove::face_turn(f, t)))
            .map(|m| self.finisher(vec![m], m.notation(n)))
            .collect();
        macros.extend(self.vertical.iter().map(|f| self.finisher(f.moves.clone(), f.name.clone())));
        let dst: Vec<Vec<u16>> = macros
            .iter()
            .map(|m| {
                let mut d = vec![0u16; m.src.len()];
                for (k, &s) in m.src.iter().enumerate() {
                    d[s as usize] = k as u16;
                }
                d
            })
            .collect();
        let orbit = |t: usize| t.min(w - 1 - t);

        for (i, &x) in loose.iter().enumerate() {
            for &y in &loose[i + 1..] {
                if orbit(x % w) != orbit(y % w) {
                    continue;
                }
                // Un nœud : (position de l'aile x, position de l'aile y), par leur facette 0.
                type Node = [u16; 2];
                let start: Node = [(2 * x) as u16, (2 * y) as u16];
                let mut nodes: Vec<(Node, usize, usize)> = vec![(start, usize::MAX, usize::MAX)];
                let mut seen: HashSet<Node> = HashSet::from([start]);
                let mut next = 0;
                while next < nodes.len() {
                    let (pos, ..) = nodes[next];
                    let (wx, wy) = (pos[0] as usize / 2, pos[1] as usize / 2);
                    let (tx, ty) = (wx % w, wy % w);
                    if wx / w == UF && wy / w == UF && tx + ty == w - 1 && tx < ty {
                        let mut path = Vec::new();
                        let mut at = next;
                        while nodes[at].1 != usize::MAX {
                            path.push(nodes[at].2);
                            at = nodes[at].1;
                        }
                        path.reverse();
                        let a: Vec<NMove> = path.iter().flat_map(|&m| macros[m].moves.clone()).collect();
                        // Les `swaps` sont rangés par orbite k = 2, 3, … : `swaps[k - 2]`.
                        let swap = &swaps[tx];
                        let back = inverse_of(&a);
                        let mut moves = a.clone();
                        moves.extend_from_slice(&swap.moves);
                        moves.extend(back);
                        let mut trial = cube.clone();
                        trial.apply_all(&moves);
                        let after = self.read(&trial);
                        if self.total(&|k| after[k]) > total {
                            *cube = trial;
                            let names: Vec<&str> = path.iter().map(|&m| macros[m].name.as_str()).collect();
                            let name = if names.is_empty() {
                                swap.name.clone()
                            } else {
                                format!("{} · {} · (retour)", names.join(" · "), swap.name)
                            };
                            return Some((moves, name));
                        }
                    }
                    for (m, d) in dst.iter().enumerate() {
                        let node = [d[pos[0] as usize], d[pos[1] as usize]];
                        if seen.insert(node) {
                            nodes.push((node, next, m));
                        }
                    }
                    next += 1;
                }
            }
        }
        None
    }

    /// Retournements `R U R' F R' F' R`, leurs inverses et leurs images par rotation du cube ;
    /// avec le quart de tour net qu'ils font à une face (les tranches lui sont parallèles ; son inverse remet
    /// en place la couronne d'arêtes de cette face).
    fn flips(&self, all_rotations: bool) -> Vec<(Vec<NMove>, NMove)> {
        let base = edge_flip();
        let inverse: Vec<NMove> = base.iter().rev().map(|m| m.inverse()).collect();
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for g in rotations() {
            if !all_rotations && g[Face::U.index()] != Face::U {
                continue;
            }
            for alg in [&base, &inverse] {
                let moves: Vec<NMove> =
                    alg.iter().map(|m| NMove::face_turn(g[m.face.index()], m.turns)).collect();
                let net = Face::ALL.into_iter().find_map(|f| {
                    let turns = moves.iter().filter(|m| m.face == f).map(|m| m.turns as usize).sum::<usize>() % 4;
                    (turns != 0).then(|| NMove::face_turn(f, turns as u8))
                });
                if let Some(net) = net {
                    if seen.insert(moves.clone()) {
                        out.push((moves, net));
                    }
                }
            }
        }
        out
    }

    /// « tranche · retourner · tranche inverse » pour toutes les tranches intérieures
    /// contiguës parallèles à l'axe du retournement, et le retournement seul.
    fn flip_finishers(&self, all_rotations: bool) -> Vec<Finisher> {
        let n = self.n;
        let mut out = Vec::new();
        for (flip, net) in self.flips(all_rotations) {
            let flip_name = format_nmoves(n, &flip);
            let fix = net.inverse();
            // Sans tranche, puis avec chaque tranche ; avec ou sans remise en place de la couronne.
            let mut slices = vec![None];
            for a in 2..n {
                for b in a..n {
                    for turns in 1..=3u8 {
                        slices.push(Some(NMove::new(net.face, a as u8, b as u8, turns)));
                    }
                }
            }
            for slice in slices {
                for ring in [false, true] {
                    let mut moves: Vec<NMove> = slice.into_iter().collect();
                    moves.extend_from_slice(&flip);
                    moves.extend(slice.map(NMove::inverse));
                    let mut name = match slice {
                        Some(s) => format!(
                            "tranche {} · retourner {flip_name} · tranche {}",
                            s.notation(n),
                            s.inverse().notation(n)
                        ),
                        None => format!("retourner {flip_name}"),
                    };
                    if ring {
                        moves.push(fix);
                        name = format!("{name} · {}", fix.notation(n));
                    }
                    out.push(self.finisher(moves, name));
                }
            }
        }
        out
    }

    /// Apparie une arête de plus, à n'importe quelle place libre (les arêtes `done` le sont
    /// déjà et le restent) ; renvoie la sous-étape, la place de l'arête appariée et l'arête
    /// (index de `EDGE_COLOR`) que la sous-étape nomme : une arête appariée par elle, de
    /// préférence une qui ne l'était pas avant, et pas encore nommée (`named`).
    fn pair_edge(
        &self,
        cube: &mut NCube,
        done: &[usize],
        named: &[usize],
    ) -> Result<(NStep, usize, usize), SolveError> {
        let paired_pieces = |cube: &NCube| -> Vec<usize> {
            let state = self.read(cube);
            let get = |k: usize| state[k];
            (0..12).filter(|&e| self.paired(&get, e)).map(|e| piece_of(self.pair_of(&get, e, 0))).collect()
        };
        let before = paired_pieces(cube);
        let free: Vec<usize> = (0..12).filter(|e| !done.contains(e)).collect();
        // Meilleure arête libre : celle qui a déjà le plus d'ailes accordées.
        let best = |get: Get| free.iter().map(|&e| self.score(get, e)).max().unwrap_or(0);
        let (mut moves, mut names) = (Vec::new(), Vec::new());
        for _ in 0..self.w {
            let state = self.read(cube);
            let base = best(&|k| state[k]);
            if base == self.w {
                break;
            }
            let goal = |get: Get| {
                done.iter().all(|&e| self.paired(get, e)) && best(get) > base
            };
            // Du moins coûteux au plus coûteux : préparation courte, préparation défaite après
            // coup, préparation longue ; d'abord autour de l'axe vertical, puis toute orientation.
            let (m, name) = self
                .improve(cube, &goal, &[&self.vertical], 2)
                .or_else(|| self.improve_conjugated(cube, &goal, &self.vertical))
                .or_else(|| self.improve(cube, &goal, &[&self.vertical], SETUP_DEPTH))
                .or_else(|| self.improve(cube, &goal, &[self.anywhere()], 2))
                .or_else(|| self.improve_conjugated(cube, &goal, self.anywhere()))
                .or_else(|| self.improve(cube, &goal, &[self.anywhere()], SETUP_DEPTH))
                .ok_or_else(|| {
                SolveError::Internal(format!("arêtes : aucune façon d'apparier une arête de plus ({} faites)", done.len()))
            })?;
            moves.extend(m);
            names.push(name);
        }
        let state = self.read(cube);
        let get = |k: usize| state[k];
        let target = free
            .iter()
            .copied()
            .find(|&e| self.paired(&get, e))
            .ok_or_else(|| SolveError::Internal("arêtes : aucune arête appariée à la fin de la recherche".into()))?;
        if !done.iter().all(|&e| self.paired(&get, e)) {
            return Err(SolveError::Internal("arêtes : une arête déjà appariée a été défaite".into()));
        }
        let after = paired_pieces(cube);
        let piece = after
            .iter()
            .copied()
            .find(|p| !before.contains(p) && !named.contains(p))
            .or_else(|| after.iter().copied().find(|p| !named.contains(p)))
            .ok_or_else(|| SolveError::Internal("arêtes : aucune arête appariée à nommer".into()))?;
        let label = format!("Arête {}", edge_name(piece));
        let algorithm = if names.is_empty() { "déjà en place".to_string() } else { names.join(" · ") };
        Ok((NStep { label, algorithm, moves: simplify_n(&moves) }, target, piece))
    }

    /// Les deux dernières arêtes, avec la parité des arêtes pour N impair.
    fn last_two(&self, cube: &mut NCube, done: &[usize]) -> Result<NStage, SolveError> {
        let n = self.n;
        let start = self.read(cube);
        let taken: Vec<usize> = done.iter().map(|&e| piece_of(self.pair_of(&|k| start[k], e, 0))).collect();
        let left: Vec<String> = (0..12).filter(|p| !taken.contains(p)).map(edge_name).collect();
        let label = format!("Arêtes {}", left.join(" et "));

        let l2e: Vec<Finisher> = (1..n)
            .flat_map(|a| (a..n).map(move |b| (a, b)))
            .map(|(a, b)| {
                let moves = l2e_layers(n, a, b);
                let name = format!("deux dernières arêtes {}", format_nmoves(n, &moves));
                self.finisher(moves, name)
            })
            .collect();
        let parity: Vec<Finisher> = (2..=n / 2)
            .map(|k| {
                let moves = wing_swap(n, k);
                let name = format!("parité d'arête, orbite {k} : {}", format_nmoves(n, &moves));
                self.finisher(moves, name)
            })
            .collect();

        let mut steps: Vec<NStep> = Vec::new();
        // Les applications consécutives de l'algorithme se regroupent en une sous-étape.
        let mut open: Option<(Vec<NMove>, Vec<String>)> = None;
        let close = |open: &mut Option<(Vec<NMove>, Vec<String>)>, steps: &mut Vec<NStep>| {
            if let Some((moves, names)) = open.take() {
                steps.push(NStep { label: label.clone(), algorithm: names.join(" · "), moves: simplify_n(&moves) });
            }
        };
        for _ in 0..12 * self.w {
            let state = self.read(cube);
            let total = self.total(&|k| state[k]);
            if total == 12 * self.w {
                break;
            }
            let goal = |get: Get| self.total(get) > total;
            if let Some((moves, name)) = self.improve(cube, &goal, &[&l2e], SETUP_DEPTH) {
                let entry = open.get_or_insert_with(|| (Vec::new(), Vec::new()));
                entry.0.extend(moves);
                entry.1.push(name);
            } else if let Some((moves, name)) = self.improve(cube, &goal, &[&parity], SETUP_DEPTH) {
                close(&mut open, &mut steps);
                steps.push(NStep { label: "Parité d'arête".into(), algorithm: name, moves: simplify_n(&moves) });
            } else if let Some((moves, name)) = self.improve_transported(cube, &parity) {
                close(&mut open, &mut steps);
                let label = if n % 2 == 1 { "Parité d'arête" } else { "Échange d'ailes" };
                steps.push(NStep { label: label.into(), algorithm: name, moves: simplify_n(&moves) });
            } else {
                // Cas qui demandent deux applications dont la première n'avance pas seule :
                // recherche courte parmi les tours de face, l'algorithme et la parité.
                let mut macros: Vec<NMacro> = Face::ALL
                    .into_iter()
                    .flat_map(|f| (1..=3).map(move |t| NMacro::from_moves(n, vec![NMove::face_turn(f, t)])))
                    .collect();
                for f in l2e.iter().chain(&parity) {
                    macros.push(NMacro::new(n, f.moves.clone(), f.name.clone()));
                }
                let set = NMacroSet::new(n, macros, &Tracker::new(self.watched.clone()));
                let depth = if n <= 5 { 5 } else { 4 };
                let solved = |st: &[Color]| self.total(&|k| st[k]) == 12 * self.w;
                if let Some(path) = set.search(cube, depth, &solved) {
                    let (moves, name) = set.apply_path(cube, &path);
                    close(&mut open, &mut steps);
                    steps.push(NStep { label: label.clone(), algorithm: name, moves: simplify_n(&moves) });
                    break;
                }
                return Err(SolveError::Internal("arêtes : les deux dernières arêtes résistent".into()));
            }
        }
        close(&mut open, &mut steps);
        if steps.is_empty() {
            steps.push(NStep { label, algorithm: "déjà en place".into(), moves: Vec::new() });
        }
        Ok(NStage {
            name: "Deux dernières arêtes".into(),
            goal: "Apparier les deux dernières arêtes avec l'algorithme des deux dernières arêtes \
                   (et la parité d'arête sur les cubes impairs)"
                .into(),
            steps,
        })
    }
}

/// Suite inverse.
fn inverse_of(moves: &[NMove]) -> Vec<NMove> {
    moves.iter().rev().map(|m| m.inverse()).collect()
}

/// Préparations de 1 ou 2 tours de face (sans deux tours de la même face de suite).
fn short_setups() -> Vec<Vec<NMove>> {
    let turns: Vec<NMove> =
        Face::ALL.into_iter().flat_map(|f| (1..=3).map(move |t| NMove::face_turn(f, t))).collect();
    let mut setups: Vec<Vec<NMove>> = vec![Vec::new()];
    setups.extend(turns.iter().map(|&m| vec![m]));
    for &a in &turns {
        for &b in turns.iter().filter(|b| b.face != a.face) {
            setups.push(vec![a, b]);
        }
    }
    setups
}

/// Arête du 3×3 (index de `EDGE_COLOR`) dont les couleurs sont celles de la paire.
fn piece_of((a, b): Pair) -> usize {
    EDGE_COLOR.iter().position(|c| (c[0] == a && c[1] == b) || (c[0] == b && c[1] == a)).unwrap_or(0)
}

/// Apparie les 12 arêtes d'un cube N×N (N ≥ 4) dont les centres sont faits ; les centres
/// restent faits. Renvoie les étapes « Appariement des arêtes » et « Deux dernières arêtes ».
pub(crate) fn solve_edges(cube: &mut NCube) -> Result<Vec<NStage>, SolveError> {
    let n = cube.n();
    if n < 4 {
        return Err(SolveError::Internal(format!("arêtes : cube {n}×{n} sans ailes à apparier")));
    }
    let centers_done = |cube: &NCube| {
        (0..6).all(|f| {
            (1..n - 1).all(|r| (1..n - 1).all(|c| cube.get(f * n * n + r * n + c) == Color::ALL[f]))
        })
    };
    if !centers_done(cube) {
        return Err(SolveError::Internal("arêtes : les centres ne sont pas faits".into()));
    }
    let edges = Edges::new(n);
    let mut steps = Vec::new();
    let mut done = Vec::new();
    let mut named = Vec::new();
    for _ in 0..PAIRED_ONE_BY_ONE {
        let (step, place, piece) = edges.pair_edge(cube, &done, &named)?;
        steps.push(step);
        done.push(place);
        named.push(piece);
    }
    let first = NStage {
        name: "Appariement des arêtes".into(),
        goal: "Joindre les ailes de chaque arête : tranche, retournement, tranche inverse".into(),
        steps,
    };
    let second = edges.last_two(cube, &done)?;
    let state = edges.read(cube);
    if !centers_done(cube) || !(0..12).all(|e| edges.paired(&|k| state[k], e)) {
        return Err(SolveError::Internal("arêtes : centres abîmés ou arête non appariée à la fin".into()));
    }
    Ok(vec![first, second])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facelet::Color;
    use crate::nalgs::edge_parity_odd;
    use crate::ncenters::solve_centers;
    use crate::ncube::wing_facelets_n;
    use crate::nmove::{parse_nmoves, random_nscramble};
    use crate::scramble::Rng;
    use std::time::Instant;

    /// Les centres de chaque face ont la couleur de la face.
    fn centers_done(cube: &NCube) -> bool {
        let n = cube.n();
        (0..6).all(|f| {
            (1..n - 1).all(|r| (1..n - 1).all(|c| cube.get(f * n * n + r * n + c) == Color::ALL[f]))
        })
    }

    /// Les 12 arêtes sont appariées : toutes les ailes d'une arête montrent la même paire
    /// de couleurs, dans le même sens.
    fn edges_paired(cube: &NCube) -> bool {
        let mut first: Vec<Option<[Color; 2]>> = vec![None; 12];
        wing_facelets_n(cube.n()).into_iter().all(|(e, pair)| {
            let colors = pair.map(|f| cube.get(f));
            *first[e].get_or_insert(colors) == colors
        })
    }

    fn scrambled(rng: &mut Rng, n: usize) -> NCube {
        let mut cube = NCube::solved(n);
        cube.apply_all(&random_nscramble(rng, n));
        if n % 2 == 1 {
            let rotation = cube.orientation_to_standard().unwrap();
            cube.apply_all(&rotation);
        }
        cube
    }

    fn labels(stages: &[NStage]) -> Vec<&str> {
        stages.iter().flat_map(|s| s.steps.iter().map(|st| st.label.as_str())).collect()
    }

    #[test]
    fn edges_paired_random() {
        for (n, count) in [(4, 20), (5, 20), (6, 5), (7, 5)] {
            let mut rng = Rng::new(600 + n as u64);
            let mut total_time = std::time::Duration::ZERO;
            let mut total_moves = 0;
            for _ in 0..count {
                let mut cube = scrambled(&mut rng, n);
                solve_centers(&mut cube).unwrap();
                let start = cube.clone();
                let started = Instant::now();
                let stages = solve_edges(&mut cube).unwrap();
                total_time += started.elapsed();
                assert!(centers_done(&cube), "n = {n} : centres abîmés");
                assert!(edges_paired(&cube), "n = {n} : arêtes non appariées");
                let names: Vec<&str> = stages.iter().map(|s| s.name.as_str()).collect();
                assert_eq!(names, ["Appariement des arêtes", "Deux dernières arêtes"]);
                let pairing = labels(&stages[..1]);
                assert_eq!(pairing.len(), 10, "n = {n}");
                assert!(pairing.iter().all(|l| l.starts_with("Arête ")), "n = {n} : {pairing:?}");
                assert!(stages[1].steps.iter().all(|s| s.label.starts_with("Arêtes ")
                    || s.label == "Parité d'arête" || s.label == "Échange d'ailes"));
                for step in stages.iter().flat_map(|s| &s.steps) {
                    assert!(step.moves.is_empty() || !step.algorithm.is_empty(), "n = {n}, {} : algorithme sans nom", step.label);
                }
                let mut replay = start.clone();
                for stage in &stages {
                    replay.apply_all(&stage.moves());
                }
                assert_eq!(replay, cube, "n = {n} : rejouer les coups ne donne pas le même état");
                total_moves += stages.iter().map(|s| s.move_count()).sum::<usize>();
            }
            println!(
                "arêtes {n}×{n} : {count} cubes, {:.2?} par cube, {} coups en moyenne",
                total_time / count,
                total_moves / count as usize
            );
        }
    }

    /// Chaque sous-étape d'appariement porte le nom d'une arête différente, et cette arête
    /// est bien appariée une fois la sous-étape rejouée.
    #[test]
    fn pairing_labels_are_distinct_and_true() {
        for n in [4, 5] {
            let mut rng = Rng::new(700 + n as u64);
            for _ in 0..20 {
                let mut cube = scrambled(&mut rng, n);
                solve_centers(&mut cube).unwrap();
                let mut replay = cube.clone();
                let stages = solve_edges(&mut cube).unwrap();
                let mut seen: Vec<String> = Vec::new();
                for step in &stages[0].steps {
                    replay.apply_all(&step.moves);
                    assert!(!seen.contains(&step.label), "n = {n} : {} répété", step.label);
                    seen.push(step.label.clone());
                    let name = step.label.strip_prefix("Arête ").unwrap();
                    let piece = (0..12).find(|&p| edge_name(p) == name).unwrap();
                    let mut slots: Vec<Vec<[Color; 2]>> = vec![Vec::new(); 12];
                    for (e, pair) in wing_facelets_n(n) {
                        slots[e].push(pair.map(|f| replay.get(f)));
                    }
                    let paired = slots.iter().any(|w| {
                        w.iter().all(|p| *p == w[0]) && piece_of((w[0][0], w[0][1])) == piece
                    });
                    assert!(paired, "n = {n} : {} n'est pas appariée après sa sous-étape", step.label);
                }
            }
        }
    }

    #[test]
    #[ignore]
    fn edges_stress() {
        for (n, count) in [(4, 300), (5, 200), (6, 80), (7, 60)] {
            let mut rng = Rng::new(9000 + n as u64);
            for _ in 0..count {
                let mut cube = scrambled(&mut rng, n);
                solve_centers(&mut cube).unwrap();
                solve_edges(&mut cube).unwrap();
                assert!(centers_done(&cube) && edges_paired(&cube));
            }
            println!("stress {n} ok");
        }
    }

    #[test]
    fn odd_edge_parity_case() {
        for n in [5, 7] {
            for (k, turns) in [(2, "R U F' L2 D B' U2"), (2, "F2 L' D2 R B U'"), (2, "U R2 F D' L B2")] {
                let mut cube = NCube::solved(n);
                cube.apply_all(&edge_parity_odd(n, k));
                cube.apply_all(&parse_nmoves(n, turns).unwrap());
                assert!(centers_done(&cube) && !edges_paired(&cube));
                let start = cube.clone();
                let stages = solve_edges(&mut cube).unwrap();
                assert!(centers_done(&cube) && edges_paired(&cube), "n = {n}, {turns}");
                assert!(labels(&stages).contains(&"Parité d'arête"), "n = {n}, {turns} : {:?}", labels(&stages));
                let mut replay = start;
                for stage in &stages {
                    replay.apply_all(&stage.moves());
                }
                assert_eq!(replay, cube);
            }
        }
    }
}

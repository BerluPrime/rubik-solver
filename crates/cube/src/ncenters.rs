//! Les centres des grands cubes (N ≥ 4), pièce par pièce.
//!
//! Étape 1 : le centre blanc en D, puis le jaune en U. Étape 2 : le cube tourne (`z`), le
//! blanc passe à gauche et le jaune à droite ; on forme vert (F), rouge (U), bleu (B) puis
//! orange (D), et `z'` remet le cube. Après `z`, seules des tranches parallèles à R servent
//! (elles ne touchent ni L ni R) : c'est ce que donnent d'elles-mêmes les insertions et les
//! commutateurs retenus, car ils ne peuvent toucher qu'à la face visée et à des faces non finies.
//!
//! Une face se fait orbite par orbite, de l'intérieur vers l'extérieur ; une orbite est
//! l'ensemble des pièces de centre échangeables (même position à une rotation près). Pour
//! chaque pièce, on essaie, du plus court au plus long :
//! 1. une **insertion** `kR U kR'` (et ses images sur les autres faces), éventuellement
//!    encadrée par un tour de la face visée, après un tour de la face d'où vient la pièce ;
//! 2. un **commutateur** de centres `kR U lL' U' kR' U lL U'` (3-cycle, et ses images),
//!    encadré de même, quand l'insertion déplacerait une pièce déjà placée ;
//! 3. si les pièces utiles sont toutes sur la face opposée : une insertion qui les amène sur
//!    une face voisine, puis 1 ou 2.

use std::collections::HashSet;

use crate::facelet::Color;
use crate::moves::Face;
use crate::nalgs::{center_comm, center_inserts};
use crate::ncube::{move_perm, NCube};
use crate::nmove::{format_nmoves, simplify_n, NMove};
use crate::nsearch::{NMacro, NMacroSet, Tracker};
use crate::nsolve::{NStage, NStep};
use crate::solver::SolveError;

/// Image d'un algorithme standard, avec ses permutations.
struct Alg {
    moves: Vec<NMove>,
    /// `inv[j]` : facette d'où vient ce qui arrive en `j`.
    inv: Vec<u16>,
    /// Facettes de centre déplacées.
    moved: Vec<usize>,
}

impl Alg {
    fn new(n: usize, moves: Vec<NMove>) -> Alg {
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
        let moved = (0..perm.len()).filter(|&i| perm[i] as usize != i && is_center(n, i)).collect();
        Alg { moves, inv, moved }
    }

    /// Face tournée au milieu d'une insertion `X S X'`.
    fn turned(&self) -> Face {
        self.moves[1].face
    }
}

/// Toutes les images, par les 24 rotations du cube, des insertions et des commutateurs.
struct Pool {
    inserts: Vec<Alg>,
    comms: Vec<Alg>,
}

impl Pool {
    fn new(n: usize) -> Pool {
        let rotations = rotations();
        let mut seen = HashSet::new();
        let mut images = |bases: Vec<Vec<NMove>>| {
            let mut out = Vec::new();
            for base in bases {
                for g in &rotations {
                    let moves: Vec<NMove> = base
                        .iter()
                        .map(|m| nearest(n, NMove::new(g[m.face.index()], m.outer, m.inner, m.turns)))
                        .collect();
                    if seen.insert(moves.clone()) {
                        out.push(Alg::new(n, moves));
                    }
                }
            }
            out
        };
        let inserts = images((2..n).flat_map(|k| center_inserts(n, k)).collect());
        let comms = images(
            (2..n)
                .flat_map(|k| (2..n).map(move |l| (k, l)))
                .filter(|&(k, l)| k + l != n + 1)
                .map(|(k, l)| center_comm(n, k, l))
                .collect(),
        );
        Pool { inserts, comms }
    }
}

/// Écrit une tranche seule depuis la face la plus proche, comme on la nomme : sur le 5×5,
/// `4L` devient `2R'` (même mouvement).
fn nearest(n: usize, m: NMove) -> NMove {
    let depth = m.outer as usize;
    if m.outer == m.inner && 2 * depth > n + 1 {
        NMove::slice(m.face.opposite(), (n + 1 - depth) as u8, 4 - m.turns)
    } else {
        m
    }
}

/// Les 24 rotations du cube, chacune vue comme le renommage des faces qu'elle induit
/// (`g[f.index()]` : où va la face `f`). Une rotation garde le sens des quarts de tour :
/// renommer les faces d'un algorithme donne le même algorithme joué sur d'autres faces.
pub(crate) fn rotations() -> Vec<[Face; 6]> {
    use Face::*;
    let cycle = |pairs: [(Face, Face); 4]| {
        let mut g = Face::ALL;
        for (from, to) in pairs {
            g[from.index()] = to;
        }
        g
    };
    let x = cycle([(F, U), (U, B), (B, D), (D, F)]);
    let y = cycle([(F, L), (L, B), (B, R), (R, F)]);
    let mut all = vec![Face::ALL];
    let mut i = 0;
    while i < all.len() {
        for g in [x, y] {
            let next = all[i].map(|f| g[f.index()]);
            if !all.contains(&next) {
                all.push(next);
            }
        }
        i += 1;
    }
    all
}

fn is_center(n: usize, i: usize) -> bool {
    let (r, c) = ((i % (n * n)) / n, i % n);
    (1..n - 1).contains(&r) && (1..n - 1).contains(&c)
}

/// Centre fixe d'une face (N impair) : il ne bouge jamais par rapport à sa face.
fn is_fixed(n: usize, i: usize) -> bool {
    n % 2 == 1 && i % (n * n) == (n / 2) * (n + 1)
}

fn face_of(n: usize, i: usize) -> Face {
    Face::ALL[i / (n * n)]
}

/// Positions (ligne, colonne) obtenues en tournant `(r, c)` d'un quart de tour à la fois.
fn rotation_class(n: usize, r: usize, c: usize) -> Vec<(usize, usize)> {
    let mut class = vec![(r, c)];
    let mut p = (r, c);
    for _ in 0..3 {
        p = (p.1, n - 1 - p.0);
        if !class.contains(&p) {
            class.push(p);
        }
    }
    class
}

/// Les orbites de centres d'une face, de l'intérieur vers l'extérieur.
fn face_orbits(n: usize) -> Vec<Vec<(usize, usize)>> {
    let mut classes: Vec<Vec<(usize, usize)>> = Vec::new();
    for r in 1..n - 1 {
        for c in 1..n - 1 {
            if !classes.iter().any(|class| class.contains(&(r, c))) {
                classes.push(rotation_class(n, r, c));
            }
        }
    }
    let m = n as i64 - 1;
    classes.sort_by_key(|class| {
        let (r, c) = class[0];
        (2 * r as i64 - m).pow(2) + (2 * c as i64 - m).pow(2)
    });
    classes
}

/// Toutes les facettes de l'orbite de la facette de centre `i` (sur les six faces).
fn orbit(n: usize, i: usize) -> Vec<usize> {
    let (r, c) = ((i % (n * n)) / n, i % n);
    let class = rotation_class(n, r, c);
    (0..6).flat_map(|f| class.iter().map(move |&(r, c)| f * n * n + r * n + c)).collect()
}

/// Chaque orbite doit contenir autant de pièces de chaque couleur qu'il y a de places par face.
fn check_orbits(cube: &NCube) -> Result<(), SolveError> {
    let n = cube.n();
    for class in face_orbits(n) {
        let (r, c) = class[0];
        let mut counts = [0usize; 6];
        for f in orbit(n, r * n + c) {
            counts[cube.get(f) as usize] += 1;
        }
        if let Some(color) = Color::ALL.iter().find(|&&col| counts[col as usize] != class.len()) {
            return Err(SolveError::Impossible(format!(
                "les centres {} ne peuvent pas venir d'un vrai cube (orbite de la case {}-{})",
                color.name_fr(),
                r + 1,
                c + 1
            )));
        }
    }
    Ok(())
}

/// Macro candidate pour une pièce : coups et nom pour l'apprenant.
type Spec = (Vec<NMove>, String);

/// `T^a (nom) T^-a` : l'algorithme est joué après avoir tourné la face visée, puis on la remet.
fn framed(n: usize, face: Face, a: u8, moves: &[NMove], name: String) -> Spec {
    if a == 0 {
        return (moves.to_vec(), name);
    }
    let (pre, post) = (NMove::face_turn(face, a), NMove::face_turn(face, 4 - a));
    let mut all = vec![pre];
    all.extend_from_slice(moves);
    all.push(post);
    (all, format!("{} ({name}) {}", pre.notation(n), post.notation(n)))
}

struct Centers<'a> {
    n: usize,
    pool: &'a Pool,
    /// Couleur visée pour chaque face, dans le repère courant du cube.
    target: [Color; 6],
    /// Faces dont tous les centres sont faits.
    done: [bool; 6],
    /// Facettes de centre dont la couleur est acquise (pièces déjà traitées, centres fixes).
    treated: Vec<bool>,
}

impl Centers<'_> {
    fn target_of(&self, i: usize) -> Color {
        self.target[i / (self.n * self.n)]
    }

    /// Faces non finies voisines de `face` : d'où viennent les pièces.
    fn sources(&self, face: Face) -> Vec<Face> {
        Face::ALL
            .into_iter()
            .filter(|&f| f != face && f != face.opposite() && !self.done[f.index()])
            .collect()
    }

    /// Fait les centres de `face`, pièce par pièce ; renvoie la sous-étape.
    fn solve_face(&mut self, cube: &mut NCube, face: Face, label: &str) -> Result<NStep, SolveError> {
        let n = self.n;
        self.treated = (0..6 * n * n)
            .map(|i| is_center(n, i) && (self.done[i / (n * n)] || is_fixed(n, i)))
            .collect();
        let mut moves = Vec::new();
        let mut names = Vec::new();
        for class in face_orbits(n) {
            for (r, c) in class {
                let t = face.index() * n * n + r * n + c;
                if self.treated[t] {
                    continue;
                }
                if cube.get(t) != self.target_of(t) {
                    let (m, name) = self.place(cube, face, t)?;
                    moves.extend(m);
                    names.push(name);
                }
                self.treated[t] = true;
                let disturbed = (0..6 * n * n).find(|&i| self.treated[i] && cube.get(i) != self.target_of(i));
                if let Some(bad) = disturbed {
                    return Err(SolveError::Internal(format!(
                        "centres : la facette {bad} a été dérangée en plaçant la facette {t}"
                    )));
                }
            }
        }
        self.done[face.index()] = true;
        let algorithm = if names.is_empty() { "déjà en place".to_string() } else { names.join(" · ") };
        Ok(NStep { label: label.to_string(), algorithm, moves: simplify_n(&moves) })
    }

    /// Amène une pièce de la bonne couleur en `t` sans déranger les pièces déjà traitées.
    fn place(&self, cube: &mut NCube, face: Face, t: usize) -> Result<Spec, SolveError> {
        let n = self.n;
        let sources = self.sources(face);
        let all_centers: Vec<usize> = (0..6 * n * n).filter(|&i| is_center(n, i)).collect();
        let orbit = orbit(n, t);
        let setups: Vec<Spec> = sources
            .iter()
            .flat_map(|&s| (1..=3).map(move |k| NMove::face_turn(s, k)))
            .map(|m| (vec![m], m.notation(n)))
            .collect();
        let inserts = self.inserts_into(face, t, &sources);
        let comms = self.comms_into(face, t, &sources);
        // Les insertions déplacent des lignes entières : on suit tous les centres. Les
        // commutateurs, tours de faces non finies et transferts ne touchent aux pièces
        // traitées que dans l'orbite de `t` : on ne suit que cette orbite.
        let (all, orb) = (all_centers.as_slice(), orbit.as_slice());
        let mut tiers: Vec<(&[usize], Vec<&[Spec]>, usize)> =
            vec![(all, vec![&setups, &inserts], 2), (orb, vec![&setups, &comms], 2)];
        let far = face.opposite();
        let transfers = if self.done[far.index()] { Vec::new() } else { self.transfers(far, t, &sources) };
        if !transfers.is_empty() {
            tiers.push((all, vec![&setups, &transfers, &inserts], 2));
            tiers.push((orb, vec![&setups, &transfers, &comms], 3));
        }
        for (tracked, specs, depth) in tiers {
            if let Some(found) = self.search(cube, t, tracked, &specs, depth) {
                return Ok(found);
            }
        }
        Err(SolveError::Internal(format!("centres : aucune pièce trouvée pour la facette {t}")))
    }

    /// Cherche (au plus `depth` macros) de quoi placer `t` sans déranger les facettes traitées
    /// parmi `tracked` ; applique le chemin trouvé au cube.
    fn search(
        &self,
        cube: &mut NCube,
        t: usize,
        tracked: &[usize],
        specs: &[&[Spec]],
        depth: usize,
    ) -> Option<Spec> {
        let n = self.n;
        if specs.last().is_none_or(|s| s.is_empty()) {
            return None;
        }
        let mut index = vec![usize::MAX; 6 * n * n];
        for (k, &f) in tracked.iter().enumerate() {
            index[f] = k;
        }
        // La pièce visée d'abord : c'est elle qui échoue le plus souvent.
        let checks: Vec<(usize, Color)> = std::iter::once(t)
            .chain(tracked.iter().copied().filter(|&f| self.treated[f]))
            .map(|f| (index[f], self.target_of(f)))
            .collect();
        let goal = move |state: &[Color]| checks.iter().all(|&(k, c)| state[k] == c);
        let macros = specs
            .iter()
            .flat_map(|s| s.iter())
            .map(|(moves, name)| NMacro::new(n, moves.clone(), name.clone()))
            .collect();
        let set = NMacroSet::new(n, macros, &Tracker::new(tracked.to_vec()));
        let path = set.search(cube, depth, &goal)?;
        Some(set.apply_path(cube, &path))
    }

    /// Insertions (éventuellement encadrées par un tour de `face`) qui amènent en `t` une
    /// pièce d'une face source.
    fn inserts_into(&self, face: Face, t: usize, sources: &[Face]) -> Vec<Spec> {
        let n = self.n;
        let mut out = Vec::new();
        for a in 0..4u8 {
            let q = if a == 0 { t } else { move_perm(n, NMove::face_turn(face, a))[t] as usize };
            for alg in &self.pool.inserts {
                let from = alg.inv[q] as usize;
                if from != q && sources.contains(&alg.turned()) && face_of(n, from) == alg.turned() {
                    let name = format!("insertion {}", format_nmoves(n, &alg.moves));
                    out.push(framed(n, face, a, &alg.moves, name));
                }
            }
        }
        out
    }

    /// Commutateurs (éventuellement encadrés par un tour de `face`) qui amènent en `t` une
    /// pièce d'une face source, sans toucher à aucune autre pièce de `face`.
    fn comms_into(&self, face: Face, t: usize, sources: &[Face]) -> Vec<Spec> {
        let n = self.n;
        let mut out = Vec::new();
        for a in 0..4u8 {
            let q = if a == 0 { t } else { move_perm(n, NMove::face_turn(face, a))[t] as usize };
            for alg in &self.pool.comms {
                if alg.moved.contains(&q)
                    && alg.moved.iter().all(|&p| p == q || sources.contains(&face_of(n, p)))
                {
                    let name = format!("commutateur {}", format_nmoves(n, &alg.moves));
                    out.push(framed(n, face, a, &alg.moves, name));
                }
            }
        }
        out
    }

    /// Insertions qui font passer des pièces de l'orbite de `t` de la face opposée `far`
    /// vers une face source.
    fn transfers(&self, far: Face, t: usize, sources: &[Face]) -> Vec<Spec> {
        let n = self.n;
        let orbit = orbit(n, t);
        self.pool
            .inserts
            .iter()
            .filter(|alg| {
                let line: Vec<usize> = alg.moved.iter().copied().filter(|&p| face_of(n, p) != far).collect();
                alg.turned() == far
                    && line.iter().all(|&p| sources.contains(&face_of(n, p)))
                    && line.iter().any(|p| orbit.contains(p))
            })
            .map(|alg| (alg.moves.clone(), format!("insertion {}", format_nmoves(n, &alg.moves))))
            .collect()
    }

    /// Le cube vient de tourner de `rotation` : couleurs visées et faces finies suivent.
    fn turn(&mut self, rotation: NMove) {
        let n = self.n;
        let perm = move_perm(n, rotation);
        let (target, done) = (self.target, self.done);
        for f in 0..6 {
            let g = perm[f * n * n + n + 1] as usize / (n * n);
            self.target[g] = target[f];
            self.done[g] = done[f];
        }
    }
}

/// Résout les centres d'un cube N×N (N ≥ 4). Pour N impair, le cube doit déjà être orienté
/// (centres fixes à leur place). Renvoie les étapes « Centres blanc et jaune » et
/// « 4 derniers centres » ; le cube est modifié en conséquence.
pub(crate) fn solve_centers(cube: &mut NCube) -> Result<Vec<NStage>, SolveError> {
    let n = cube.n();
    if n < 4 {
        return Err(SolveError::Internal(format!("centres : cube {n}×{n} sans centres à former")));
    }
    check_orbits(cube)?;
    let pool = Pool::new(n);
    let mut centers = Centers { n, pool: &pool, target: Color::ALL, done: [false; 6], treated: Vec::new() };

    let white = centers.solve_face(cube, Face::D, "Centre blanc")?;
    let yellow = centers.solve_face(cube, Face::U, "Centre jaune")?;
    let first = NStage {
        name: "Centres blanc et jaune".into(),
        goal: "Regrouper les centres blancs en bas puis jaunes en haut".into(),
        steps: vec![white, yellow],
    };

    let rotation_step = |label: &str, m: NMove| NStep {
        label: label.to_string(),
        algorithm: format_nmoves(n, &[m]),
        moves: vec![m],
    };
    let side_faces_done = [Face::R, Face::F, Face::L, Face::B].iter().all(|&f| {
        let i = f.index();
        (1..n - 1).all(|r| (1..n - 1).all(|c| cube.get(i * n * n + r * n + c) == Color::ALL[i]))
    });
    let steps = if side_faces_done {
        // Rien à former : ni z ni z' pour rien.
        vec![NStep {
            label: "Centres vert, rouge, bleu et orange".into(),
            algorithm: "déjà en place".into(),
            moves: Vec::new(),
        }]
    } else {
        let z = NMove::rotation(Face::F, n, 1);
        cube.apply(z);
        centers.turn(z);
        let mut steps = vec![rotation_step("Tourner le cube (z)", z)];
        // Après z : le rouge (ancien L) est en haut, l'orange (ancien R) en bas.
        let last_four = [
            (Face::F, "Centre vert"),
            (Face::U, "Centre rouge"),
            (Face::B, "Centre bleu"),
            (Face::D, "Centre orange"),
        ];
        for (face, label) in last_four {
            steps.push(centers.solve_face(cube, face, label)?);
        }
        let z_back = z.inverse();
        cube.apply(z_back);
        steps.push(rotation_step("Remettre le cube (z')", z_back));
        steps
    };
    let second = NStage {
        name: "4 derniers centres".into(),
        goal: "Le blanc et le jaune passent sur les côtés (z) ; on forme vert, rouge, bleu, orange \
               avec des insertions par tranche qui ne les touchent pas"
            .into(),
        steps,
    };

    let all_done = (0..6 * n * n).all(|i| !is_center(n, i) || cube.get(i) == Color::ALL[i / (n * n)]);
    if !all_done {
        return Err(SolveError::Internal("centres : une face n'est pas faite à la fin".into()));
    }
    Ok(vec![first, second])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nmove::random_nscramble;
    use crate::scramble::Rng;
    use std::time::Instant;

    /// Les (n-2)² centres de chaque face ont la couleur standard de la face.
    fn centers_done(cube: &NCube) -> bool {
        let n = cube.n();
        (0..6).all(|f| {
            (1..n - 1).all(|r| (1..n - 1).all(|c| cube.get(f * n * n + r * n + c) == Color::ALL[f]))
        })
    }

    /// Cube mélangé ; N impair : orienté comme le fait `nsolve` avant les centres.
    fn scrambled(rng: &mut Rng, n: usize) -> NCube {
        let mut cube = NCube::solved(n);
        cube.apply_all(&random_nscramble(rng, n));
        if n % 2 == 1 {
            let rotation = cube.orientation_to_standard().unwrap();
            cube.apply_all(&rotation);
        }
        cube
    }

    const LABELS: [&str; 8] = [
        "Centre blanc",
        "Centre jaune",
        "Tourner le cube (z)",
        "Centre vert",
        "Centre rouge",
        "Centre bleu",
        "Centre orange",
        "Remettre le cube (z')",
    ];

    fn labels(stages: &[NStage]) -> Vec<&str> {
        stages.iter().flat_map(|s| s.steps.iter().map(|st| st.label.as_str())).collect()
    }

    /// Centres déjà faits (arêtes en désordre) : l'étape « 4 derniers centres » ne joue rien,
    /// pas même les rotations z et z'.
    #[test]
    fn centers_already_done_play_nothing() {
        for n in [4, 6] {
            let mut rng = Rng::new(800 + n as u64);
            let mut cube = scrambled(&mut rng, n);
            solve_centers(&mut cube).unwrap();
            assert!(centers_done(&cube));
            let before = cube.clone();
            let stages = solve_centers(&mut cube).unwrap();
            assert_eq!(cube, before, "n = {n}");
            for stage in &stages {
                assert_eq!(stage.move_count(), 0, "n = {n} : {} {:?}", stage.name, labels(&stages));
            }
            assert!(!labels(&stages).iter().any(|l| l.contains("(z")), "n = {n} : {:?}", labels(&stages));
        }
    }

    #[test]
    fn centers_solved_random() {
        for (n, count) in [(4, 20), (5, 20), (6, 5), (7, 5)] {
            let mut rng = Rng::new(500 + n as u64);
            let started = Instant::now();
            let mut total_moves = 0;
            for _ in 0..count {
                let start = scrambled(&mut rng, n);
                let mut cube = start.clone();
                let stages = solve_centers(&mut cube).unwrap();
                assert!(centers_done(&cube), "n = {n} : centres non résolus");
                let names: Vec<&str> = stages.iter().map(|s| s.name.as_str()).collect();
                assert_eq!(names, ["Centres blanc et jaune", "4 derniers centres"]);
                assert_eq!(labels(&stages), LABELS);
                let mut replay = start.clone();
                for stage in &stages {
                    replay.apply_all(&stage.moves());
                }
                assert_eq!(replay, cube, "n = {n} : rejouer les coups ne donne pas le même état");
                total_moves += stages.iter().map(|s| s.move_count()).sum::<usize>();
            }
            let elapsed = started.elapsed();
            println!(
                "centres {n}×{n} : {count} mélanges en {elapsed:.2?} \
                 ({:.0?} par cube, {} coups en moyenne)",
                elapsed / count,
                total_moves / count as usize
            );
        }
    }

    #[test]
    fn centers_noop_when_solved() {
        for n in 4..=7 {
            let mut cube = NCube::solved(n);
            let stages = solve_centers(&mut cube).unwrap();
            assert!(cube.is_solved());
            assert_eq!(labels(&stages), ["Centre blanc", "Centre jaune", "Centres vert, rouge, bleu et orange"]);
            for step in stages.iter().flat_map(|s| &s.steps) {
                assert!(step.moves.is_empty(), "n = {n}, {}", step.label);
            }
        }
    }

    /// Le commutateur (encadré par un tour de la face visée) amène en toute place de centre
    /// une pièce de n'importe quelle face voisine : c'est ce qui garantit l'étape 2 de `place`.
    #[test]
    fn commutator_reaches_every_center() {
        for n in 4..=7 {
            let pool = Pool::new(n);
            let centers =
                Centers { n, pool: &pool, target: Color::ALL, done: [false; 6], treated: Vec::new() };
            for face in Face::ALL {
                for source in Face::ALL.into_iter().filter(|&s| s != face && s != face.opposite()) {
                    for t in (0..6 * n * n).filter(|&i| face_of(n, i) == face && is_center(n, i)) {
                        assert!(
                            is_fixed(n, t) || !centers.comms_into(face, t, &[source]).is_empty(),
                            "n = {n} : aucun commutateur de {source:?} vers la facette {t}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn slices_named_from_nearest_face() {
        let (r, l) = (NMove::slice(Face::R, 2, 3), NMove::slice(Face::L, 4, 1));
        assert_eq!(nearest(5, l), r);
        assert_eq!(nearest(5, r), r);
        assert_eq!(nearest(5, NMove::slice(Face::L, 3, 1)), NMove::slice(Face::L, 3, 1));
        assert_eq!(nearest(4, NMove::slice(Face::U, 3, 2)), NMove::slice(Face::D, 2, 2));
    }

    #[test]
    fn centers_impossible_orbit() {
        // 6×6 : un centre « coin » (1, 1) de U échangé avec un centre oblique (1, 2) de F.
        let n = 6;
        let mut cube = NCube::solved(n);
        let (a, b) = (n + 1, 2 * n * n + n + 2);
        let (ca, cb) = (cube.get(a), cube.get(b));
        cube.set(a, cb);
        cube.set(b, ca);
        assert!(matches!(solve_centers(&mut cube), Err(SolveError::Impossible(_))));
    }

    #[test]
    fn centers_steps_name_algorithms() {
        let mut rng = Rng::new(77);
        for n in 4..=7 {
            let mut cube = scrambled(&mut rng, n);
            for step in solve_centers(&mut cube).unwrap().iter().flat_map(|s| &s.steps) {
                if !step.moves.is_empty() {
                    assert!(!step.algorithm.is_empty(), "n = {n}, {} : algorithme sans nom", step.label);
                }
            }
        }
    }
}

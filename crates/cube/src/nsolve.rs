//! Point d'entrée du solveur N×N : types de solution, vérification des pièces, et
//! résolution du 3×3 (réutilise le solveur « méthode débutant »).

use std::collections::HashMap;

use crate::cubie::CubieCube;
use crate::facelet::{
    corner_name, edge_name, from_facelets, Color, Facelets, CORNER_COLOR, EDGE_COLOR, from_facelets_unchecked,
};
use crate::n2x2::solve_2x2;
use crate::nalgs::{oll_parity, pll_parity};
use crate::ncenters::solve_centers;
use crate::ncube::{corner_facelets_n, facelet_geometry_n, wing_facelets_n, NCube};
use crate::nedges::solve_edges;
use crate::nmove::{format_nmoves, NMove};
use crate::solver::{solve_with_hook, ParityHook, SolveError, Stage};

/// Une sous-étape : placer une pièce, ou appliquer un algorithme.
#[derive(Clone, Debug)]
pub struct NStep {
    pub label: String,
    pub algorithm: String,
    pub moves: Vec<NMove>,
}

#[derive(Clone, Debug)]
pub struct NStage {
    pub name: String,
    pub goal: String,
    pub steps: Vec<NStep>,
}

impl NStage {
    pub fn moves(&self) -> Vec<NMove> {
        self.steps.iter().flat_map(|s| s.moves.iter().copied()).collect()
    }

    pub fn move_count(&self) -> usize {
        self.steps.iter().map(|s| s.moves.len()).sum()
    }
}

#[derive(Clone, Debug)]
pub struct NSolution {
    pub n: usize,
    pub stages: Vec<NStage>,
}

impl NSolution {
    pub fn moves(&self) -> Vec<NMove> {
        self.stages.iter().flat_map(|s| s.moves()).collect()
    }

    pub fn move_count(&self) -> usize {
        self.stages.iter().map(|s| s.move_count()).sum()
    }
}

/// Vérifie que les pièces du cube existent vraiment : comptes de couleurs et centres
/// (via `validate`), coins bien orientés, et pour N ≥ 4 ailes cohérentes.
pub fn check_pieces(cube: &NCube) -> Result<(), SolveError> {
    let impossible = |msg: String| SolveError::Impossible(msg);
    cube.validate().map_err(|e| impossible(e.to_string()))?;
    let n = cube.n();
    let mut seen = [false; 8];
    let mut twist = 0usize;
    for (k, facelets) in corner_facelets_n(n).iter().enumerate() {
        let colors = facelets.map(|f| cube.get(f));
        let piece = CORNER_COLOR.iter().position(|c| (0..3).any(|r| (0..3).all(|i| c[(i + r) % 3] == colors[i])));
        let Some(piece) = piece else {
            return Err(impossible(format!("le coin en {} a des couleurs impossibles", corner_name(k))));
        };
        if std::mem::replace(&mut seen[piece], true) {
            return Err(impossible(format!("le coin {} apparaît deux fois", corner_name(piece))));
        }
        // Orientation : rang de la facette jaune ou blanche dans le coin.
        twist += colors.iter().position(|c| matches!(c, Color::U | Color::D)).unwrap_or(0);
    }
    if twist % 3 != 0 {
        return Err(impossible("un coin est tourné sur lui-même : impossible avec un vrai cube".into()));
    }
    if n >= 5 && n % 2 == 1 {
        skeleton_check(cube)?;
    }
    if n >= 4 {
        let mut counts = [0usize; 12];
        for (_, pair) in wing_facelets_n(n) {
            let [a, b] = pair.map(|f| cube.get(f));
            let edge = EDGE_COLOR.iter().position(|c| (c[0] == a && c[1] == b) || (c[0] == b && c[1] == a));
            match edge {
                Some(e) => counts[e] += 1,
                None => {
                    return Err(impossible(format!(
                        "une aile {}-{} n'existe sur aucune arête",
                        a.name_fr(),
                        b.name_fr()
                    )))
                }
            }
        }
        for (e, &k) in counts.iter().enumerate() {
            if k != n - 2 {
                return Err(impossible(format!(
                    "l'arête {} apparaît {k} fois au lieu de {}",
                    edge_name(e),
                    n - 2
                )));
            }
        }
        wings_chirality(cube)?;
    }
    Ok(())
}

/// Sens des ailes : chaque aile (hors aile du milieu) a une paire de couleurs et un sens ;
/// pour une paire et une orbite données, les deux ailes symétriques ont des sens opposés et
/// chaque (paire, orbite, sens) apparaît exactement une fois. Une aile peinte à l'envers
/// casse ce compte.
fn wings_chirality(cube: &NCube) -> Result<(), SolveError> {
    let n = cube.n();
    let w = n - 2;
    let mut counts: HashMap<(usize, usize, i32), usize> = HashMap::new();
    for (k, (_, pair)) in wing_facelets_n(n).into_iter().enumerate() {
        let t = k % w;
        if n % 2 == 1 && t == w / 2 {
            continue;
        }
        let [a, b] = pair.map(|f| cube.get(f));
        // Facette portant la couleur d'indice le plus faible, puis l'autre.
        let [fx, fy] = if (a as usize) < (b as usize) { pair } else { [pair[1], pair[0]] };
        let (x, y) = (cube.get(fx), cube.get(fy));
        let (nx, ny) = (facelet_geometry_n(n, fx).1, facelet_geometry_n(n, fy).1);
        let cross = [
            nx[1] * ny[2] - nx[2] * ny[1],
            nx[2] * ny[0] - nx[0] * ny[2],
            nx[0] * ny[1] - nx[1] * ny[0],
        ];
        let (pos, _) = facelet_geometry_n(n, pair[0]);
        let chirality = (0..3).map(|i| cross[i] * pos[i]).sum::<i32>().signum();
        let key = (x as usize * 6 + y as usize, t.min(w - 1 - t), chirality);
        let count = counts.entry(key).or_insert(0);
        *count += 1;
        if *count > 1 {
            return Err(SolveError::Impossible(format!("une aile {}-{} est montée à l'envers", x.name_fr(), y.name_fr())));
        }
    }
    Ok(())
}

/// N impair ≥ 5 : coins, aile du milieu de chaque arête et centres fixes forment un vrai 3×3 ;
/// sinon aucune suite de coups ne le résoudra (arête du milieu retournée, parité de pièces…).
fn skeleton_check(cube: &NCube) -> Result<(), SolveError> {
    let n = cube.n();
    let rotation = cube.orientation_to_standard().ok_or_else(|| SolveError::Impossible("centres impossibles".into()))?;
    let mut oriented = cube.clone();
    oriented.apply_all(&rotation);
    let mut f: Facelets = oriented.reduced_to_3x3();
    let wings = wing_facelets_n(n);
    for e in 0..12 {
        let pair = wings[e * (n - 2) + (n - 3) / 2].1;
        for k in 0..2 {
            f[crate::facelet::EDGE_FACELET[e][k]] = oriented.get(pair[k]);
        }
    }
    for (i, face) in Color::ALL.iter().enumerate() {
        f[i * 9 + 4] = *face;
    }
    from_facelets(&f).map(|_| ()).map_err(|e| {
        SolveError::Impossible(format!("arête du milieu retournée ou parité impossible ({e})"))
    })
}

/// Parités des cubes pairs : un grand cube réduit à un 3×3 peut avoir une arête retournée
/// ou deux arêtes échangées, impossibles sur un vrai 3×3. On les corrige avec un algorithme
/// qui ne touche, en couleurs, qu'à ces arêtes.
struct NParity {
    n: usize,
    /// Une parité est apparue alors qu'elle ne le devrait pas (N impair), ou la correction a échoué.
    failed: bool,
}

impl NParity {
    fn fix(&mut self, c: &mut CubieCube, label: &str, alg: fn(usize) -> Vec<NMove>) -> Option<NStep> {
        if self.n % 2 == 1 {
            self.failed = true;
            return None;
        }
        let alg = alg(self.n);
        let mut cube = NCube::from_reduced(self.n, c);
        cube.apply_all(&alg);
        match from_facelets_unchecked(&cube.reduced_to_3x3()) {
            Ok(fixed) => {
                *c = fixed;
                Some(NStep { label: label.into(), algorithm: format_nmoves(self.n, &alg), moves: alg })
            }
            Err(_) => {
                self.failed = true;
                None
            }
        }
    }
}

impl ParityHook for NParity {
    fn oll(&mut self, c: &mut CubieCube) -> Option<NStep> {
        if c.eo.iter().map(|&o| o as usize).sum::<usize>() % 2 == 0 {
            return None;
        }
        self.fix(c, "Parité OLL (une arête retournée)", oll_parity)
    }

    fn pll(&mut self, c: &mut CubieCube) -> Option<NStep> {
        if permutation_parity(&c.cp) == permutation_parity(&c.ep) {
            return None;
        }
        self.fix(c, "Parité PLL (deux arêtes échangées)", pll_parity)
    }
}

fn permutation_parity(p: &[u8]) -> usize {
    (0..p.len()).flat_map(|i| (i + 1..p.len()).map(move |j| (i, j))).filter(|&(i, j)| p[i] > p[j]).count() % 2
}

fn convert(stage: Stage) -> NStage {
    NStage {
        name: stage.name.to_string(),
        goal: stage.goal.to_string(),
        steps: stage
            .steps
            .into_iter()
            .map(|s| NStep {
                label: s.label,
                algorithm: s.algorithm,
                moves: s.moves.into_iter().map(NMove::from).collect(),
            })
            .collect(),
    }
}

/// Résout cube.n() ≥ 3 une fois ramené à un 3×3 : étapes du 3×3, avec les parités en tête
/// de la croix jaune et des arêtes jaunes.
fn solve_reduced(n: usize, reduced: &CubieCube) -> Result<Vec<NStage>, SolveError> {
    let mut hook = NParity { n, failed: false };
    let result = solve_with_hook(reduced, &mut hook);
    if hook.failed {
        return Err(SolveError::Internal("parité inattendue ou irréparable".into()));
    }
    let (solution, parity) = result?;
    let mut stages: Vec<NStage> = solution.stages.into_iter().map(convert).collect();
    for (index, step) in parity {
        stages[index].steps.insert(0, step);
    }
    Ok(stages)
}

/// Résout un cube N×N en étapes lisibles.
pub fn nsolve(cube: &NCube) -> Result<NSolution, SolveError> {
    check_pieces(cube)?;
    let n = cube.n();
    if n == 2 {
        return Ok(NSolution { n, stages: solve_2x2(cube)? });
    }
    let mut stages = Vec::new();
    let mut work = cube.clone();
    // N impair : les centres fixes donnent l'orientation. N pair : seulement si les centres
    // sont déjà faits (cube réduit, tourné) ; sinon la résolution des centres s'en charge.
    let rotation = if n % 2 == 1 {
        Some(
            cube.orientation_to_standard()
                .ok_or_else(|| SolveError::Impossible("centres impossibles".into()))?,
        )
    } else {
        cube.united_centers_orientation()
    };
    if let Some(rotation) = rotation {
        work.apply_all(&rotation);
        if !rotation.is_empty() {
            stages.push(NStage {
                name: "Orienter le cube".into(),
                goal: "Jaune en haut, vert devant".into(),
                steps: vec![NStep {
                    label: "Rotation du cube entier".into(),
                    algorithm: format_nmoves(n, &rotation),
                    moves: rotation,
                }],
            });
        }
    }
    if n == 3 {
        let c = work.to_cubie().map_err(|e| SolveError::Impossible(e.to_string()))?;
        c.verify()?;
        stages.extend(solve_reduced(n, &c)?);
        return Ok(NSolution { n, stages });
    }
    // Un cube déjà résolu (aux rotations près) n'a ni centres ni arêtes à former : sinon la
    // rotation `z` des centres ajouterait deux coups inutiles.
    if !work.is_solved() {
        stages.extend(solve_centers(&mut work)?);
        stages.extend(solve_edges(&mut work)?);
    }
    let reduced = from_facelets_unchecked(&work.reduced_to_3x3())
        .map_err(|e| SolveError::Internal(format!("lecture du cube réduit : {e}")))?;
    stages.extend(solve_reduced(n, &reduced)?);
    let mut check = cube.clone();
    for stage in &stages {
        check.apply_all(&stage.moves());
    }
    if !check.is_solved() {
        return Err(SolveError::Internal(format!("le {n}×{n} n'est pas résolu à la fin")));
    }
    Ok(NSolution { n, stages })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solver::solve;
    use crate::moves::Face;
    use crate::facelet::{CORNER_FACELET, EDGE_FACELET};
    use crate::nalgs::{oll_parity, pll_parity};
    use crate::nmove::{parse_nmoves, random_nscramble};
    use crate::scramble::{random_scramble, Rng};

    #[test]
    fn nsolve_3x3_matches_solve() {
        let mut rng = Rng::new(2026);
        for _ in 0..60 {
            let c = CubieCube::from_moves(&random_scramble(&mut rng, 25));
            let reference = solve(&c).unwrap();
            let ns = nsolve(&NCube::from_cubie(&c)).unwrap();
            let expected: Vec<NMove> = reference.moves().into_iter().map(NMove::from).collect();
            assert_eq!(ns.moves(), expected);
            assert_eq!(ns.stages.len(), reference.stages.len());
            for (a, b) in ns.stages.iter().zip(&reference.stages) {
                assert_eq!(a.name, b.name);
                assert_eq!(a.goal, b.goal);
            }
            let mut cube = NCube::from_cubie(&c);
            cube.apply_all(&ns.moves());
            assert!(cube.is_solved());
        }
    }

    #[test]
    fn nsolve_3x3_rotated_adds_stage_zero() {
        let mut cube = NCube::solved(3);
        cube.apply(NMove::rotation(Face::U, 3, 1));
        let ns = nsolve(&cube).unwrap();
        assert_eq!(ns.stages.len(), 8);
        assert_eq!(ns.stages[0].name, "Orienter le cube");
        assert_eq!(ns.stages[0].goal, "Jaune en haut, vert devant");
        assert_eq!(ns.stages[0].steps[0].label, "Rotation du cube entier");
        cube.apply_all(&ns.moves());
        assert!(cube.is_solved());
        // Un cube déjà orienté n'a pas d'étape 0.
        assert_eq!(nsolve(&NCube::solved(3)).unwrap().stages.len(), 7);
    }

    /// Cube pair déjà réduit (centres unis, arêtes appariées) mais tourné : une rotation du
    /// cube entier suffit, rien à refaire.
    #[test]
    fn nsolve_even_solved_rotated() {
        for n in [4, 6] {
            for turn in ["x", "y", "z2"] {
                let mut cube = NCube::solved(n);
                cube.apply_all(&parse_nmoves(n, turn).unwrap());
                let ns = nsolve(&cube).unwrap_or_else(|e| panic!("n = {n}, {turn} : {e}"));
                assert_eq!(ns.stages[0].name, "Orienter le cube", "n = {n}, {turn}");
                assert_eq!(ns.stages[0].steps.len(), 1);
                assert_eq!(ns.stages[0].moves().len(), 1, "n = {n}, {turn}");
                assert_eq!(ns.stages[0].goal, "Jaune en haut, vert devant");
                let mut replay = cube.clone();
                replay.apply_all(&ns.moves());
                assert!(replay.is_solved(), "n = {n}, {turn}");
            }
        }
    }

    /// 4×4 déjà réduit puis tourné : ni centres ni arêtes à refaire.
    #[test]
    fn nsolve_even_reduced_rotated_keeps_centers_and_edges() {
        let mut cube = NCube::solved(4);
        cube.apply_all(&parse_nmoves(4, "R U F x").unwrap());
        let ns = assert_solves(&cube);
        assert_eq!(ns.stages[0].name, "Orienter le cube");
        for stage in &ns.stages[1..] {
            if ["Centres blanc et jaune", "4 derniers centres", "Appariement des arêtes", "Deux dernières arêtes"]
                .contains(&stage.name.as_str())
            {
                assert_eq!(stage.move_count(), 0, "{} : {:?}", stage.name, stage.moves());
            }
        }
    }

    /// Une aile peinte à l'envers (deux couleurs échangées) est refusée tout de suite.
    #[test]
    fn check_pieces_rejects_flipped_wing() {
        for n in 4..=7 {
            let mut cube = NCube::solved(n);
            let [f0, f1] = wing_facelets_n(n)[0].1;
            let (a, b) = (cube.get(f0), cube.get(f1));
            cube.set(f0, b);
            cube.set(f1, a);
            let started = std::time::Instant::now();
            let result = nsolve(&cube);
            assert!(matches!(result, Err(SolveError::Impossible(_))), "n = {n} : {result:?}");
            assert!(started.elapsed().as_millis() < 500, "n = {n} : trop lent");
        }
    }

    /// Les cubes légitimes passent la vérification des ailes.
    #[test]
    fn check_pieces_accepts_scrambles() {
        let mut rng = Rng::new(31);
        for n in 4..=7 {
            for _ in 0..30 {
                let cube = scrambled(n, &mut rng);
                check_pieces(&cube).unwrap_or_else(|e| panic!("n = {n} : {e}"));
            }
        }
    }

    #[test]
    fn nsolve_rejects_impossible_3x3() {
        let mut c = NCube::solved(3);
        let [a, b] = EDGE_FACELET[0];
        let (ca, cb) = (c.get(a), c.get(b));
        c.set(a, cb);
        c.set(b, ca);
        assert!(matches!(nsolve(&c), Err(SolveError::Impossible(_))));
    }

    fn scrambled(n: usize, rng: &mut Rng) -> NCube {
        let mut cube = NCube::solved(n);
        cube.apply_all(&random_nscramble(rng, n));
        cube
    }

    /// Rejoue chaque étape sur une copie : le cube est résolu à la fin.
    fn assert_solves(cube: &NCube) -> NSolution {
        let ns = nsolve(cube).unwrap_or_else(|e| panic!("n = {} : {e}", cube.n()));
        let mut replay = cube.clone();
        for stage in &ns.stages {
            replay.apply_all(&stage.moves());
        }
        assert!(replay.is_solved(), "n = {} non résolu", cube.n());
        ns
    }

    #[test]
    fn nsolve_all_sizes_random() {
        let mut rng = Rng::new(77);
        for (n, count) in [(2, 20), (4, 20), (5, 20), (6, 5), (7, 5)] {
            for _ in 0..count {
                assert_solves(&scrambled(n, &mut rng));
            }
        }
    }

    /// Cube résolu, puis algorithme de parité, puis quelques tours de face.
    fn with_parity(n: usize, algs: &[Vec<NMove>]) -> NCube {
        let mut cube = NCube::solved(n);
        for a in algs {
            cube.apply_all(a);
        }
        cube.apply_all(&parse_nmoves(n, "R U F2 L' D B").unwrap());
        cube
    }

    fn stage<'a>(ns: &'a NSolution, name: &str) -> &'a NStage {
        ns.stages.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("étape {name} absente"))
    }

    const OLL_LABEL: &str = "Parité OLL (une arête retournée)";
    const PLL_LABEL: &str = "Parité PLL (deux arêtes échangées)";

    #[test]
    fn oll_parity_alone_4x4() {
        let ns = assert_solves(&with_parity(4, &[oll_parity(4)]));
        let cross = stage(&ns, "Croix jaune");
        assert_eq!(cross.steps[0].label, OLL_LABEL);
        assert_eq!(cross.steps[0].algorithm, format_nmoves(4, &oll_parity(4)));
        assert!(cross.steps.len() >= 2);
        assert!(ns.stages.iter().flat_map(|s| &s.steps).all(|s| s.label != PLL_LABEL));
    }

    #[test]
    fn pll_parity_alone_4x4() {
        let ns = assert_solves(&with_parity(4, &[pll_parity(4)]));
        let edges = stage(&ns, "Arêtes jaunes");
        assert_eq!(edges.steps[0].label, PLL_LABEL);
        assert_eq!(edges.steps[0].algorithm, format_nmoves(4, &pll_parity(4)));
        assert!(ns.stages.iter().flat_map(|s| &s.steps).all(|s| s.label != OLL_LABEL));
    }

    #[test]
    fn both_parities_4x4() {
        let ns = assert_solves(&with_parity(4, &[oll_parity(4), pll_parity(4)]));
        assert_eq!(stage(&ns, "Croix jaune").steps[0].label, OLL_LABEL);
        assert_eq!(stage(&ns, "Arêtes jaunes").steps[0].label, PLL_LABEL);
    }

    #[test]
    fn both_parities_6x6() {
        let ns = assert_solves(&with_parity(6, &[oll_parity(6), pll_parity(6)]));
        assert_eq!(stage(&ns, "Croix jaune").steps[0].label, OLL_LABEL);
        assert_eq!(stage(&ns, "Arêtes jaunes").steps[0].label, PLL_LABEL);
    }

    #[test]
    fn solved_cubes_need_no_moves() {
        for n in 2..=7 {
            let ns = nsolve(&NCube::solved(n)).unwrap();
            assert_eq!(ns.move_count(), 0, "n = {n}");
        }
    }

    #[test]
    fn three_by_three_unchanged() {
        let mut rng = Rng::new(31);
        for _ in 0..20 {
            let c = CubieCube::from_moves(&random_scramble(&mut rng, 25));
            let reference = solve(&c).unwrap();
            let ns = nsolve(&NCube::from_cubie(&c)).unwrap();
            let expected: Vec<NMove> = reference.moves().into_iter().map(NMove::from).collect();
            assert_eq!(ns.moves(), expected);
            let labels: Vec<_> = ns.stages.iter().flat_map(|s| s.steps.iter().map(|x| x.label.clone())).collect();
            let want: Vec<_> = reference.stages.iter().flat_map(|s| s.steps.iter().map(|x| x.label.clone())).collect();
            assert_eq!(labels, want);
        }
    }

    #[test]
    fn middle_edge_flipped_5x5_is_impossible() {
        let mut c = NCube::solved(5);
        let wings = wing_facelets_n(5);
        // Aile du milieu (t = 1) de l'arête 0.
        let [a, b] = wings[1].1;
        let (ca, cb) = (c.get(a), c.get(b));
        c.set(a, cb);
        c.set(b, ca);
        let err = nsolve(&c).unwrap_err();
        assert!(matches!(err, SolveError::Impossible(_)), "{err}");
        // Même chose sur un 7×7 (aile du milieu t = 2).
        let mut c = NCube::solved(7);
        let [a, b] = wing_facelets_n(7)[2].1;
        let (ca, cb) = (c.get(a), c.get(b));
        c.set(a, cb);
        c.set(b, ca);
        assert!(matches!(nsolve(&c), Err(SolveError::Impossible(_))));
    }

    #[test]
    #[ignore]
    fn budget_7x7() {
        let mut rng = Rng::new(7);
        let mut total = 0;
        for i in 0..5 {
            let cube = scrambled(7, &mut rng);
            let t = std::time::Instant::now();
            let ns = assert_solves(&cube);
            let dt = t.elapsed();
            println!("7x7 #{i} : {dt:?}, {} coups", ns.move_count());
            assert!(dt.as_secs_f64() < 5.0, "trop lent : {dt:?}");
            total += ns.move_count();
        }
        println!("7x7 moyenne : {} coups", total / 5);
    }

    #[test]
    #[ignore]
    fn average_moves_per_size() {
        let mut rng = Rng::new(99);
        for n in 2..=7 {
            let count = if n <= 5 { 20 } else { 5 };
            let mut total = 0;
            for _ in 0..count {
                total += assert_solves(&scrambled(n, &mut rng)).move_count();
            }
            println!("n = {n} : moyenne {} coups ({count} mélanges)", total / count);
        }
    }

    #[test]
    fn corner_and_wing_tables() {
        assert_eq!(corner_facelets_n(3), CORNER_FACELET);
        let wings = wing_facelets_n(3);
        assert_eq!(wings.len(), 12);
        for (e, (idx, pair)) in wings.iter().enumerate() {
            assert_eq!((*idx, *pair), (e, EDGE_FACELET[e]));
        }
        assert_eq!(wing_facelets_n(2).len(), 0);
        let wings = wing_facelets_n(5);
        assert_eq!(wings.len(), 36);
        let mut seen = std::collections::HashSet::new();
        for (e, pair) in &wings {
            assert!(*e < 12);
            assert!(seen.insert(pair[0]) && seen.insert(pair[1]));
        }
        for corner in corner_facelets_n(5) {
            for f in corner {
                assert!(seen.insert(f), "facette partagée");
            }
        }
        // Chaque aile d'un cube résolu a les couleurs de son arête.
        let solved = NCube::solved(5);
        for (e, pair) in &wings {
            let mut got = [solved.get(pair[0]), solved.get(pair[1])];
            let mut want = EDGE_COLOR[*e];
            got.sort_by_key(|c| *c as usize);
            want.sort_by_key(|c| *c as usize);
            assert_eq!(got, want);
        }
    }

    #[test]
    fn impossible_pieces_detected() {
        // 4×4 : coin peint en miroir (deux facettes échangées).
        let mut c = NCube::solved(4);
        let f = corner_facelets_n(4)[0];
        let (a, b) = (c.get(f[0]), c.get(f[1]));
        c.set(f[0], b);
        c.set(f[1], a);
        let err = check_pieces(&c).unwrap_err();
        assert!(matches!(&err, SolveError::Impossible(m) if m.contains("coin")), "{err}");
        // 5×5 : une aile blanc-rouge échange sa facette rouge avec la verte d'une aile jaune-vert.
        let mut c = NCube::solved(5);
        let wings = wing_facelets_n(5);
        let find = |e: usize| wings.iter().find(|(i, _)| *i == e).unwrap().1;
        let (dl, uf) = (find(6), find(1));
        // EDGE 6 = DL (facettes D, L) ; EDGE 1 = UF (facettes U, F).
        c.set(dl[1], Color::F);
        c.set(uf[1], Color::L);
        let err = check_pieces(&c).unwrap_err();
        assert!(matches!(&err, SolveError::Impossible(m) if m.contains("apparaît")), "{err}");
        // 2×2 : coin avec deux faces jaunes.
        let mut c = NCube::solved(2);
        let f = corner_facelets_n(2)[0];
        let old = c.get(f[1]);
        c.set(f[1], Color::U);
        // Compensation pour garder les comptes : une facette jaune ailleurs devient `old`.
        let other = (0..24).find(|&i| c.get(i) == Color::U && !f.contains(&i)).unwrap();
        c.set(other, old);
        assert!(matches!(check_pieces(&c), Err(SolveError::Impossible(_))));
        // Un cube valide passe.
        for n in 2..=7 {
            assert_eq!(check_pieces(&NCube::solved(n)), Ok(()));
        }
        assert!(corner_name(0).len() > 0 && CORNER_COLOR.len() == 8);
    }
}

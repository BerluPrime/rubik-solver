//! Point d'entrée du solveur N×N : types de solution, vérification des pièces, et
//! résolution du 3×3 (réutilise le solveur « méthode débutant »).

use crate::facelet::{corner_name, edge_name, Color, CORNER_COLOR, EDGE_COLOR};
use crate::ncube::{corner_facelets_n, wing_facelets_n, NCube};
use crate::nmove::{format_nmoves, NMove};
use crate::n2x2::solve_2x2;
use crate::solver::{solve, SolveError};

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
    }
    Ok(())
}

/// Résout un cube N×N en étapes lisibles.
pub fn nsolve(cube: &NCube) -> Result<NSolution, SolveError> {
    check_pieces(cube)?;
    let n = cube.n();
    if n == 2 {
        return Ok(NSolution { n, stages: solve_2x2(cube)? });
    }
    if n != 3 {
        return Err(SolveError::Internal("à venir".into()));
    }
    let rotation = cube
        .orientation_to_standard()
        .ok_or_else(|| SolveError::Impossible("centres impossibles".into()))?;
    let mut oriented = cube.clone();
    oriented.apply_all(&rotation);
    let solution = solve(&oriented.to_cubie().map_err(|e| SolveError::Impossible(e.to_string()))?)?;
    let mut stages = Vec::new();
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
    for stage in solution.stages {
        stages.push(NStage {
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
        });
    }
    Ok(NSolution { n, stages })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cubie::CubieCube;
    use crate::moves::Face;
    use crate::facelet::{CORNER_FACELET, EDGE_FACELET};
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

    #[test]
    fn nsolve_rejects_impossible_3x3() {
        let mut c = NCube::solved(3);
        let [a, b] = EDGE_FACELET[0];
        let (ca, cb) = (c.get(a), c.get(b));
        c.set(a, cb);
        c.set(b, ca);
        assert!(matches!(nsolve(&c), Err(SolveError::Impossible(_))));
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

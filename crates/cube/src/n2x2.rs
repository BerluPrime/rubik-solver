//! Le 2×2 : les coins se résolvent comme ceux du 3×3 (étapes « coins » de la méthode
//! débutant), sans arêtes ni centres.

use crate::cubie::CubieCube;
use crate::facelet::{from_facelets_unchecked, to_facelets, CORNER_COLOR, CORNER_FACELET};
use crate::moves::Face;
use crate::ncube::{corner_facelets_n, NCube};
use crate::nmove::{format_nmoves, NMove};
use crate::nsolve::{NStage, NStep};
use crate::solver::{first_layer, yellow_corners_orient, yellow_corners_permute, SolveError};

/// Position DBL dans l'ordre des coins (URF UFL ULB UBR DFR DLF DBL DRB).
const DBL: usize = 6;

/// Le coin blanc-bleu-rouge est en bas à gauche derrière, blanc en bas.
fn dbl_in_place(cube: &NCube) -> bool {
    corner_facelets_n(2)[DBL].map(|f| cube.get(f)) == CORNER_COLOR[DBL]
}

/// La plus courte suite (0 à 2 coups) de rotations du cube entier qui amène le coin
/// blanc-bleu-rouge en DBL, blanc en bas.
fn orientation_rotation(cube: &NCube) -> Option<Vec<NMove>> {
    if dbl_in_place(cube) {
        return Some(vec![]);
    }
    let rotations: Vec<NMove> = [Face::R, Face::U, Face::F]
        .iter()
        .flat_map(|&f| (1..=3).map(move |t| NMove::rotation(f, 2, t)))
        .collect();
    let tried = |seq: &[NMove]| {
        let mut c = cube.clone();
        c.apply_all(seq);
        dbl_in_place(&c)
    };
    rotations
        .iter()
        .find(|&&a| tried(&[a]))
        .map(|&a| vec![a])
        .or_else(|| {
            rotations
                .iter()
                .flat_map(|&a| rotations.iter().map(move |&b| [a, b]))
                .find(|seq| tried(seq))
                .map(|seq| seq.to_vec())
        })
}

/// Lit les 8 coins d'un 2×2 orienté dans un `CubieCube` (arêtes résolues, `verify` non appelé).
fn read_corners(cube: &NCube) -> Result<CubieCube, SolveError> {
    let mut f = to_facelets(&CubieCube::SOLVED);
    for (i, slots) in corner_facelets_n(2).iter().enumerate() {
        for k in 0..3 {
            f[CORNER_FACELET[i][k]] = cube.get(slots[k]);
        }
    }
    from_facelets_unchecked(&f).map_err(|e| SolveError::Impossible(e.to_string()))
}

pub(crate) fn solve_2x2(cube: &NCube) -> Result<Vec<NStage>, SolveError> {
    let rotation = orientation_rotation(cube)
        .ok_or_else(|| SolveError::Impossible("il manque le coin blanc-bleu-rouge".into()))?;
    let mut oriented = cube.clone();
    oriented.apply_all(&rotation);
    let mut c = read_corners(&oriented)?;

    let mut stages = Vec::new();
    if !rotation.is_empty() {
        stages.push(NStage {
            name: "Orienter le cube".into(),
            goal: "Coin blanc-bleu-rouge en bas à gauche derrière (DBL), blanc en bas".into(),
            steps: vec![NStep {
                label: "Rotation du cube entier".into(),
                algorithm: format_nmoves(2, &rotation),
                moves: rotation,
            }],
        });
    }
    for stage in [
        first_layer(&mut c, true)?,
        yellow_corners_permute(&mut c, true)?,
        yellow_corners_orient(&mut c)?,
    ] {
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
    let mut check = cube.clone();
    for stage in &stages {
        check.apply_all(&stage.moves());
    }
    if !check.is_solved() {
        return Err(SolveError::Internal("le 2×2 n'est pas résolu à la fin".into()));
    }
    Ok(stages)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facelet::Color;
    use crate::nmove::random_nscramble;
    use crate::nsolve::nsolve;
    use crate::scramble::Rng;

    #[test]
    fn solves_random_2x2() {
        let mut rng = Rng::new(22);
        for _ in 0..100 {
            let scramble = random_nscramble(&mut rng, 2);
            let mut cube = NCube::solved(2);
            cube.apply_all(&scramble);
            let sol = nsolve(&cube).unwrap();
            assert!((3..=4).contains(&sol.stages.len()), "{} étapes", sol.stages.len());
            cube.apply_all(&sol.moves());
            assert!(cube.is_solved());
        }
    }

    #[test]
    fn solves_2x2_odd_corner_parity() {
        let mut cube = NCube::solved(2);
        cube.apply(NMove::face_turn(Face::U, 1));
        let sol = nsolve(&cube).unwrap();
        cube.apply_all(&sol.moves());
        assert!(cube.is_solved());
    }

    #[test]
    fn solved_2x2_is_empty() {
        let sol = nsolve(&NCube::solved(2)).unwrap();
        assert_eq!(sol.move_count(), 0);
    }

    #[test]
    fn rotated_2x2_gets_stage_zero() {
        let mut cube = NCube::solved(2);
        cube.apply(NMove::rotation(Face::U, 2, 1));
        let sol = nsolve(&cube).unwrap();
        assert_eq!(sol.stages[0].name, "Orienter le cube");
        assert_eq!(
            sol.stages[0].goal,
            "Coin blanc-bleu-rouge en bas à gauche derrière (DBL), blanc en bas"
        );
        cube.apply_all(&sol.moves());
        assert!(cube.is_solved());
    }

    #[test]
    fn rejects_twisted_2x2_corner() {
        let mut cube = NCube::solved(2);
        let f = corner_facelets_n(2)[0];
        let (a, b, c) = (cube.get(f[0]), cube.get(f[1]), cube.get(f[2]));
        cube.set(f[0], b);
        cube.set(f[1], c);
        cube.set(f[2], a);
        assert!(matches!(nsolve(&cube), Err(SolveError::Impossible(_))));
    }

    #[test]
    fn rejects_duplicate_2x2_corner() {
        // Le coin 1 est peint comme une copie du coin 0 (jaune-orange-vert) ; une facette
        // orange d'un coin suivant devient rouge pour garder les comptes de couleurs.
        let mut cube = NCube::solved(2);
        let (src, dst) = (corner_facelets_n(2)[0], corner_facelets_n(2)[1]);
        for k in 0..3 {
            cube.set(dst[k], cube.get(src[k]));
        }
        let other = corner_facelets_n(2)[2..]
            .iter()
            .flatten()
            .copied()
            .find(|&i| cube.get(i) == Color::R)
            .unwrap();
        cube.set(other, Color::L);
        assert_eq!(cube.validate(), Ok(()), "les comptes doivent rester plausibles");
        let err = nsolve(&cube).unwrap_err();
        assert!(matches!(&err, SolveError::Impossible(m) if m.contains("deux fois")), "{err}");
    }
}

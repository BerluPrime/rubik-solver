//! Validation d'un cube N×N saisi à la main, orientation standard et pont avec le 3×3.

use crate::cubie::CubieCube;
use crate::facelet::{from_facelets, to_facelets, Color, Facelets, CORNER_FACELET, EDGE_FACELET};
use crate::moves::Face;
use crate::ncube::{corner_facelets_n, wing_facelets_n, NCube, NCubeError};
use crate::nmove::NMove;

/// Facette du centre fixe de `face` ; n'existe que pour N impair.
pub fn center_facelet(n: usize, face: Face) -> Option<usize> {
    (n % 2 == 1).then(|| face.index() * n * n + (n / 2) * n + n / 2)
}

impl NCube {
    /// La plus courte suite (0 à 2 coups) de rotations `x y z` qui met chaque centre fixe
    /// sur sa face standard (jaune en haut, vert devant…). N impair seulement.
    pub fn orientation_to_standard(&self) -> Option<Vec<NMove>> {
        let n = self.n;
        center_facelet(n, Face::U)?;
        let rotations: Vec<NMove> = [Face::R, Face::U, Face::F]
            .iter()
            .flat_map(|&f| (1..=3).map(move |t| NMove::rotation(f, n, t)))
            .collect();
        let standard = |c: &NCube| {
            Face::ALL.iter().all(|&f| c.get(center_facelet(n, f).unwrap()) == Color::ALL[f.index()])
        };
        if standard(self) {
            return Some(vec![]);
        }
        for &a in &rotations {
            let mut one = self.clone();
            one.apply(a);
            if standard(&one) {
                return Some(vec![a]);
            }
        }
        for &a in &rotations {
            for &b in &rotations {
                let mut two = self.clone();
                two.apply_all(&[a, b]);
                if standard(&two) {
                    return Some(vec![a, b]);
                }
            }
        }
        None
    }

    /// N pair : si les centres de chaque face sont unis (centres faits, quelle que soit
    /// l'orientation du cube), la plus courte suite de rotations `x y z` qui les met aux
    /// couleurs standard ; `None` si des centres ne sont pas faits ou si deux faces ont la
    /// même couleur.
    pub(crate) fn united_centers_orientation(&self) -> Option<Vec<NMove>> {
        let n = self.n;
        if n % 2 == 1 || n < 4 {
            return None;
        }
        let united = (0..6).all(|f| {
            let first = self.get(f * n * n + n + 1);
            (1..n - 1).all(|r| (1..n - 1).all(|c| self.get(f * n * n + r * n + c) == first))
        });
        if !united {
            return None;
        }
        let standard = |c: &NCube| Face::ALL.iter().all(|&f| c.get(f.index() * n * n + n + 1) == Color::ALL[f.index()]);
        let rotations: Vec<NMove> = [Face::R, Face::U, Face::F]
            .iter()
            .flat_map(|&f| (1..=3).map(move |t| NMove::rotation(f, n, t)))
            .collect();
        if standard(self) {
            return Some(vec![]);
        }
        for &a in &rotations {
            let mut one = self.clone();
            one.apply(a);
            if standard(&one) {
                return Some(vec![a]);
            }
        }
        for &a in &rotations {
            for &b in &rotations {
                let mut two = self.clone();
                two.apply_all(&[a, b]);
                if standard(&two) {
                    return Some(vec![a, b]);
                }
            }
        }
        None
    }

    /// Vérifie qu'un état saisi est cohérent : comptage des couleurs, centres (N impair),
    /// et pour le 3×3 la validité complète (pièces existantes, orientations, parité).
    pub fn validate(&self) -> Result<(), NCubeError> {
        let expected = self.n * self.n;
        let counts = self.color_counts();
        if let Some(&color) = Color::ALL.iter().find(|&&c| counts[c as usize] != expected) {
            return Err(NCubeError::WrongColorCount { color, count: counts[color as usize], expected });
        }
        if self.n % 2 == 1 {
            let rotation = self.orientation_to_standard().ok_or(NCubeError::WrongCenters)?;
            if self.n == 3 {
                let mut oriented = self.clone();
                oriented.apply_all(&rotation);
                oriented.to_cubie()?;
            }
        }
        Ok(())
    }

    pub fn from_cubie(c: &CubieCube) -> NCube {
        NCube { n: 3, facelets: to_facelets(c).to_vec() }
    }

    /// Le 3×3 que voit un cube réduit : coins, première aile de chaque arête (celle de
    /// l'orbite la plus proche du bord) et facette (1,1) de chaque centre.
    pub(crate) fn reduced_to_3x3(&self) -> Facelets {
        let n = self.n;
        let mut f = [Color::U; 54];
        for (slots, target) in corner_facelets_n(n).iter().zip(CORNER_FACELET) {
            for k in 0..3 {
                f[target[k]] = self.get(slots[k]);
            }
        }
        for (e, pair) in wing_facelets_n(n).into_iter().step_by(n - 2) {
            for k in 0..2 {
                f[EDGE_FACELET[e][k]] = self.get(pair[k]);
            }
        }
        for face in 0..6 {
            f[face * 9 + 4] = self.get(face * n * n + n + 1);
        }
        f
    }

    /// Le cube N×N dont chaque autocollant du 3×3 `c` couvre tout son bloc.
    pub(crate) fn from_reduced(n: usize, c: &CubieCube) -> NCube {
        let small = to_facelets(c);
        let block = |k: usize| match k {
            0 => 0..1,
            1 => 1..n - 1,
            _ => n - 1..n,
        };
        let mut cube = NCube::solved(n);
        for (i, &color) in small.iter().enumerate() {
            let (face, k) = (i / 9, i % 9);
            for r in block(k / 3) {
                for col in block(k % 3) {
                    cube.set(face * n * n + r * n + col, color);
                }
            }
        }
        cube
    }

    /// Convertit un 3×3 (sans le réorienter) vers le modèle par pièces du solveur.
    pub fn to_cubie(&self) -> Result<CubieCube, NCubeError> {
        let facelets: Facelets = self.facelets.as_slice().try_into().map_err(|_| NCubeError::NotThree(self.n))?;
        from_facelets(&facelets).map_err(NCubeError::Invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cubie::CubeError;
    use crate::facelet::EDGE_FACELET;
    use crate::moves::parse_moves;
    use crate::ncube::{MAX_SIZE, MIN_SIZE};

    #[test]
    fn solved_cubes_are_valid() {
        for n in MIN_SIZE..=MAX_SIZE {
            assert_eq!(NCube::solved(n).validate(), Ok(()), "n {n}");
        }
    }

    #[test]
    fn wrong_count_detected() {
        let mut c = NCube::solved(4);
        c.set(0, Color::R);
        assert!(matches!(c.validate(), Err(NCubeError::WrongColorCount { .. })));
    }

    #[test]
    fn impossible_3x3_detected() {
        let mut c = NCube::solved(3);
        let [a, b] = EDGE_FACELET[0];
        let (ca, cb) = (c.get(a), c.get(b));
        c.set(a, cb);
        c.set(b, ca);
        assert_eq!(c.validate(), Err(NCubeError::Invalid(CubeError::EdgeFlip)));
    }

    #[test]
    fn validate_accepts_rotated_cube() {
        let mut c = NCube::solved(3);
        c.apply(NMove::rotation(Face::U, 3, 1));
        assert_eq!(c.validate(), Ok(()));
        let rot = c.orientation_to_standard().unwrap();
        assert_eq!(rot.len(), 1);
        c.apply_all(&rot);
        assert_eq!(c.to_cubie().unwrap(), CubieCube::SOLVED);
    }

    #[test]
    fn orientation_restores_scramble() {
        let scramble = parse_moves("R U2 F' L D B2").unwrap();
        let mut c = NCube::from_cubie(&CubieCube::from_moves(&scramble));
        c.apply(NMove::rotation(Face::R, 3, 1));
        c.apply(NMove::rotation(Face::U, 3, 1));
        assert_eq!(c.validate(), Ok(()));
        let rot = c.orientation_to_standard().unwrap();
        c.apply_all(&rot);
        assert_eq!(c.to_cubie().unwrap(), CubieCube::from_moves(&scramble));
    }

    #[test]
    fn standard_cube_needs_no_rotation() {
        assert_eq!(NCube::solved(5).orientation_to_standard(), Some(vec![]));
    }

    #[test]
    fn mirror_centers_rejected() {
        let mut c = NCube::solved(5);
        let r = center_facelet(5, Face::R).unwrap();
        let l = center_facelet(5, Face::L).unwrap();
        c.set(r, Color::L);
        c.set(l, Color::R);
        assert_eq!(c.validate(), Err(NCubeError::WrongCenters));
    }

    #[test]
    fn even_cubes_have_no_fixed_orientation() {
        assert_eq!(NCube::solved(4).orientation_to_standard(), None);
        assert_eq!(center_facelet(4, Face::U), None);
        assert_eq!(center_facelet(3, Face::F), Some(22));
    }

    #[test]
    fn cubie_bridge() {
        let x = CubieCube::from_moves(&parse_moves("F R U' B2 L").unwrap());
        assert_eq!(NCube::from_cubie(&x).to_cubie(), Ok(x));
        assert_eq!(NCube::solved(4).to_cubie(), Err(NCubeError::NotThree(4)));
    }
}

//! Cube N×N (2 ≤ N ≤ 7) représenté par ses 6·N² facettes.
//!
//! Même convention que [`crate::facelet`] : faces U R F D L B, chacune lue ligne par
//! ligne comme sur le patron. Pour N = 3, l'indexation est identique à `Facelets`.
//!
//! Géométrie en coordonnées doublées pour rester entier quel que soit N : une pièce
//! a ses coordonnées dans {-(N-1), -(N-3), …, N-1}. Pour N = 3 on obtient exactement
//! le double des coordonnées de [`crate::geometry::facelet_geometry`].

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::facelet::Color;
use crate::geometry::{face_normal, rotate90, IVec3};
use crate::moves::Face;
use crate::nmove::NMove;

pub const MIN_SIZE: usize = 2;
pub const MAX_SIZE: usize = 7;

pub fn facelet_count(n: usize) -> usize {
    6 * n * n
}

/// Position de la pièce (coordonnées doublées) et normale de la facette `i`.
pub fn facelet_geometry_n(n: usize, i: usize) -> (IVec3, IVec3) {
    let m = n as i32 - 1;
    let k = i % (n * n);
    let r = (k / n) as i32;
    let c = (k % n) as i32;
    let a = |k: i32| 2 * k - m;
    match i / (n * n) {
        0 => ([a(c), m, a(r)], [0, 1, 0]),
        1 => ([m, -a(r), -a(c)], [1, 0, 0]),
        2 => ([a(c), -a(r), m], [0, 0, 1]),
        3 => ([a(c), -m, -a(r)], [0, -1, 0]),
        4 => ([-m, -a(r), a(c)], [-1, 0, 0]),
        5 => ([-a(c), -a(r), -m], [0, 0, -1]),
        _ => panic!("facette hors limites : {i} (n = {n})"),
    }
}

/// Axe de la face et signe de sa normale sur cet axe.
fn axis_and_sign(face: Face) -> (usize, i32) {
    let normal = face_normal(face);
    let axis = normal.iter().position(|&v| v != 0).unwrap();
    (axis, normal[axis])
}

/// Index de la facette de géométrie donnée, pour chaque taille (table calculée une fois).
fn facelet_index(n: usize, pos: IVec3, normal: IVec3) -> usize {
    static TABLES: OnceLock<Vec<HashMap<(IVec3, IVec3), usize>>> = OnceLock::new();
    let tables = TABLES.get_or_init(|| {
        (0..=MAX_SIZE)
            .map(|n| {
                if n < MIN_SIZE {
                    return HashMap::new();
                }
                (0..facelet_count(n)).map(|i| (facelet_geometry_n(n, i), i)).collect()
            })
            .collect()
    });
    tables[n][&(pos, normal)]
}

/// La pièce en `pos` fait-elle partie des couches tournées par `m` ?
pub fn in_layers(n: usize, m: NMove, pos: IVec3) -> bool {
    let (axis, sign) = axis_and_sign(m.face);
    let depth = (n as i32 - 1 - sign * pos[axis]) / 2 + 1;
    (m.outer as i32..=m.inner as i32).contains(&depth)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NCube {
    n: usize,
    facelets: Vec<Color>,
}

impl NCube {
    /// Cube résolu de taille `n` ; panique hors de 2..=7.
    pub fn solved(n: usize) -> NCube {
        assert!((MIN_SIZE..=MAX_SIZE).contains(&n), "taille {n} hors de {MIN_SIZE}..={MAX_SIZE}");
        let facelets = (0..facelet_count(n)).map(|i| Color::ALL[i / (n * n)]).collect();
        NCube { n, facelets }
    }

    pub fn n(&self) -> usize {
        self.n
    }

    pub fn facelets(&self) -> &[Color] {
        &self.facelets
    }

    pub fn get(&self, i: usize) -> Color {
        self.facelets[i]
    }

    pub fn set(&mut self, i: usize, c: Color) {
        self.facelets[i] = c;
    }

    pub fn apply(&mut self, m: NMove) {
        let n = self.n;
        let (axis, sign) = axis_and_sign(m.face);
        let old = self.facelets.clone();
        for (i, &color) in old.iter().enumerate() {
            let (mut p, mut nrm) = facelet_geometry_n(n, i);
            if !in_layers(n, m, p) {
                continue;
            }
            // Un quart horaire vu depuis la face = -90° autour de sa normale sortante.
            for _ in 0..m.turns % 4 {
                p = rotate90(p, axis, -sign);
                nrm = rotate90(nrm, axis, -sign);
            }
            self.facelets[facelet_index(n, p, nrm)] = color;
        }
    }

    pub fn apply_all(&mut self, ms: &[NMove]) {
        for &m in ms {
            self.apply(m);
        }
    }

    /// Chaque face est d'une seule couleur (quelle que soit l'orientation du cube).
    pub fn is_solved(&self) -> bool {
        self.facelets.chunks(self.n * self.n).all(|face| face.iter().all(|&c| c == face[0]))
    }

    /// Nombre de facettes de chaque couleur, indexé par `Color as usize`.
    pub fn color_counts(&self) -> [usize; 6] {
        let mut counts = [0; 6];
        for &c in &self.facelets {
            counts[c as usize] += 1;
        }
        counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cubie::CubieCube;
    use crate::facelet::to_facelets;
    use crate::geometry::facelet_geometry;
    use crate::moves::{parse_moves, Move};

    #[test]
    fn geometry_n3_is_doubled_3x3() {
        for i in 0..54 {
            let (p, nrm) = facelet_geometry(i);
            assert_eq!(facelet_geometry_n(3, i), ([2 * p[0], 2 * p[1], 2 * p[2]], nrm), "facette {i}");
        }
    }

    #[test]
    fn geometry_unique_for_all_sizes() {
        for n in MIN_SIZE..=MAX_SIZE {
            let mut seen = std::collections::HashSet::new();
            for i in 0..facelet_count(n) {
                assert!(seen.insert(facelet_geometry_n(n, i)), "n {n}, facette {i}");
            }
            assert_eq!(seen.len(), 6 * n * n);
        }
    }

    #[test]
    fn n3_matches_cubie_model() {
        let check = |moves: &[Move]| {
            let mut c = NCube::solved(3);
            for &m in moves {
                c.apply(m.into());
            }
            let expected = to_facelets(&CubieCube::from_moves(moves));
            assert_eq!(c.facelets(), &expected[..], "{moves:?}");
        };
        for m in Move::all() {
            check(&[m]);
        }
        check(&parse_moves("R U2 F' L D B2 R' U F2 D' L2").unwrap());
    }

    fn scrambled(n: usize) -> NCube {
        let mut c = NCube::solved(n);
        c.apply_all(&[
            NMove::face_turn(Face::R, 1),
            NMove::face_turn(Face::U, 1),
            NMove::face_turn(Face::F, 3),
        ]);
        c
    }

    #[test]
    fn every_move_has_order_4() {
        for n in MIN_SIZE..=MAX_SIZE {
            let start = scrambled(n);
            for face in Face::ALL {
                for outer in 1..=n as u8 {
                    for inner in outer..=n as u8 {
                        let m = NMove::new(face, outer, inner, 1);
                        let mut c = start.clone();
                        c.apply(m);
                        assert_ne!(c, start, "n {n}, {m:?} ne fait rien");
                        for _ in 0..3 {
                            c.apply(m);
                        }
                        assert_eq!(c, start, "n {n}, {m:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn slice_direction_conventions() {
        let mut a = scrambled(3);
        a.apply(NMove::wide(Face::R, 2, 1));
        a.apply(NMove::face_turn(Face::R, 3));
        let mut b = scrambled(3);
        b.apply(NMove::slice(Face::R, 2, 1));
        assert_eq!(a, b);

        let mut l = scrambled(3);
        l.apply(NMove::slice(Face::L, 2, 1));
        let mut r = scrambled(3);
        r.apply(NMove::slice(Face::R, 2, 3));
        assert_eq!(l, r);
    }

    #[test]
    fn rotations_keep_solved() {
        for n in MIN_SIZE..=MAX_SIZE {
            for face in [Face::R, Face::U, Face::F] {
                let mut c = NCube::solved(n);
                c.apply(NMove::rotation(face, n, 1));
                assert!(c.is_solved(), "n {n}, rotation {face:?}");
                assert_ne!(c, NCube::solved(n));
            }
        }
    }

    #[test]
    fn in_layers_counts_from_face() {
        assert!(in_layers(4, NMove::slice(Face::R, 2, 1), [1, 0, 0]));
        assert!(!in_layers(4, NMove::slice(Face::R, 2, 1), [3, 0, 0]));
        assert!(in_layers(4, NMove::slice(Face::L, 2, 1), [-1, 3, 3]));
        assert!(!in_layers(4, NMove::slice(Face::L, 2, 1), [1, 3, 3]));
    }

    #[test]
    fn solved_counts_and_state() {
        let c = NCube::solved(5);
        assert!(c.is_solved());
        assert_eq!(c.color_counts(), [25; 6]);
        assert!(!scrambled(5).is_solved());
    }
}

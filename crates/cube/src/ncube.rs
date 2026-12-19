//! Cube N×N (2 ≤ N ≤ 7) représenté par ses 6·N² facettes.
//!
//! Même convention que [`crate::facelet`] : faces U R F D L B, chacune lue ligne par
//! ligne comme sur le patron. Pour N = 3, l'indexation est identique à `Facelets`.
//!
//! Géométrie en coordonnées doublées pour rester entier quel que soit N : une pièce
//! a ses coordonnées dans {-(N-1), -(N-3), …, N-1}. Pour N = 3 on obtient exactement
//! le double des coordonnées de [`crate::geometry::facelet_geometry`].

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use std::fmt;

use crate::cubie::CubeError;
use crate::facelet::{Color, CORNER_FACELET, EDGE_FACELET};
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

/// Permutation d'un mouvement : `perm[i]` est l'index d'arrivée de la facette `i`.
/// Calculée une fois par (taille, mouvement) puis conservée (fuite volontaire :
/// le nombre de mouvements distincts est borné).
pub fn move_perm(n: usize, m: NMove) -> &'static [u16] {
    static CACHE: OnceLock<Mutex<HashMap<(usize, NMove), &'static [u16]>>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Default::default).lock().unwrap();
    *cache.entry((n, m)).or_insert_with(|| {
        let (axis, sign) = axis_and_sign(m.face);
        let perm: Vec<u16> = (0..facelet_count(n))
            .map(|i| {
                let (mut p, mut nrm) = facelet_geometry_n(n, i);
                if in_layers(n, m, p) {
                    // Un quart horaire vu depuis la face = -90° autour de sa normale sortante.
                    for _ in 0..m.turns % 4 {
                        p = rotate90(p, axis, -sign);
                        nrm = rotate90(nrm, axis, -sign);
                    }
                }
                facelet_index(n, p, nrm) as u16
            })
            .collect();
        Box::leak(perm.into_boxed_slice())
    })
}

/// Mouvement d'un quart de tour qui emmène la facette `facelet` dans la direction `dir`
/// (vecteur unitaire signé dans le plan de la facette) : c'est le geste « glisser le
/// doigt sur le cube ». Panique si `dir` est parallèle à la normale de la facette.
pub fn turn_from_drag(n: usize, facelet: usize, dir: IVec3) -> NMove {
    let (pos, normal) = facelet_geometry_n(n, facelet);
    // La rotation de +90° autour de w = normale × dir pousse la facette vers dir.
    let w = [
        normal[1] * dir[2] - normal[2] * dir[1],
        normal[2] * dir[0] - normal[0] * dir[2],
        normal[0] * dir[1] - normal[1] * dir[0],
    ];
    let axis = w.iter().position(|&v| v != 0).expect("direction parallèle à la normale");
    let s = w[axis];
    let p = pos[axis];
    let positive = [Face::R, Face::U, Face::F][axis];
    let (face, sigma) = if p >= 0 { (positive, 1) } else { (positive.opposite(), -1) };
    let depth = (n as i32 - 1 - sigma * p) / 2 + 1;
    // Un quart horaire de `face` est une rotation de signe -sigma autour de l'axe.
    let turns = if s == -sigma { 1 } else { 3 };
    NMove::slice(face, depth as u8, turns)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NCubeError {
    BadLength(usize),
    BadLetter(char),
    WrongColorCount { color: Color, count: usize, expected: usize },
    WrongCenters,
    NotThree(usize),
    Invalid(CubeError),
}

impl fmt::Display for NCubeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NCubeError::BadLength(len) => write!(
                f,
                "{len} facettes : il en faut 6·N² (24, 54, 96, 150, 216 ou 294)"
            ),
            NCubeError::BadLetter(c) => write!(f, "lettre de facette invalide '{c}' (attendu U R F D L B)"),
            NCubeError::WrongColorCount { color, count, expected } => write!(
                f,
                "le {} apparaît {count} fois au lieu de {expected}",
                color.name_fr()
            ),
            NCubeError::WrongCenters => write!(
                f,
                "centres impossibles : paires opposées mal placées, ou cube miroir"
            ),
            NCubeError::NotThree(n) => write!(f, "opération réservée au 3×3 (cube {n}×{n})"),
            NCubeError::Invalid(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for NCubeError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NCube {
    pub(crate) n: usize,
    pub(crate) facelets: Vec<Color>,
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
        if m.turns % 4 == 0 {
            return;
        }
        let perm = move_perm(self.n, m);
        let old = self.facelets.clone();
        for (i, &color) in old.iter().enumerate() {
            self.facelets[perm[i] as usize] = color;
        }
    }

    /// Ancienne application, directement par la géométrie (référence pour les tests).
    #[cfg(test)]
    fn apply_geometric(&mut self, m: NMove) {
        let n = self.n;
        let (axis, sign) = axis_and_sign(m.face);
        let old = self.facelets.clone();
        for (i, &color) in old.iter().enumerate() {
            let (mut p, mut nrm) = facelet_geometry_n(n, i);
            if !in_layers(n, m, p) {
                continue;
            }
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

    /// Les facettes en lettres U R F D L B, dans l'ordre du patron.
    pub fn to_letters(&self) -> String {
        self.facelets.iter().map(|c| c.letter()).collect()
    }

    /// Lit 6·N² lettres (espaces ignorés, minuscules acceptées) ; N est déduit de la longueur.
    pub fn from_letters(s: &str) -> Result<NCube, NCubeError> {
        let letters: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
        let n = (MIN_SIZE..=MAX_SIZE)
            .find(|&n| facelet_count(n) == letters.len())
            .ok_or(NCubeError::BadLength(letters.len()))?;
        let facelets = letters
            .iter()
            .map(|&ch| Color::from_letter(ch.to_ascii_uppercase()).ok_or(NCubeError::BadLetter(ch)))
            .collect::<Result<_, _>>()?;
        Ok(NCube { n, facelets })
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

/// Facettes de chacun des 8 coins d'un cube N×N, dans l'ordre de `CORNER_FACELET`
/// (positions URF UFL ULB UBR DFR DLF DBL DRB, facettes dans le même ordre).
pub(crate) fn corner_facelets_n(n: usize) -> [[usize; 3]; 8] {
    let m = n as i32 - 1;
    let mut out = [[0; 3]; 8];
    for (k, corner) in CORNER_FACELET.iter().enumerate() {
        for (j, &f) in corner.iter().enumerate() {
            // Le coin 3×3 donne les signes de la position et la normale de chaque facette.
            let (pos, normal) = facelet_geometry_n(3, f);
            out[k][j] = facelet_index(n, pos.map(|v| v.signum() * m), normal);
        }
    }
    out
}

/// Ailes d'un cube N×N : pour chaque arête (ordre de `EDGE_FACELET`), les N-2 paires de
/// facettes, du côté négatif au côté positif de l'axe de l'arête. Vide pour N = 2.
pub(crate) fn wing_facelets_n(n: usize) -> Vec<(usize, [usize; 2])> {
    let m = n as i32 - 1;
    let mut out = Vec::new();
    for (e, edge) in EDGE_FACELET.iter().enumerate() {
        let geo = [facelet_geometry_n(3, edge[0]), facelet_geometry_n(3, edge[1])];
        // L'axe de l'arête est celui où la pièce 3×3 est au milieu.
        let axis = (0..3).find(|&a| geo[0].0[a] == 0).unwrap();
        for t in 0..n.saturating_sub(2) {
            let along = 2 * (t as i32 + 1) - m;
            let mut pair = [0; 2];
            for (j, (pos, normal)) in geo.iter().enumerate() {
                let mut p = pos.map(|v| v.signum() * m);
                p[axis] = along;
                pair[j] = facelet_index(n, p, *normal);
            }
            out.push((e, pair));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cubie::CubieCube;
    use crate::facelet::to_facelets;
    use crate::geometry::facelet_geometry;
    use crate::moves::{parse_moves, Move};

    #[test]
    fn cached_apply_matches_geometry() {
        for n in MIN_SIZE..=MAX_SIZE {
            let mut moves = vec![
                NMove::face_turn(Face::R, 1),
                NMove::face_turn(Face::U, 3),
                NMove::slice(Face::F, 2, 2),
                NMove::wide(Face::L, 2, 1),
                NMove::rotation(Face::U, n, 1),
                NMove::rotation(Face::B, n, 3),
            ];
            if n >= 4 {
                moves.push(NMove::slice(Face::R, 2, 3));
                moves.push(NMove::new(Face::D, 2, n as u8 - 1, 1));
            }
            // Cube non trivial : chaque facette distincte grâce à un brouillage préalable.
            let mut base = NCube::solved(n);
            for m in &moves {
                base.apply_geometric(*m);
                base.apply_geometric(NMove::face_turn(Face::F, 1));
            }
            for &m in &moves {
                let mut a = base.clone();
                let mut b = base.clone();
                a.apply(m);
                b.apply_geometric(m);
                assert_eq!(a, b, "n {n}, {m:?}");
            }
        }
    }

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
    fn drag_front_right_up_is_r() {
        assert_eq!(turn_from_drag(3, 18 + 5, [0, 1, 0]), NMove::face_turn(Face::R, 1));
    }

    #[test]
    fn drag_front_top_left_is_u() {
        assert_eq!(turn_from_drag(3, 18 + 1, [-1, 0, 0]), NMove::face_turn(Face::U, 1));
    }

    #[test]
    fn drag_top_middle_back_is_slice() {
        assert_eq!(turn_from_drag(3, 7, [0, 0, -1]), NMove::slice(Face::R, 2, 1));
    }

    #[test]
    fn drag_4x4_inner_down_is_2l() {
        assert_eq!(turn_from_drag(4, 32 + 1, [0, -1, 0]), NMove::slice(Face::L, 2, 1));
    }

    #[test]
    fn drag_moves_sticker_along_dir() {
        let axes: [IVec3; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
        for n in MIN_SIZE..=MAX_SIZE {
            for i in 0..facelet_count(n) {
                let (pos, normal) = facelet_geometry_n(n, i);
                for dir in axes.iter().copied().filter(|d| d.iter().zip(normal).all(|(a, b)| a * b == 0)) {
                    // Un seul autocollant marqué, pour le suivre.
                    let mut c = NCube { n, facelets: vec![Color::U; facelet_count(n)] };
                    c.set(i, Color::R);
                    c.apply(turn_from_drag(n, i, dir));
                    let j = c.facelets().iter().position(|&col| col == Color::R).unwrap();
                    let (pos_j, normal_j) = facelet_geometry_n(n, j);
                    let along: i32 = (0..3).map(|k| (pos_j[k] - pos[k]) * dir[k]).sum();
                    assert!(along > 0 || normal_j != normal, "n {n}, facette {i}, dir {dir:?} -> {j}");
                }
            }
        }
    }

    #[test]
    fn error_messages_fit_one_line() {
        // Affichés sur une ligne du visualiseur : environ 70 caractères au plus.
        let errors = [
            NCubeError::BadLength(53),
            NCubeError::BadLetter('X'),
            NCubeError::WrongColorCount { color: Color::R, count: 26, expected: 25 },
            NCubeError::WrongCenters,
            NCubeError::NotThree(4),
            NCubeError::Invalid(CubeError::InvalidCorner(3)),
        ];
        for e in errors {
            let text = e.to_string();
            assert!(text.chars().count() <= 70, "{} caractères : {text}", text.chars().count());
        }
    }

    #[test]
    fn letters_roundtrip() {
        let c = scrambled(4);
        assert_eq!(NCube::from_letters(&c.to_letters()), Ok(c));
        assert!(NCube::solved(4).to_letters().starts_with(&"U".repeat(16)));
        assert_eq!(NCube::from_letters(&NCube::solved(2).to_letters().to_lowercase()), Ok(NCube::solved(2)));
    }

    #[test]
    fn letters_errors() {
        assert_eq!(NCube::from_letters(&"U".repeat(53)), Err(NCubeError::BadLength(53)));
        assert_eq!(NCube::from_letters(&"U".repeat(6)), Err(NCubeError::BadLength(6)));
        let bad = format!("X{}", "U".repeat(53));
        assert_eq!(NCube::from_letters(&bad), Err(NCubeError::BadLetter('X')));
    }

    #[test]
    fn solved_counts_and_state() {
        let c = NCube::solved(5);
        assert!(c.is_solved());
        assert_eq!(c.color_counts(), [25; 6]);
        assert!(!scrambled(5).is_solved());
    }
}

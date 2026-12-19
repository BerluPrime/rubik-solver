//! Représentation par facettes : 54 autocollants, face par face dans l'ordre U R F D L B.
//!
//! Chaque face est lue ligne par ligne, telle qu'on la voit sur le patron :
//!
//! ```text
//!              U1 U2 U3
//!              U4 U5 U6
//!              U7 U8 U9
//!   L1 L2 L3   F1 F2 F3   R1 R2 R3   B1 B2 B3
//!   L4 L5 L6   F4 F5 F6   R4 R5 R6   B4 B5 B6
//!   L7 L8 L9   F7 F8 F9   R7 R8 R9   B7 B8 B9
//!              D1 D2 D3
//!              D4 D5 D6
//!              D7 D8 D9
//! ```
//!
//! Une couleur est identifiée par la face dont elle est le centre :
//! U = jaune, R = orange, F = vert, D = blanc, L = rouge, B = bleu.

use crate::cubie::{CubeError, CubieCube};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Color {
    U,
    R,
    F,
    D,
    L,
    B,
}

impl Color {
    pub const ALL: [Color; 6] = [Color::U, Color::R, Color::F, Color::D, Color::L, Color::B];

    pub fn name_fr(self) -> &'static str {
        match self {
            Color::U => "jaune",
            Color::R => "orange",
            Color::F => "vert",
            Color::D => "blanc",
            Color::L => "rouge",
            Color::B => "bleu",
        }
    }

    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            Color::U => (255, 213, 0),
            Color::R => (255, 106, 0),
            Color::F => (0, 155, 72),
            Color::D => (245, 245, 245),
            Color::L => (196, 30, 58),
            Color::B => (0, 70, 173),
        }
    }

    pub fn letter(self) -> char {
        ['U', 'R', 'F', 'D', 'L', 'B'][self as usize]
    }

    pub fn from_letter(c: char) -> Option<Color> {
        Color::ALL.iter().copied().find(|col| col.letter() == c)
    }
}

pub type Facelets = [Color; 54];

/// Facettes de chaque position de coin (dans l'ordre URF UFL ULB UBR DFR DLF DBL DRB).
pub const CORNER_FACELET: [[usize; 3]; 8] = [
    [8, 9, 20],
    [6, 18, 38],
    [0, 36, 47],
    [2, 45, 11],
    [29, 26, 15],
    [27, 44, 24],
    [33, 53, 42],
    [35, 17, 51],
];

/// Facettes de chaque position d'arête (UR UF UL UB DR DF DL DB FR FL BL BR).
pub const EDGE_FACELET: [[usize; 2]; 12] = [
    [5, 10],
    [7, 19],
    [3, 37],
    [1, 46],
    [32, 16],
    [28, 25],
    [30, 43],
    [34, 52],
    [23, 12],
    [21, 41],
    [50, 39],
    [48, 14],
];

pub const CORNER_COLOR: [[Color; 3]; 8] = {
    use Color::*;
    [
        [U, R, F],
        [U, F, L],
        [U, L, B],
        [U, B, R],
        [D, F, R],
        [D, L, F],
        [D, B, L],
        [D, R, B],
    ]
};

pub const EDGE_COLOR: [[Color; 2]; 12] = {
    use Color::*;
    [
        [U, R],
        [U, F],
        [U, L],
        [U, B],
        [D, R],
        [D, F],
        [D, L],
        [D, B],
        [F, R],
        [F, L],
        [B, L],
        [B, R],
    ]
};

/// Nom d'une pièce d'après ses couleurs, ex. « blanc-vert-orange ».
pub fn corner_name(piece: usize) -> String {
    CORNER_COLOR[piece].iter().map(|c| c.name_fr()).collect::<Vec<_>>().join("-")
}

pub fn edge_name(piece: usize) -> String {
    EDGE_COLOR[piece].iter().map(|c| c.name_fr()).collect::<Vec<_>>().join("-")
}

pub fn to_facelets(c: &CubieCube) -> Facelets {
    let mut f = [Color::U; 54];
    for (i, face) in Color::ALL.iter().enumerate() {
        f[i * 9 + 4] = *face;
    }
    for i in 0..8 {
        let piece = c.cp[i] as usize;
        let ori = c.co[i] as usize;
        for n in 0..3 {
            f[CORNER_FACELET[i][(n + ori) % 3]] = CORNER_COLOR[piece][n];
        }
    }
    for i in 0..12 {
        let piece = c.ep[i] as usize;
        let ori = c.eo[i] as usize;
        for n in 0..2 {
            f[EDGE_FACELET[i][(n + ori) % 2]] = EDGE_COLOR[piece][n];
        }
    }
    f
}

pub fn from_facelets(f: &Facelets) -> Result<CubieCube, CubeError> {
    let c = from_facelets_unchecked(f)?;
    c.verify()?;
    Ok(c)
}

/// Comme `from_facelets` (comptes, centres, reconnaissance des pièces) mais sans `verify` :
/// ni vrillage total, ni retournement, ni parité (utile pour un 2×2 ou un N×N réduit).
pub(crate) fn from_facelets_unchecked(f: &Facelets) -> Result<CubieCube, CubeError> {
    let mut counts = [0; 6];
    for col in f {
        counts[*col as usize] += 1;
    }
    if counts.iter().any(|&n| n != 9) {
        return Err(CubeError::WrongColorCount);
    }
    if (0..6).any(|i| f[i * 9 + 4] != Color::ALL[i]) {
        return Err(CubeError::WrongCenters);
    }

    let mut c = CubieCube::SOLVED;
    for i in 0..8 {
        let fac = CORNER_FACELET[i];
        let ori = (0..3)
            .find(|&o| matches!(f[fac[o]], Color::U | Color::D))
            .ok_or(CubeError::InvalidCorner(i))?;
        let col1 = f[fac[(ori + 1) % 3]];
        let col2 = f[fac[(ori + 2) % 3]];
        let piece = (0..8)
            .find(|&j| CORNER_COLOR[j][1] == col1 && CORNER_COLOR[j][2] == col2)
            .ok_or(CubeError::InvalidCorner(i))?;
        c.cp[i] = piece as u8;
        c.co[i] = ori as u8;
    }
    for i in 0..12 {
        let a = f[EDGE_FACELET[i][0]];
        let b = f[EDGE_FACELET[i][1]];
        let (piece, ori) = (0..12)
            .find_map(|j| {
                if EDGE_COLOR[j] == [a, b] {
                    Some((j, 0))
                } else if EDGE_COLOR[j] == [b, a] {
                    Some((j, 1))
                } else {
                    None
                }
            })
            .ok_or(CubeError::InvalidEdge(i))?;
        c.ep[i] = piece as u8;
        c.eo[i] = ori;
    }
    Ok(c)
}

/// Lit 54 lettres (URFDLB), espaces ignorés.
pub fn parse_facelets(s: &str) -> Result<Facelets, CubeError> {
    let letters: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    if letters.len() != 54 {
        return Err(CubeError::BadLength(letters.len()));
    }
    let mut f = [Color::U; 54];
    for (i, ch) in letters.iter().enumerate() {
        f[i] = Color::from_letter(ch.to_ascii_uppercase()).ok_or(CubeError::BadLetter(*ch))?;
    }
    Ok(f)
}

pub fn facelets_to_string(f: &Facelets) -> String {
    f.iter().map(|c| c.letter()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::parse_moves;

    #[test]
    fn solved_cube_has_uniform_faces() {
        let f = to_facelets(&CubieCube::SOLVED);
        for (i, col) in f.iter().enumerate() {
            assert_eq!(*col, Color::ALL[i / 9]);
        }
    }

    #[test]
    fn facelet_roundtrip() {
        let c = CubieCube::from_moves(&parse_moves("R U2 F' L D B2 R' U F2 D'").unwrap());
        let back = from_facelets(&to_facelets(&c)).unwrap();
        assert_eq!(c, back);
    }

    #[test]
    fn string_roundtrip() {
        let c = CubieCube::from_moves(&parse_moves("F R U' B2").unwrap());
        let s = facelets_to_string(&to_facelets(&c));
        assert_eq!(from_facelets(&parse_facelets(&s).unwrap()).unwrap(), c);
    }

    #[test]
    fn detects_flipped_edge() {
        let mut f = to_facelets(&CubieCube::SOLVED);
        f.swap(EDGE_FACELET[0][0], EDGE_FACELET[0][1]);
        assert_eq!(from_facelets(&f), Err(CubeError::EdgeFlip));
    }
}

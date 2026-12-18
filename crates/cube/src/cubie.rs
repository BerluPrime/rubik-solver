//! Représentation par pièces (« cubies »), à la Kociemba.
//!
//! `cp[i]` est le coin qui occupe la position `i`, `co[i]` sa torsion (0, 1, 2).
//! `ep[i]` est l'arête qui occupe la position `i`, `eo[i]` son orientation (0, 1).

use std::fmt;
use std::sync::OnceLock;

use crate::moves::Move;

// Coins
pub const URF: usize = 0;
pub const UFL: usize = 1;
pub const ULB: usize = 2;
pub const UBR: usize = 3;
pub const DFR: usize = 4;
pub const DLF: usize = 5;
pub const DBL: usize = 6;
pub const DRB: usize = 7;

// Arêtes
pub const UR: usize = 0;
pub const UF: usize = 1;
pub const UL: usize = 2;
pub const UB: usize = 3;
pub const DR: usize = 4;
pub const DF: usize = 5;
pub const DL: usize = 6;
pub const DB: usize = 7;
pub const FR: usize = 8;
pub const FL: usize = 9;
pub const BL: usize = 10;
pub const BR: usize = 11;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct CubieCube {
    pub cp: [u8; 8],
    pub co: [u8; 8],
    pub ep: [u8; 12],
    pub eo: [u8; 12],
}

impl fmt::Debug for CubieCube {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", crate::facelet::facelets_to_string(&crate::facelet::to_facelets(self)))
    }
}

/// Les 6 quarts de tour de base (U R F D L B), en notation « remplacé par ».
const BASIC_MOVES: [CubieCube; 6] = [
    // U
    CubieCube {
        cp: [UBR as u8, URF as u8, UFL as u8, ULB as u8, DFR as u8, DLF as u8, DBL as u8, DRB as u8],
        co: [0; 8],
        ep: [UB as u8, UR as u8, UF as u8, UL as u8, DR as u8, DF as u8, DL as u8, DB as u8, FR as u8, FL as u8, BL as u8, BR as u8],
        eo: [0; 12],
    },
    // R
    CubieCube {
        cp: [DFR as u8, UFL as u8, ULB as u8, URF as u8, DRB as u8, DLF as u8, DBL as u8, UBR as u8],
        co: [2, 0, 0, 1, 1, 0, 0, 2],
        ep: [FR as u8, UF as u8, UL as u8, UB as u8, BR as u8, DF as u8, DL as u8, DB as u8, DR as u8, FL as u8, BL as u8, UR as u8],
        eo: [0; 12],
    },
    // F
    CubieCube {
        cp: [UFL as u8, DLF as u8, ULB as u8, UBR as u8, URF as u8, DFR as u8, DBL as u8, DRB as u8],
        co: [1, 2, 0, 0, 2, 1, 0, 0],
        ep: [UR as u8, FL as u8, UL as u8, UB as u8, DR as u8, FR as u8, DL as u8, DB as u8, UF as u8, DF as u8, BL as u8, BR as u8],
        eo: [0, 1, 0, 0, 0, 1, 0, 0, 1, 1, 0, 0],
    },
    // D
    CubieCube {
        cp: [URF as u8, UFL as u8, ULB as u8, UBR as u8, DLF as u8, DBL as u8, DRB as u8, DFR as u8],
        co: [0; 8],
        ep: [UR as u8, UF as u8, UL as u8, UB as u8, DF as u8, DL as u8, DB as u8, DR as u8, FR as u8, FL as u8, BL as u8, BR as u8],
        eo: [0; 12],
    },
    // L
    CubieCube {
        cp: [URF as u8, ULB as u8, DBL as u8, UBR as u8, DFR as u8, UFL as u8, DLF as u8, DRB as u8],
        co: [0, 1, 2, 0, 0, 2, 1, 0],
        ep: [UR as u8, UF as u8, BL as u8, UB as u8, DR as u8, DF as u8, FL as u8, DB as u8, FR as u8, UL as u8, DL as u8, BR as u8],
        eo: [0; 12],
    },
    // B
    CubieCube {
        cp: [URF as u8, UFL as u8, UBR as u8, DRB as u8, DFR as u8, DLF as u8, ULB as u8, DBL as u8],
        co: [0, 0, 1, 2, 0, 0, 2, 1],
        ep: [UR as u8, UF as u8, UL as u8, BR as u8, DR as u8, DF as u8, DL as u8, BL as u8, FR as u8, FL as u8, UB as u8, DB as u8],
        eo: [0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 1, 1],
    },
];

/// Les 18 mouvements précalculés (index = `Move::index`).
fn move_cubes() -> &'static [CubieCube; 18] {
    static CUBES: OnceLock<[CubieCube; 18]> = OnceLock::new();
    CUBES.get_or_init(|| {
        let mut out = [CubieCube::SOLVED; 18];
        for (f, basic) in BASIC_MOVES.iter().enumerate() {
            let mut c = CubieCube::SOLVED;
            for t in 0..3 {
                c = c.multiply(basic);
                out[f * 3 + t] = c;
            }
        }
        out
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CubeError {
    WrongColorCount,
    WrongCenters,
    InvalidCorner(usize),
    InvalidEdge(usize),
    DuplicatePiece,
    CornerTwist,
    EdgeFlip,
    Parity,
    BadLength(usize),
    BadLetter(char),
}

impl fmt::Display for CubeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CubeError::WrongColorCount => write!(f, "chaque couleur doit apparaître exactement 9 fois"),
            CubeError::WrongCenters => write!(f, "les centres doivent être dans l'ordre U R F D L B"),
            CubeError::InvalidCorner(i) => write!(f, "le coin en position {i} n'existe pas (couleurs impossibles)"),
            CubeError::InvalidEdge(i) => write!(f, "l'arête en position {i} n'existe pas (couleurs impossibles)"),
            CubeError::DuplicatePiece => write!(f, "une même pièce apparaît deux fois"),
            CubeError::CornerTwist => write!(f, "un coin est tourné sur lui-même : cube insoluble"),
            CubeError::EdgeFlip => write!(f, "une arête est retournée : cube insoluble"),
            CubeError::Parity => write!(f, "deux pièces sont échangées : cube insoluble"),
            CubeError::BadLength(n) => write!(f, "54 facettes attendues, {n} reçues"),
            CubeError::BadLetter(c) => write!(f, "lettre de facette invalide '{c}' (attendu U R F D L B)"),
        }
    }
}

impl std::error::Error for CubeError {}

impl CubieCube {
    pub const SOLVED: CubieCube = CubieCube {
        cp: [0, 1, 2, 3, 4, 5, 6, 7],
        co: [0; 8],
        ep: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        eo: [0; 12],
    };

    /// Composition : l'état `self` suivi de la transformation `b`.
    pub fn multiply(&self, b: &CubieCube) -> CubieCube {
        let mut r = CubieCube::SOLVED;
        for i in 0..8 {
            let from = b.cp[i] as usize;
            r.cp[i] = self.cp[from];
            r.co[i] = (self.co[from] + b.co[i]) % 3;
        }
        for i in 0..12 {
            let from = b.ep[i] as usize;
            r.ep[i] = self.ep[from];
            r.eo[i] = (self.eo[from] + b.eo[i]) % 2;
        }
        r
    }

    pub fn apply_move(&mut self, m: Move) {
        *self = self.multiply(&move_cubes()[m.index()]);
    }

    pub fn apply_moves(&mut self, moves: &[Move]) {
        for &m in moves {
            self.apply_move(m);
        }
    }

    pub fn with_move(&self, m: Move) -> CubieCube {
        self.multiply(&move_cubes()[m.index()])
    }

    pub fn with_moves(&self, moves: &[Move]) -> CubieCube {
        let mut c = *self;
        c.apply_moves(moves);
        c
    }

    pub fn from_moves(moves: &[Move]) -> CubieCube {
        CubieCube::SOLVED.with_moves(moves)
    }

    pub fn is_solved(&self) -> bool {
        *self == CubieCube::SOLVED
    }

    pub fn corner_solved(&self, piece: usize) -> bool {
        self.cp[piece] as usize == piece && self.co[piece] == 0
    }

    pub fn edge_solved(&self, piece: usize) -> bool {
        self.ep[piece] as usize == piece && self.eo[piece] == 0
    }

    /// Position actuelle de l'arête `piece`.
    pub fn edge_position(&self, piece: usize) -> usize {
        self.ep.iter().position(|&e| e as usize == piece).expect("arête manquante")
    }

    /// Vérifie qu'un état (par exemple saisi à la main) est atteignable.
    pub fn verify(&self) -> Result<(), CubeError> {
        let mut seen_c = [false; 8];
        for &c in &self.cp {
            if c >= 8 || seen_c[c as usize] {
                return Err(CubeError::DuplicatePiece);
            }
            seen_c[c as usize] = true;
        }
        let mut seen_e = [false; 12];
        for &e in &self.ep {
            if e >= 12 || seen_e[e as usize] {
                return Err(CubeError::DuplicatePiece);
            }
            seen_e[e as usize] = true;
        }
        if self.co.iter().map(|&x| x as u32).sum::<u32>() % 3 != 0 {
            return Err(CubeError::CornerTwist);
        }
        if self.eo.iter().map(|&x| x as u32).sum::<u32>() % 2 != 0 {
            return Err(CubeError::EdgeFlip);
        }
        if parity(&self.cp) != parity(&self.ep) {
            return Err(CubeError::Parity);
        }
        Ok(())
    }
}

/// Parité d'une permutation (nombre d'inversions modulo 2).
fn parity(p: &[u8]) -> u8 {
    let mut s = 0;
    for i in 0..p.len() {
        for j in i + 1..p.len() {
            if p[j] < p[i] {
                s ^= 1;
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::parse_moves;

    fn order(alg: &str) -> usize {
        let moves = parse_moves(alg).unwrap();
        let mut c = CubieCube::from_moves(&moves);
        let mut n = 1;
        while !c.is_solved() {
            c.apply_moves(&moves);
            n += 1;
        }
        n
    }

    #[test]
    fn every_move_has_order_four() {
        for m in Move::all().iter().filter(|m| m.turns == 1) {
            assert_eq!(order(&m.to_string()), 4, "{m}");
        }
    }

    #[test]
    fn known_orders() {
        assert_eq!(order("R U"), 105);
        assert_eq!(order("R U R' U'"), 6);
        assert_eq!(order("R2 U2"), 6);
    }

    #[test]
    fn move_then_inverse_is_identity() {
        for m in Move::all() {
            assert!(CubieCube::from_moves(&[m, m.inverse()]).is_solved());
        }
    }

    #[test]
    fn scrambles_are_valid() {
        let c = CubieCube::from_moves(&parse_moves("R U F' D2 L B' U2 R' F").unwrap());
        assert!(c.verify().is_ok());
    }
}

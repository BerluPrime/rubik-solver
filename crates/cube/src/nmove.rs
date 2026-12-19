//! Mouvements d'un cube N×N : une face et une plage de couches comptées depuis elle.
//!
//! `outer..=inner` désigne les couches qui tournent, 1 étant la couche extérieure :
//! `R` = 1..=1, `2R` = 2..=2, `Rw` = 1..=2, `x` = 1..=N (tout le cube).

use crate::moves::{Face, Move};

/// `turns` quarts de tour horaires, vus depuis `face`, des couches `outer..=inner`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NMove {
    pub face: Face,
    pub outer: u8,
    pub inner: u8,
    pub turns: u8,
}

impl NMove {
    pub const fn new(face: Face, outer: u8, inner: u8, turns: u8) -> NMove {
        NMove { face, outer, inner, turns: turns % 4 }
    }

    /// Couche extérieure seule : `R`.
    pub const fn face_turn(face: Face, turns: u8) -> NMove {
        NMove::new(face, 1, 1, turns)
    }

    /// Une couche intérieure seule : `2R`.
    pub const fn slice(face: Face, depth: u8, turns: u8) -> NMove {
        NMove::new(face, depth, depth, turns)
    }

    /// Les couches 1 à `depth` ensemble : `Rw` (depth 2), `3Rw`.
    pub const fn wide(face: Face, depth: u8, turns: u8) -> NMove {
        NMove::new(face, 1, depth, turns)
    }

    /// Tout le cube : `x` (R), `y` (U), `z` (F).
    pub const fn rotation(face: Face, n: usize, turns: u8) -> NMove {
        NMove::new(face, 1, n as u8, turns)
    }

    pub const fn inverse(self) -> NMove {
        NMove::new(self.face, self.outer, self.inner, 4 - self.turns)
    }
}

impl From<Move> for NMove {
    fn from(m: Move) -> NMove {
        NMove::face_turn(m.face, m.turns)
    }
}

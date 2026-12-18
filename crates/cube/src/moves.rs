//! Faces, mouvements et notation Singmaster (`R U R' U2`).

use std::fmt;

/// Les six faces, dans l'ordre standard U R F D L B.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    U,
    R,
    F,
    D,
    L,
    B,
}

impl Face {
    pub const ALL: [Face; 6] = [Face::U, Face::R, Face::F, Face::D, Face::L, Face::B];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn letter(self) -> char {
        ['U', 'R', 'F', 'D', 'L', 'B'][self as usize]
    }

    pub fn from_letter(c: char) -> Option<Face> {
        Some(match c {
            'U' => Face::U,
            'R' => Face::R,
            'F' => Face::F,
            'D' => Face::D,
            'L' => Face::L,
            'B' => Face::B,
            _ => return None,
        })
    }

    pub fn opposite(self) -> Face {
        Face::ALL[(self as usize + 3) % 6]
    }

    /// Renomme la face comme si on regardait le cube depuis la face de droite
    /// (rotation `y`) : un algorithme écrit pour la face avant F s'applique alors à R.
    pub fn rotate_y(self) -> Face {
        match self {
            Face::F => Face::R,
            Face::R => Face::B,
            Face::B => Face::L,
            Face::L => Face::F,
            f => f,
        }
    }
}

/// Un mouvement de face : `turns` quarts de tour dans le sens horaire (1, 2 ou 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Move {
    pub face: Face,
    pub turns: u8,
}

impl Move {
    pub const fn new(face: Face, turns: u8) -> Move {
        Move { face, turns: turns % 4 }
    }

    /// Les 18 mouvements : U U2 U' R R2 R' ...
    pub fn all() -> [Move; 18] {
        let mut out = [Move::new(Face::U, 1); 18];
        for (i, f) in Face::ALL.iter().enumerate() {
            for t in 0..3 {
                out[i * 3 + t] = Move::new(*f, t as u8 + 1);
            }
        }
        out
    }

    /// Index 0..18 (face * 3 + quarts - 1).
    pub fn index(self) -> usize {
        self.face.index() * 3 + self.turns as usize - 1
    }

    pub fn inverse(self) -> Move {
        Move::new(self.face, 4 - self.turns)
    }

    pub fn rotate_y(self, times: usize) -> Move {
        let mut face = self.face;
        for _ in 0..times % 4 {
            face = face.rotate_y();
        }
        Move::new(face, self.turns)
    }
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let suffix = match self.turns {
            2 => "2",
            3 => "'",
            _ => "",
        };
        write!(f, "{}{}", self.face.letter(), suffix)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseMoveError {
    pub position: usize,
    pub found: char,
}

impl fmt::Display for ParseMoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "caractère inattendu '{}' à la position {} (attendu : U R F D L B suivi de ', 2 ou rien)",
            self.found, self.position
        )
    }
}

impl std::error::Error for ParseMoveError {}

/// Lit une séquence en notation Singmaster : `R U R' U'`, `F2 B'`, `(R U2) R'`.
/// Les espaces et parenthèses sont ignorés ; `'`, `’` et `i` marquent l'inverse.
pub fn parse_moves(s: &str) -> Result<Vec<Move>, ParseMoveError> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() || c == '(' || c == ')' || c == ',' {
            i += 1;
            continue;
        }
        let face = Face::from_letter(c).ok_or(ParseMoveError { position: i, found: c })?;
        i += 1;
        let mut count = 1u32;
        if i < chars.len() {
            if let Some(d) = chars[i].to_digit(10) {
                count = d;
                i += 1;
            }
        }
        let mut prime = false;
        if i < chars.len() && matches!(chars[i], '\'' | '’' | 'i') {
            prime = true;
            i += 1;
        }
        let turns = if prime { (4 - count % 4) % 4 } else { count % 4 };
        if turns != 0 {
            out.push(Move::new(face, turns as u8));
        }
    }
    Ok(out)
}

pub fn format_moves(moves: &[Move]) -> String {
    moves.iter().map(|m| m.to_string()).collect::<Vec<_>>().join(" ")
}

/// Fusionne les mouvements consécutifs d'une même face (`U U` → `U2`, `R R'` → rien).
pub fn simplify(moves: &[Move]) -> Vec<Move> {
    let mut out: Vec<Move> = Vec::with_capacity(moves.len());
    for &m in moves {
        match out.last() {
            Some(last) if last.face == m.face => {
                let turns = (last.turns + m.turns) % 4;
                out.pop();
                if turns != 0 {
                    out.push(Move::new(m.face, turns));
                }
            }
            _ => out.push(m),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format_roundtrip() {
        let moves = parse_moves("R U R' U' F2 (B L2') D3").unwrap();
        assert_eq!(format_moves(&moves), "R U R' U' F2 B L2 D'");
    }

    #[test]
    fn parse_rejects_garbage() {
        let err = parse_moves("R X").unwrap_err();
        assert_eq!(err.found, 'X');
    }

    #[test]
    fn simplify_merges_same_face() {
        let moves = parse_moves("U U R R' F U2 U").unwrap();
        assert_eq!(format_moves(&simplify(&moves)), "U2 F U'");
    }
}

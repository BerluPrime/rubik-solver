//! Mouvements d'un cube N×N : une face et une plage de couches comptées depuis elle.
//!
//! `outer..=inner` désigne les couches qui tournent, 1 étant la couche extérieure :
//! `R` = 1..=1, `2R` = 2..=2, `Rw` = 1..=2, `x` = 1..=N (tout le cube).

use std::fmt;

use crate::moves::{Face, Move};
use crate::scramble::{random_scramble, Rng};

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

impl NMove {
    /// Écriture en notation N×N : `R`, `2R`, `Rw`, `3Rw`, `2-3Rw`, `x`, `y'`…
    pub fn notation(self, n: usize) -> String {
        let f = self.face.letter();
        let (outer, inner) = (self.outer, self.inner);
        let (body, turns) = if outer == 1 && inner as usize == n {
            let (rot, inverse) = match self.face {
                Face::R => ('x', false),
                Face::L => ('x', true),
                Face::U => ('y', false),
                Face::D => ('y', true),
                Face::F => ('z', false),
                Face::B => ('z', true),
            };
            (rot.to_string(), if inverse { (4 - self.turns) % 4 } else { self.turns })
        } else if outer == inner {
            (if outer == 1 { f.to_string() } else { format!("{outer}{f}") }, self.turns)
        } else if outer == 1 {
            (if inner == 2 { format!("{f}w") } else { format!("{inner}{f}w") }, self.turns)
        } else {
            (format!("{outer}-{inner}{f}w"), self.turns)
        };
        let suffix = match turns {
            2 => "2",
            3 => "'",
            _ => "",
        };
        format!("{body}{suffix}")
    }
}

/// Fusionne les coups consécutifs de mêmes couches (face, outer, inner) et retire ceux
/// qui s'annulent : `2R 2R 2R'` devient `2R`.
pub fn simplify_n(ms: &[NMove]) -> Vec<NMove> {
    let mut out: Vec<NMove> = Vec::new();
    for &m in ms {
        match out.last_mut() {
            Some(last) if (last.face, last.outer, last.inner) == (m.face, m.outer, m.inner) => {
                last.turns = (last.turns + m.turns) % 4;
                if last.turns == 0 {
                    out.pop();
                }
            }
            _ => {
                if m.turns % 4 != 0 {
                    out.push(m);
                }
            }
        }
    }
    out
}

pub fn format_nmoves(n: usize, ms: &[NMove]) -> String {
    ms.iter().map(|m| m.notation(n)).collect::<Vec<_>>().join(" ")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseNMoveError {
    pub position: usize,
    pub message: String,
}

impl fmt::Display for ParseNMoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "position {} : {}", self.position, self.message)
    }
}

impl std::error::Error for ParseNMoveError {}

/// Lit une séquence en notation N×N pour un cube de taille `n`.
///
/// Accepte `R`, `2R`, `Rw`, `3Rw`, `2-3Rw`, `x y z`, suivis de `2` ou `'` (ainsi que
/// `’` et `i`, comme [`crate::parse_moves`]). Espaces, virgules et parenthèses ignorés.
pub fn parse_nmoves(n: usize, s: &str) -> Result<Vec<NMove>, ParseNMoveError> {
    let chars: Vec<char> = s.chars().collect();
    let err = |position: usize, message: String| ParseNMoveError { position, message };
    let number = |i: &mut usize| -> Option<u32> {
        let start = *i;
        while *i < chars.len() && chars[*i].is_ascii_digit() {
            *i += 1;
        }
        (start < *i).then(|| chars[start..*i].iter().collect::<String>().parse().unwrap_or(u32::MAX))
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() || matches!(c, '(' | ')' | ',') {
            i += 1;
            continue;
        }
        let start = i;
        let (face, outer, inner) = if let Some(face) = match c {
            'x' => Some(Face::R),
            'y' => Some(Face::U),
            'z' => Some(Face::F),
            _ => None,
        } {
            i += 1;
            (face, 1, n as u32)
        } else {
            let first = number(&mut i);
            let second = if first.is_some() && i < chars.len() && chars[i] == '-' {
                i += 1;
                Some(number(&mut i).ok_or_else(|| err(i, "nombre attendu après '-'".into()))?)
            } else {
                None
            };
            let letter = chars.get(i).copied();
            let face = letter.and_then(Face::from_letter).ok_or_else(|| match letter {
                Some(l) => err(start, format!("mouvement inconnu '{l}'")),
                None => err(start, "face attendue (U R F D L B, ou x y z)".into()),
            })?;
            i += 1;
            let wide = i < chars.len() && chars[i] == 'w';
            if wide {
                i += 1;
            }
            match (first, second, wide) {
                (None, _, false) => (face, 1, 1),
                (None, _, true) => (face, 1, 2),
                (Some(a), None, false) => (face, a, a),
                (Some(a), None, true) => (face, 1, a),
                (Some(a), Some(b), _) => (face, a, b),
            }
        };
        if outer < 1 || outer > inner || inner as usize > n {
            return Err(err(start, format!("couches {outer} à {inner} impossibles sur un cube {n}×{n}")));
        }
        let mut count = 1u32;
        if let Some(d) = chars.get(i).and_then(|ch| ch.to_digit(10)) {
            count = d;
            i += 1;
        }
        let mut prime = false;
        if matches!(chars.get(i), Some('\'' | '’' | 'i')) {
            prime = true;
            i += 1;
        }
        let turns = if prime { (4 - count % 4) % 4 } else { count % 4 };
        if turns != 0 {
            out.push(NMove::new(face, outer as u8, inner as u8, turns as u8));
        }
    }
    Ok(out)
}

/// Mélange aléatoire d'un cube N×N. Pour N = 3, c'est exactement `random_scramble(rng, 25)`.
///
/// Ailleurs : face au hasard, une seule couche parmi les `n / 2` les plus proches de la
/// face, jamais deux coups de suite sur la même face et la même couche.
pub fn random_nscramble(rng: &mut Rng, n: usize) -> Vec<NMove> {
    if n == 3 {
        return random_scramble(rng, 25).into_iter().map(Into::into).collect();
    }
    let len = if n == 2 { 11 } else { 20 * (n - 2) };
    let mut out: Vec<NMove> = Vec::with_capacity(len);
    while out.len() < len {
        let face = Face::ALL[rng.below(6)];
        let depth = rng.below(n / 2) as u8 + 1;
        if out.last().is_some_and(|l| l.face == face && l.outer == depth) {
            continue;
        }
        out.push(NMove::slice(face, depth, rng.below(3) as u8 + 1));
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn simplify_merges_same_layers() {
        let m = |d, t| NMove::slice(Face::R, d, t);
        assert_eq!(simplify_n(&[m(2, 1), m(2, 1), m(2, 3)]), vec![m(2, 1)]);
        assert_eq!(simplify_n(&[m(2, 1), m(2, 3)]), vec![]);
        let mixed = [NMove::face_turn(Face::R, 1), m(2, 1)];
        assert_eq!(simplify_n(&mixed), mixed.to_vec());
        // Après une annulation, les voisins se rejoignent.
        let u = NMove::face_turn(Face::U, 1);
        assert_eq!(simplify_n(&[u, m(2, 1), m(2, 3), u]), vec![NMove::face_turn(Face::U, 2)]);
    }

    use super::*;
    use crate::ncube::{NCube, MAX_SIZE, MIN_SIZE};

    #[test]
    fn parse_full_notation() {
        let ms = parse_nmoves(5, "R 2R Rw 3Rw 2-3Rw x y' z2 U2 F'").unwrap();
        assert_eq!(
            ms,
            vec![
                NMove::face_turn(Face::R, 1),
                NMove::slice(Face::R, 2, 1),
                NMove::wide(Face::R, 2, 1),
                NMove::wide(Face::R, 3, 1),
                NMove::new(Face::R, 2, 3, 1),
                NMove::rotation(Face::R, 5, 1),
                NMove::rotation(Face::U, 5, 3),
                NMove::rotation(Face::F, 5, 2),
                NMove::face_turn(Face::U, 2),
                NMove::face_turn(Face::F, 3),
            ]
        );
    }

    #[test]
    fn notation_roundtrip() {
        for n in MIN_SIZE..=MAX_SIZE {
            for face in Face::ALL {
                for outer in 1..=n as u8 {
                    for inner in outer..=n as u8 {
                        for turns in 1..=3 {
                            let m = NMove::new(face, outer, inner, turns);
                            let text = m.notation(n);
                            let parsed = parse_nmoves(n, &text).unwrap();
                            let full_back = outer == 1 && inner as usize == n
                                && matches!(face, Face::L | Face::D | Face::B);
                            if full_back {
                                // `x'` se relit comme R sur tout le cube : même effet.
                                let mut a = NCube::solved(n);
                                a.apply(NMove::face_turn(Face::R, 1));
                                a.apply(NMove::face_turn(Face::U, 1));
                                let mut b = a.clone();
                                a.apply(m);
                                b.apply_all(&parsed);
                                assert_eq!(a, b, "n {n}, {text}");
                            } else {
                                assert_eq!(parsed, vec![m], "n {n}, {text}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn rotation_notation() {
        assert_eq!(NMove::rotation(Face::R, 4, 1).notation(4), "x");
        assert_eq!(NMove::new(Face::L, 1, 4, 1).notation(4), "x'");
        assert_eq!(NMove::new(Face::D, 1, 3, 2).notation(3), "y2");
        assert_eq!(NMove::slice(Face::R, 3, 3).notation(7), "3R'");
        assert_eq!(NMove::wide(Face::B, 2, 2).notation(4), "Bw2");
    }

    #[test]
    fn parse_rejects_too_deep() {
        assert!(parse_nmoves(3, "4R").is_err());
        assert!(parse_nmoves(7, "8R").is_err());
        assert!(parse_nmoves(5, "3-2Rw").is_err());
        assert_eq!(parse_nmoves(3, "Q").unwrap_err().position, 0);
        assert_eq!(parse_nmoves(3, "R 2").unwrap_err().position, 2);
    }

    #[test]
    fn parse_accepts_existing_syntax() {
        assert_eq!(
            parse_nmoves(3, "(R U2) R’ Fi").unwrap(),
            vec![
                NMove::face_turn(Face::R, 1),
                NMove::face_turn(Face::U, 2),
                NMove::face_turn(Face::R, 3),
                NMove::face_turn(Face::F, 3),
            ]
        );
    }

    #[test]
    fn scramble_lengths_and_rules() {
        assert_eq!(random_nscramble(&mut Rng::new(1), 2).len(), 11);
        assert_eq!(random_nscramble(&mut Rng::new(1), 7).len(), 100);
        let s = random_nscramble(&mut Rng::new(1), 5);
        assert_eq!(s.len(), 60);
        for w in s.windows(2) {
            assert!((w[0].face, w[0].outer, w[0].inner) != (w[1].face, w[1].outer, w[1].inner));
        }
        assert!(s.iter().all(|m| m.outer == m.inner && m.inner <= 2 && m.turns != 0));
        assert_eq!(s, random_nscramble(&mut Rng::new(1), 5));
    }

    #[test]
    fn scramble_3x3_unchanged() {
        let a = random_nscramble(&mut Rng::new(7), 3);
        let b: Vec<NMove> = random_scramble(&mut Rng::new(7), 25).into_iter().map(Into::into).collect();
        assert_eq!(a, b);
    }
}

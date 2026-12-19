//! Mode Manipulation : traduction des touches en mouvements et historique des coups.

use cube::{Face, NMove};

/// Préfixe en cours de saisie : `2` puis `R` = `2R`, `W` puis `R` = `Rw`, `3 W R` = `3Rw`.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyPrefix {
    pub depth: Option<u8>,
    pub wide: bool,
}

/// Le mouvement de `face` avec le préfixe saisi ; `None` si la couche dépasse le cube.
pub fn prefixed_move(prefix: KeyPrefix, face: Face, inverse: bool, n: usize) -> Option<NMove> {
    let turns = if inverse { 3 } else { 1 };
    let m = match (prefix.depth, prefix.wide) {
        (None, false) => NMove::face_turn(face, turns),
        (None, true) => NMove::wide(face, 2, turns),
        (Some(d), false) => NMove::slice(face, d, turns),
        (Some(d), true) => NMove::wide(face, d, turns),
    };
    (m.outer >= 1 && m.inner as usize <= n).then_some(m)
}

/// Chiffre tapé, y compris sur la rangée du haut d'un clavier AZERTY sans Maj.
pub fn typed_digit(c: char) -> Option<u8> {
    if let Some(d) = c.to_digit(10) {
        return Some(d as u8);
    }
    let azerty = ['à', '&', 'é', '"', '\'', '(', '-', 'è', '_', 'ç'];
    azerty.iter().position(|&a| a == c).map(|d| d as u8)
}

/// `'` tapé après un coup : le dernier coup de l'historique devient son inverse.
/// Renvoie le mouvement à jouer en plus pour y arriver (aucun pour un demi-tour).
pub fn prime_last(history: &mut [NMove]) -> Option<NMove> {
    let last = history.last_mut()?;
    let fix = NMove::new(last.face, last.outer, last.inner, (4 - 2 * last.turns % 4) % 4);
    *last = last.inverse();
    (fix.turns != 0).then_some(fix)
}

#[derive(Default)]
pub struct PlayState {
    pub history: Vec<NMove>,
    pub prefix: KeyPrefix,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_from_qwerty_and_azerty() {
        assert_eq!(typed_digit('2'), Some(2));
        assert_eq!(typed_digit('7'), Some(7));
        assert_eq!(typed_digit('é'), Some(2));
        assert_eq!(typed_digit('"'), Some(3));
        assert_eq!(typed_digit('\''), Some(4));
        assert_eq!(typed_digit('('), Some(5));
        assert_eq!(typed_digit('-'), Some(6));
        assert_eq!(typed_digit('è'), Some(7));
        assert_eq!(typed_digit('&'), Some(1));
        assert_eq!(typed_digit('r'), None);
    }

    #[test]
    fn apostrophe_inverts_last_move() {
        let r = NMove::face_turn(Face::R, 1);
        let mut h = vec![r];
        assert_eq!(prime_last(&mut h), Some(NMove::face_turn(Face::R, 2)));
        assert_eq!(h, vec![r.inverse()]);

        let mut half = vec![NMove::slice(Face::U, 2, 2)];
        assert_eq!(prime_last(&mut half), None);
        assert_eq!(half, vec![NMove::slice(Face::U, 2, 2)]);

        assert_eq!(prime_last(&mut []), None);
    }

    #[test]
    fn prefixed_moves() {
        let p = |depth, wide| KeyPrefix { depth, wide };
        assert_eq!(prefixed_move(p(Some(2), false), Face::R, false, 5), Some(NMove::slice(Face::R, 2, 1)));
        assert_eq!(prefixed_move(p(Some(3), true), Face::R, true, 5), Some(NMove::wide(Face::R, 3, 3)));
        assert_eq!(prefixed_move(p(None, true), Face::U, false, 5), Some(NMove::wide(Face::U, 2, 1)));
        assert_eq!(prefixed_move(p(Some(6), false), Face::R, false, 5), None);
        assert_eq!(prefixed_move(p(None, false), Face::F, true, 3), Some(NMove::face_turn(Face::F, 3)));
    }
}

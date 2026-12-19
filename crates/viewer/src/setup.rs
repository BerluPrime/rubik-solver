//! Mode Setup : peindre les facettes, avec annulation, et disposition du panneau.

use cube::{Color, NCube, MAX_SIZE, MIN_SIZE};
use macroquad::math::{vec2, Vec2};

/// Disposition du panneau (partagée entre le dessin et les clics).
pub const SIZE_Y: f32 = 96.0;
pub const SIZE_W: f32 = 48.0;
pub const SIZE_STEP: f32 = 56.0;
pub const SWATCH_Y: f32 = 176.0;
pub const SWATCH_W: f32 = 50.0;
pub const SWATCH_STEP: f32 = 58.0;
pub const PANEL_X: f32 = 18.0;

pub struct SetupState {
    pub brush: Color,
    undo: Vec<(usize, Color)>,
}

impl SetupState {
    pub fn new() -> SetupState {
        SetupState { brush: Color::U, undo: Vec::new() }
    }

    /// Peint la facette `i` avec le pinceau ; rien n'est empilé si la couleur ne change pas.
    pub fn paint(&mut self, cube: &mut NCube, i: usize) {
        let old = cube.get(i);
        if old != self.brush {
            self.undo.push((i, old));
            cube.set(i, self.brush);
        }
    }

    pub fn undo(&mut self, cube: &mut NCube) {
        if let Some((i, old)) = self.undo.pop() {
            cube.set(i, old);
        }
    }

    pub fn reset(&mut self) {
        self.undo.clear();
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn has_paint(&self) -> bool {
        !self.undo.is_empty()
    }
}

/// Coin haut-gauche du bouton de la taille `n`.
pub fn size_button(n: usize) -> Vec2 {
    vec2(PANEL_X + (n - MIN_SIZE) as f32 * SIZE_STEP, SIZE_Y)
}

/// Coin haut-gauche de la case de la couleur d'index `k` (ordre `Color::ALL`).
pub fn swatch(k: usize) -> Vec2 {
    vec2(PANEL_X + k as f32 * SWATCH_STEP, SWATCH_Y)
}

/// Taille dont le bouton est sous `p`.
pub fn size_button_at(p: Vec2) -> Option<usize> {
    (MIN_SIZE..=MAX_SIZE).find(|&n| inside(p, size_button(n), SIZE_W, 36.0))
}

fn inside(p: Vec2, corner: Vec2, w: f32, h: f32) -> bool {
    p.x >= corner.x && p.x <= corner.x + w && p.y >= corner.y && p.y <= corner.y + h
}

/// Couleur dont la case est sous `p`.
pub fn swatch_at(p: Vec2) -> Option<Color> {
    (0..6).find(|&k| inside(p, swatch(k), SWATCH_W, SWATCH_W)).map(|k| Color::ALL[k])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paint_and_undo() {
        let mut c = NCube::solved(3);
        let mut s = SetupState::new();
        assert_eq!(s.brush, Color::U);
        s.brush = Color::R;
        s.paint(&mut c, 0);
        assert_eq!(c.get(0), Color::R);
        assert!(s.has_paint());
        s.undo(&mut c);
        assert_eq!(c.get(0), Color::U);
        s.undo(&mut c);
        assert_eq!(c, NCube::solved(3));
    }

    #[test]
    fn paint_same_color_not_stacked() {
        let mut c = NCube::solved(3);
        let mut s = SetupState::new();
        s.paint(&mut c, 0);
        assert!(!s.has_paint());
        assert_eq!(c, NCube::solved(3));
    }

    #[test]
    fn panel_hit_tests() {
        assert_eq!(size_button_at(size_button(5) + vec2(10., 10.)), Some(5));
        assert_eq!(size_button_at(vec2(1., 1.)), None);
        assert_eq!(swatch_at(swatch(2) + vec2(5., 40.)), Some(Color::F));
        assert_eq!(swatch_at(swatch(5) + vec2(SWATCH_W + 3., 5.)), None);
    }
}

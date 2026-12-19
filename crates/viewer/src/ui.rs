//! Couleurs et petits utilitaires de texte partagés par les écrans du visualiseur.

use macroquad::prelude::*;

use crate::shell::Mode;

pub const PANEL: Color = Color::new(0.0, 0.0, 0.0, 0.55);
pub const TEXT: Color = Color::new(0.92, 0.92, 0.94, 1.0);
pub const DIM: Color = Color::new(0.55, 0.57, 0.62, 1.0);
pub const ACCENT: Color = Color::new(1.0, 0.82, 0.2, 1.0);
pub const DONE: Color = Color::new(0.35, 0.85, 0.45, 1.0);

/// Largeur du panneau de gauche et hauteur du bandeau des modes.
pub const SIDE_W: f32 = 380.0;
pub const BANNER_H: f32 = 36.0;
pub const ERROR: Color = Color::new(1.0, 0.42, 0.38, 1.0);

/// Bandeau en haut, à droite du panneau : SETUP · MANIPULATION · RESOLUTION.
pub fn draw_mode_banner(mode: Mode) {
    draw_rectangle(SIDE_W, 0.0, screen_width() - SIDE_W, BANNER_H, PANEL);
    let items = [(Mode::Setup, "SETUP"), (Mode::Play, "MANIPULATION"), (Mode::Solve, "RESOLUTION")];
    let mut x = SIDE_W + 24.0;
    for (i, (m, label)) in items.iter().enumerate() {
        if i > 0 {
            text("·", x, 25.0, 20.0, DIM);
            x += 26.0;
        }
        text(label, x, 25.0, 20.0, if *m == mode { ACCENT } else { DIM });
        x += measure(label, 20.0) + 18.0;
    }
    let hint = "Tab : changer de mode";
    text(hint, screen_width() - 24.0 - measure(hint, 16.0), 24.0, 16.0, DIM);
}

/// La police par défaut de macroquad est ASCII : on retire les accents.
pub fn ascii(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'É' | 'È' | 'Ê' => 'E',
            'À' => 'A',
            'Ç' => 'C',
            '·' => '|',
            '→' => '>',
            '×' => 'x',
            '²' => '2',
            '’' => '\'',
            c => c,
        })
        .collect()
}

pub fn text(s: &str, x: f32, y: f32, size: f32, color: Color) {
    draw_text(&ascii(s), x, y, size, color);
}

pub fn measure(s: &str, size: f32) -> f32 {
    measure_text(&ascii(s), None, size as u16, 1.0).width
}

pub fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in s.split_whitespace() {
        let last = lines.last_mut().unwrap();
        if !last.is_empty() && last.len() + 1 + word.len() > width {
            lines.push(word.to_string());
        } else {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(word);
        }
    }
    lines
}

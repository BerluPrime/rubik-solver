//! Lecteur de solution : ligne de temps, lecture étape par étape, entrées, interface.

use cube::{NCube, NMove, NSolution, NStage};
use macroquad::prelude::*;

use crate::render::{draw_rubik, Orbit, Turn};
use crate::ui::{measure, text, wrap, ACCENT, BANNER_H, DIM, DONE, PANEL, TEXT};

/// Pause automatique entre deux étapes pendant la lecture (secondes).
const STAGE_PAUSE: f32 = 0.9;

/// Nom de l'étape que `nsolve` place en tête quand le cube n'est pas orienté.
/// Lignes au plus pour le libellé et l'algorithme d'une sous-étape.
const ALGORITHM_LINES: usize = 3;

const ORIENT_STAGE: &str = "Orienter le cube";

/// Plage de coups, contenant `cursor`, dont la largeur cumulée (`widths`, avance de chaque
/// coup) tient dans `max_width` : on part du curseur et on s'étend des deux côtés.
pub fn fit_window(widths: &[f32], cursor: usize, max_width: f32) -> std::ops::Range<usize> {
    let (mut start, mut end) = (cursor, cursor + 1);
    let mut used = widths[cursor];
    loop {
        let mut grew = false;
        if end < widths.len() && used + widths[end] <= max_width {
            used += widths[end];
            end += 1;
            grew = true;
        }
        if start > 0 && used + widths[start - 1] <= max_width {
            start -= 1;
            used += widths[start];
            grew = true;
        }
        if !grew {
            return start..end;
        }
    }
}

/// Lignes de la sous-étape : libellé et algorithme, au plus `max_lines` lignes de `width`
/// caractères ; « ... » en fin de dernière ligne si ça dépasse.
pub fn step_lines(label: &str, algorithm: &str, width: usize, max_lines: usize) -> Vec<String> {
    let mut lines = wrap(&format!("{label}   [{algorithm}]"), width);
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        let last = lines.last_mut().unwrap();
        while !last.is_empty() && last.chars().count() + 4 > width {
            match last.rfind(' ') {
                Some(i) => last.truncate(i),
                None => last.clear(),
            }
        }
        last.push_str(" ...");
    }
    lines
}

/// Sous-titre de l'en-tête : la méthode dépend de la taille.
pub fn method_title(n: usize) -> &'static str {
    if n >= 4 {
        "Méthode par réduction"
    } else {
        "Méthode couche par couche"
    }
}

/// Un coup de la solution, avec l'étape et la sous-étape auxquelles il appartient.
struct Entry {
    stage: usize,
    step: usize,
    index: usize,
    mv: NMove,
}

struct Anim {
    /// Le coup affiché (l'inverse du coup de la solution quand on recule).
    mv: NMove,
    forward: bool,
    t: f32,
}

pub struct Player {
    scramble_text: String,
    start: NCube,
    cube: NCube,
    stages: Vec<NStage>,
    /// Numéro affiché de la première étape : 0 si l'orientation est en tête, sinon 1.
    first_number: usize,
    timeline: Vec<Entry>,
    stage_starts: Vec<usize>,
    cursor: usize,
    anim: Option<Anim>,
    playing: bool,
    pause: f32,
    /// Quarts de tour par seconde.
    speed: f32,
    show_help: bool,
}

impl Player {
    /// Prépare la lecture de `solution`, calculée à partir de `start`.
    pub fn new(start: NCube, scramble_text: String, solution: NSolution) -> Player {
        let stages = solution.stages;
        let first_number = if stages.first().is_some_and(|s| s.name == ORIENT_STAGE) { 0 } else { 1 };
        let mut timeline = Vec::new();
        let mut stage_starts = Vec::new();
        for (si, stage) in stages.iter().enumerate() {
            stage_starts.push(timeline.len());
            for (pi, step) in stage.steps.iter().enumerate() {
                for (index, &mv) in step.moves.iter().enumerate() {
                    timeline.push(Entry { stage: si, step: pi, index, mv });
                }
            }
        }
        Player {
            scramble_text,
            cube: start.clone(),
            start,
            stages,
            first_number,
            timeline,
            stage_starts,
            cursor: 0,
            anim: None,
            playing: false,
            pause: 0.0,
            speed: 2.5,
            show_help: true,
        }
    }

    /// Numéro affiché de la dernière étape (N dans « Etape i/N »).
    fn last_number(&self) -> usize {
        (self.stages.len() + self.first_number).saturating_sub(1)
    }

    /// L'état affiché, animation en cours terminée.
    pub fn current_cube(&self) -> NCube {
        let mut c = self.cube.clone();
        if let Some(a) = &self.anim {
            c.apply(a.mv);
        }
        c
    }

    /// Reprend la vitesse et l'aide d'un lecteur précédent.
    pub fn with_settings_of(mut self, other: &Player) -> Player {
        self.speed = other.speed;
        self.show_help = other.show_help;
        self
    }

    // ------------------------------------------------------------------
    // Navigation dans la solution

    fn finish_anim(&mut self) {
        if let Some(a) = self.anim.take() {
            self.cube.apply(a.mv);
            if a.forward {
                self.cursor += 1;
            } else {
                self.cursor -= 1;
            }
        }
    }

    fn step_forward(&mut self) {
        self.finish_anim();
        if let Some(e) = self.timeline.get(self.cursor) {
            self.anim = Some(Anim { mv: e.mv, forward: true, t: 0.0 });
        }
    }

    fn step_backward(&mut self) {
        self.finish_anim();
        if self.cursor > 0 {
            let mv = self.timeline[self.cursor - 1].mv.inverse();
            self.anim = Some(Anim { mv, forward: false, t: 0.0 });
        }
    }

    fn jump_to(&mut self, target: usize) {
        self.anim = None;
        self.pause = 0.0;
        self.cursor = target.min(self.timeline.len());
        let moves: Vec<NMove> = self.timeline[..self.cursor].iter().map(|e| e.mv).collect();
        self.cube = self.start.clone();
        self.cube.apply_all(&moves);
    }

    fn next_stage(&mut self) {
        self.finish_anim();
        let target = self
            .stage_starts
            .iter()
            .copied()
            .find(|&s| s > self.cursor)
            .unwrap_or(self.timeline.len());
        self.jump_to(target);
    }

    fn previous_stage(&mut self) {
        self.finish_anim();
        let target = self.stage_starts.iter().copied().rev().find(|&s| s < self.cursor).unwrap_or(0);
        self.jump_to(target);
    }

    /// Index du coup « en cours » (celui qu'on anime, ou le prochain à jouer).
    fn focus(&self) -> Option<usize> {
        match &self.anim {
            Some(a) if !a.forward => Some(self.cursor - 1),
            _ => (self.cursor < self.timeline.len()).then_some(self.cursor),
        }
    }

    fn current_stage(&self) -> usize {
        match self.focus() {
            Some(i) => self.timeline[i].stage,
            None => self.stages.len() - 1,
        }
    }

    fn stage_end(&self, stage: usize) -> usize {
        self.stage_starts.get(stage + 1).copied().unwrap_or(self.timeline.len())
    }

    // ------------------------------------------------------------------
    // Mise à jour

    pub fn update(&mut self, dt: f32) {
        self.handle_input();

        if let Some(a) = &mut self.anim {
            let duration = if a.mv.turns == 2 { 1.6 } else { 1.0 };
            a.t += dt * self.speed / duration;
            if a.t >= 1.0 {
                let forward = a.forward;
                self.finish_anim();
                let c = self.cursor;
                if forward && self.playing && c > 0 && c < self.timeline.len() {
                    if self.timeline[c].stage != self.timeline[c - 1].stage {
                        self.pause = STAGE_PAUSE;
                    }
                }
            }
        } else if self.playing {
            if self.pause > 0.0 {
                self.pause -= dt;
            } else if self.cursor < self.timeline.len() {
                self.step_forward();
            } else {
                self.playing = false;
            }
        }
    }

    fn handle_input(&mut self) {
        if is_key_pressed(KeyCode::Space) {
            if self.cursor >= self.timeline.len() && self.anim.is_none() {
                self.jump_to(0);
                self.playing = true;
            } else {
                self.playing = !self.playing;
                self.pause = 0.0;
            }
        }
        if is_key_pressed(KeyCode::Right) {
            self.playing = false;
            self.step_forward();
        }
        if is_key_pressed(KeyCode::Left) {
            self.playing = false;
            self.step_backward();
        }
        if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::N) {
            self.next_stage();
        }
        if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::P) {
            self.previous_stage();
        }
        if is_key_pressed(KeyCode::R) || is_key_pressed(KeyCode::Home) {
            self.playing = false;
            self.jump_to(0);
        }
        if is_key_pressed(KeyCode::End) {
            self.playing = false;
            self.jump_to(self.timeline.len());
        }
        if is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd) {
            self.speed = (self.speed * 1.25).min(20.0);
        }
        if is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract) {
            self.speed = (self.speed / 1.25).max(0.4);
        }
        if is_key_pressed(KeyCode::H) {
            self.show_help = !self.show_help;
        }
    }

    // ------------------------------------------------------------------
    // Dessin

    pub fn draw(&self, orbit: &Orbit) {
        set_camera(&orbit.camera());
        let turn = self.anim.as_ref().map(|a| Turn { mv: a.mv, t: a.t });
        draw_rubik(&self.cube, turn.as_ref());

        set_default_camera();
        self.draw_side_panel();
        self.draw_bottom_panel();
        if self.show_help {
            self.draw_help();
        }
    }

    fn draw_side_panel(&self) {
        let w = 380.0;
        draw_rectangle(0.0, 0.0, w, screen_height(), PANEL);
        let x = 18.0;
        let mut y = 38.0;
        text("RUBIK'S CUBE SOLVER", x, y, 28.0, TEXT);
        y += 22.0;
        text(method_title(self.start.n()), x, y, 18.0, DIM);

        y += 34.0;
        text("Melange :", x, y, 18.0, DIM);
        for line in wrap(&self.scramble_text, 34) {
            y += 20.0;
            text(&line, x, y, 18.0, TEXT);
        }

        y += 36.0;
        let current = self.current_stage();
        let finished = self.focus().is_none();
        for (i, stage) in self.stages.iter().enumerate() {
            let done = finished || (self.cursor >= self.stage_end(i) && i != current);
            let (marker, color) = if i == current && !finished {
                (">", ACCENT)
            } else if done {
                ("v", DONE)
            } else {
                (" ", DIM)
            };
            text(marker, x, y, 20.0, color);
            text(&format!("{}. {}", i + self.first_number, stage.name), x + 18.0, y, 20.0, color);
            let count = format!("{}", stage.move_count());
            text(&count, w - 18.0 - measure(&count, 18.0), y, 18.0, DIM);
            y += 26.0;

            // Sous-étapes de l'étape courante
            if i == current && !finished {
                let focus_step = self.focus().map(|f| self.timeline[f].step);
                for (pi, step) in stage.steps.iter().enumerate() {
                    if step.moves.is_empty() {
                        continue;
                    }
                    let color = if Some(pi) == focus_step { ACCENT } else { DIM };
                    text(&step.label, x + 34.0, y, 17.0, color);
                    y += 20.0;
                }
                y += 6.0;
            }
        }
    }

    fn draw_bottom_panel(&self) {
        let h = 190.0;
        let x0 = 380.0;
        let y0 = screen_height() - h;
        let w = screen_width() - x0;
        draw_rectangle(x0, y0, w, h, PANEL);
        let x = x0 + 24.0;

        let progress = format!("Coup {}/{}", self.cursor, self.timeline.len());
        let status = if self.playing { "Lecture" } else { "Pause" };
        let info = format!("{progress}   {status}   x{:.1}", self.speed / 2.5);
        text(&info, screen_width() - 24.0 - measure(&info, 20.0), y0 + 34.0, 20.0, DIM);

        let Some(f) = self.focus() else {
            let msg = if self.cube.is_solved() {
                format!("Cube resolu ! ({} coups)", self.timeline.len())
            } else {
                "Fin de la solution".to_string()
            };
            text(&msg, x, y0 + 60.0, 34.0, DONE);
            text("Espace pour rejouer, M pour un nouveau melange", x, y0 + 95.0, 20.0, DIM);
            return;
        };

        let entry = &self.timeline[f];
        let stage = &self.stages[entry.stage];
        let step = &stage.steps[entry.step];
        let last = self.last_number();
        let title = format!("Etape {}/{} - {}", entry.stage + self.first_number, last, stage.name);
        text(&title, x, y0 + 34.0, 28.0, ACCENT);
        text(&stage.goal, x, y0 + 58.0, 18.0, DIM);
        let chars = (((w - 48.0) / 11.0) as usize).max(20);
        for (i, line) in step_lines(&step.label, &step.algorithm, chars, ALGORITHM_LINES).iter().enumerate() {
            text(line, x, y0 + 86.0 + 20.0 * i as f32, 20.0, TEXT);
        }

        // Coups de la sous-étape : fenêtre en pixels autour du coup courant.
        let n = self.start.n();
        let size = 30.0;
        let gap = 18.0;
        let cy = y0 + 170.0;
        let names: Vec<String> = step.moves.iter().map(|m| m.notation(n)).collect();
        let widths: Vec<f32> = names.iter().map(|s| measure(s, size) + gap).collect();
        let dots = measure("...", size) + gap;
        let room = screen_width() - 60.0 - x;
        let window = fit_window(&widths, entry.index, room - 2.0 * dots);
        let mut cx = x;
        if window.start > 0 {
            text("...", cx, cy, size, DIM);
            cx += dots;
        }
        for k in window.clone() {
            let tw = widths[k] - gap;
            let color = if k == entry.index {
                draw_rectangle(cx - 6.0, cy - 26.0, tw + 12.0, 34.0, ACCENT);
                Color::new(0.1, 0.1, 0.1, 1.0)
            } else if k < entry.index {
                DIM
            } else {
                TEXT
            };
            text(&names[k], cx, cy, size, color);
            cx += widths[k];
        }
        if window.end < step.moves.len() {
            text("...", cx, cy, size, DIM);
        }
    }

    fn draw_help(&self) {
        let lines = [
            "Espace   lecture / pause",
            "<- ->    coup precedent / suivant",
            "Haut Bas etape precedente / suivante",
            "R  Fin   debut / fin",
            "+ -      vitesse",
            "M        nouveau melange",
            "Tab      manipuler le cube",
            "Souris   tourner, molette zoom",
            "H        masquer l'aide",
        ];
        let w = 300.0;
        let x = screen_width() - w - 14.0;
        let top = BANNER_H + 10.0;
        draw_rectangle(x, top, w, 22.0 * lines.len() as f32 + 16.0, PANEL);
        for (i, l) in lines.iter().enumerate() {
            text(l, x + 12.0, top + 22.0 + 22.0 * i as f32, 18.0, DIM);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cube::{nsolve, Face, NCube, NMove};

    fn player_for(start: NCube) -> Player {
        let solution = nsolve(&start).unwrap();
        Player::new(start, "t".into(), solution)
    }

    fn scrambled(n: usize) -> NCube {
        let mut c = NCube::solved(n);
        c.apply_all(&cube::parse_nmoves(n, "R U2 F' L D B2 R' U F2 D' L2").unwrap());
        c
    }

    #[test]
    fn fit_window_keeps_cursor_and_width() {
        let widths = [40.0, 40.0, 97.0, 40.0, 40.0, 40.0, 97.0, 40.0];
        for cursor in 0..widths.len() {
            for max in [100.0, 150.0, 300.0, 1000.0] {
                let r = fit_window(&widths, cursor, max);
                assert!(r.contains(&cursor), "curseur {cursor}, max {max}");
                let sum: f32 = widths[r.clone()].iter().sum();
                assert!(r.len() == 1 || sum <= max, "curseur {cursor}, max {max} : {r:?} = {sum}");
            }
        }
        // Tout tient.
        assert_eq!(fit_window(&widths, 3, 1000.0), 0..8);
        // Curseur en fin de liste : la fenêtre s'étend vers la gauche.
        let r = fit_window(&widths, 7, 140.0);
        assert_eq!(r.end, 8);
        assert!(r.start < 7);
        // Un coup plus large que le maximum reste affiché seul.
        assert_eq!(fit_window(&[300.0, 20.0], 0, 100.0), 0..1);
        // Un coup large entre petits : il est visible.
        assert!(fit_window(&widths, 2, 120.0).contains(&2));
    }

    #[test]
    fn step_lines_bounded() {
        let alg = "2-3Rw2 U2 3Rw' ".repeat(60);
        let lines = step_lines("Parité OLL", &alg, 60, 3);
        assert_eq!(lines.len(), 3);
        assert!(lines.iter().all(|l| l.len() <= 60), "{lines:?}");
        assert!(lines[2].ends_with("..."));
        let short = step_lines("Arête UF", "R U R'", 60, 3);
        assert_eq!(short, vec!["Arête UF [R U R']".to_string()]);
    }

    #[test]
    fn method_title_depends_on_size() {
        assert_eq!(method_title(2), "Méthode couche par couche");
        assert_eq!(method_title(3), "Méthode couche par couche");
        assert_eq!(method_title(4), "Méthode par réduction");
        assert_eq!(method_title(7), "Méthode par réduction");
    }

    #[test]
    fn player_adds_orientation_stage() {
        let mut c = NCube::solved(3);
        c.apply(NMove::rotation(Face::F, 3, 1));
        let p = player_for(c);
        assert_eq!(p.stages[0].name, "Orienter le cube");
        assert_eq!(p.stages.len(), 8);
    }

    #[test]
    fn player_without_rotation_has_seven_stages() {
        let p = player_for(scrambled(3));
        assert_eq!(p.stages.len(), 7);
        assert_ne!(p.stages[0].name, "Orienter le cube");
    }

    #[test]
    fn player_numbers_stages() {
        // Sans orientation : 1..N
        let p = player_for(scrambled(3));
        assert_eq!(p.first_number, 1);
        assert_eq!(p.last_number(), 7);
        let p2 = player_for(scrambled(2));
        // Un 2x2 n'a pas de centres : l'orientation en tête ne dépend que de la solution.
        let oriented = p2.stages[0].name == "Orienter le cube";
        assert_eq!(p2.first_number, if oriented { 0 } else { 1 });
        assert_eq!(p2.last_number() - p2.first_number + 1, p2.stages.len());
        // Avec orientation : 0..N
        let mut c = scrambled(3);
        c.apply(NMove::rotation(Face::R, 3, 1));
        let p3 = player_for(c);
        assert_eq!(p3.first_number, 0);
        assert_eq!(p3.last_number(), 7);
        assert_eq!(p3.stages.len(), 8);
    }

    #[test]
    fn player_timeline_solves() {
        let mut start = scrambled(3);
        start.apply(NMove::rotation(Face::R, 3, 1));
        let p = player_for(start.clone());
        let moves: Vec<NMove> = p.timeline.iter().map(|e| e.mv).collect();
        start.apply_all(&moves);
        assert!(start.is_solved());
    }
}

//! Lecteur de solution : ligne de temps, lecture étape par étape, entrées, interface.

use cube::{format_nmoves, solve, NCube, NMove};
use macroquad::prelude::*;

use crate::render::{draw_rubik, Orbit, Turn};
use crate::ui::{measure, text, wrap, ACCENT, DIM, DONE, PANEL, TEXT};

/// Pause automatique entre deux étapes pendant la lecture (secondes).
const STAGE_PAUSE: f32 = 0.9;


/// Une étape affichée : celles du solveur, précédées si besoin de l'orientation du cube.
pub struct StageView {
    pub name: String,
    pub goal: String,
    pub steps: Vec<StepView>,
}

pub struct StepView {
    pub label: String,
    pub algorithm: String,
    pub moves: Vec<NMove>,
}

impl StageView {
    fn move_count(&self) -> usize {
        self.steps.iter().map(|s| s.moves.len()).sum()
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
    stages: Vec<StageView>,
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
    orbit: Orbit,
    last_mouse: Option<Vec2>,
    show_help: bool,
}

impl Player {
    /// Prépare la lecture de la résolution de `start` (3×3 seulement pour l'instant).
    pub fn new(start: NCube, scramble_text: String) -> Result<Player, String> {
        let n = start.n();
        if n != 3 {
            return Err(format!("Resolution des cubes {n}x{n} : a venir"));
        }
        start.validate().map_err(|e| e.to_string())?;
        let rotation = start.orientation_to_standard().ok_or_else(|| cube::NCubeError::WrongCenters.to_string())?;
        let mut oriented = start.clone();
        oriented.apply_all(&rotation);
        let cubie = oriented.to_cubie().map_err(|e| e.to_string())?;
        let solution = solve(&cubie).map_err(|e| e.to_string())?;

        let mut stages = Vec::new();
        let first_number = if rotation.is_empty() { 1 } else { 0 };
        if !rotation.is_empty() {
            stages.push(StageView {
                name: "Orienter le cube".into(),
                goal: "Jaune en haut, vert devant".into(),
                steps: vec![StepView {
                    label: "Rotation du cube entier".into(),
                    algorithm: format_nmoves(3, &rotation),
                    moves: rotation,
                }],
            });
        }
        for stage in &solution.stages {
            stages.push(StageView {
                name: stage.name.into(),
                goal: stage.goal.into(),
                steps: stage
                    .steps
                    .iter()
                    .map(|s| StepView {
                        label: s.label.clone(),
                        algorithm: s.algorithm.clone(),
                        moves: s.moves.iter().map(|&m| m.into()).collect(),
                    })
                    .collect(),
            });
        }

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
        Ok(Player {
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
            orbit: Orbit::default(),
            last_mouse: None,
            show_help: true,
        })
    }

    /// L'état affiché, animation en cours terminée.
    pub fn current_cube(&self) -> NCube {
        let mut c = self.cube.clone();
        if let Some(a) = &self.anim {
            c.apply(a.mv);
        }
        c
    }

    pub fn with_camera_of(mut self, other: &Player) -> Player {
        self.orbit = other.orbit;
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

        // Caméra : glisser pour tourner, molette pour zoomer
        let mouse = Vec2::from(mouse_position());
        if is_mouse_button_down(MouseButton::Left) {
            if let Some(last) = self.last_mouse {
                let d = mouse - last;
                self.orbit.yaw -= d.x * 0.008;
                self.orbit.pitch = (self.orbit.pitch + d.y * 0.008).clamp(-1.45, 1.45);
            }
            self.last_mouse = Some(mouse);
        } else {
            self.last_mouse = None;
        }
        let wheel = mouse_wheel().1;
        if wheel != 0.0 {
            self.orbit.dist = (self.orbit.dist - wheel.signum() * 0.5).clamp(5.0, 20.0);
        }
    }

    // ------------------------------------------------------------------
    // Dessin

    pub fn draw(&self) {
        clear_background(Color::from_rgba(26, 28, 36, 255));

        set_camera(&self.orbit.camera());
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
        text("Methode couche par couche", x, y, 18.0, DIM);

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
        let h = 150.0;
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
        let last = self.stages.len() - 1 + self.first_number;
        let title = format!("Etape {}/{} - {}", entry.stage + self.first_number, last, stage.name);
        text(&title, x, y0 + 34.0, 28.0, ACCENT);
        text(&stage.goal, x, y0 + 58.0, 18.0, DIM);
        text(&format!("{}   [{}]", step.label, step.algorithm), x, y0 + 86.0, 20.0, TEXT);

        // Coups de la sous-étape, le coup courant en surbrillance
        let size = 30.0;
        let mut cx = x;
        let cy = y0 + 128.0;
        for (k, mv) in step.moves.iter().enumerate() {
            let s = mv.notation(3);
            let tw = measure(&s, size);
            let color = if k == entry.index {
                draw_rectangle(cx - 6.0, cy - 26.0, tw + 12.0, 34.0, ACCENT);
                Color::new(0.1, 0.1, 0.1, 1.0)
            } else if k < entry.index {
                DIM
            } else {
                TEXT
            };
            text(&s, cx, cy, size, color);
            cx += tw + 18.0;
            if cx > screen_width() - 60.0 {
                text("...", cx, cy, size, DIM);
                break;
            }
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
            "Souris   tourner, molette zoom",
            "H        masquer l'aide",
        ];
        let w = 300.0;
        let x = screen_width() - w - 14.0;
        draw_rectangle(x, 14.0, w, 22.0 * lines.len() as f32 + 16.0, PANEL);
        for (i, l) in lines.iter().enumerate() {
            text(l, x + 12.0, 36.0 + 22.0 * i as f32, 18.0, DIM);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cube::{Face, NCube, NMove};

    #[test]
    fn player_refuses_other_sizes() {
        let e = Player::new(NCube::solved(4), "t".into()).err().unwrap();
        assert!(e.contains("a venir"), "{e}");
    }

    #[test]
    fn player_adds_orientation_stage() {
        let mut c = NCube::solved(3);
        c.apply(NMove::rotation(Face::F, 3, 1));
        let p = Player::new(c, "t".into()).unwrap();
        assert_eq!(p.stages[0].name, "Orienter le cube");
        assert_eq!(p.stages.len(), 8);
    }

    fn scrambled() -> NCube {
        let mut c = NCube::solved(3);
        c.apply_all(&cube::parse_nmoves(3, "R U2 F' L D B2 R' U F2 D' L2").unwrap());
        c
    }

    #[test]
    fn player_without_rotation_has_seven_stages() {
        let p = Player::new(scrambled(), "t".into()).unwrap();
        assert_eq!(p.stages.len(), 7);
        assert_ne!(p.stages[0].name, "Orienter le cube");
    }

    #[test]
    fn player_timeline_solves() {
        let mut start = scrambled();
        start.apply(NMove::rotation(Face::R, 3, 1));
        let p = Player::new(start.clone(), "t".into()).unwrap();
        let moves: Vec<NMove> = p.timeline.iter().map(|e| e.mv).collect();
        start.apply_all(&moves);
        assert!(start.is_solved());
    }
}

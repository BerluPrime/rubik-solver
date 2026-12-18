//! État de l'application : ligne de temps de la solution, lecture, entrées, interface.

use cube::{solve, CubieCube, Move, Solution};
use macroquad::prelude::*;

use crate::render::{draw_rubik, Orbit, Turn};

/// Pause automatique entre deux étapes pendant la lecture (secondes).
const STAGE_PAUSE: f32 = 0.9;

const PANEL: Color = Color::new(0.0, 0.0, 0.0, 0.55);
const TEXT: Color = Color::new(0.92, 0.92, 0.94, 1.0);
const DIM: Color = Color::new(0.55, 0.57, 0.62, 1.0);
const ACCENT: Color = Color::new(1.0, 0.82, 0.2, 1.0);
const DONE: Color = Color::new(0.35, 0.85, 0.45, 1.0);

/// Un coup de la solution, avec l'étape et la sous-étape auxquelles il appartient.
struct Entry {
    stage: usize,
    step: usize,
    index: usize,
    mv: Move,
}

struct Anim {
    /// Le coup affiché (l'inverse du coup de la solution quand on recule).
    mv: Move,
    forward: bool,
    t: f32,
}

pub struct App {
    scramble_text: String,
    start: CubieCube,
    cube: CubieCube,
    solution: Solution,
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

impl App {
    pub fn new(start: CubieCube, scramble_text: String) -> Result<App, String> {
        let solution = solve(&start).map_err(|e| e.to_string())?;
        let mut timeline = Vec::new();
        let mut stage_starts = Vec::new();
        for (si, stage) in solution.stages.iter().enumerate() {
            stage_starts.push(timeline.len());
            for (pi, step) in stage.steps.iter().enumerate() {
                for (index, &mv) in step.moves.iter().enumerate() {
                    timeline.push(Entry { stage: si, step: pi, index, mv });
                }
            }
        }
        Ok(App {
            scramble_text,
            start,
            cube: start,
            solution,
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

    pub fn with_camera_of(mut self, other: &App) -> App {
        self.orbit = other.orbit;
        self.speed = other.speed;
        self.show_help = other.show_help;
        self
    }

    // ------------------------------------------------------------------
    // Navigation dans la solution

    fn finish_anim(&mut self) {
        if let Some(a) = self.anim.take() {
            self.cube.apply_move(a.mv);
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
        let moves: Vec<Move> = self.timeline[..self.cursor].iter().map(|e| e.mv).collect();
        self.cube = self.start.with_moves(&moves);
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
            None => self.solution.stages.len() - 1,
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
        for (i, stage) in self.solution.stages.iter().enumerate() {
            let done = finished || (self.cursor >= self.stage_end(i) && i != current);
            let (marker, color) = if i == current && !finished {
                (">", ACCENT)
            } else if done {
                ("v", DONE)
            } else {
                (" ", DIM)
            };
            text(marker, x, y, 20.0, color);
            text(&format!("{}. {}", i + 1, stage.name), x + 18.0, y, 20.0, color);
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
        let stage = &self.solution.stages[entry.stage];
        let step = &stage.steps[entry.step];
        let title = format!("Etape {}/{} - {}", entry.stage + 1, self.solution.stages.len(), stage.name);
        text(&title, x, y0 + 34.0, 28.0, ACCENT);
        text(stage.goal, x, y0 + 58.0, 18.0, DIM);
        text(&format!("{}   [{}]", step.label, step.algorithm), x, y0 + 86.0, 20.0, TEXT);

        // Coups de la sous-étape, le coup courant en surbrillance
        let size = 30.0;
        let mut cx = x;
        let cy = y0 + 128.0;
        for (k, mv) in step.moves.iter().enumerate() {
            let s = mv.to_string();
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

/// La police par défaut de macroquad est ASCII : on retire les accents.
fn ascii(s: &str) -> String {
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
            '’' => '\'',
            c => c,
        })
        .collect()
}

fn text(s: &str, x: f32, y: f32, size: f32, color: Color) {
    draw_text(&ascii(s), x, y, size, color);
}

fn measure(s: &str, size: f32) -> f32 {
    measure_text(&ascii(s), None, size as u16, 1.0).width
}

fn wrap(s: &str, width: usize) -> Vec<String> {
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

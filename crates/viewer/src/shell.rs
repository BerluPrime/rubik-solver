//! Les trois modes du visualiseur (Setup, Manipulation, Résolution) et ce qu'ils
//! partagent : le cube, la caméra et les messages.

use cube::{
    format_moves, format_nmoves, random_nscramble, random_scramble, Color as CubeColor, CubieCube, Face, NCube,
    NMove, Rng, MAX_SIZE, MIN_SIZE,
};
use macroquad::prelude::*;

use cube::ncube::{facelet_geometry_n, turn_from_drag};

use crate::anim::Animator;
use crate::pick::{choose_axis, facelet_center, in_plane_axes, mouse_ray, pick_facelet, project, DRAG_PX};
use crate::play::{prefixed_move, prime_last, typed_digit, KeyPrefix, PlayState};
use crate::player::Player;
use crate::render::{draw_rubik, to_vec3, world_scale, Orbit};
use crate::setup::{size_button, size_button_at, swatch, swatch_at, SetupState, SIZE_W, SIZE_Y, SWATCH_W, SWATCH_Y};
use crate::ui::{draw_mode_banner, measure, text, wrap, ACCENT, DIM, DONE, ERROR, PANEL, SIDE_W, TEXT};

/// Durée d'affichage d'un message (secondes).
const MESSAGE_SECS: f32 = 4.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Setup,
    Play,
    Solve,
}

/// Appui de la souris commencé sur une facette.
struct Gesture {
    facelet: usize,
    start: Vec2,
    /// Le quart de tour de ce geste a déjà été joué.
    done: bool,
}

pub struct Shell {
    mode: Mode,
    /// L'état du cube en Setup et en Manipulation.
    cube: NCube,
    animator: Animator,
    play: PlayState,
    setup: SetupState,
    /// Point de départ d'un clic en Setup (un clic = moins de DRAG_PX de déplacement).
    click_start: Option<Vec2>,
    /// Changement de taille en attente de confirmation (taille, secondes restantes).
    pending_size: Option<(usize, f32)>,
    /// Le lecteur, en mode Résolution.
    player: Option<Player>,
    orbit: Orbit,
    last_mouse: Option<Vec2>,
    gesture: Option<Gesture>,
    message: Option<(String, f32, Color)>,
}

impl Shell {
    pub fn new(cube: NCube, mode: Mode, label: String) -> Shell {
        let mut shell = Shell {
            mode,
            cube,
            animator: Animator::new(),
            play: PlayState::default(),
            setup: SetupState::new(),
            click_start: None,
            pending_size: None,
            player: None,
            orbit: Orbit::default(),
            last_mouse: None,
            gesture: None,
            message: None,
        };
        if mode == Mode::Solve {
            shell.mode = Mode::Play;
            shell.start_solving(label);
        }
        shell
    }

    fn say(&mut self, msg: impl Into<String>) {
        self.message = Some((msg.into(), MESSAGE_SECS, ERROR));
    }

    fn inform(&mut self, msg: impl Into<String>) {
        self.message = Some((msg.into(), MESSAGE_SECS, ACCENT));
    }

    /// Passe en Résolution depuis l'état courant, ou affiche pourquoi c'est impossible.
    fn start_solving(&mut self, label: String) {
        self.animator.finish_all(&mut self.cube);
        match Player::new(self.cube.clone(), label) {
            Ok(p) => {
                self.player = Some(p);
                self.mode = Mode::Solve;
            }
            Err(e) => self.say(e),
        }
    }

    fn enter_play(&mut self) {
        self.play = PlayState::default();
        self.mode = Mode::Play;
    }

    // ------------------------------------------------------------------
    // Mise à jour

    pub fn update(&mut self, dt: f32) {
        if let Some((_, t, _)) = &mut self.message {
            *t -= dt;
            if *t <= 0.0 {
                self.message = None;
            }
        }
        if let Some((_, t)) = &mut self.pending_size {
            *t -= dt;
            if *t <= 0.0 {
                self.pending_size = None;
            }
        }
        // Caractères réellement tapés (indépendants de la disposition du clavier)
        let typed: Vec<char> = std::iter::from_fn(get_char_pressed).collect();

        if is_key_pressed(KeyCode::Tab) {
            self.on_tab();
            return;
        }
        self.handle_mouse();
        match self.mode {
            Mode::Solve => self.update_solve(dt),
            Mode::Play => self.update_play(dt, &typed),
            Mode::Setup => self.update_setup(&typed),
        }
    }

    fn on_tab(&mut self) {
        match self.mode {
            Mode::Play => {
                self.animator.finish_all(&mut self.cube);
                self.setup.reset();
                self.mode = Mode::Setup;
            }
            Mode::Setup => self.confirm_setup(),
            Mode::Solve => {
                if let Some(p) = self.player.take() {
                    self.cube = p.current_cube();
                }
                self.enter_play();
            }
        }
    }

    /// Facette sous la souris (hors du panneau de gauche).
    fn facelet_under(&self, mouse: Vec2) -> Option<usize> {
        if mouse.x < SIDE_W {
            return None;
        }
        let ndc = vec2(2.0 * mouse.x / screen_width() - 1.0, 1.0 - 2.0 * mouse.y / screen_height());
        let (origin, dir) = mouse_ray(self.orbit.camera().matrix(), ndc);
        pick_facelet(self.cube.n(), origin, dir)
    }

    /// Le quart de tour qui suit le mieux un glissement commencé sur `facelet`.
    fn turn_for_drag(&self, facelet: usize, drag: Vec2) -> NMove {
        let n = self.cube.n();
        let vp = self.orbit.camera().matrix();
        let screen = vec2(screen_width(), screen_height());
        let center = facelet_center(n, facelet);
        let at = project(vp, center, screen);
        let candidates: Vec<_> = in_plane_axes(facelet_geometry_n(n, facelet).1)
            .iter()
            .map(|&a| (a, project(vp, center + to_vec3(a) * world_scale(n), screen) - at))
            .collect();
        turn_from_drag(n, facelet, choose_axis(&candidates, drag))
    }

    /// Souris : geste sur le cube en Manipulation, sinon caméra (et molette pour zoomer).
    fn handle_mouse(&mut self) {
        let mouse = Vec2::from(mouse_position());
        if is_mouse_button_pressed(MouseButton::Left) && self.mode == Mode::Play {
            self.gesture = self.facelet_under(mouse).map(|facelet| Gesture { facelet, start: mouse, done: false });
        }
        if !is_mouse_button_down(MouseButton::Left) {
            self.gesture = None;
        }
        if let Some(g) = &self.gesture {
            let drag = mouse - g.start;
            if !g.done && drag.length() >= DRAG_PX {
                let m = self.turn_for_drag(g.facelet, drag);
                self.do_move(m);
                if let Some(g) = &mut self.gesture {
                    g.done = true;
                }
            }
        }

        if self.mode == Mode::Setup {
            if is_mouse_button_pressed(MouseButton::Left) {
                self.click_start = Some(mouse);
            }
            if is_mouse_button_released(MouseButton::Left) {
                if let Some(start) = self.click_start.take() {
                    if (mouse - start).length() < DRAG_PX {
                        self.setup_click(mouse);
                    }
                }
            }
        }

        let orbiting = is_mouse_button_down(MouseButton::Right)
            || (is_mouse_button_down(MouseButton::Left) && self.gesture.is_none());
        // Un appui commencé sur le panneau ne fait pas tourner la vue.
        if orbiting && (self.last_mouse.is_some() || mouse.x >= SIDE_W) {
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

    fn update_solve(&mut self, dt: f32) {
        if is_key_pressed(KeyCode::M) {
            let scramble = random_scramble(&mut Rng::from_time(), 25);
            let start = NCube::from_cubie(&CubieCube::from_moves(&scramble));
            if let Ok(p) = Player::new(start, format_moves(&scramble)) {
                self.player = Some(match &self.player {
                    Some(old) => p.with_settings_of(old),
                    None => p,
                });
            }
        }
        if let Some(p) = &mut self.player {
            p.update(dt);
        }
    }

    fn do_move(&mut self, m: NMove) {
        self.animator.push(m);
        self.play.history.push(m);
    }

    fn update_play(&mut self, dt: f32, typed: &[char]) {
        let n = self.cube.n();
        for &c in typed {
            // `'` comme en notation : le dernier coup devient son inverse.
            // (Sur AZERTY c'est aussi la touche 4 : le préfixe 4 demande alors Maj.)
            if matches!(c, '\'' | '’') {
                if let Some(fix) = prime_last(&mut self.play.history) {
                    self.animator.push(fix);
                }
                self.play.prefix = KeyPrefix::default();
                continue;
            }
            if let Some(d) = typed_digit(c) {
                self.play.prefix.depth = Some(d);
                continue;
            }
            let inverse = c.is_uppercase();
            match c.to_ascii_lowercase() {
                'w' => self.play.prefix.wide = true,
                'x' | 'y' | 'z' => {
                    let face = match c.to_ascii_lowercase() {
                        'x' => Face::R,
                        'y' => Face::U,
                        _ => Face::F,
                    };
                    self.do_move(NMove::rotation(face, n, if inverse { 3 } else { 1 }));
                    self.play.prefix = KeyPrefix::default();
                }
                'm' => {
                    self.animator.finish_all(&mut self.cube);
                    let scramble = random_nscramble(&mut Rng::from_time(), n);
                    self.cube.apply_all(&scramble);
                    self.play.history.clear();
                    self.inform(format!("Melange de {} coups", scramble.len()));
                }
                lower => {
                    let Some(face) = Face::from_letter(lower.to_ascii_uppercase()) else { continue };
                    match prefixed_move(self.play.prefix, face, inverse, n) {
                        Some(m) => self.do_move(m),
                        None => self.say(format!("Cette couche n'existe pas sur un cube {n}x{n}")),
                    }
                    self.play.prefix = KeyPrefix::default();
                }
            }
        }
        if is_key_pressed(KeyCode::Backspace) {
            if let Some(m) = self.play.history.pop() {
                self.animator.push(m.inverse());
            }
        }
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
            self.start_solving("etat manipule".into());
        }
        self.animator.update(dt, &mut self.cube);
    }

    fn update_setup(&mut self, typed: &[char]) {
        let n = self.cube.n();
        for &c in typed {
            match c {
                '+' | '=' => self.request_size(n + 1),
                '-' => self.request_size(n - 1),
                _ => {
                    if let Some(d @ 1..=6) = typed_digit(c) {
                        self.setup.brush = CubeColor::ALL[d as usize - 1];
                    }
                }
            }
        }
        if is_key_pressed(KeyCode::Backspace) {
            self.setup.undo(&mut self.cube);
        }
        if is_key_pressed(KeyCode::Delete) {
            self.cube = NCube::solved(self.cube.n());
            self.setup.reset();
        }
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
            self.confirm_setup();
        }
    }

    fn setup_click(&mut self, mouse: Vec2) {
        if let Some(k) = size_button_at(mouse) {
            self.request_size(k);
        } else if let Some(c) = swatch_at(mouse) {
            self.setup.brush = c;
        } else if let Some(i) = self.facelet_under(mouse) {
            self.setup.paint(&mut self.cube, i);
        }
    }

    /// Nouvelle taille (cube résolu). Si le cube actuel n'est pas résolu, il faut
    /// demander deux fois : la peinture serait perdue (et `-` est le 6 d'un AZERTY).
    fn request_size(&mut self, k: usize) {
        let n = self.cube.n();
        if !(MIN_SIZE..=MAX_SIZE).contains(&k) || k == n {
            return;
        }
        let confirmed = self.pending_size.is_some_and(|(p, _)| p == k);
        if self.cube != NCube::solved(n) && !confirmed {
            self.pending_size = Some((k, MESSAGE_SECS));
            self.say(format!("Encore une fois pour passer en {k}x{k} : la peinture sera effacee"));
            return;
        }
        self.pending_size = None;
        self.message = None;
        self.cube = NCube::solved(k);
        self.setup.reset();
    }

    /// Valide l'état peint : erreur affichée, ou passage en Manipulation.
    fn confirm_setup(&mut self) {
        match self.cube.validate() {
            Err(e) => self.say(e.to_string()),
            Ok(()) => {
                println!("-f {}", self.cube.to_letters());
                self.enter_play();
                self.inform("Etat valide (chaine -f affichee dans le terminal)");
            }
        }
    }

    // ------------------------------------------------------------------
    // Dessin

    pub fn draw(&self) {
        clear_background(Color::from_rgba(26, 28, 36, 255));
        match (&self.player, self.mode) {
            (Some(p), Mode::Solve) => p.draw(&self.orbit),
            _ => {
                set_camera(&self.orbit.camera());
                draw_rubik(&self.cube, self.animator.turn());
                set_default_camera();
                draw_rectangle(0.0, 0.0, SIDE_W, screen_height(), PANEL);
                match self.mode {
                    Mode::Setup => self.draw_setup_panel(),
                    _ => self.draw_play_panel(),
                }
            }
        }
        draw_mode_banner(self.mode);
        self.draw_message();
    }

    fn draw_play_panel(&self) {
        let n = self.cube.n();
        let x = 18.0;
        let mut y = 38.0;
        text("MANIPULATION", x, y, 28.0, TEXT);
        y += 22.0;
        text(&format!("Cube {n}x{n}"), x, y, 18.0, DIM);

        y += 34.0;
        text("Coups joues :", x, y, 18.0, DIM);
        let history = &self.play.history;
        let recent = &history[history.len().saturating_sub(12)..];
        if recent.is_empty() {
            y += 20.0;
            text("(aucun)", x, y, 18.0, DIM);
        }
        for line in wrap(&format_nmoves(n, recent), 34) {
            y += 20.0;
            text(&line, x, y, 18.0, TEXT);
        }
        let prefix = self.play.prefix;
        if prefix != KeyPrefix::default() {
            y += 28.0;
            let depth = prefix.depth.map(|d| d.to_string()).unwrap_or_default();
            let wide = if prefix.wide { "w" } else { "" };
            text(&format!("En attente : {depth}?{wide}"), x, y, 18.0, ACCENT);
        }

        let help = [
            "u r f d l b  tourner (Maj ou ' = inverse)",
            "2..7 puis lettre  couche (2R)",
            "w puis lettre  couches larges (Rw)",
            "x y z  tourner tout le cube",
            "Glisser sur le cube  une couche",
            "Retour arriere  annuler",
            "m  melanger",
            "Entree  resoudre",
            "Tab  peindre le cube",
        ];
        let mut hy = screen_height() - 22.0 * help.len() as f32 - 10.0;
        for line in help {
            text(line, x, hy, 17.0, DIM);
            hy += 22.0;
        }
    }

    fn draw_setup_panel(&self) {
        let n = self.cube.n();
        let x = 18.0;
        text("SETUP", x, 38.0, 28.0, TEXT);
        text(&format!("Cube {n}x{n} : peindre les facettes"), x, 60.0, 18.0, DIM);

        text("Taille :", x, SIZE_Y - 10.0, 18.0, DIM);
        for k in MIN_SIZE..=MAX_SIZE {
            let p = size_button(k);
            let current = k == n;
            let bg = if current { ACCENT } else { Color::new(1.0, 1.0, 1.0, 0.08) };
            draw_rectangle(p.x, p.y, SIZE_W, 36.0, bg);
            let label = k.to_string();
            let fg = if current { Color::new(0.1, 0.1, 0.1, 1.0) } else { TEXT };
            text(&label, p.x + (SIZE_W - measure(&label, 24.0)) / 2.0, p.y + 26.0, 24.0, fg);
        }

        text("Couleur :", x, SWATCH_Y - 10.0, 18.0, DIM);
        for (k, &c) in CubeColor::ALL.iter().enumerate() {
            let p = swatch(k);
            if c == self.setup.brush {
                draw_rectangle(p.x - 4.0, p.y - 4.0, SWATCH_W + 8.0, SWATCH_W + 8.0, WHITE);
            }
            let (r, g, b) = c.rgb();
            draw_rectangle(p.x, p.y, SWATCH_W, SWATCH_W, Color::from_rgba(r, g, b, 255));
            text(&(k + 1).to_string(), p.x + 20.0, p.y + SWATCH_W + 22.0, 18.0, DIM);
        }

        let mut y = SWATCH_Y + SWATCH_W + 70.0;
        text("Facettes par couleur :", x, y, 18.0, DIM);
        let counts = self.cube.color_counts();
        let expected = n * n;
        for c in CubeColor::ALL {
            y += 24.0;
            let count = counts[c as usize];
            let color = if count == expected { DONE } else { ERROR };
            text(c.name_fr(), x + 16.0, y, 18.0, TEXT);
            text(&format!("{count} / {expected}"), x + 160.0, y, 18.0, color);
        }

        let help = [
            "Clic sur le cube  peindre",
            "1..6 ou clic  choisir la couleur",
            "+ -  taille du cube",
            "Retour arriere  annuler",
            "Suppr  cube resolu",
            "Glisser  tourner la vue",
            "Entree ou Tab  valider",
        ];
        let mut hy = screen_height() - 22.0 * help.len() as f32 - 10.0;
        for line in help {
            text(line, x, hy, 17.0, DIM);
            hy += 22.0;
        }
    }

    fn draw_message(&self) {
        let Some((msg, _, color)) = &self.message else { return };
        let x = SIDE_W + 24.0;
        // Police à chasse fixe : environ 12 px par caractère à cette taille.
        let per_line = ((screen_width() - x - 24.0) / 12.0).max(20.0) as usize;
        let lines = wrap(msg, per_line);
        let h = 28.0 * lines.len() as f32 + 10.0;
        let top = screen_height() - 160.0 - h;
        draw_rectangle(x - 12.0, top, screen_width() - x - 12.0, h, PANEL);
        for (k, line) in lines.iter().enumerate() {
            text(line, x, top + 26.0 + 28.0 * k as f32, 22.0, *color);
        }
    }
}

//! Visualiseur 3D : affiche le cube mélangé puis anime la solution étape par étape.

mod player;
mod render;
mod ui;

use cube::{format_moves, parse_moves, random_scramble, CubieCube, NCube, Rng};
use macroquad::prelude::*;

use player::Player;

fn window_conf() -> Conf {
    Conf {
        window_title: "Rubik's Cube Solver 3D".to_owned(),
        window_width: 1280,
        window_height: 800,
        sample_count: 4,
        ..Default::default()
    }
}

/// Lit `--scramble`, `--facelets` et `--seed` ; par défaut, mélange aléatoire.
fn initial_cube() -> Result<(NCube, String), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |names: &[&str]| {
        args.iter()
            .position(|a| names.contains(&a.as_str()))
            .and_then(|i| args.get(i + 1).cloned())
    };
    if let Some(f) = get(&["-f", "--facelets"]) {
        let cube = NCube::from_letters(&f).map_err(|e| e.to_string())?;
        return Ok((cube, "état saisi".into()));
    }
    let scramble = match get(&["-s", "--scramble"]) {
        Some(s) => parse_moves(&s).map_err(|e| e.to_string())?,
        None => {
            let mut rng = match get(&["--seed"]) {
                Some(s) => Rng::new(s.parse().map_err(|_| format!("graine invalide : {s}"))?),
                None => Rng::from_time(),
            };
            random_scramble(&mut rng, 25)
        }
    };
    Ok((NCube::from_cubie(&CubieCube::from_moves(&scramble)), format_moves(&scramble)))
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut app = match initial_cube().and_then(|(cube, text)| Player::new(cube, text)) {
        Ok(app) => app,
        Err(e) => {
            eprintln!("erreur : {e}");
            return;
        }
    };

    loop {
        if is_key_pressed(KeyCode::M) {
            let scramble = random_scramble(&mut Rng::from_time(), 25);
            let start = NCube::from_cubie(&CubieCube::from_moves(&scramble));
            if let Ok(new_app) = Player::new(start, format_moves(&scramble)) {
                app = new_app.with_camera_of(&app);
            }
        }
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        app.update(get_frame_time());
        app.draw();
        next_frame().await
    }
}

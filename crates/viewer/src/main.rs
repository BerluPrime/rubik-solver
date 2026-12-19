//! Visualiseur 3D : peindre un cube N×N, le manipuler, et animer sa résolution étape par étape.

mod anim;
mod play;
mod pick;
mod player;
mod render;
mod setup;
mod shell;
mod ui;

use cube::{format_nmoves, parse_nmoves, random_nscramble, NCube, Rng, MAX_SIZE, MIN_SIZE};
use macroquad::prelude::*;

use shell::{Mode, Shell};

fn window_conf() -> Conf {
    Conf {
        window_title: "Rubik's Cube Solver 3D".to_owned(),
        window_width: 1280,
        window_height: 800,
        sample_count: 4,
        ..Default::default()
    }
}

/// Ce que le visualiseur affiche au démarrage.
pub struct Launch {
    pub cube: NCube,
    pub mode: Mode,
    pub label: String,
}

/// Lit `--size`, `--facelets`, `--scramble` et `--seed`.
///
/// `--size N` seul : cube résolu en Setup. Sinon le cube est mélangé (ou saisi) et
/// s'ouvre en Résolution pour un 3×3, en Manipulation pour les autres tailles.
fn parse_launch(args: &[String], time_seed: u64) -> Result<Launch, String> {
    let get = |names: &[&str]| {
        args.iter()
            .position(|a| names.contains(&a.as_str()))
            .and_then(|i| args.get(i + 1).cloned())
    };
    let size_error = || format!("taille entre {MIN_SIZE} et {MAX_SIZE}");
    let size = match get(&["--size"]) {
        Some(s) => {
            let n: usize = s.parse().map_err(|_| size_error())?;
            if !(MIN_SIZE..=MAX_SIZE).contains(&n) {
                return Err(size_error());
            }
            Some(n)
        }
        None => None,
    };
    let n = size.unwrap_or(3);
    let mode_for = |n: usize| if n == 3 { Mode::Solve } else { Mode::Play };

    if let Some(f) = get(&["-f", "--facelets"]) {
        let cube = NCube::from_letters(&f).map_err(|e| e.to_string())?;
        cube.validate().map_err(|e| e.to_string())?;
        return Ok(Launch { mode: mode_for(cube.n()), cube, label: "état saisi".into() });
    }
    let seed = get(&["--seed"]);
    let scramble = match get(&["-s", "--scramble"]) {
        Some(s) => parse_nmoves(n, &s).map_err(|e| e.to_string())?,
        None if size.is_some() && seed.is_none() => {
            return Ok(Launch { cube: NCube::solved(n), mode: Mode::Setup, label: String::new() });
        }
        None => {
            let seed = match seed {
                Some(s) => s.parse().map_err(|_| format!("graine invalide : {s}"))?,
                None => time_seed,
            };
            random_nscramble(&mut Rng::new(seed), n)
        }
    };
    let mut cube = NCube::solved(n);
    cube.apply_all(&scramble);
    Ok(Launch { cube, mode: mode_for(n), label: format_nmoves(n, &scramble) })
}

#[macroquad::main(window_conf)]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let time_seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    let launch = match parse_launch(&args, time_seed) {
        Ok(launch) => launch,
        Err(e) => {
            eprintln!("erreur : {e}");
            return;
        }
    };
    let mut shell = Shell::new(launch.cube, launch.mode, launch.label);

    loop {
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        shell.update(get_frame_time());
        shell.draw();
        next_frame().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cube::{format_moves, random_scramble, Face, NMove};

    fn launch(args: &[&str]) -> Result<Launch, String> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        parse_launch(&args, 42)
    }

    #[test]
    fn launch_default_is_3x3_solve() {
        let l = launch(&[]).unwrap();
        assert_eq!(l.cube.n(), 3);
        assert_eq!(l.mode, Mode::Solve);
        assert!(!l.cube.is_solved());
    }

    #[test]
    fn launch_size_alone_is_setup() {
        let l = launch(&["--size", "5"]).unwrap();
        assert_eq!(l.cube, NCube::solved(5));
        assert_eq!(l.mode, Mode::Setup);
    }

    #[test]
    fn launch_size_out_of_range() {
        assert!(launch(&["--size", "9"]).is_err());
        assert!(launch(&["--size", "1"]).is_err());
        assert!(launch(&["--size", "abc"]).is_err());
    }

    #[test]
    fn launch_facelets_infers_size() {
        let letters = NCube::solved(2).to_letters();
        let l = launch(&["-f", &letters]).unwrap();
        assert_eq!(l.cube.n(), 2);
        assert_eq!(l.mode, Mode::Play);
    }

    #[test]
    fn launch_rejects_invalid_facelets() {
        let bad = format!("R{}", &NCube::solved(3).to_letters()[1..]);
        assert!(launch(&["-f", &bad]).is_err());
    }

    #[test]
    fn launch_scramble_with_size() {
        let l = launch(&["-s", "R U", "--size", "4"]).unwrap();
        let mut expected = NCube::solved(4);
        expected.apply_all(&[NMove::face_turn(Face::R, 1), NMove::face_turn(Face::U, 1)]);
        assert_eq!(l.cube, expected);
        assert_eq!(l.mode, Mode::Play);
    }

    #[test]
    fn launch_seed_unchanged() {
        let l = launch(&["--seed", "7"]).unwrap();
        assert_eq!(l.label, format_moves(&random_scramble(&mut Rng::new(7), 25)));
        assert_eq!(l.mode, Mode::Solve);
    }

    #[test]
    fn launch_seed_with_size() {
        let l = launch(&["--seed", "7", "--size", "6"]).unwrap();
        assert_eq!(l.cube.n(), 6);
        assert_eq!(l.mode, Mode::Play);
        assert!(!l.cube.is_solved());
    }
}

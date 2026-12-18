//! `rubik` : mélange (ou lit) un cube, le résout et affiche chaque étape.

use std::process::ExitCode;

use cube::facelet::{from_facelets, parse_facelets, to_facelets};
use cube::{format_moves, parse_moves, random_scramble, solve, CubieCube, Facelets, Rng};

const HELP: &str = "\
rubik — solveur de Rubik's Cube, méthode couche par couche

USAGE :
    rubik [OPTIONS]

OPTIONS :
    -s, --scramble \"<coups>\"   mélange à appliquer (notation Singmaster, ex. \"R U R' U'\")
    -f, --facelets <54 lettres>  état du cube, faces dans l'ordre U R F D L B
                                 (lettre = face dont le centre a cette couleur)
        --seed <n>               graine du mélange aléatoire
    -n, --nets                   afficher le patron du cube après chaque étape
        --plain                  pas de couleurs ANSI (lettres à la place)
    -h, --help                   afficher cette aide

Sans -s ni -f, un mélange aléatoire de 25 coups est généré.
Couleurs : U jaune, R orange, F vert, D blanc, L rouge, B bleu.
";

struct Options {
    scramble: Option<String>,
    facelets: Option<String>,
    seed: Option<u64>,
    nets: bool,
    plain: bool,
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options { scramble: None, facelets: None, seed: None, nets: false, plain: false };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} attend une valeur"));
        match arg.as_str() {
            "-s" | "--scramble" => opts.scramble = Some(value(&arg)?),
            "-f" | "--facelets" => opts.facelets = Some(value(&arg)?),
            "--seed" => {
                let v = value(&arg)?;
                opts.seed = Some(v.parse().map_err(|_| format!("graine invalide : {v}"))?);
            }
            "-n" | "--nets" => opts.nets = true,
            "--plain" => opts.plain = true,
            "-h" | "--help" => {
                print!("{HELP}");
                std::process::exit(0);
            }
            other => return Err(format!("option inconnue : {other} (voir --help)")),
        }
    }
    Ok(opts)
}

fn sticker(c: cube::Color, plain: bool) -> String {
    if plain {
        format!("{} ", c.letter())
    } else {
        let (r, g, b) = c.rgb();
        format!("\x1b[38;2;{r};{g};{b}m██\x1b[0m")
    }
}

/// Affiche le patron (dépliage en croix) du cube.
fn print_net(f: &Facelets, plain: bool) {
    let row = |face: usize, r: usize| -> String {
        (0..3).map(|c| sticker(f[face * 9 + r * 3 + c], plain)).collect::<Vec<_>>().join("")
    };
    let pad = "       ";
    for r in 0..3 {
        println!("    {pad}{}", row(0, r));
    }
    for r in 0..3 {
        // L F R B
        println!("    {} {} {} {}", row(4, r), row(2, r), row(1, r), row(5, r));
    }
    for r in 0..3 {
        println!("    {pad}{}", row(3, r));
    }
}

fn run() -> Result<(), String> {
    let opts = parse_args()?;

    let start: CubieCube = if let Some(f) = &opts.facelets {
        let facelets = parse_facelets(f).map_err(|e| e.to_string())?;
        from_facelets(&facelets).map_err(|e| e.to_string())?
    } else {
        let scramble = match &opts.scramble {
            Some(s) => parse_moves(s).map_err(|e| e.to_string())?,
            None => {
                let mut rng = opts.seed.map(Rng::new).unwrap_or_else(Rng::from_time);
                random_scramble(&mut rng, 25)
            }
        };
        println!("Mélange ({} coups) : {}", scramble.len(), format_moves(&scramble));
        CubieCube::from_moves(&scramble)
    };

    println!();
    print_net(&to_facelets(&start), opts.plain);

    let solution = solve(&start).map_err(|e| e.to_string())?;
    let mut cube = start;

    for (i, stage) in solution.stages.iter().enumerate() {
        println!();
        println!(
            "\x1b[1mÉtape {}/{} — {}\x1b[0m  ({} coups)",
            i + 1,
            solution.stages.len(),
            stage.name,
            stage.move_count()
        );
        println!("  {}", stage.goal);
        if stage.steps.is_empty() {
            println!("  · déjà fait");
        }
        for step in &stage.steps {
            println!("  · {:<36} {}", step.label, step.algorithm);
            if !step.moves.is_empty() {
                println!("      → {}", format_moves(&step.moves));
            }
        }
        cube.apply_moves(&stage.moves());
        if opts.nets {
            print_net(&to_facelets(&cube), opts.plain);
        }
    }

    println!();
    println!("Solution complète ({} coups) :", solution.move_count());
    println!("{}", format_moves(&solution.moves()));
    println!("{}", if cube.is_solved() { "✔ Cube résolu" } else { "✘ Échec" });
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erreur : {e}");
            ExitCode::FAILURE
        }
    }
}

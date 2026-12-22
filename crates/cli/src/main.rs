//! `rubik` : mélange (ou lit) un cube N×N (2 à 7), le résout et affiche chaque étape.

use std::fmt::Write as _;
use std::process::ExitCode;

use cube::{
    format_nmoves, nsolve, parse_nmoves, random_nscramble, NCube, NSolution, Rng, MAX_SIZE,
    MIN_SIZE,
};

const HELP: &str = "\
rubik — solveur de Rubik's Cube N×N (2 à 7), méthode couche par couche / réduction

USAGE :
    rubik [OPTIONS]

OPTIONS :
        --size <n>               taille du cube, de 2 à 7 (défaut : 3)
    -s, --scramble \"<coups>\"   mélange à appliquer (notation Singmaster étendue,
                                 ex. \"R U R' U'\", \"2R\", \"Rw2\", \"3Fw'\", \"x\")
    -f, --facelets <6·N² lettres>  état du cube, faces dans l'ordre U R F D L B
                                 (lettre = face dont le centre a cette couleur ; N est déduit)
        --seed <n>               graine du mélange aléatoire
    -n, --nets                   afficher le patron du cube après chaque étape
        --plain                  pas de couleurs ANSI (lettres à la place)
    -h, --help                   afficher cette aide

Sans -s ni -f, un mélange aléatoire est généré (25 coups pour un 3×3).
Couleurs : U jaune, R orange, F vert, D blanc, L rouge, B bleu.
";

#[derive(Debug)]
struct Options {
    size: usize,
    size_given: bool,
    scramble: Option<String>,
    facelets: Option<String>,
    seed: Option<u64>,
    nets: bool,
    plain: bool,
    help: bool,
}

fn parse_args_from(args: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        size: 3,
        size_given: false,
        scramble: None,
        facelets: None,
        seed: None,
        nets: false,
        plain: false,
        help: false,
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().cloned().ok_or(format!("{name} attend une valeur"));
        match arg.as_str() {
            "--size" => {
                let v = value(arg)?;
                let n: usize = v.parse().map_err(|_| format!("taille invalide : {v}"))?;
                if !(MIN_SIZE..=MAX_SIZE).contains(&n) {
                    return Err(format!("taille {n} hors de {MIN_SIZE}…{MAX_SIZE}"));
                }
                opts.size = n;
                opts.size_given = true;
            }
            "-s" | "--scramble" => opts.scramble = Some(value(arg)?),
            "-f" | "--facelets" => opts.facelets = Some(value(arg)?),
            "--seed" => {
                let v = value(arg)?;
                opts.seed = Some(v.parse().map_err(|_| format!("graine invalide : {v}"))?);
            }
            "-n" | "--nets" => opts.nets = true,
            "--plain" => opts.plain = true,
            "-h" | "--help" => opts.help = true,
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

/// Le patron (dépliage en croix) du cube : chaque face sur N lignes.
fn net_n(cube: &NCube, plain: bool) -> String {
    let n = cube.n();
    let f = cube.facelets();
    let row = |face: usize, r: usize| -> String {
        (0..n).map(|c| sticker(f[face * n * n + r * n + c], plain)).collect::<Vec<_>>().join("")
    };
    let pad = " ".repeat(2 * n + 1);
    let mut out = String::new();
    for r in 0..n {
        let _ = writeln!(out, "    {pad}{}", row(0, r));
    }
    for r in 0..n {
        // L F R B
        let _ = writeln!(out, "    {} {} {} {}", row(4, r), row(2, r), row(1, r), row(5, r));
    }
    for r in 0..n {
        let _ = writeln!(out, "    {pad}{}", row(3, r));
    }
    out
}

fn print_net_n(cube: &NCube, plain: bool) {
    print!("{}", net_n(cube, plain));
}

/// Cube de départ, et la ligne de mélange à afficher s'il y en a une.
fn start_cube(opts: &Options) -> Result<(NCube, Option<String>), String> {
    if let Some(f) = &opts.facelets {
        let cube = NCube::from_letters(f).map_err(|e| e.to_string())?;
        if opts.size_given && cube.n() != opts.size {
            let m = cube.n();
            return Err(format!("--size {} ne correspond pas aux facettes (cube {m}×{m})", opts.size));
        }
        return Ok((cube, None));
    }
    let n = opts.size;
    let scramble = match &opts.scramble {
        Some(s) => parse_nmoves(n, s).map_err(|e| e.to_string())?,
        None => {
            let mut rng = opts.seed.map(Rng::new).unwrap_or_else(Rng::from_time);
            random_nscramble(&mut rng, n)
        }
    };
    let mut cube = NCube::solved(n);
    cube.apply_all(&scramble);
    let line = format!("Mélange ({} coups) : {}", scramble.len(), format_nmoves(n, &scramble));
    Ok((cube, Some(line)))
}

/// Le déroulé de la solution : étapes, sous-étapes, solution complète, verdict.
fn render_solution(start: &NCube, solution: &NSolution, plain: bool, nets: bool) -> String {
    let n = start.n();
    let mut out = String::new();
    let mut cube = start.clone();
    for (i, stage) in solution.stages.iter().enumerate() {
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "\x1b[1mÉtape {}/{} — {}\x1b[0m  ({} coups)",
            i + 1,
            solution.stages.len(),
            stage.name,
            stage.move_count()
        );
        let _ = writeln!(out, "  {}", stage.goal);
        if stage.steps.is_empty() {
            let _ = writeln!(out, "  · déjà fait");
        }
        for step in &stage.steps {
            let _ = writeln!(out, "  · {:<36} {}", step.label, step.algorithm);
            if !step.moves.is_empty() {
                let _ = writeln!(out, "      → {}", format_nmoves(n, &step.moves));
            }
        }
        cube.apply_all(&stage.moves());
        if nets {
            out.push_str(&net_n(&cube, plain));
        }
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "Solution complète ({} coups) :", solution.move_count());
    let _ = writeln!(out, "{}", format_nmoves(n, &solution.moves()));
    let _ = writeln!(out, "{}", if cube.is_solved() { "✔ Cube résolu" } else { "✘ Échec" });
    out
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = parse_args_from(&args)?;
    if opts.help {
        print!("{HELP}");
        return Ok(());
    }

    let (start, line) = start_cube(&opts)?;
    if let Some(line) = line {
        println!("{line}");
    }
    println!();
    print_net_n(&start, opts.plain);

    let solution = nsolve(&start).map_err(|e| e.to_string())?;
    print!("{}", render_solution(&start, &solution, opts.plain, opts.nets));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn cli_size_and_seed() {
        let o = parse_args_from(&args(&["--size", "5", "--seed", "3"])).unwrap();
        assert_eq!(o.size, 5);
        assert_eq!(o.seed, Some(3));
    }

    #[test]
    fn cli_rejects_bad_size() {
        assert!(parse_args_from(&args(&["--size", "8"])).is_err());
        assert!(parse_args_from(&args(&["--size", "1"])).is_err());
        assert!(parse_args_from(&args(&["--size", "x"])).is_err());
    }

    #[test]
    fn cli_facelets_any_size() {
        let letters = NCube::solved(4).to_letters();
        assert_eq!(letters.len(), 96);
        let o = parse_args_from(&args(&["-f", &letters])).unwrap();
        assert_eq!(start_cube(&o).unwrap().0.n(), 4);
    }

    #[test]
    fn net_has_n_rows_per_face() {
        let net = net_n(&NCube::solved(5), true);
        assert_eq!(net.lines().filter(|l| !l.trim().is_empty()).count(), 15);
    }

    #[test]
    fn render_solves_2x2() {
        let o = parse_args_from(&args(&["--size", "2", "--seed", "1"])).unwrap();
        let (cube, _) = start_cube(&o).unwrap();
        let sol = cube::nsolve(&cube).unwrap();
        let out = render_solution(&cube, &sol, true, false);
        assert!(out.contains("Cube résolu"));
    }
}

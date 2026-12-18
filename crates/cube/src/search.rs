//! Recherche en profondeur itérative (IDDFS) sur un alphabet d'algorithmes.
//!
//! Au lieu de chercher parmi les 18 mouvements de base, chaque étape de la méthode
//! débutant fournit ses propres « macros » (algorithmes connus + tours de U).
//! La solution trouvée s'exprime donc avec les algorithmes qu'un humain apprend.

use crate::cubie::CubieCube;
use crate::moves::{format_moves, parse_moves, Face, Move};

pub struct Macro {
    pub moves: Vec<Move>,
    pub name: String,
    /// Effet précalculé : appliquer la macro coûte une seule composition.
    effect: CubieCube,
    /// Simple tour de la face U (ajustement, « AUF »).
    is_auf: bool,
}

impl Macro {
    pub fn new(moves: Vec<Move>) -> Macro {
        let is_auf = moves.len() == 1 && moves[0].face == Face::U;
        Macro {
            name: format_moves(&moves),
            effect: CubieCube::from_moves(&moves),
            moves,
            is_auf,
        }
    }

    pub fn parse(alg: &str) -> Macro {
        Macro::new(parse_moves(alg).expect("algorithme interne invalide"))
    }

    /// Le même algorithme vu depuis une autre face (`times` rotations y).
    pub fn rotated(alg: &str, times: usize) -> Macro {
        let moves = parse_moves(alg).expect("algorithme interne invalide");
        Macro::new(moves.into_iter().map(|m| m.rotate_y(times)).collect())
    }

    pub fn auf() -> Vec<Macro> {
        vec![Macro::parse("U"), Macro::parse("U'"), Macro::parse("U2")]
    }
}

pub struct MacroSet {
    pub macros: Vec<Macro>,
    /// `cancels[a][b]` : jouer b juste après a ne sert à rien.
    cancels: Vec<Vec<bool>>,
}

impl MacroSet {
    pub fn new(macros: Vec<Macro>) -> MacroSet {
        let cancels = macros
            .iter()
            .map(|a| {
                macros
                    .iter()
                    .map(|b| (a.is_auf && b.is_auf) || a.effect.multiply(&b.effect).is_solved())
                    .collect()
            })
            .collect();
        MacroSet { macros, cancels }
    }

    /// Plus courte suite de macros (en nombre de macros) qui atteint `goal`.
    pub fn search(
        &self,
        start: &CubieCube,
        max_depth: usize,
        goal: &dyn Fn(&CubieCube) -> bool,
    ) -> Option<Vec<usize>> {
        let mut path = Vec::new();
        (0..=max_depth).find_map(|depth| {
            path.clear();
            self.dfs(start, depth, goal, &mut path).then(|| path.clone())
        })
    }

    fn dfs(
        &self,
        cube: &CubieCube,
        depth: usize,
        goal: &dyn Fn(&CubieCube) -> bool,
        path: &mut Vec<usize>,
    ) -> bool {
        if depth == 0 {
            return goal(cube);
        }
        for (i, m) in self.macros.iter().enumerate() {
            if let Some(&last) = path.last() {
                if self.cancels[last][i] {
                    continue;
                }
            }
            path.push(i);
            if self.dfs(&cube.multiply(&m.effect), depth - 1, goal, path) {
                return true;
            }
            path.pop();
        }
        false
    }
}

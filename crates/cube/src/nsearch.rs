//! Recherche en profondeur itérative (IDDFS) sur un alphabet de « macros » N×N.
//!
//! Même principe que `search.rs` pour le 3×3, mais l'état n'est que la couleur des
//! facettes *suivies* : appliquer une macro revient à permuter ce petit tableau.

use crate::facelet::Color;
use crate::ncube::{move_perm, NCube};
use crate::nmove::{format_nmoves, simplify_n, NMove};

/// Une suite de coups traitée comme un seul pas de recherche.
pub struct NMacro {
    pub name: String,
    pub moves: Vec<NMove>,
    /// Permutation complète : la facette `i` arrive en `perm[i]`.
    perm: Vec<u16>,
}

impl NMacro {
    pub fn new(n: usize, moves: Vec<NMove>, name: impl Into<String>) -> NMacro {
        let mut perm: Vec<u16> = (0..6 * n * n).map(|i| i as u16).collect();
        for &m in &moves {
            let step = move_perm(n, m);
            for p in perm.iter_mut() {
                *p = step[*p as usize];
            }
        }
        NMacro { name: name.into(), moves, perm }
    }

    /// Macro nommée d'après sa notation.
    pub fn from_moves(n: usize, moves: Vec<NMove>) -> NMacro {
        let name = format_nmoves(n, &moves);
        NMacro::new(n, moves, name)
    }
}

/// Facettes dont la couleur est suivie par la recherche.
pub struct Tracker {
    watched: Vec<u16>,
}

impl Tracker {
    pub fn new(watched: Vec<usize>) -> Tracker {
        Tracker { watched: watched.into_iter().map(|i| i as u16).collect() }
    }

    pub fn watched(&self) -> &[u16] {
        &self.watched
    }

    /// Index de la facette `facelet` dans le tableau d'état, si elle est suivie.
    pub fn index_of(&self, facelet: usize) -> Option<usize> {
        self.watched.iter().position(|&w| w as usize == facelet)
    }
}

pub struct NMacroSet {
    pub macros: Vec<NMacro>,
    watched: Vec<u16>,
    /// `src[m][k]` : index suivi d'où vient la couleur qui arrive en `watched[k]`.
    src: Vec<Vec<u16>>,
    /// `cancels[a][b]` : jouer b juste après a ne change rien aux facettes suivies.
    cancels: Vec<Vec<bool>>,
}

impl NMacroSet {
    /// Panique si les facettes suivies ne sont pas stables par toutes les macros.
    pub fn new(n: usize, macros: Vec<NMacro>, tracker: &Tracker) -> NMacroSet {
        let total = 6 * n * n;
        let mut index = vec![u16::MAX; total];
        for (k, &w) in tracker.watched.iter().enumerate() {
            index[w as usize] = k as u16;
        }
        let src: Vec<Vec<u16>> = macros
            .iter()
            .map(|m| {
                let mut inv = vec![0u16; total];
                for (i, &p) in m.perm.iter().enumerate() {
                    inv[p as usize] = i as u16;
                }
                tracker
                    .watched
                    .iter()
                    .map(|&w| {
                        let s = index[inv[w as usize] as usize];
                        assert!(
                            s != u16::MAX,
                            "facettes suivies non stables par la macro {}",
                            m.name
                        );
                        s
                    })
                    .collect()
            })
            .collect();
        let cancels = src
            .iter()
            .map(|a| {
                src.iter()
                    .map(|b| (0..a.len()).all(|k| a[b[k] as usize] as usize == k))
                    .collect()
            })
            .collect();
        NMacroSet { macros, watched: tracker.watched.clone(), src, cancels }
    }

    /// Plus courte suite de macros (en nombre de macros) qui atteint `goal`.
    /// `goal` reçoit les couleurs aux positions suivies (`state[k]` = position `watched[k]`).
    pub fn search(
        &self,
        start: &NCube,
        max_depth: usize,
        goal: &dyn Fn(&[Color]) -> bool,
    ) -> Option<Vec<usize>> {
        let first: Vec<Color> = self.watched.iter().map(|&w| start.get(w as usize)).collect();
        // Un tampon d'état par profondeur : aucune allocation dans la boucle.
        let mut states: Vec<Vec<Color>> = vec![first; max_depth + 1];
        let mut path = Vec::with_capacity(max_depth);
        (0..=max_depth).find_map(|depth| {
            path.clear();
            self.dfs(&mut states, 0, depth, goal, &mut path).then(|| path.clone())
        })
    }

    fn dfs(
        &self,
        states: &mut [Vec<Color>],
        level: usize,
        remaining: usize,
        goal: &dyn Fn(&[Color]) -> bool,
        path: &mut Vec<usize>,
    ) -> bool {
        if remaining == 0 {
            return goal(&states[level]);
        }
        for (i, src) in self.src.iter().enumerate() {
            if let Some(&last) = path.last() {
                if self.cancels[last][i] {
                    continue;
                }
            }
            let (head, tail) = states.split_at_mut(level + 1);
            let (cur, next) = (&head[level], &mut tail[0]);
            for (slot, &s) in next.iter_mut().zip(src) {
                *slot = cur[s as usize];
            }
            path.push(i);
            if self.dfs(states, level + 1, remaining - 1, goal, path) {
                return true;
            }
            path.pop();
        }
        false
    }

    /// Applique le chemin au cube ; renvoie les coups simplifiés et les noms joints.
    pub fn apply_path(&self, cube: &mut NCube, path: &[usize]) -> (Vec<NMove>, String) {
        let mut all = Vec::new();
        for &i in path {
            all.extend_from_slice(&self.macros[i].moves);
        }
        cube.apply_all(&all);
        let name = if path.is_empty() {
            "déjà en place".to_string()
        } else {
            path.iter().map(|&i| self.macros[i].name.as_str()).collect::<Vec<_>>().join(" · ")
        };
        (simplify_n(&all), name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::Face;
    use crate::ncube::facelet_count;

    /// Toutes les facettes de centre d'un cube 4×4 (les 4 du milieu de chaque face).
    fn centers(n: usize) -> Vec<usize> {
        (0..facelet_count(n))
            .filter(|&i| {
                let (r, c) = ((i % (n * n)) / n, i % n);
                (1..n - 1).contains(&r) && (1..n - 1).contains(&c)
            })
            .collect()
    }

    fn setup() -> (NMacroSet, Tracker, NCube) {
        let n = 4;
        let tracker = Tracker::new(centers(n));
        let mk = |m: NMove| NMacro::from_moves(n, vec![m]);
        let r2 = |t| NMove::slice(Face::R, 2, t);
        let macros = vec![
            mk(r2(1)),
            mk(r2(3)),
            mk(r2(2)),
            mk(NMove::face_turn(Face::U, 1)),
            mk(NMove::face_turn(Face::U, 3)),
        ];
        let set = NMacroSet::new(n, macros, &tracker);
        let mut cube = NCube::solved(n);
        cube.apply(r2(1));
        (set, tracker, cube)
    }

    fn goal_for(tracker: &Tracker) -> impl Fn(&[Color]) -> bool {
        let n = 4;
        let expect: Vec<Color> =
            tracker.watched().iter().map(|&w| Color::ALL[w as usize / (n * n)]).collect();
        move |state: &[Color]| state == &expect[..]
    }

    #[test]
    fn search_undoes_a_slice() {
        let (set, tracker, cube) = setup();
        let goal = goal_for(&tracker);
        let path = set.search(&cube, 2, &goal).unwrap();
        assert_eq!(path, vec![1]);
        let mut c = cube.clone();
        let (moves, name) = set.apply_path(&mut c, &path);
        assert_eq!(moves, vec![NMove::slice(Face::R, 2, 3)]);
        assert_eq!(name, "2R'");
        assert!(c.is_solved());
    }

    #[test]
    fn search_respects_depth() {
        let (set, tracker, cube) = setup();
        let goal = goal_for(&tracker);
        assert_eq!(set.search(&cube, 0, &goal), None);
    }

    #[test]
    fn search_already_solved() {
        let (set, tracker, _) = setup();
        let goal = goal_for(&tracker);
        let mut c = NCube::solved(4);
        let path = set.search(&c, 2, &goal).unwrap();
        assert!(path.is_empty());
        assert_eq!(set.apply_path(&mut c, &path), (vec![], "déjà en place".to_string()));
    }

    #[test]
    #[should_panic]
    fn tracker_must_be_stable() {
        let n = 4;
        let tracker = Tracker::new(vec![centers(n)[1]]); // face U, colonne de la couche 2R
        let m = NMacro::from_moves(n, vec![NMove::slice(Face::R, 2, 1)]);
        NMacroSet::new(n, vec![m], &tracker);
    }
}

//! Modèle de Rubik's Cube 3x3x3 et solveur « méthode débutant » (couche par couche).
//!
//! - [`CubieCube`] : représentation par pièces (permutation + orientation des coins et arêtes).
//! - [`facelet`] : représentation par autocollants (54 facettes) et conversions.
//! - [`geometry`] : position 3D de chaque facette, utilisée par le visualiseur.
//! - [`solver`] : résolution en 7 étapes nommées, chacune découpée en sous-étapes.

pub mod cubie;
pub mod facelet;
pub mod geometry;
pub mod moves;
pub mod n2x2;
// Consommé par les étapes centres, arêtes et parités (à venir) : d'ici là, non utilisé.
#[allow(dead_code)]
mod nalgs;
// Consommé par `nsolve` pour N ≥ 4 (à venir) : d'ici là, seulement par ses tests.
#[allow(dead_code)]
mod ncenters;
pub mod ncube;
// Consommé par `nsolve` pour N ≥ 4 (à venir) : d'ici là, seulement par ses tests.
#[allow(dead_code)]
mod nedges;
pub mod nmove;
pub mod nsearch;
pub mod nsolve;
pub mod nvalidate;
pub mod scramble;
mod search;
pub mod solver;

pub use cubie::{CubeError, CubieCube};
pub use facelet::{Color, Facelets};
pub use moves::{format_moves, parse_moves, Face, Move, ParseMoveError};
pub use ncube::{move_perm, NCube, NCubeError, MAX_SIZE, MIN_SIZE};
pub use nmove::{format_nmoves, parse_nmoves, random_nscramble, simplify_n, NMove, ParseNMoveError};
pub use nsolve::{nsolve, NSolution, NStage, NStep};
pub use scramble::{random_scramble, Rng};
pub use solver::{solve, Solution, SolveError, Stage, Step};

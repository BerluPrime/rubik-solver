//! File d'attente de mouvements animés, pour la manipulation libre du cube.
//!
//! Les coups demandés plus vite que l'animation s'empilent et sont joués à la suite :
//! l'état final est toujours exactement la séquence demandée.

use std::collections::VecDeque;

use cube::{NCube, NMove};

use crate::render::Turn;

pub struct Animator {
    /// Quarts de tour par seconde.
    pub speed: f32,
    queue: VecDeque<NMove>,
    current: Option<Turn>,
}

impl Animator {
    pub fn new() -> Animator {
        Animator { speed: 2.5, queue: VecDeque::new(), current: None }
    }

    pub fn push(&mut self, m: NMove) {
        self.queue.push_back(m);
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn busy(&self) -> bool {
        self.current.is_some() || !self.queue.is_empty()
    }

    pub fn update(&mut self, dt: f32, cube: &mut NCube) {
        if self.current.is_none() {
            self.current = self.queue.pop_front().map(|mv| Turn { mv, t: 0.0 });
        }
        if let Some(turn) = &mut self.current {
            let duration = if turn.mv.turns == 2 { 1.6 } else { 1.0 };
            // Accélère quand des coups attendent, pour ne pas prendre de retard.
            let hurry = 1.0 + self.queue.len() as f32;
            turn.t += dt * self.speed * hurry / duration;
            if turn.t >= 1.0 {
                cube.apply(turn.mv);
                self.current = None;
            }
        }
    }

    /// Termine tout de suite le coup en cours et ceux en attente.
    pub fn finish_all(&mut self, cube: &mut NCube) {
        if let Some(turn) = self.current.take() {
            cube.apply(turn.mv);
        }
        while let Some(m) = self.queue.pop_front() {
            cube.apply(m);
        }
    }

    pub fn turn(&self) -> Option<&Turn> {
        self.current.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cube::Face;

    fn moves() -> [NMove; 3] {
        [NMove::face_turn(Face::R, 1), NMove::face_turn(Face::U, 2), NMove::slice(Face::R, 2, 3)]
    }

    fn expected() -> NCube {
        let mut c = NCube::solved(4);
        c.apply_all(&moves());
        c
    }

    #[test]
    fn animator_queue_applies_all() {
        let mut a = Animator::new();
        let mut c = NCube::solved(4);
        for m in moves() {
            a.push(m);
        }
        assert!(a.busy());
        let mut frames = 0;
        while a.busy() {
            a.update(0.5, &mut c);
            frames += 1;
            assert!(frames < 100, "l'animation ne se termine pas");
        }
        assert_eq!(c, expected());
    }

    #[test]
    fn finish_all_mid_turn() {
        let mut a = Animator::new();
        let mut c = NCube::solved(4);
        for m in moves() {
            a.push(m);
        }
        a.update(0.1, &mut c);
        assert!(a.turn().is_some());
        a.finish_all(&mut c);
        assert!(!a.busy());
        assert!(a.turn().is_none());
        assert_eq!(c, expected());
    }
}

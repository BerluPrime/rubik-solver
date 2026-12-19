//! Souris → cube : rayon depuis la caméra, facette visée, direction d'un glissement.
//!
//! Fonctions pures (aucun appel à la fenêtre), pour pouvoir les tester.

use cube::geometry::IVec3;
use cube::ncube::{facelet_count, facelet_geometry_n};
use macroquad::prelude::*;

use crate::render::{to_vec3, unit, world_scale, STICKER_LIFT};

/// Déplacement minimal (pixels) pour qu'un appui devienne un glissement.
pub const DRAG_PX: f32 = 12.0;

/// Rayon (origine, direction unitaire) passant par le point `ndc` de l'écran
/// (coordonnées normalisées, de -1 à 1, y vers le haut).
pub fn mouse_ray(view_proj: Mat4, ndc: Vec2) -> (Vec3, Vec3) {
    let inv = view_proj.inverse();
    let near = inv.project_point3(vec3(ndc.x, ndc.y, -1.0));
    let far = inv.project_point3(vec3(ndc.x, ndc.y, 1.0));
    (near, (far - near).normalize())
}

/// Position à l'écran (pixels, y vers le bas) d'un point du monde.
pub fn project(view_proj: Mat4, world: Vec3, screen: Vec2) -> Vec2 {
    let ndc = view_proj.project_point3(world);
    vec2((ndc.x + 1.0) * 0.5 * screen.x, (1.0 - ndc.y) * 0.5 * screen.y)
}

/// Centre d'une facette dans le monde (sur l'autocollant).
pub fn facelet_center(n: usize, i: usize) -> Vec3 {
    let (p, nrm) = facelet_geometry_n(n, i);
    let s = world_scale(n);
    to_vec3(p) * s + to_vec3(nrm) * STICKER_LIFT * 2.0 * s
}

/// La facette visible la plus proche touchée par le rayon.
pub fn pick_facelet(n: usize, origin: Vec3, dir: Vec3) -> Option<usize> {
    let half = world_scale(n); // demi-pas d'une pièce
    let mut best: Option<(f32, usize)> = None;
    for i in 0..facelet_count(n) {
        let normal = facelet_geometry_n(n, i).1;
        let nv = to_vec3(normal);
        let denom = dir.dot(nv);
        if denom >= 0.0 {
            continue; // facette vue de dos
        }
        let center = facelet_center(n, i);
        let t = (center - origin).dot(nv) / denom;
        if t <= 0.0 || best.is_some_and(|(bt, _)| bt <= t) {
            continue;
        }
        let d = origin + dir * t - center;
        let axis = normal.iter().position(|&v| v != 0).unwrap();
        let inside = |k: usize| d.dot(unit((axis + k) % 3)).abs() <= half;
        if inside(1) && inside(2) {
            best = Some((t, i));
        }
    }
    best.map(|(_, i)| i)
}

/// Les 4 directions unitaires dans le plan d'une facette de normale `normal`.
pub fn in_plane_axes(normal: IVec3) -> [IVec3; 4] {
    let axis = normal.iter().position(|&v| v != 0).unwrap();
    let e = |k: usize, sign: i32| {
        let mut v = [0; 3];
        v[(axis + k) % 3] = sign;
        v
    };
    [e(1, 1), e(1, -1), e(2, 1), e(2, -1)]
}

/// Parmi des directions et leur image à l'écran, celle qui suit le mieux le geste.
pub fn choose_axis(candidates: &[(IVec3, Vec2)], drag: Vec2) -> IVec3 {
    let drag = drag.normalize_or_zero();
    candidates
        .iter()
        .max_by(|a, b| a.1.normalize_or_zero().dot(drag).total_cmp(&b.1.normalize_or_zero().dot(drag)))
        .map(|c| c.0)
        .expect("aucune direction candidate")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_hits_front_center() {
        assert_eq!(pick_facelet(3, vec3(0., 0., 10.), vec3(0., 0., -1.)), Some(22));
    }

    #[test]
    fn ray_hits_4x4_sticker() {
        assert_eq!(pick_facelet(4, vec3(0.375, 0.375, 10.), vec3(0., 0., -1.)), Some(38));
    }

    #[test]
    fn ray_from_top() {
        assert_eq!(pick_facelet(3, vec3(0., 10., 0.), vec3(0., -1., 0.)), Some(4));
    }

    #[test]
    fn ray_misses() {
        assert_eq!(pick_facelet(3, vec3(5., 5., 10.), vec3(0., 0., -1.)), None);
    }

    #[test]
    fn unproject_roundtrip() {
        let vp = Mat4::perspective_rh_gl(45f32.to_radians(), 1.6, 0.1, 100.0)
            * Mat4::look_at_rh(vec3(3., 4., 8.), Vec3::ZERO, Vec3::Y);
        let screen = vec2(1280., 800.);
        let p = vec3(0.3, -0.2, 0.5);
        let px = project(vp, p, screen);
        let ndc = vec2(2. * px.x / screen.x - 1., 1. - 2. * px.y / screen.y);
        let (o, d) = mouse_ray(vp, ndc);
        let to_p = p - o;
        assert!((to_p - d * to_p.dot(d)).length() < 1e-3);
        assert!((d.length() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn plane_axes_are_perpendicular() {
        let axes = in_plane_axes([0, 0, 1]);
        assert!(axes.contains(&[1, 0, 0]) && axes.contains(&[-1, 0, 0]));
        assert!(axes.contains(&[0, 1, 0]) && axes.contains(&[0, -1, 0]));
    }

    #[test]
    fn choose_axis_picks_best() {
        let c = [
            ([1, 0, 0], vec2(100., 0.)),
            ([-1, 0, 0], vec2(-100., 0.)),
            ([0, 1, 0], vec2(0., -100.)),
            ([0, -1, 0], vec2(0., 100.)),
        ];
        assert_eq!(choose_axis(&c, vec2(5., -40.)), [0, 1, 0]);
        assert_eq!(choose_axis(&c, vec2(-30., 10.)), [-1, 0, 0]);
    }
}

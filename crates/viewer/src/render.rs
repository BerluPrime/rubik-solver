//! Dessin du cube N×N en 3D : pièces de surface noires + autocollants colorés.
//!
//! Le rendu ne garde aucun état : les couleurs viennent du `NCube` courant et la
//! position de chaque autocollant de `cube::ncube` (coordonnées doublées). Le cube est
//! mis à l'échelle pour garder la même taille à l'écran quelle que soit N. Pendant une
//! animation, les couches qui tournent sont dessinées avec une rotation partielle.

use std::f32::consts::FRAC_PI_2;

use cube::geometry::{face_normal, IVec3};
use cube::ncube::{facelet_count, facelet_geometry_n, in_layers};
use cube::{NCube, NMove};
use macroquad::models::draw_affine_parallelogram;
use macroquad::prelude::*;

const BODY_COLOR: Color = Color::new(0.06, 0.06, 0.07, 1.0);
// Proportions d'une pièce dont le pas est 1 (multipliées par `2 · world_scale(n)`).
pub const BODY_HALF: f32 = 0.49;
pub const STICKER_HALF: f32 = 0.42;
pub const STICKER_LIFT: f32 = 0.502;

/// Facteur coordonnées doublées → monde : un 3×3 garde sa taille d'origine.
pub fn world_scale(n: usize) -> f32 {
    1.5 / n as f32
}

#[derive(Clone, Copy)]
pub struct Orbit {
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
}

impl Default for Orbit {
    fn default() -> Self {
        Orbit { yaw: 0.65, pitch: 0.5, dist: 9.5 }
    }
}

impl Orbit {
    pub fn camera(&self) -> Camera3D {
        let p = vec3(
            self.dist * self.pitch.cos() * self.yaw.sin(),
            self.dist * self.pitch.sin(),
            self.dist * self.pitch.cos() * self.yaw.cos(),
        );
        Camera3D {
            position: p,
            target: vec3(0.0, 0.0, 0.0),
            up: vec3(0.0, 1.0, 0.0),
            z_near: 0.1,
            z_far: 100.0,
            ..Default::default()
        }
    }
}

/// Mouvement en cours d'animation, `t` dans [0, 1].
pub struct Turn {
    pub mv: NMove,
    pub t: f32,
}

pub fn unit(axis: usize) -> Vec3 {
    let mut v = Vec3::ZERO;
    v[axis] = 1.0;
    v
}

pub fn to_vec3(v: IVec3) -> Vec3 {
    vec3(v[0] as f32, v[1] as f32, v[2] as f32)
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Éclairage très simple : une lumière directionnelle fixe.
fn shade(color: Color, normal: Vec3) -> Color {
    let light = vec3(0.35, 1.0, 0.6).normalize();
    let k = 0.62 + 0.38 * normal.dot(light).max(0.0);
    Color::new(color.r * k, color.g * k, color.b * k, color.a)
}

/// Un carré sur la face `normal` d'une pièce centrée en `center`, tourné par `q`.
fn draw_square(center: Vec3, normal: IVec3, lift: f32, half: f32, q: Quat, color: Color) {
    let axis = normal.iter().position(|&v| v != 0).unwrap();
    let n = to_vec3(normal);
    let e1 = unit((axis + 1) % 3);
    let e2 = unit((axis + 2) % 3);
    let offset = center + n * lift - (e1 + e2) * half;
    draw_affine_parallelogram(
        q * offset,
        q * (e1 * 2.0 * half),
        q * (e2 * 2.0 * half),
        None,
        shade(color, q * n),
    );
}

pub fn draw_rubik(cube: &NCube, turn: Option<&Turn>) {
    let n = cube.n();
    let scale = world_scale(n);
    let u = 2.0 * scale;
    let world = |p: IVec3| to_vec3(p) * scale;

    let rotation = turn.map(|turn| {
        let normal = face_normal(turn.mv.face);
        let axis = normal.iter().position(|&v| v != 0).unwrap();
        let quarters = match turn.mv.turns {
            1 => 1.0,
            2 => 2.0,
            _ => -1.0,
        };
        let angle = -(normal[axis] as f32) * quarters * FRAC_PI_2 * smoothstep(turn.t);
        (turn.mv, Quat::from_axis_angle(unit(axis), angle))
    });
    let rot_for = |p: IVec3| match rotation {
        Some((mv, q)) if in_layers(n, mv, p) => q,
        _ => Quat::IDENTITY,
    };

    // Corps noirs des pièces de surface
    let m = n as i32 - 1;
    let normals: [IVec3; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
    let coords: Vec<i32> = (0..n as i32).map(|k| 2 * k - m).collect();
    for &x in &coords {
        for &y in &coords {
            for &z in &coords {
                if x.abs() != m && y.abs() != m && z.abs() != m {
                    continue;
                }
                let p = [x, y, z];
                let q = rot_for(p);
                for nrm in normals {
                    draw_square(world(p), nrm, BODY_HALF * u, BODY_HALF * u, q, BODY_COLOR);
                }
            }
        }
    }

    // Autocollants
    for i in 0..facelet_count(n) {
        let (p, nrm) = facelet_geometry_n(n, i);
        let (r, g, b) = cube.get(i).rgb();
        let color = Color::from_rgba(r, g, b, 255);
        draw_square(world(p), nrm, STICKER_LIFT * u, STICKER_HALF * u, rot_for(p), color);
    }
}

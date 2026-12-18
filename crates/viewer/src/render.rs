//! Dessin du cube en 3D : 26 pièces noires + 54 autocollants colorés.
//!
//! Le rendu ne garde aucun état : les couleurs viennent du `CubieCube` courant et
//! la position de chaque autocollant de `cube::geometry`. Pendant une animation,
//! la couche qui tourne est simplement dessinée avec une rotation partielle.

use std::f32::consts::FRAC_PI_2;

use cube::facelet::to_facelets;
use cube::geometry::{face_rotation, facelet_geometry, IVec3};
use cube::{CubieCube, Move};
use macroquad::models::draw_affine_parallelogram;
use macroquad::prelude::*;

const BODY_COLOR: Color = Color::new(0.06, 0.06, 0.07, 1.0);
const BODY_HALF: f32 = 0.49;
const STICKER_HALF: f32 = 0.42;
const STICKER_LIFT: f32 = 0.502;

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
    pub mv: Move,
    pub t: f32,
}

fn unit(axis: usize) -> Vec3 {
    let mut v = Vec3::ZERO;
    v[axis] = 1.0;
    v
}

fn to_vec3(v: IVec3) -> Vec3 {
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

pub fn draw_rubik(cube: &CubieCube, turn: Option<&Turn>) {
    let colors = to_facelets(cube);

    let rotation = turn.map(|turn| {
        let (axis, layer, sign) = face_rotation(turn.mv.face);
        let quarters = match turn.mv.turns {
            1 => 1.0,
            2 => 2.0,
            _ => -1.0,
        };
        let angle = sign as f32 * quarters * FRAC_PI_2 * smoothstep(turn.t);
        (axis, layer, Quat::from_axis_angle(unit(axis), angle))
    });
    let rot_for = |p: IVec3| match rotation {
        Some((axis, layer, q)) if p[axis] == layer => q,
        _ => Quat::IDENTITY,
    };

    // Corps noirs des 26 pièces visibles
    let normals: [IVec3; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                if x == 0 && y == 0 && z == 0 {
                    continue;
                }
                let p = [x, y, z];
                let q = rot_for(p);
                for n in normals {
                    draw_square(to_vec3(p), n, BODY_HALF, BODY_HALF, q, BODY_COLOR);
                }
            }
        }
    }

    // Autocollants
    for (i, col) in colors.iter().enumerate() {
        let (p, n) = facelet_geometry(i);
        let (r, g, b) = col.rgb();
        let color = Color::from_rgba(r, g, b, 255);
        draw_square(to_vec3(p), n, STICKER_LIFT, STICKER_HALF, rot_for(p), color);
    }
}

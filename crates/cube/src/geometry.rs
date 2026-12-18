//! Géométrie 3D du cube, partagée avec le visualiseur.
//!
//! Repère : x vers la droite (R), y vers le haut (U), z vers l'avant (F).
//! Les pièces sont centrées sur des coordonnées entières dans {-1, 0, 1}.

use crate::moves::Face;

pub type IVec3 = [i32; 3];

/// Normale sortante d'une face.
pub fn face_normal(face: Face) -> IVec3 {
    match face {
        Face::U => [0, 1, 0],
        Face::R => [1, 0, 0],
        Face::F => [0, 0, 1],
        Face::D => [0, -1, 0],
        Face::L => [-1, 0, 0],
        Face::B => [0, 0, -1],
    }
}

/// Rotation d'un quart de tour horaire de `face` : (axe, couche, signe de l'angle).
///
/// Le signe est celui de l'angle autour de l'axe positif (règle de la main droite) :
/// tourner U dans le sens horaire vu du dessus, c'est tourner de -90° autour de +y.
pub fn face_rotation(face: Face) -> (usize, i32, i32) {
    let n = face_normal(face);
    let axis = n.iter().position(|&v| v != 0).unwrap();
    let layer = n[axis];
    (axis, layer, -layer)
}

/// Position de la pièce et normale de l'autocollant pour la facette `i` (0..54).
pub fn facelet_geometry(i: usize) -> (IVec3, IVec3) {
    let r = ((i % 9) / 3) as i32;
    let c = (i % 3) as i32;
    match i / 9 {
        0 => ([c - 1, 1, r - 1], [0, 1, 0]),
        1 => ([1, 1 - r, 1 - c], [1, 0, 0]),
        2 => ([c - 1, 1 - r, 1], [0, 0, 1]),
        3 => ([c - 1, -1, 1 - r], [0, -1, 0]),
        4 => ([-1, 1 - r, c - 1], [-1, 0, 0]),
        5 => ([1 - c, 1 - r, -1], [0, 0, -1]),
        _ => panic!("facette hors limites : {i}"),
    }
}

/// Rotation de 90° autour d'un axe ; `sign` = +1 (sens trigonométrique) ou -1.
pub fn rotate90(v: IVec3, axis: usize, sign: i32) -> IVec3 {
    let [x, y, z] = v;
    match (axis, sign > 0) {
        (0, true) => [x, -z, y],
        (0, false) => [x, z, -y],
        (1, true) => [z, y, -x],
        (1, false) => [-z, y, x],
        (2, true) => [-y, x, z],
        (2, false) => [y, -x, z],
        _ => panic!("axe invalide"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cubie::CubieCube;
    use crate::facelet::to_facelets;
    use crate::moves::{parse_moves, Move};

    fn find_facelet(pos: IVec3, normal: IVec3) -> usize {
        (0..54).find(|&j| facelet_geometry(j) == (pos, normal)).unwrap()
    }

    /// Vérifie que les tables de mouvements (cubie.rs) et la rotation géométrique
    /// (utilisée par le rendu 3D) décrivent exactement le même mouvement.
    #[test]
    fn geometry_matches_move_tables() {
        let base = CubieCube::from_moves(&parse_moves("R U2 F' L D B2 R' U F2 D' L2").unwrap());
        let before = to_facelets(&base);
        for face in Face::ALL {
            let after = to_facelets(&base.with_move(Move::new(face, 1)));
            let (axis, layer, sign) = face_rotation(face);
            for i in 0..54 {
                let (p, n) = facelet_geometry(i);
                if p[axis] == layer {
                    let j = find_facelet(rotate90(p, axis, sign), rotate90(n, axis, sign));
                    assert_eq!(after[j], before[i], "face {face:?}, facette {i} -> {j}");
                } else {
                    assert_eq!(after[i], before[i], "face {face:?}, facette {i} immobile");
                }
            }
        }
    }

    #[test]
    fn every_facelet_has_unique_geometry() {
        for i in 0..54 {
            let (p, n) = facelet_geometry(i);
            assert_eq!(find_facelet(p, n), i);
        }
    }
}

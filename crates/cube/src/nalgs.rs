//! Algorithmes standards des grands cubes (centres, arêtes, parités).
//!
//! Chaque algorithme est écrit en notation N×N dans un gabarit, la couche voulue est
//! substituée, puis le texte est lu par [`parse_nmoves`]. Les tests vérifient l'effet de
//! chacun sur un cube résolu, facette par facette (couleurs, pas identité des pièces ;
//! permutation exacte pour le commutateur de centres).

use crate::moves::Face;
use crate::nmove::{parse_nmoves, NMove};

/// Lit un algorithme écrit pour un cube `n`×`n` ; une erreur est un bogue du gabarit.
fn alg(n: usize, text: &str) -> Vec<NMove> {
    parse_nmoves(n, text).unwrap_or_else(|e| panic!("algorithme « {text} » illisible (n = {n}) : {e}"))
}

/// Parité OLL (N pair ≥ 4) : retourne l'arête UF entière (toutes ses ailes).
///
/// Forme de Chris Hardwick `r2 B2 U2 l U2 r' U2 r U2 F2 r F2 l' B2 r2`, avec `r` / `l` =
/// les tranches intérieures `2-{h}Rw` / `2-{h}Lw` (h = N/2 ; `2R` / `2L` sur le 4×4).
/// Seuls des centres de U s'échangent en plus (même couleur, invisible).
pub(crate) fn oll_parity(n: usize) -> Vec<NMove> {
    debug_assert!(n >= 4 && n % 2 == 0, "parité OLL : cube pair ≥ 4 (n = {n})");
    let h = n / 2;
    hardwick_parity(n, &format!("2-{h}Rw"), &format!("2-{h}Lw"))
}

/// `r2 B2 U2 l U2 r' U2 r U2 F2 r F2 l' B2 r2` : échange (donc retourne, en couleurs) les
/// ailes de UF déplacées par `r` avec leurs symétriques.
fn hardwick_parity(n: usize, r: &str, l: &str) -> Vec<NMove> {
    alg(n, &format!("{r}2 B2 U2 {l} U2 {r}' U2 {r} U2 F2 {r} F2 {l}' B2 {r}2"))
}

/// Parité PLL (N pair ≥ 4) : échange les arêtes UF et UB entières.
///
/// Forme standard `r2 U2 r2 Uw2 r2 u2`, avec `r` = `2-{h}Rw`, `Uw` = `{h}Uw` et `u` =
/// `2-{h}Uw` (h = N/2 ; sur le 4×4 : `2R2 U2 2R2 Uw2 2R2 2U2`). Le dernier coup est une
/// tranche intérieure : avec `Uw2`, la couche U garderait un demi-tour de trop. Seuls des
/// centres de même couleur s'échangent en plus.
pub(crate) fn pll_parity(n: usize) -> Vec<NMove> {
    debug_assert!(n >= 4 && n % 2 == 0, "parité PLL : cube pair ≥ 4 (n = {n})");
    let h = n / 2;
    let (r, uw, u) = (format!("2-{h}Rw"), format!("{h}Uw"), format!("2-{h}Uw"));
    alg(n, &format!("{r}2 U2 {r}2 {uw}2 {r}2 {u}2"))
}

/// Retournement de stockage `R U R' F R' F' R` (couches extérieures seules).
pub(crate) fn edge_flip() -> Vec<NMove> {
    alg(3, "R U R' F R' F' R")
}

/// Algorithme des deux dernières arêtes (N ≥ 4) : `Dw R F' U R' F Dw'`, avec `Dw` =
/// `{h}Dw` (couches 1 à h = N/2 côté D : `Dw` sur 4×4/5×5, `3Dw` sur 6×6/7×7). Son
/// effet est vérifié en situation par l'étape des arêtes.
#[cfg(test)]
pub(crate) fn l2e(n: usize) -> Vec<NMove> {
    debug_assert!(n >= 4, "deux dernières arêtes : n ≥ 4 (n = {n})");
    let d = format!("{}Dw", n / 2);
    alg(n, &format!("{d} R F' U R' F {d}'"))
}

/// Variante de [`l2e`] dont la tranche `Dw` couvre les couches `outer..=inner` côté D
/// (`outer` = 1 : tranche large ; `outer` ≥ 2 : tranche intérieure). `l2e_layers(n, 1, n / 2)`
/// est exactement [`l2e`].
pub(crate) fn l2e_layers(n: usize, outer: usize, inner: usize) -> Vec<NMove> {
    debug_assert!(n >= 4 && 1 <= outer && outer <= inner && inner < n, "couches {outer}..={inner} (n = {n})");
    let d = NMove::new(Face::D, outer as u8, inner as u8, 1);
    let mut out = vec![d];
    out.extend(alg(n, "R F' U R' F"));
    out.push(d.inverse());
    out
}

/// Parité des arêtes (N impair ≥ 5) : échange les deux ailes de l'orbite `k` de UF (celles
/// des couches `k` depuis L et depuis R, 2 ≤ k ≤ (N-1)/2), ce qui les montre retournées.
///
/// Même forme que [`oll_parity`] avec `r` = `kR` et `l` = `kL` ; seuls des centres de U
/// s'échangent en plus (même couleur).
#[cfg(test)]
pub(crate) fn edge_parity_odd(n: usize, k: usize) -> Vec<NMove> {
    debug_assert!(n >= 5 && n % 2 == 1, "parité des arêtes : cube impair ≥ 5 (n = {n})");
    debug_assert!((2..=(n - 1) / 2).contains(&k), "orbite {k} hors de 2..={}", (n - 1) / 2);
    wing_swap(n, k)
}

/// Échange les deux ailes de l'orbite `k` de UF (celles des couches `k` depuis L et depuis R,
/// 2 ≤ k, 2k ≤ N), toute taille N ≥ 4 : même algorithme que [`edge_parity_odd`], dont c'est la
/// version sans restriction de parité de N.
pub(crate) fn wing_swap(n: usize, k: usize) -> Vec<NMove> {
    debug_assert!(n >= 4 && (2..=n / 2).contains(&k), "orbite {k} hors de 2..={} (n = {n})", n / 2);
    hardwick_parity(n, &format!("{k}R"), &format!("{k}L"))
}

/// Commutateur de centres `r U l' U' r' U l U'`, avec `r` = la tranche `kR` (couche `k`
/// depuis R) et `l` = la tranche `lL` (couche `l` depuis L) : cycle exact de 3 facettes de
/// centre (une de U, deux de F), rien d'autre ne bouge.
///
/// Domaine : `k`, `l` dans 2..=N-1 et `k + l ≠ N + 1` (sinon `kR` et `lL` sont la même
/// tranche et ce n'est plus un 3-cycle).
pub(crate) fn center_comm(n: usize, k: usize, l: usize) -> Vec<NMove> {
    debug_assert!(
        (2..n).contains(&k) && (2..n).contains(&l),
        "tranches intérieures : k = {k}, l = {l} (n = {n})"
    );
    debug_assert!(k + l != n + 1, "kR et lL sont la même tranche (n = {n}, k = {k}, l = {l})");
    let (r, l) = (format!("{k}R"), format!("{l}L"));
    alg(n, &format!("{r} U {l}' U' {r}' U {l} U'"))
}

/// Les six insertions de centre autour de la tranche `kR` : `kR U kR'`, `kR U' kR'`,
/// `kR U2 kR'`, `kR' U kR`, `kR' U' kR`, `kR' U2 kR`, dans cet ordre.
pub(crate) fn center_inserts(n: usize, k: usize) -> Vec<Vec<NMove>> {
    debug_assert!((2..n).contains(&k), "tranche intérieure : k = {k} (n = {n})");
    let mut out = Vec::new();
    for (s, inv) in [("", "'"), ("'", "")] {
        for u in ["", "'", "2"] {
            out.push(alg(n, &format!("{k}R{s} U{u} {k}R{inv}")));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ncube::{move_perm, wing_facelets_n, NCube};

    /// Index de l'arête UF et de l'arête UB dans `EDGE_FACELET`.
    const UF: usize = 1;
    const UB: usize = 3;

    /// Positions dont la couleur diffère entre deux cubes.
    fn changed_facelets(before: &NCube, after: &NCube) -> Vec<usize> {
        (0..before.facelets().len()).filter(|&i| before.get(i) != after.get(i)).collect()
    }

    /// Cube résolu après l'algorithme.
    fn applied(n: usize, alg: &[NMove]) -> NCube {
        let mut cube = NCube::solved(n);
        cube.apply_all(alg);
        cube
    }

    /// Ailes (paires de facettes) d'une arête, du côté négatif au côté positif de son axe.
    fn wings(n: usize, edge: usize) -> Vec<[usize; 2]> {
        wing_facelets_n(n).into_iter().filter(|&(e, _)| e == edge).map(|(_, p)| p).collect()
    }

    /// Permutation totale d'une séquence : `perm[i]` est l'index d'arrivée de la facette `i`.
    fn net_perm(n: usize, alg: &[NMove]) -> Vec<usize> {
        let mut perm: Vec<usize> = (0..6 * n * n).collect();
        for &m in alg {
            let p = move_perm(n, m);
            perm = perm.iter().map(|&i| p[i] as usize).collect();
        }
        perm
    }

    /// La facette `i` est-elle un centre (ni bord ni coin de sa face) ?
    fn is_center(n: usize, i: usize) -> bool {
        let k = i % (n * n);
        let (r, c) = (k / n, k % n);
        (1..n - 1).contains(&r) && (1..n - 1).contains(&c)
    }

    /// Vérifie que `after` est le cube résolu dont on a échangé les couleurs des paires
    /// `swaps`, et que les positions changées sont exactement celles attendues.
    fn assert_effect(name: &str, n: usize, after: &NCube, swaps: &[(usize, usize)]) {
        let solved = NCube::solved(n);
        let mut expected = solved.clone();
        for &(a, b) in swaps {
            expected.set(a, solved.get(b));
            expected.set(b, solved.get(a));
        }
        let got = changed_facelets(&solved, after);
        let want = changed_facelets(&solved, &expected);
        assert_eq!(got, want, "{name} (n = {n}) : facettes changées");
        assert_eq!(after, &expected, "{name} (n = {n}) : couleurs");
    }

    #[test]
    fn oll_parity_flips_only_uf() {
        for n in [4, 6] {
            let swaps: Vec<_> = wings(n, UF).iter().map(|&[u, f]| (u, f)).collect();
            assert_effect("parité OLL", n, &applied(n, &oll_parity(n)), &swaps);
        }
    }

    #[test]
    fn pll_parity_swaps_only_uf_ub() {
        for n in [4, 6] {
            // Les facettes U gardent leur couleur : seules les facettes F de UF et B de UB
            // échangent leurs couleurs.
            let swaps: Vec<_> =
                wings(n, UF).iter().zip(wings(n, UB)).map(|(&[_, f], [_, b])| (f, b)).collect();
            assert_effect("parité PLL", n, &applied(n, &pll_parity(n)), &swaps);
        }
    }

    #[test]
    fn edge_flip_keeps_centers() {
        let alg = edge_flip();
        assert!(alg.iter().all(|m| m.outer == 1 && m.inner == 1), "couches extérieures seules");
        for n in 4..=7 {
            // Permutation totale : chaque centre reste un centre de la même face.
            let perm = net_perm(n, &alg);
            for i in (0..6 * n * n).filter(|&i| is_center(n, i)) {
                assert!(
                    is_center(n, perm[i]) && perm[i] / (n * n) == i / (n * n),
                    "n = {n} : le centre {i} part en {}",
                    perm[i]
                );
            }
            let after = applied(n, &alg);
            assert!(changed_facelets(&NCube::solved(n), &after).iter().all(|&i| !is_center(n, i)));
        }
    }

    #[test]
    fn edge_parity_swaps_one_orbit() {
        for n in [5, 7] {
            for k in 2..=(n - 1) / 2 {
                let uf = wings(n, UF);
                // Aile à la couche k depuis L (indice k-2) et depuis R (indice n-1-k).
                let swaps: Vec<_> = [uf[k - 2], uf[n - 1 - k]].iter().map(|&[u, f]| (u, f)).collect();
                let name = format!("parité des arêtes, orbite {k}");
                assert_effect(&name, n, &applied(n, &edge_parity_odd(n, k)), &swaps);
            }
        }
    }

    #[test]
    fn wing_swap_swaps_one_orbit_any_size() {
        for n in 4..=7 {
            for k in 2..=n / 2 {
                let uf = wings(n, UF);
                // Aile à la couche k depuis L (indice k-2) et depuis R (indice n-1-k).
                let swaps: Vec<_> = [uf[k - 2], uf[n - 1 - k]].iter().map(|&[u, f]| (u, f)).collect();
                let name = format!("échange d'ailes, orbite {k}");
                assert_effect(&name, n, &applied(n, &wing_swap(n, k)), &swaps);
            }
        }
    }

    #[test]
    fn center_comm_is_3_cycle() {
        for n in 4..=7 {
            for k in 2..n {
                for l in (2..n).filter(|&l| k + l != n + 1) {
                    let perm = net_perm(n, &center_comm(n, k, l));
                    // Une permutation qui ne déplace que 3 facettes est un 3-cycle.
                    let moved: Vec<usize> = (0..perm.len()).filter(|&i| perm[i] != i).collect();
                    assert_eq!(moved.len(), 3, "n = {n}, k = {k}, l = {l} : {moved:?}");
                    assert!(moved.iter().all(|&i| is_center(n, i)), "n = {n}, k = {k}, l = {l}");
                    let faces: Vec<usize> = moved.iter().map(|&i| i / (n * n)).collect();
                    assert_eq!(faces, [0, 2, 2], "un centre de U, deux de F (n = {n}, k = {k}, l = {l})");
                    // En couleurs : seules ces facettes peuvent changer.
                    let after = applied(n, &center_comm(n, k, l));
                    let changed = changed_facelets(&NCube::solved(n), &after);
                    assert!(changed.iter().all(|i| moved.contains(i)), "n = {n}, k = {k}, l = {l}");
                }
            }
        }
    }

    #[test]
    fn center_inserts_are_six_conjugates() {
        for n in 4..=7 {
            for k in 2..n {
                let inserts = center_inserts(n, k);
                assert_eq!(inserts.len(), 6);
                for alg in &inserts {
                    assert_eq!(alg.len(), 3);
                    assert_eq!(alg[2], alg[0].inverse(), "conjugué par la tranche");
                }
            }
        }
    }

    #[test]
    fn l2e_layers_generalises_l2e() {
        for n in 4..=7 {
            assert_eq!(l2e_layers(n, 1, n / 2), l2e(n), "n = {n}");
            for (a, b) in [(1, 1), (2, 2), (2, n - 1), (1, n - 1)] {
                let alg = l2e_layers(n, a, b);
                assert_eq!(alg.len(), 7);
                assert_eq!(alg[6], alg[0].inverse());
                // Les centres reviennent : la tranche est défaite et le milieu n'a que des tours de face.
                let perm = net_perm(n, &alg);
                for i in (0..6 * n * n).filter(|&i| is_center(n, i)) {
                    assert!(
                        perm[i] / (n * n) == i / (n * n) && is_center(n, perm[i]),
                        "n = {n}, couches {a}..{b} : le centre {i} part en {}",
                        perm[i]
                    );
                }
            }
        }
    }

    #[test]
    fn l2e_parses() {
        for n in 4..=7 {
            assert_eq!(l2e(n).len(), 7, "n = {n}");
        }
    }
}


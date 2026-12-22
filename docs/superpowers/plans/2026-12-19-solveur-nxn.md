# Solveur N×N par réduction — plan de réalisation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal :** résoudre étape par étape tout cube de 2×2 à 7×7 avec la méthode par réduction et des algorithmes standards nommés, dans la bibliothèque, le visualiseur et la CLI.

**Architecture :** `nsolve(&NCube) -> Result<NSolution, SolveError>` dans la crate `cube`. Un moteur de recherche IDDFS sur N×N (`nsearch.rs`) travaille sur des permutations de facettes précalculées et ne suit que les facettes utiles à l'étape. Les étapes sont : centres (`ncenters.rs`), arêtes (`nedges.rs`), puis phase 3×3 par le solveur existant (`solver.rs`), auquel on ajoute un crochet de parité. Le 2×2 est dans `n2x2.rs`. Les algorithmes standards sont dans `nalgs.rs`, chacun testé par son effet.

**Tech Stack :** Rust 2021, workspace existant ; `cube` sans dépendance ; viewer macroquad 0.4 (thread `std::thread` pour le calcul).

**Spec :** [docs/superpowers/specs/2026-12-19-solveur-nxn-design.md](../specs/2026-12-19-solveur-nxn-design.md)

## Global Constraints

- Tailles 2 à 7 (`MIN_SIZE`, `MAX_SIZE`). Cube tenu **blanc en bas (D), jaune en haut (U), vert devant (F)**, schéma standard (rouge L, orange R, bleu B).
- **3×3 inchangé** : `nsolve` sur un 3×3 orienté donne exactement les coups et étapes de `solve` (avec l'étape 0 en tête si une rotation est nécessaire).
- Chaque sous-étape nomme ses algorithmes (champ `algorithm`, comme le 3×3). Aucun algorithme non standard.
- Tout algorithme de `nalgs.rs` a un test d'effet. Si l'effet attendu n'est pas obtenu, on essaie les variantes listées dans la tâche. Si aucune ne marche, on s'arrête et on demande (« plan cassé »).
- `nsolve` ne panique jamais sur une entrée : erreurs `SolveError::Impossible(String)` (cube peint impossible) ou `SolveError::Internal(String)`.
- Budget : 7×7 résolu en ≤ 5 s en `--release`.
- Textes en français, accents dans la bibliothèque (le visualiseur les retire via `ascii()`).
- Branche `feature/solveur-nxn` ; `cargo test --workspace` vert à chaque commit. En profil test (opt-level 1), les tests 6×6 et 7×7 restent courts (≤ 10 mélanges).

## Review Focus

1. **Cube pair peint de façon impossible** (coin inexistant, aile orpheline, schéma miroir) → `SolveError::Impossible` avec un message clair, jamais `Internal` ni boucle. → tâche 2 (`impossible_pieces_detected`).
2. **Parité OLL et PLL simultanées** sur 4×4 et 6×6 : les deux sous-étapes apparaissent, au bon endroit, et le cube finit résolu. → tâche 7 (`both_parities_4x4`, `both_parities_6x6`).
3. **Cube déjà réduit ou déjà résolu** (aucun centre ni arête à faire) : étapes à 0 coup, pas d'erreur. → tâche 7 (`solved_cubes_need_no_moves`).
4. **Calcul long dans le visualiseur** : `Entrée` répétée pendant un calcul ne lance pas deux calculs. Tab pendant le calcul l'abandonne proprement. → tâche 8 (`pending_solve_is_single`).
5. **Sous-étape de plusieurs centaines de coups** : le bandeau montre le coup courant, quel que soit son rang. → tâche 8 (`move_window_contains_cursor`).

---

### Task 1 : Permutations précalculées et recherche N×N

**Files :**
- Modify : `crates/cube/src/ncube.rs` (cache de permutations, `apply` via le cache)
- Create : `crates/cube/src/nsearch.rs`
- Modify : `crates/cube/src/lib.rs`
- Ajouter au premier commit la spec et ce plan

**Interfaces :**
- Produces :
  - `pub fn move_perm(n: usize, m: NMove) -> &'static [u16]` : `perm[i]` = index d'arrivée de la facette `i`. Cache `OnceLock<Mutex<HashMap<(usize, NMove), &'static [u16]>>>` (fuite volontaire via `Box::leak`, nombre de mouvements borné).
  - `NCube::apply` utilise `move_perm` (résultat identique à l'actuel).
  - `nsearch.rs` :
    - `pub struct NMacro { pub name: String, pub moves: Vec<NMove>, perm: Vec<u16> }` avec `NMacro::new(n, moves: Vec<NMove>, name: impl Into<String>)` ; le nom par défaut est `format_nmoves(n, &moves)`.
    - `pub struct Tracker { watched: Vec<u16> }` : facettes suivies. `Tracker::new(watched: Vec<usize>)`.
    - `pub struct NMacroSet { pub macros: Vec<NMacro>, .. }` avec `NMacroSet::new(n, macros, tracker: &Tracker)`. Pour chaque macro, la restriction de sa permutation aux facettes suivies est précalculée. Les paires de macros qui s'annulent sur les facettes suivies sont marquées.
    - `pub fn search(&self, start: &NCube, max_depth: usize, goal: &dyn Fn(&[Color]) -> bool) -> Option<Vec<usize>>` : IDDFS. L'état est le tableau des couleurs **aux positions suivies** (`state[k] = couleur à la position watched[k]`). Appliquer une macro revient à permuter ce tableau. `goal` reçoit ce tableau.
    - `pub fn apply_path(&self, cube: &mut NCube, path: &[usize]) -> (Vec<NMove>, String)` : applique et renvoie les coups simplifiés et les noms joints par ` · ` (« déjà en place » si vide).
  - `pub fn simplify_n(ms: &[NMove]) -> Vec<NMove>` dans `nmove.rs` : fusionne les coups consécutifs de même (face, outer, inner).

Algorithme (seul point non déterminé) : pour suivre une position `p` à travers une macro de permutation `perm` (la facette en `i` va en `perm[i]`), la couleur qui arrive en `p` vient de `inv[p]`. Il faut donc précalculer, pour chaque macro, `src[k]` = index dans `watched` de `inv[watched[k]]`. C'est valide seulement si `inv[watched[k]]` est lui-même suivi. Les facettes suivies doivent former un ensemble **stable par toutes les macros de l'ensemble** (par exemple toutes les facettes de centre d'une orbite) : `NMacroSet::new` le vérifie par `assert!`.

- [ ] **Step 1 : créer la branche** `git checkout -b feature/solveur-nxn`
- [ ] **Step 2 : écrire les tests qui échouent**

```rust
// ncube.rs
#[test] fn cached_apply_matches_geometry() {
    // n in 2..=7, quelques NMove (face, slice, wide, rotation) : NCube::apply == ancienne application géométrique
    // (garder l'ancienne implémentation sous #[cfg(test)] fn apply_geometric)
}
// nsearch.rs
#[test] fn search_undoes_a_slice() {
    // n = 4 ; cube résolu + 2R ; facettes suivies = toutes les facettes de centre ;
    // macros = {2R, 2R', 2R2, U, U'} ; goal = centres résolus ; search(.., 2, goal) == Some(chemin de longueur 1 vers 2R')
}
#[test] fn search_respects_depth() { /* même cas avec max_depth 0 -> None */ }
#[test] #[should_panic] fn tracker_must_be_stable() { /* suivre une seule facette de centre avec la macro 2R -> panique */ }
#[test] fn simplify_merges_same_layers() { /* [2R, 2R, 2R'] -> [2R] ; [R, 2R] inchangé */ }
```

- [ ] **Step 3 : lancer** `cargo test -p cube nsearch` → échec.
- [ ] **Step 4 : implémenter.**
- [ ] **Step 5 : lancer** `cargo test --workspace` → tout passe.
- [ ] **Step 6 : commit** — `git add docs crates/cube && git commit -m "cube: permutations précalculées et recherche N×N"`

---

### Task 2 : Types de solution, `nsolve` pour 3×3, vérification des pièces

**Files :**
- Create : `crates/cube/src/nsolve.rs`
- Modify : `crates/cube/src/solver.rs` (`SolveError::Impossible(String)`, Display « cube impossible : … »)
- Modify : `crates/cube/src/lib.rs` (réexports `nsolve`, `NSolution`, `NStage`, `NStep`)

**Interfaces :**
- Consumes : `solve`, `NCube::orientation_to_standard`, `to_cubie`, `validate`.
- Produces :
  - `pub struct NStep { pub label: String, pub algorithm: String, pub moves: Vec<NMove> }`, `pub struct NStage { pub name: String, pub goal: String, pub steps: Vec<NStep> }`, `pub struct NSolution { pub n: usize, pub stages: Vec<NStage> }` (+ `moves()`, `move_count()`), tous `Clone, Debug`.
  - `pub fn nsolve(cube: &NCube) -> Result<NSolution, SolveError>`. Pour N = 3 : `validate` (sinon `Impossible`), étape 0 si besoin (nom « Orienter le cube », but « Jaune en haut, vert devant », sous-étape « Rotation du cube entier »), puis les 7 étapes de `solve` converties. Pour N ≠ 3 dans cette tâche : vérification des pièces puis `Err(Internal("à venir"))`.
  - `pub fn check_pieces(cube: &NCube) -> Result<(), SolveError>` : comptes (via `validate`), puis chaque **coin** (les 3 facettes de coin) a les couleurs d'un vrai coin dans le bon sens (comparer à `CORNER_COLOR` à rotation cyclique près), puis pour N ≥ 4 chaque **aile** a 2 couleurs d'une vraie arête, et chaque arête (paire de couleurs non ordonnée) apparaît exactement N−2 fois. Messages : « le coin en {position} a des couleurs impossibles », « l'arête {couleurs} apparaît {k} fois au lieu de {N−2} ».
  - `pub(crate) fn corner_facelets_n(n) -> [[usize; 3]; 8]` et `pub(crate) fn wing_facelets_n(n) -> Vec<(usize /*arête 0..12*/, [usize; 2])>`, dans `ncube.rs`. Ils sont calculés par la géométrie : un coin = 3 facettes à la même position extrême. Une aile = 2 facettes de même position sur une arête. Ordre des arêtes et des facettes aligné sur `EDGE_FACELET` / `CORNER_FACELET` pour N = 3.
  - Déplacer `StageView/StepView` du visualiseur n'est **pas** dans cette tâche (tâche 8).

- [ ] **Step 1 : écrire les tests qui échouent**

```rust
#[test] fn nsolve_3x3_matches_solve() {
    // 60 mélanges Rng::new(2026) : moves de nsolve(NCube::from_cubie(c)) == solve(c).moves() (convertis), mêmes noms d'étapes
}
#[test] fn nsolve_3x3_rotated_adds_stage_zero() { /* solved(3)+y : stages[0].name == "Orienter le cube", 8 étapes */ }
#[test] fn nsolve_rejects_impossible_3x3() { /* arête retournée -> Err(Impossible(_)) */ }
#[test] fn corner_and_wing_tables() {
    // n = 3 : corner_facelets_n(3) == CORNER_FACELET ; ailes : 12 entrées == EDGE_FACELET
    // n = 5 : 8 coins, 36 ailes (3 par arête), toutes distinctes
}
#[test] fn impossible_pieces_detected() {
    // 4×4 : échanger les couleurs de deux facettes d'un même coin (coin peint en miroir) -> Impossible
    // 5×5 : arête blanc-vert apparaissant 4 fois et blanc-rouge 2 fois (repeindre une aile) -> Impossible
    // 2×2 : coin avec deux faces jaunes -> Impossible
}
```

- [ ] **Step 2 : lancer** `cargo test -p cube nsolve` → échec.
- [ ] **Step 3 : implémenter.**
- [ ] **Step 4 : lancer** `cargo test --workspace` → tout passe.
- [ ] **Step 5 : commit** — `git commit -am "cube: nsolve (3×3), types de solution, vérification des pièces"`

---

### Task 3 : Le 2×2

**Files :**
- Create : `crates/cube/src/n2x2.rs`
- Modify : `crates/cube/src/solver.rs` (rendre `pub(crate)` : `first_layer`, `yellow_corners_permute`, `yellow_corners_orient`, et leurs objectifs, en ajoutant un paramètre `corners_only: bool` qui ignore les arêtes dans les objectifs)
- Modify : `crates/cube/src/nsolve.rs` (N = 2)

**Interfaces :**
- Produces : `pub(crate) fn solve_2x2(cube: &NCube) -> Result<Vec<NStage>, SolveError>`.

Méthode :
1. Étape 0 : la plus courte suite (≤ 2) de `NMove::rotation(R|U|F, 2, t)` qui amène le coin blanc-bleu-rouge en DBL, blanc en bas. La sous-étape est omise si la suite est vide.
2. Lecture des coins dans un `CubieCube` (arêtes résolues, `verify` non appelé).
3. Les étapes « Première couronne », « Placement des coins jaunes » et « Orientation des coins jaunes » sont jouées avec `corners_only = true`. Leurs `Move` deviennent des `NMove::face_turn`.

Le 3-cycle `U R U' L' U R' U' L` déplace aussi des arêtes, sans importance sur un 2×2. Si la parité des coins du haut est impaire, la recherche du placement prend un `U` (il est dans l'alphabet par `rotations` + AUF : ajouter `Macro::auf()` au jeu de l'étape 6 **uniquement** quand `corners_only`).

- [ ] **Step 1 : écrire les tests qui échouent**

```rust
#[test] fn solves_random_2x2() { /* 100 mélanges random_nscramble(.., 2) : rejouer la solution -> is_solved() ; 3 ou 4 étapes */ }
#[test] fn solves_2x2_odd_corner_parity() { /* solved(2) + U : résolu */ }
#[test] fn solved_2x2_is_empty() { /* move_count() == 0 */ }
```

- [ ] **Step 2 : lancer** `cargo test -p cube 2x2` → échec.
- [ ] **Step 3 : implémenter.**
- [ ] **Step 4 : lancer** `cargo test --workspace` → tout passe, y compris les 60 mélanges 3×3 inchangés.
- [ ] **Step 5 : commit** — `git commit -am "cube: résolution du 2×2 par les étapes coins"`

---

### Task 4 : Bibliothèque d'algorithmes standards, testés par leur effet

**Files :**
- Create : `crates/cube/src/nalgs.rs`

**Interfaces :**
- Produces (toutes `pub(crate) fn …(n: usize) -> Vec<NMove>`, construites avec `parse_nmoves(n, …)` après substitution de la couche) :
  - `oll_parity(n)` (n pair ≥ 4) : `Rw U2 x Rw U2 Rw U2 Rw' U2 Lw U2 Rw' U2 Rw U2 Rw' U2 Rw'` avec `Rw`/`Lw` = `{h}Rw`/`{h}Lw`, `h = n/2`. **Effet attendu :** sur un cube résolu, toutes les ailes de l'arête UF sont retournées. Rien d'autre ne change : centres, coins, autres ailes. Variantes si l'effet n'est pas obtenu : remplacer `{h}Rw` par la tranche intérieure seule `{2}-{h}Rw` ; ou `r U2 r U2 r U2 r U2 r U2` répété comme dans la notation de Chris Hardwick (`r2 B2 U2 l U2 r' U2 r U2 F2 r F2 l' B2 r2` avec r = tranches 2…h).
  - `pll_parity(n)` (n pair ≥ 4) : `r2 U2 r2 Uw2 r2 Uw2` avec `r` = tranches intérieures `2-{h}Rw` (pour 4×4 : `2R`) et `Uw` = `{h}Uw`. **Effet attendu :** les arêtes UF et UB sont échangées en entier, rien d'autre ne change. Variante : `Rw2 U2 Rw2 Uw2 Rw2 Uw2` (avec `{h}Rw`).
  - `edge_flip()` : `R U R' F R' F' R` (retournement de stockage). **Effet testé :** il ne touche à aucun centre et ne déplace que des pièces des couches extérieures.
  - `l2e(n)` (n ≥ 4) : `Dw R F' U R' F Dw'` avec `Dw` = tranches intérieures côté D (`2-{k}Dw` selon l'orbite, ou `{h}Dw` pour 4×4). L'effet est testé dans la tâche 6, en situation.
  - `edge_parity_odd(n, k)` (n impair ≥ 5, orbite k) : `Rw U2 Rw U2 F2 Rw F2 Lw' U2 Lw U2 Rw2` avec `Rw` = la tranche `kR`. **Effet attendu :** sur un cube résolu, les deux ailes de l'orbite k de l'arête UF sont échangées entre elles. Centres et autres pièces : seuls des centres de U et F peuvent bouger, et ils doivent rester de la bonne couleur (vérifier les couleurs, pas les pièces). Variante : `kR2 B2 U2 kL U2 kR' U2 kR U2 F2 kR F2 kL' B2 kR2`.
  - `center_comm(n, k, l)` : `[kR, U lR' U']` = `kR U lR' U' kR' U lR U'`. **Effet attendu :** exactement 3 facettes de centre changent, aucune autre facette.
  - `center_inserts(n, k)` : `kR U kR'`, `kR U' kR'`, `kR U2 kR'`, `kR' U kR`, `kR' U' kR`, `kR' U2 kR`.

- [ ] **Step 1 : écrire les tests d'effet** (un test par algorithme, pour chaque n concerné, sur `NCube::solved(n)`, en comparant facette par facette). Assertions exactes :
  - `oll_parity_flips_only_uf` (n = 4, 6)
  - `pll_parity_swaps_only_uf_ub` (n = 4, 6)
  - `edge_flip_keeps_centers` (n = 4…7)
  - `edge_parity_swaps_one_orbit` (n = 5, 7, chaque orbite k)
  - `center_comm_is_3_cycle` (n = 4…7, toutes les couches k ≠ l intérieures)
- [ ] **Step 2 : lancer** `cargo test -p cube nalgs` → échec (fonctions absentes).
- [ ] **Step 3 : implémenter** la première version de chaque algorithme ; si un test d'effet échoue, essayer les variantes listées, une par une, et noter le résultat dans le journal (`Ruling`).
- [ ] **Step 4 : lancer** `cargo test --workspace` → tout passe.
- [ ] **Step 5 : commit** — `git commit -am "cube: algorithmes standards des grands cubes, testés par leur effet"`

---

### Task 5 : Les centres

**Files :**
- Create : `crates/cube/src/ncenters.rs`

**Interfaces :**
- Consumes : `NMacroSet`, `Tracker`, `center_inserts`, `center_comm`.
- Produces : `pub(crate) fn solve_centers(cube: &mut NCube) -> Result<Vec<NStage>, SolveError>`. Pour n ≥ 4, deux étapes :
  1. **« Centres blanc et jaune »** (but : « Regrouper les centres blancs en bas puis jaunes en haut »), sous-étapes « Centre blanc » et « Centre jaune ».
  2. **« 4 derniers centres »** (but : « Le blanc et le jaune passent sur les côtés (z) ; on forme vert, rouge, bleu, orange avec des insertions par tranche qui ne les touchent pas »). Sous-étapes : « Tourner le cube (z) », « Centre vert », « Centre rouge », « Centre bleu », « Centre orange », « Remettre le cube (z') ».

Méthode :
- Une **orbite** de centres = ensemble des pièces de centre échangeables (même paire {distance au bord}). Chaque orbite est résolue séparément, pièce par pièce, dans un ordre fixe (de l'intérieur vers l'extérieur de la face). Facettes suivies : toutes les facettes de centre de l'orbite (ensemble stable).
- Objectif pour une pièce : toutes les pièces déjà traitées de la face et des faces finies ont leur couleur cible, ainsi que la pièce courante.
- Alphabet pour les faces blanc et jaune : tours de face (`U D F B L R`, 1 à 3 quarts) + `center_inserts(n, k)` et leurs images sur les 4 faces latérales (préfixer d'une rotation de cube interdit : on réécrit l'algorithme sur la face voulue en renommant les faces, comme `Move::rotate_y`). Profondeur ≤ 4.
- Après `z` (blanc à gauche, jaune à droite), alphabet : tours de `U F D B` + insertions `kR U kR'`… (les tranches `kR` ne touchent ni L ni R) ; profondeur ≤ 4. Si une pièce n'est pas trouvée à cette profondeur, ajouter `center_comm` et recommencer jusqu'à 3 (objectif garanti par 3-cycle).
- Les coups `z` / `z'` sont de vraies sous-étapes (`NMove::rotation(F, n, 1)` / `3`).

- [ ] **Step 1 : écrire les tests qui échouent**

```rust
#[test] fn centers_solved_random() {
    // n = 4, 5 (20 mélanges), 6, 7 (5 mélanges) : après solve_centers, chaque face a ses (n-2)² centres
    // de la couleur standard ; rejouer les coups des étapes sur une copie donne le même état
}
#[test] fn centers_noop_when_solved() { /* solved(n) : toutes les sous-étapes ont 0 coup sauf z/z' */ }
#[test] fn centers_steps_name_algorithms() { /* chaque sous-étape non vide a un champ algorithm non vide */ }
```

- [ ] **Step 2 : lancer** `cargo test -p cube centers` → échec.
- [ ] **Step 3 : implémenter.**
- [ ] **Step 4 : lancer** `cargo test --workspace` → tout passe ; mesurer `cargo test --release -p cube centers -- --nocapture` (temps 7×7 noté au journal).
- [ ] **Step 5 : commit** — `git commit -am "cube: résolution des centres des grands cubes"`

---

### Task 6 : Appariement des arêtes et deux dernières arêtes

**Files :**
- Create : `crates/cube/src/nedges.rs`

**Interfaces :**
- Consumes : `NMacroSet`, `edge_flip`, `l2e`, `edge_parity_odd`, `wing_facelets_n`.
- Produces : `pub(crate) fn solve_edges(cube: &mut NCube) -> Result<Vec<NStage>, SolveError>` (centres supposés faits) → étapes **« Appariement des arêtes »** (sous-étapes « Arête {couleurs} » pour 10 arêtes) et **« Deux dernières arêtes »** (sous-étapes « Arêtes {a} et {b} », et pour n impair « Parité d'arête » si besoin).

Méthode (tranche – retourner – tranche) :
- Facettes suivies : toutes les ailes, plus les facettes de centre (pour vérifier qu'elles restent intactes). L'ensemble est stable par tous les mouvements.
- Une arête est **appariée** quand toutes ses ailes, à une même position d'arête, forment la même paire de couleurs dans le même sens (pour n impair, celui de l'arête du milieu).
- Pour chaque arête cible (ordre fixe des 12 arêtes du 3×3, les 10 premières), une recherche avec objectif « centres intacts, arêtes déjà appariées le restent, l'arête cible est appariée ». Alphabet : tours de `U D F B R L` (1 à 3 quarts) ; tranches `kUw`/`kDw` intérieures (couches 2…k, toutes orbites) et leurs inverses ; `edge_flip` et ses images sur les 4 faces latérales. Profondeur ≤ 5. Le motif attendu (nommé dans `algorithm`) est `tranche · retourner · tranche inverse`.
- Deux dernières : `l2e(n)` avec préparation (tours de face, ≤ 3) ; pour n impair, si une orbite reste croisée, `edge_parity_odd(n, k)` en préparation de UF.

- [ ] **Step 1 : écrire les tests qui échouent**

```rust
#[test] fn edges_paired_random() {
    // n = 4, 5 (20 mélanges), 6, 7 (5) : solve_centers puis solve_edges -> centres intacts, 12 arêtes appariées
}
#[test] fn odd_edge_parity_case() {
    // 5×5 : construire un état centres faits, 10 arêtes appariées, dernière paire avec une orbite croisée
    // (appliquer edge_parity_odd à un cube résolu, puis quelques tours de face) -> solve_edges l'apparie et
    // la sous-étape « Parité d'arête » est présente
}
```

- [ ] **Step 2 : lancer** `cargo test -p cube edges` → échec.
- [ ] **Step 3 : implémenter.**
- [ ] **Step 4 : lancer** `cargo test --workspace` → tout passe ; temps 7×7 en release noté au journal.
- [ ] **Step 5 : commit** — `git commit -am "cube: appariement des arêtes et deux dernières arêtes"`

---

### Task 7 : Phase 3×3 avec parités, `nsolve` complet

**Files :**
- Modify : `crates/cube/src/solver.rs` (point d'entrée avec crochet)
- Modify : `crates/cube/src/ncube.rs` ou `nvalidate.rs` (lecture réduite)
- Modify : `crates/cube/src/nsolve.rs`
- Modify : `crates/cube/src/facelet.rs` (`from_facelets_unchecked`)

**Interfaces :**
- Produces :
  - `pub(crate) fn from_facelets_unchecked(f: &Facelets) -> Result<CubieCube, CubeError>` : identique à `from_facelets` mais sans les contrôles d'orientation totale ni de parité. Il vérifie seulement l'existence des pièces. `from_facelets` l'appelle, puis `verify`.
  - `NCube::reduced_to_3x3(&self) -> Facelets` (coins ; pour chaque arête l'aile de l'orbite la plus proche du bord, `k = 1` ; centre = facette de centre (1,1) de la face) et `NCube::from_reduced(n, &CubieCube) -> NCube` (chaque autocollant 3×3 étendu à son bloc).
  - `pub(crate) trait ParityHook { fn oll(&mut self, c: &mut CubieCube) -> Option<NStep>; fn pll(&mut self, c: &mut CubieCube) -> Option<NStep>; }` et `pub(crate) fn solve_with_hook(c: &CubieCube, hook: &mut dyn ParityHook) -> Result<(Solution, Vec<(usize, NStep)>), SolveError>`. C'est le même code que `solve`, sauf qu'il n'appelle pas `verify` pour l'arête retournée ni pour la parité. Il appelle `hook.oll` au début de `yellow_cross` et `hook.pll` au début de `yellow_edges`. Il renvoie à part les sous-étapes de parité, avec l'indice de l'étape (dans `solution.stages`) en tête de laquelle `nsolve` les insère. `Step` (3×3) n'est pas modifié. `solve(c)` = `verify` + `solve_with_hook(c, &mut NoParity).0`.
  - `NParity { n }` implémente `ParityHook` :
    - **OLL** : si la somme des `eo` est impaire, étendre `c` en `NCube` (`from_reduced`), appliquer `oll_parity(n)`, relire avec `reduced_to_3x3`, puis `from_facelets_unchecked`, et remplacer `c`. Sous-étape « Parité OLL (une arête retournée) », algorithm = notation.
    - **PLL** : si `parity(cp) != parity(ep)`, faire de même avec `pll_parity(n)`. Sous-étape « Parité PLL (deux arêtes échangées) ».
    - Les `Move` des étapes 3×3 deviennent des `NMove::face_turn` ; les sous-étapes de parité sont déjà des `NStep`.
  - `nsolve` pour n ≥ 4 : `check_pieces`, étape 0 (n impair), centres, arêtes, phase 3×3 avec `NParity`. Pour n impair, le crochet ne déclenche jamais (`unreachable` remplacé par `Internal` s'il le fait).

- [ ] **Step 1 : écrire les tests qui échouent**

```rust
#[test] fn nsolve_all_sizes_random() {
    // n = 2, 4, 5 : 20 mélanges ; n = 6, 7 : 5 mélanges ; rejouer chaque étape -> cube résolu à la fin
}
#[test] fn oll_parity_alone_4x4() { /* solved(4) + oll_parity(4) + quelques tours de face : sous-étape « Parité OLL » en tête de « Croix jaune », résolu */ }
#[test] fn pll_parity_alone_4x4() { /* idem avec pll_parity : « Parité PLL » en tête de « Arêtes jaunes » */ }
#[test] fn both_parities_4x4() { /* oll + pll : les deux sous-étapes, résolu */ }
#[test] fn both_parities_6x6() { /* idem 6×6 */ }
#[test] fn solved_cubes_need_no_moves() { /* n = 2…7 : solved(n) -> move_count() == 0, aucune erreur */ }
#[test] fn three_by_three_unchanged() { /* reprend nsolve_3x3_matches_solve après l'ajout du crochet */ }
#[test] #[ignore] fn budget_7x7() { /* release : 5 mélanges 7×7, chacun < 5 s (Instant) */ }
```

- [ ] **Step 2 : lancer** `cargo test -p cube nsolve` → échec.
- [ ] **Step 3 : implémenter.**
- [ ] **Step 4 : lancer** `cargo test --workspace` puis `cargo test --release -p cube budget_7x7 -- --ignored` → tout passe.
- [ ] **Step 5 : commit** — `git commit -am "cube: nsolve complet, parités OLL/PLL au moment de la croix et des arêtes jaunes"`

---

### Task 8 : Visualiseur — toutes les tailles, calcul en arrière-plan

**Files :**
- Modify : `crates/viewer/src/player.rs` (utilise `NSolution` ; supprime `StageView/StepView` et le refus N ≠ 3 ; numérotation générique ; fenêtre glissante)
- Modify : `crates/viewer/src/shell.rs` (calcul dans un thread)

**Interfaces :**
- Produces :
  - `Player::new(start: NCube, label: String, solution: NSolution) -> Player` (plus d'erreur : le calcul est fait avant).
  - `pub fn move_window(len: usize, cursor: usize, max: usize) -> std::ops::Range<usize>` dans `player.rs` : fenêtre de `max` coups contenant `cursor`, centrée autant que possible.
  - Shell : `pending: Option<std::sync::mpsc::Receiver<Result<NSolution, String>>>` + `pending_start: NCube` ; `fn request_solve(&mut self, label)` : si `pending` existe déjà, ne fait rien ; sinon lance `std::thread::spawn` avec `nsolve` et affiche le message « Calcul de la solution… » (couleur ACCENT, sans durée tant que le calcul tourne). `update` sonde `try_recv` : Ok → `Player::new` + mode Solve ; Err(message) → `say`. Tab ou `M` pendant le calcul : `pending = None` (le thread finit seul, son résultat est ignoré).
  - Numérotation : l'étape « Orienter le cube » reçoit le numéro 0, les autres sont numérotées de 1 à N dans l'ordre. Le titre s'écrit « Etape i/N ».
  - Le lancement en mode Solve (`Shell::new` avec Mode::Solve) passe par `request_solve`.

- [ ] **Step 1 : écrire les tests qui échouent**

```rust
#[test] fn move_window_contains_cursor() {
    assert_eq!(move_window(5, 2, 10), 0..5);
    assert_eq!(move_window(300, 0, 20), 0..20);
    assert_eq!(move_window(300, 150, 20), 140..160);
    assert_eq!(move_window(300, 299, 20), 280..300);
}
#[test] fn pending_solve_is_single() {
    // fonction pure extraite : `should_start_solve(pending: bool) -> bool` ; ou test sur une struct SolveJob
    // sans fenêtre : start(), start() -> un seul job ; cancel() -> pending vide
}
#[test] fn player_numbers_stages() { /* NSolution 4×4 réelle : titres 1..N ; avec orientation : 0..N */ }
```

- [ ] **Step 2 : lancer** `cargo test -p rubik-viewer` → échec.
- [ ] **Step 3 : implémenter** (extraire la logique du job dans une petite struct `SolveJob` testable sans fenêtre).
- [ ] **Step 4 : lancer** `cargo test --workspace` → tout passe.
- [ ] **Step 5 : vérifier à l'écran** — `--size 4` puis `m` puis `Entrée` : message de calcul, puis lecture. Les étapes Centres, Arêtes et 3×3 sont visibles ; une parité apparaît en tête de « Croix jaune » quand il y en a une. Faire de même avec `--size 7` : la fenêtre reste fluide pendant le calcul, et le bandeau suit le coup courant. Le 3×3 par défaut doit être identique à avant.
- [ ] **Step 6 : commit** — `git add -A crates/viewer && git commit -m "viewer: résolution de toutes les tailles, calcul en arrière-plan"`

---

### Task 9 : CLI N×N et README

**Files :**
- Modify : `crates/cli/src/main.rs`
- Modify : `README.md`

**Interfaces :**
- Produces : options `--size N` (2…7, défaut 3), `-s` en notation N×N (`parse_nmoves`), `-f` de 6·N² lettres (`NCube::from_letters`), `--seed`, `-n` (patron N×N : chaque face en N lignes, même disposition en croix que l'actuel), `--plain`. Résolution par `nsolve`. Sortie : pour chaque étape, nom, but et sous-étapes (label, algorithme, coups en notation N×N) comme aujourd'hui. `fn print_net_n(cube: &NCube, plain: bool)` remplace `print_net`.
- La sortie d'un 3×3 sans option doit rester **identique octet pour octet** à celle d'avant pour `--seed 7` (comparer avec la sortie de `main` avant la tâche, enregistrée en Step 1).

- [ ] **Step 1 : enregistrer la référence** — `cargo run -q -p rubik-cli -- --seed 7 --plain -n > /tmp/…/ref.txt` (dans le dossier de travail du plan) avant de toucher au code.
- [ ] **Step 2 : écrire les tests qui échouent** (dans `main.rs`, sur une fonction pure `parse_args_from(args: &[String]) -> Result<Options, String>` et sur `render_solution(&NCube, &NSolution, plain, nets) -> String`) :

```rust
#[test] fn cli_size_and_seed() { /* ["--size","5","--seed","3"] -> Options { size: 5, seed: Some(3), .. } */ }
#[test] fn cli_rejects_bad_size() { /* ["--size","8"] -> Err */ }
#[test] fn cli_facelets_any_size() { /* -f de 96 lettres -> taille 4 */ }
#[test] fn net_has_n_rows_per_face() { /* print_net_n(solved(5), plain) : 15 lignes non vides */ }
```

- [ ] **Step 3 : lancer** `cargo test -p rubik-cli` → échec.
- [ ] **Step 4 : implémenter.**
- [ ] **Step 5 : lancer** `cargo test --workspace` puis comparer `--seed 7 --plain -n` à la référence (`diff` vide).
- [ ] **Step 6 : README** — section « Les étapes des grands cubes » (centres, arêtes, deux dernières, parités OLL/PLL au moment de la croix et des arêtes jaunes, 2×2), CLI `--size`, pistes à jour ; commit — `git commit -am "cli: tailles 2 à 7 ; README des grands cubes"`

# Cube N×N : setup des couleurs et manipulation — plan de réalisation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal :** dans le visualiseur, mettre un cube de 2×2 à 7×7, peindre ses facettes, le manipuler (clavier et souris), et résoudre le 3×3 étape par étape depuis l'état obtenu.

**Architecture :** un modèle générique par facettes `NCube` (6·N² couleurs) et un mouvement générique `NMove` (face + plage de couches) s'ajoutent à la crate `cube`, à côté du modèle 3×3 `CubieCube`, qui reste celui du solveur. Le visualiseur affiche et anime un `NCube`. Il est réorganisé en trois modes (Setup, Manipulation, Résolution) pilotés par un `Shell`.

**Tech Stack :** Rust 2021, workspace existant ; `cube` sans dépendance ; viewer en macroquad 0.4 (`Camera3D` implémente le trait `Camera` avec `matrix() -> Mat4`).

**Spec :** [docs/superpowers/specs/2026-12-19-cube-nxn-setup-design.md](../specs/2026-12-19-cube-nxn-setup-design.md)

## Global Constraints

- Tailles : `MIN_SIZE = 2`, `MAX_SIZE = 7`, partout.
- Ordre des facettes : faces **U R F D L B**, chaque face lue ligne par ligne comme sur le patron ; pour N = 3, l'indexation est identique à `Facelets`.
- 6 couleurs standard seulement (`cube::Color`), touches pinceau `1`…`6` dans l'ordre `Color::ALL` (jaune, orange, vert, blanc, rouge, bleu).
- La crate `cube` reste sans dépendance ; la CLI `rubik` ne change pas.
- Le 3×3 garde son comportement : `rubik-viewer` sans option = 3×3 mélangé de 25 coups en mode Résolution, `--seed 7` donne le même mélange qu'avant.
- Textes d'interface en français, passés par `ascii()` (la police par défaut n'a pas d'accents), comme aujourd'hui.
- Pas de saut silencieux : tout changement d'état pendant la lecture est animé (étape 0 d'orientation comprise).
- Travailler sur une branche `feature/cube-nxn` (créée avant la tâche 1) ; `cargo test --workspace` vert à chaque commit.

## Review Focus

1. **3×3 peint « tourné »** (jaune devant, etc.) ou manipulé avec `x y z` / tranches : il doit être accepté et réorienté par l'étape 0, pas refusé. → tests dans la tâche 3 (`validate_accepts_rotated_cube`, `orientation_restores_scramble`) et la tâche 5 (`player_adds_orientation_stage`).
2. **Schéma de couleurs miroir** sur un cube impair (centres R et L échangés) : refusé avec un message clair. → tâche 3 (`mirror_centers_rejected`).
3. **Touches ou gestes plus rapides que l'animation** : l'état final doit être exactement la séquence demandée. → tâche 6 (`animator_queue_applies_all`, `finish_all_mid_turn`).
4. **`Entrée` sur un cube ≠ 3×3** : message « à venir », pas de plantage. → tâche 5 (`player_refuses_other_sizes`).
5. **Notation hors limites** (`4R` sur un 3×3, `8R` sur un 7×7) : erreur de parsing, jamais de panique. → tâche 2 (`parse_rejects_too_deep`).

---

### Task 1 : Géométrie N×N et application des mouvements

**Files :**
- Create : `crates/cube/src/nmove.rs` (type `NMove` et constructeurs seulement ; la notation vient en tâche 2)
- Create : `crates/cube/src/ncube.rs`
- Modify : `crates/cube/src/lib.rs` (déclarer les modules, réexporter `NCube`, `NMove`, `MIN_SIZE`, `MAX_SIZE`)
- Ajouter aussi au commit la spec et ce plan (`docs/superpowers/`)

**Interfaces :**
- Consumes : `Face`, `Move` (moves.rs), `Color` (facelet.rs), `IVec3`, `rotate90`, `face_normal`, `face_rotation` (geometry.rs).
- Produces :
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub struct NMove { pub face: Face, pub outer: u8, pub inner: u8, pub turns: u8 }` : tourne les couches `outer..=inner` comptées depuis `face` (1 = extérieure), `turns` quarts horaires vus depuis `face` (1, 2, 3 ; toujours `% 4`).
  - `NMove::new(face, outer, inner, turns) -> NMove`, `NMove::face_turn(face, turns)` (1..=1), `NMove::slice(face, depth, turns)` (depth..=depth), `NMove::wide(face, depth, turns)` (1..=depth), `NMove::rotation(face, n: usize, turns)` (1..=n), `NMove::inverse(self)`, `impl From<Move> for NMove`.
  - `pub const MIN_SIZE: usize = 2; pub const MAX_SIZE: usize = 7;`
  - `pub fn facelet_count(n: usize) -> usize` (= 6·n²)
  - `pub fn facelet_geometry_n(n: usize, i: usize) -> (IVec3, IVec3)` : (position de la pièce en coordonnées doublées, normale).
  - `pub fn in_layers(n: usize, m: NMove, pos: IVec3) -> bool`
  - `#[derive(Clone, Debug, PartialEq, Eq)] pub struct NCube` avec `solved(n) -> NCube` (panique hors 2..=7), `n(&self) -> usize`, `facelets(&self) -> &[Color]`, `get(&self, i) -> Color`, `set(&mut self, i, c: Color)`, `apply(&mut self, m: NMove)`, `apply_all(&mut self, ms: &[NMove])`, `is_solved(&self) -> bool` (chaque face uniforme), `color_counts(&self) -> [usize; 6]` (indexé par `Color as usize`).

Géométrie (coordonnées doublées : `a(k) = 2k − (n−1)`, `m = n−1`, `r` ligne, `c` colonne de la facette dans sa face) :

```
U: ([ a(c),  m,     a(r)], [0,1,0])     D: ([ a(c), -m,    -a(r)], [0,-1,0])
R: ([ m,    -a(r), -a(c)], [1,0,0])     L: ([-m,    -a(r),  a(c)], [-1,0,0])
F: ([ a(c), -a(r),  m   ], [0,0,1])     B: ([-a(c), -a(r), -m   ], [0,0,-1])
```

Couches : pour `face` de normale de signe `σ` sur l'axe `axis` (via `face_normal`), la couche `d` a la coordonnée `σ·(m − 2(d−1))` ; `in_layers` teste si `pos[axis]` est dans la plage `outer..=inner`. Un quart horaire = `rotate90(·, axis, −σ)` (même convention que `face_rotation`) appliqué à la position et à la normale des facettes concernées ; on retrouve l'index d'arrivée par une table (position, normale) → index calculée une fois par `n` (`OnceLock`).

- [ ] **Step 1 : créer la branche** — `git checkout -b feature/cube-nxn`
- [ ] **Step 2 : écrire les tests qui échouent** (module `tests` de `ncube.rs`)

```rust
#[test] fn geometry_n3_is_doubled_3x3() {
    for i in 0..54 { let (p, nrm) = geometry::facelet_geometry(i);
        assert_eq!(facelet_geometry_n(3, i), ([2*p[0], 2*p[1], 2*p[2]], nrm)); } }
#[test] fn geometry_unique_for_all_sizes() { /* n in 2..=7 : les 6n² couples (pos, normale) sont distincts */ }
#[test] fn n3_matches_cubie_model() {
    // pour chacun des 18 Move, puis pour "R U2 F' L D B2 R' U F2 D' L2" :
    // NCube::solved(3) + apply(m.into()) a les mêmes facettes que to_facelets(&CubieCube::from_moves(..))
}
#[test] fn every_move_has_order_4() {
    // n in 2..=7, toute face, tout 1 <= outer <= inner <= n, turns 1 :
    // depuis un état mélangé (R, U, F' en couche 1), appliquer 4 fois rend l'état de départ
}
#[test] fn slice_direction_conventions() {
    // n = 3 : wide(R,2,1) puis face_turn(R,3) == slice(R,2,1)
    // n = 3 : slice(L,2,1) == slice(R,2,3)
}
#[test] fn rotations_keep_solved() { /* n in 2..=7, rotation(R|U|F, n, 1) : is_solved() reste vrai */ }
#[test] fn in_layers_counts_from_face() {
    // n = 4 : slice(R,2,1) contient x = 1, pas x = 3 ; slice(L,2,1) contient x = -1
}
```

- [ ] **Step 3 : lancer** `cargo test -p cube ncube` → échec de compilation (types absents).
- [ ] **Step 4 : implémenter** `nmove.rs` (constructeurs) et `ncube.rs` avec les signatures ci-dessus.
- [ ] **Step 5 : lancer** `cargo test --workspace` → tout passe, y compris les tests existants.
- [ ] **Step 6 : commit** — `git add docs crates/cube && git commit -m "cube: modèle N×N par facettes et mouvements de couches"`

---

### Task 2 : Notation N×N, chaîne de facettes et mélanges

**Files :**
- Modify : `crates/cube/src/nmove.rs` (notation, parsing, mélange)
- Modify : `crates/cube/src/ncube.rs` (lettres, `NCubeError`)
- Modify : `crates/cube/src/lib.rs` (réexports)

**Interfaces :**
- Consumes : tâche 1 ; `Rng`, `random_scramble` (scramble.rs) ; `CubeError` (cubie.rs).
- Produces :
  - `NMove::notation(self, n: usize) -> String`
  - `pub fn format_nmoves(n: usize, ms: &[NMove]) -> String` (séparées par une espace)
  - `pub struct ParseNMoveError { pub position: usize, pub message: String }` + `Display` + `Error`
  - `pub fn parse_nmoves(n: usize, s: &str) -> Result<Vec<NMove>, ParseNMoveError>`
  - `pub fn random_nscramble(rng: &mut Rng, n: usize) -> Vec<NMove>`
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub enum NCubeError { BadLength(usize), BadLetter(char), WrongColorCount { color: Color, count: usize, expected: usize }, WrongCenters, NotThree(usize), Invalid(CubeError) }` + `Display` en français + `Error`
  - `NCube::to_letters(&self) -> String`, `NCube::from_letters(s: &str) -> Result<NCube, NCubeError>` (espaces ignorés, minuscules acceptées, `n` déduit de longueur = 6·n² avec n dans 2..=7, sinon `BadLength`)

Notation (écriture et lecture) :

| NMove | texte |
|---|---|
| outer = inner = 1 | `R` |
| outer = inner = k > 1 | `kR` |
| outer = 1, inner = 2 | `Rw` |
| outer = 1, 2 < inner < n | `kRw` |
| outer = 1, inner = n | `x` / `y` / `z` pour R / U / F ; L / D / B s'écrivent `x'` / `y'` / `z'` (sens inverse) |
| 1 < outer < inner | `outer-innerRw` |

Suffixes `2`, `'` (ainsi que `’` et `i`, comme `parse_moves`). En lecture, `kRw` avec k = n et `nR`… restent acceptés s'ils sont dans les limites. Toute couche > n ou une plage vide est une erreur avec sa position.

Mélange : n = 2 → 11 coups, n = 3 → **exactement** `random_scramble(rng, 25)` converti (préserve `--seed`), n ≥ 4 → 20·(n−2) coups. Pour n ≠ 3 : face au hasard, couche unique `k` dans `1..=n/2` (`slice`, k = 1 = couche extérieure), quarts 1 à 3, jamais deux coups de suite sur la même face et la même couche.

- [ ] **Step 1 : écrire les tests qui échouent**

```rust
#[test] fn parse_full_notation() {
    let ms = parse_nmoves(5, "R 2R Rw 3Rw 2-3Rw x y' z2 U2 F'").unwrap();
    assert_eq!(ms, vec![NMove::face_turn(Face::R,1), NMove::slice(Face::R,2,1), NMove::wide(Face::R,2,1),
        NMove::wide(Face::R,3,1), NMove::new(Face::R,2,3,1), NMove::rotation(Face::R,5,1),
        NMove::rotation(Face::U,5,3), NMove::rotation(Face::F,5,2), NMove::face_turn(Face::U,2),
        NMove::face_turn(Face::F,3)]);
}
#[test] fn notation_roundtrip() { /* n in 2..=7 : pour tout NMove valide, parse(notation) == [m] */ }
#[test] fn rotation_notation() {
    assert_eq!(NMove::rotation(Face::R,4,1).notation(4), "x");
    assert_eq!(NMove::new(Face::L,1,4,1).notation(4), "x'");
}
#[test] fn parse_rejects_too_deep() {
    assert!(parse_nmoves(3, "4R").is_err()); assert!(parse_nmoves(7, "8R").is_err());
    assert_eq!(parse_nmoves(3, "Q").unwrap_err().position, 0);
}
#[test] fn letters_roundtrip() { /* NCube 4 mélangé : from_letters(to_letters) == cube ; solved(4).to_letters() commence par 16 'U' */ }
#[test] fn letters_errors() {
    assert_eq!(NCube::from_letters(&"U".repeat(53)), Err(NCubeError::BadLength(53)));
    // 54 caractères dont un 'X' -> BadLetter('X')
}
#[test] fn scramble_lengths_and_rules() {
    // n=2 -> 11, n=5 -> 60, n=7 -> 100 ; pour n=5 : pas deux coups consécutifs de même (face, outer, inner) ;
    // même graine -> même mélange
}
#[test] fn scramble_3x3_unchanged() {
    let a = random_nscramble(&mut Rng::new(7), 3);
    let b: Vec<NMove> = random_scramble(&mut Rng::new(7), 25).into_iter().map(Into::into).collect();
    assert_eq!(a, b);
}
```

- [ ] **Step 2 : lancer** `cargo test -p cube` → échec (fonctions absentes).
- [ ] **Step 3 : implémenter** selon les interfaces et le tableau.
- [ ] **Step 4 : lancer** `cargo test --workspace` → tout passe.
- [ ] **Step 5 : commit** — `git commit -am "cube: notation N×N, chaîne de facettes et mélanges"`

---

### Task 3 : Validation, orientation et pont avec le 3×3

**Files :**
- Create : `crates/cube/src/nvalidate.rs`
- Modify : `crates/cube/src/lib.rs`

**Interfaces :**
- Consumes : tâches 1–2 ; `from_facelets`, `to_facelets`, `Facelets` (facelet.rs) ; `CubieCube`.
- Produces (méthodes de `NCube`, implémentées dans `nvalidate.rs`) :
  - `center_facelet(n: usize, face: Face) -> Option<usize>` (fonction libre ; `Some` seulement pour n impair)
  - `NCube::orientation_to_standard(&self) -> Option<Vec<NMove>>` : n impair seulement (sinon `None`). La plus courte séquence (0 à 2 coups) de rotations `NMove::rotation(R|U|F, n, 1..=3)` qui met le centre de couleur `Color::ALL[f]` sur la face `Face::ALL[f]` pour les 6 faces ; ordre d'essai déterministe (longueur, puis R, U, F, puis quarts 1, 2, 3) ; `None` si aucune.
  - `NCube::validate(&self) -> Result<(), NCubeError>` : (1) chaque couleur n² fois, sinon `WrongColorCount` sur la première fautive ; (2) n impair : `orientation_to_standard()` doit exister, sinon `WrongCenters` ; (3) n = 3 : orienter puis `to_cubie()?` (`Invalid(e)` propage le détail de `from_facelets`).
  - `NCube::from_cubie(c: &CubieCube) -> NCube` (n = 3)
  - `NCube::to_cubie(&self) -> Result<CubieCube, NCubeError>` : `NotThree(n)` si n ≠ 3, sinon `from_facelets` sans réorienter.

- [ ] **Step 1 : écrire les tests qui échouent**

```rust
#[test] fn solved_cubes_are_valid() { /* n in 2..=7 : validate() == Ok(()) */ }
#[test] fn wrong_count_detected() { /* solved(4), une facette U passée en R -> Err(WrongColorCount{..}) */ }
#[test] fn impossible_3x3_detected() {
    // solved(3) : échanger les deux facettes de l'arête UR (EDGE_FACELET[0]) -> Err(Invalid(CubeError::EdgeFlip))
}
#[test] fn validate_accepts_rotated_cube() {
    let mut c = NCube::solved(3); c.apply(NMove::rotation(Face::U, 3, 1));
    assert_eq!(c.validate(), Ok(()));
    let rot = c.orientation_to_standard().unwrap();
    assert_eq!(rot.len(), 1);
    c.apply_all(&rot); assert_eq!(c.to_cubie().unwrap(), CubieCube::SOLVED);
}
#[test] fn orientation_restores_scramble() {
    // s = "R U2 F' L D B2" ; c = from_cubie(&from_moves(s)) ; c.apply x puis y ;
    // après orientation_to_standard : to_cubie() == from_moves(s)
}
#[test] fn mirror_centers_rejected() {
    // solved(5) : échanger les couleurs des centres fixes de R et L -> Err(WrongCenters)
}
#[test] fn even_cubes_have_no_fixed_orientation() { assert_eq!(NCube::solved(4).orientation_to_standard(), None); }
#[test] fn cubie_bridge() {
    // from_cubie(x).to_cubie() == Ok(x) ; NCube::solved(4).to_cubie() == Err(NotThree(4))
}
```

- [ ] **Step 2 : lancer** `cargo test -p cube nvalidate` → échec.
- [ ] **Step 3 : implémenter.**
- [ ] **Step 4 : lancer** `cargo test --workspace` → tout passe.
- [ ] **Step 5 : commit** — `git commit -am "cube: validation N×N, orientation standard et pont 3×3"`

---

### Task 4 : Geste de la souris → mouvement de couche

**Files :**
- Modify : `crates/cube/src/ncube.rs`

**Interfaces :**
- Produces : `pub fn turn_from_drag(n: usize, facelet: usize, dir: IVec3) -> NMove` — `dir` est un vecteur unitaire signé dans le plan de la facette (jamais parallèle à sa normale ; sinon panique, c'est une erreur de programmation).

Algorithme (seul point non déterminé par la signature) : `w = normale × dir` (produit vectoriel) ; `axis` = composante non nulle de `w`, `s` = son signe ; `p = facelet_geometry_n(n, facelet).0[axis]` ; face = face positive de l'axe (R, U, F) si `p ≥ 0`, sinon négative (L, D, B), de signe `σ` ; profondeur `d = (n − 1 − σ·p) / 2 + 1` ; `turns = 1` si `s == −σ`, sinon `3` ; résultat `NMove::slice(face, d, turns)`.

- [ ] **Step 1 : écrire les tests qui échouent**

```rust
#[test] fn drag_front_right_up_is_r() { assert_eq!(turn_from_drag(3, 18 + 5, [0,1,0]), NMove::face_turn(Face::R,1)); }
#[test] fn drag_front_top_left_is_u() { assert_eq!(turn_from_drag(3, 18 + 1, [-1,0,0]), NMove::face_turn(Face::U,1)); }
#[test] fn drag_top_middle_back_is_slice() { assert_eq!(turn_from_drag(3, 7, [0,0,-1]), NMove::slice(Face::R,2,1)); }
#[test] fn drag_4x4_inner_down_is_2l() { assert_eq!(turn_from_drag(4, 32 + 1, [0,-1,0]), NMove::slice(Face::L,2,1)); }
#[test] fn drag_moves_sticker_along_dir() {
    // n in 2..=7, toute facette i, tout dir dans le plan : après apply(turn_from_drag(n,i,dir)),
    // la couleur unique placée en i (cube solved, i recoloré) se trouve en j dont
    // (pos_j − pos_i)·dir > 0, ou bien sur une autre face (le sticker a passé l'arête)
}
```

- [ ] **Step 2 : lancer** `cargo test -p cube drag` → échec.
- [ ] **Step 3 : implémenter.**
- [ ] **Step 4 : lancer** `cargo test --workspace` → tout passe.
- [ ] **Step 5 : commit** — `git commit -am "cube: traduction d'un glissement en mouvement de couche"`

---

### Task 5 : Rendu N×N et lecteur de solution sur `NCube` (étape 0 d'orientation)

**Files :**
- Modify : `crates/viewer/src/render.rs`
- Rename : `crates/viewer/src/app.rs` → `crates/viewer/src/player.rs` (`App` → `Player`)
- Create : `crates/viewer/src/ui.rs` (constantes `PANEL TEXT DIM ACCENT DONE`, `text`, `measure`, `wrap`, `ascii` déplacées depuis app.rs)
- Modify : `crates/viewer/src/main.rs` (utilise `Player`, comportement inchangé)

**Interfaces :**
- Consumes : tâches 1–3.
- Produces :
  - `render.rs` : `pub struct Turn { pub mv: NMove, pub t: f32 }` ; `pub fn world_scale(n: usize) -> f32` (= 1.5 / n : coordonnée doublée × échelle = monde ; un 3×3 garde sa taille actuelle) ; `pub fn draw_rubik(cube: &NCube, turn: Option<&Turn>)` ; `Orbit` inchangé. Constantes multipliées par `u = 2·world_scale(n)` : corps `0.49·u`, autocollant `0.42·u`, décalage `0.502·u`. Corps noirs : seules les pièces dont une coordonnée vaut ±(n−1). Toutes les couches de `in_layers(n, turn.mv, p)` tournent ensemble ; angle = `−σ · quarts · π/2 · smoothstep(t)` (quarts : 1, 2, ou −1 pour 3).
  - `player.rs` : `pub struct StageView { pub name: String, pub goal: String, pub steps: Vec<StepView> }`, `pub struct StepView { pub label: String, pub algorithm: String, pub moves: Vec<NMove> }` ; `Player::new(start: NCube, label: String) -> Result<Player, String>` ; `Player::update(&mut self, dt: f32)` ; `Player::draw(&self)` ; `Player::current_cube(&self) -> NCube` (état affiché, animation en cours terminée) ; `Player::with_camera_of(self, other: &Player) -> Player` (conservé pour cette tâche).
  - `Player::new` : n ≠ 3 → `Err("Resolution des cubes {n}x{n} : a venir")` ; `orientation_to_standard()` absente → `Err` avec le message de `WrongCenters` ; sinon résout `to_cubie()` de l'état orienté avec `solve`. Si la rotation n'est pas vide, une `StageView` « Orienter le cube » (but : « Jaune en haut, vert devant ») est placée en tête et numérotée **0** dans le panneau ; les 7 étapes gardent leurs numéros 1 à 7. Tout le reste (raccourcis, panneaux, pauses entre étapes) est inchangé ; l'état de la ligne de temps est un `NCube`.

- [ ] **Step 1 : écrire les tests qui échouent** (module `tests` de `player.rs`, sans fenêtre : `Player::new` n'appelle aucune fonction macroquad)

```rust
#[test] fn player_refuses_other_sizes() {
    let e = Player::new(NCube::solved(4), "t".into()).err().unwrap(); assert!(e.contains("a venir"));
}
#[test] fn player_adds_orientation_stage() {
    let mut c = NCube::solved(3); c.apply(NMove::rotation(Face::F, 3, 1));
    let p = Player::new(c, "t".into()).unwrap();
    assert_eq!(p.stages[0].name, "Orienter le cube"); assert_eq!(p.stages.len(), 8);
}
#[test] fn player_without_rotation_has_seven_stages() { /* état mélangé standard -> 7 StageView */ }
#[test] fn player_timeline_solves() { /* rejouer tous les NMove de la ligne de temps depuis start -> is_solved() */ }
```

- [ ] **Step 2 : lancer** `cargo test -p rubik-viewer` → échec.
- [ ] **Step 3 : implémenter** (rendu, renommage, `ui.rs`, `main.rs`).
- [ ] **Step 4 : lancer** `cargo test --workspace` → tout passe.
- [ ] **Step 5 : vérifier à l'écran** — `cargo run --release -p rubik-viewer -- --seed 7` : même mélange et même lecture qu'avant la tâche (comparer avec `git stash` au besoin) ; animations des couches fidèles.
- [ ] **Step 6 : commit** — `git add -A crates/viewer && git commit -m "viewer: rendu N×N et lecteur sur NCube avec étape d'orientation"`

---

### Task 6 : Shell à trois modes, file d'animation et manipulation au clavier

**Files :**
- Create : `crates/viewer/src/anim.rs`
- Create : `crates/viewer/src/play.rs`
- Create : `crates/viewer/src/shell.rs`
- Modify : `crates/viewer/src/player.rs` (la caméra sort du `Player` : `draw(&self, orbit: &Orbit)` ; `with_camera_of` supprimé)
- Modify : `crates/viewer/src/main.rs` (boucle → `Shell`)
- Modify : `crates/viewer/src/ui.rs` (`draw_mode_banner(mode: Mode)`)

**Interfaces :**
- Consumes : tâches 1–5.
- Produces :
  - `anim.rs` : `pub struct Animator { pub speed: f32, .. }` avec `new() -> Animator`, `push(&mut self, m: NMove)`, `busy(&self) -> bool`, `update(&mut self, dt: f32, cube: &mut NCube)` (durées : 1.0 par quart, 1.6 pour un demi-tour, divisées par `speed` comme `Player`), `finish_all(&mut self, cube: &mut NCube)`, `turn(&self) -> Option<&Turn>`.
  - `play.rs` : `#[derive(Default, Clone, Copy)] pub struct KeyPrefix { pub depth: Option<u8>, pub wide: bool }` ; `pub fn prefixed_move(prefix: KeyPrefix, face: Face, inverse: bool, n: usize) -> Option<NMove>` (`None` si depth > n) ; `pub struct PlayState { pub history: Vec<NMove>, pub prefix: KeyPrefix }`.
  - `shell.rs` : `#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Mode { Setup, Play, Solve }` ; `pub struct Shell` avec `Shell::new(cube: NCube, mode: Mode, label: String) -> Shell`, `update(&mut self, dt)`, `draw(&self)`. Le Shell possède `Orbit`, la caméra (glisser gauche hors cube, glisser droit partout, molette) et un message temporaire (4 s).

Comportement (copie fixée par la spec et la relecture) :
- **Tab** : Play → Setup (même état) ; Setup → validation comme `Entrée` (tâche 8 ; dans cette tâche, Setup affiche seulement le cube) ; Solve → Play sur `player.current_cube()`. Avant tout changement de mode : `finish_all`.
- **Play, clavier** : `U R F D L B` (Maj = inverse) consomment le préfixe ; chiffres `2`…`7` fixent la profondeur ; `W` met `wide` ; `X Y Z` = `rotation(R|U|F, n, 1)` (Maj = inverse) ; `Retour arrière` = pousse l'inverse du dernier coup de `history` et le retire ; `M` = `finish_all`, puis applique `random_nscramble` instantanément et vide l'historique ; `Entrée` = `Player::new(cube, "etat manipule")` → Solve, ou message d'erreur et on reste. Préfixe affiché tant qu'il est en attente. Les 12 derniers coups de `history` s'affichent dans le panneau (via `format_nmoves`).
- **Solve** : comportement actuel ; `M` = nouveau 3×3 mélangé (déplacé depuis `main.rs`).
- Bandeau en haut, à droite du panneau : `SETUP · MANIPULATION · RESOLUTION`, mode courant en `ACCENT`.

- [ ] **Step 1 : écrire les tests qui échouent**

```rust
// anim.rs
#[test] fn animator_queue_applies_all() {
    // push R, U, 2R sur solved(4) ; boucle update(0.5) jusqu'à !busy() -> cube == solved(4).apply_all([R,U,2R])
}
#[test] fn finish_all_mid_turn() { /* push R, U ; update(0.1) ; finish_all -> même résultat ; !busy() */ }
// play.rs
#[test] fn prefixed_moves() {
    let p = |d, w| KeyPrefix { depth: d, wide: w };
    assert_eq!(prefixed_move(p(Some(2), false), Face::R, false, 5), Some(NMove::slice(Face::R,2,1)));
    assert_eq!(prefixed_move(p(Some(3), true), Face::R, true, 5), Some(NMove::wide(Face::R,3,3)));
    assert_eq!(prefixed_move(p(None, true), Face::U, false, 5), Some(NMove::wide(Face::U,2,1)));
    assert_eq!(prefixed_move(p(Some(6), false), Face::R, false, 5), None);
    assert_eq!(prefixed_move(p(None, false), Face::F, true, 3), Some(NMove::face_turn(Face::F,3)));
}
```

- [ ] **Step 2 : lancer** `cargo test -p rubik-viewer` → échec.
- [ ] **Step 3 : implémenter.**
- [ ] **Step 4 : lancer** `cargo test --workspace` → tout passe.
- [ ] **Step 5 : vérifier à l'écran** — `cargo run --release -p rubik-viewer` : Résolution comme avant ; `Tab` → Manipulation ; taper `R U R' U'` vite (file d'attente), `Retour arrière` ×4 → résolu ; `x` puis `Entrée` → lecture avec étape 0 animée ; `Tab` revient en Manipulation.
- [ ] **Step 6 : commit** — `git add -A crates/viewer && git commit -m "viewer: modes, file d'animation et manipulation au clavier"`

---

### Task 7 : Sélection à la souris et rotation des couches par glissement

**Files :**
- Create : `crates/viewer/src/pick.rs`
- Modify : `crates/viewer/src/shell.rs`

**Interfaces :**
- Consumes : `world_scale` (tâche 5), `turn_from_drag`, `facelet_geometry_n` (tâches 1, 4), `Animator`, `PlayState` (tâche 6).
- Produces (fonctions pures, testables sans fenêtre) :
  - `pub fn mouse_ray(view_proj: Mat4, ndc: Vec2) -> (Vec3, Vec3)` : origine et direction unitaire (dé-projection de `ndc` à z = −1 et z = 1 par `view_proj.inverse()`). À l'exécution : `view_proj = orbit.camera().matrix()` (trait `macroquad::camera::Camera`), `ndc = (2x/w − 1, 1 − 2y/h)`.
  - `pub fn project(view_proj: Mat4, world: Vec3, screen: Vec2) -> Vec2` (pixels)
  - `pub fn pick_facelet(n: usize, origin: Vec3, dir: Vec3) -> Option<usize>` : plan de chaque facette (centre `pos·s + normale·0.502·u`, `s = world_scale(n)`, `u = 2s`), seulement si `dir·normale < 0`, impact à moins de `0.5·u` sur les deux axes du plan ; la plus proche.
  - `pub fn in_plane_axes(normal: IVec3) -> [IVec3; 4]` (±e1, ±e2)
  - `pub fn choose_axis(candidates: &[(IVec3, Vec2)], drag: Vec2) -> IVec3` : candidat dont la direction écran normalisée a le plus grand produit scalaire avec `drag`.
  - Seuil de geste : `pub const DRAG_PX: f32 = 12.0`.

Shell en mode Play : bouton gauche pressé sur une facette (et pas sur le panneau : `x ≥ 380`) → geste de couche : dès que le déplacement dépasse `DRAG_PX`, `choose_axis` sur les 4 axes projetés depuis le centre de la facette, `turn_from_drag` → `Animator::push` + `history` ; un seul quart de tour par geste. Pressé hors du cube → caméra.

- [ ] **Step 1 : écrire les tests qui échouent**

```rust
#[test] fn ray_hits_front_center() { assert_eq!(pick_facelet(3, vec3(0.,0.,10.), vec3(0.,0.,-1.)), Some(22)); }
#[test] fn ray_hits_4x4_sticker() { assert_eq!(pick_facelet(4, vec3(0.375,0.375,10.), vec3(0.,0.,-1.)), Some(38)); }
#[test] fn ray_from_top() { assert_eq!(pick_facelet(3, vec3(0.,10.,0.), vec3(0.,-1.,0.)), Some(4)); }
#[test] fn ray_misses() { assert_eq!(pick_facelet(3, vec3(5.,5.,10.), vec3(0.,0.,-1.)), None); }
#[test] fn unproject_roundtrip() {
    // view_proj = perspective_rh_gl(45°, 1.6, 0.1, 100) * look_at_rh((3,4,8), 0, Y) ;
    // pour un point monde P : ray = mouse_ray(vp, ndc de project(vp, P)) passe à moins de 1e-3 de P
}
#[test] fn choose_axis_picks_best() {
    let c = [([1,0,0], vec2(100.,0.)), ([-1,0,0], vec2(-100.,0.)), ([0,1,0], vec2(0.,-100.)), ([0,-1,0], vec2(0.,100.))];
    assert_eq!(choose_axis(&c, vec2(5., -40.)), [0,1,0]);
}
```

- [ ] **Step 2 : lancer** `cargo test -p rubik-viewer pick` → échec.
- [ ] **Step 3 : implémenter** `pick.rs` puis le geste dans `shell.rs`.
- [ ] **Step 4 : lancer** `cargo test --workspace` → tout passe.
- [ ] **Step 5 : vérifier à l'écran** — en Manipulation sur 3×3 puis 7×7 : glisser vers le haut sur la colonne droite de F tourne R ; une tranche interne du 7×7 tourne seule ; glisser hors du cube tourne la caméra ; un clic sur le panneau ne tourne rien.
- [ ] **Step 6 : commit** — `git add -A crates/viewer && git commit -m "viewer: rotation des couches à la souris"`

---

### Task 8 : Mode Setup (taille, pinceau, peinture, validation)

**Files :**
- Create : `crates/viewer/src/setup.rs`
- Modify : `crates/viewer/src/shell.rs`

**Interfaces :**
- Consumes : `pick_facelet`, `mouse_ray` (tâche 7) ; `NCube::validate`, `to_letters`, `color_counts` (tâches 1–3).
- Produces : `pub struct SetupState { pub brush: Color, undo: Vec<(usize, Color)> }` avec `new() -> SetupState` (pinceau jaune), `paint(&mut self, cube: &mut NCube, i: usize)` (n'empile rien si la couleur ne change pas), `undo(&mut self, cube: &mut NCube)`, `reset(&mut self)`.

Comportement (spec + relecture) :
- Panneau gauche : boutons de taille « 2 … 7 » (taille courante en `ACCENT`), palette des 6 couleurs numérotées 1–6 (pinceau encadré), compteur `x / n²` par couleur (rouge si différent de n², vert sinon), rappel des touches.
- `+` / `-` ou clic sur un bouton de taille : `NCube::solved(k)` et `reset()` (non annulable). `1`…`6` ou clic palette : pinceau.
- Clic gauche (pression puis relâche à moins de `DRAG_PX`) sur une facette hors panneau : `paint`. Tout glissement : caméra.
- `Retour arrière` : `undo`. `Suppr` : cube résolu de la taille courante + `reset()`.
- `Entrée` ou `Tab` : `validate()` ; erreur → message (texte de `NCubeError`), on reste ; succès → `println!("-f {}", cube.to_letters())` puis mode Play avec historique vide.

- [ ] **Step 1 : écrire les tests qui échouent**

```rust
#[test] fn paint_and_undo() {
    // solved(3), brush = Color::R, paint(…, 0) -> get(0) == R ; undo -> get(0) == U ; undo à vide sans effet
}
#[test] fn paint_same_color_not_stacked() { /* paint U sur une facette U puis undo -> rien ne change, pile vide */ }
```

- [ ] **Step 2 : lancer** `cargo test -p rubik-viewer setup` → échec.
- [ ] **Step 3 : implémenter.**
- [ ] **Step 4 : lancer** `cargo test --workspace` → tout passe.
- [ ] **Step 5 : vérifier à l'écran** — `Tab` jusqu'en Setup ; `+` jusqu'à 5×5 ; peindre ; compteurs à jour ; `Entrée` avec un mauvais comptage → message ; corriger → chaîne `-f` dans le terminal, passage en Manipulation. Sur 3×3 : peindre un état valide mais « tourné » (jaune devant) → `Entrée` deux fois → lecture avec étape 0.
- [ ] **Step 6 : commit** — `git add -A crates/viewer && git commit -m "viewer: mode Setup pour peindre le cube"`

---

### Task 9 : Options de lancement et README

**Files :**
- Modify : `crates/viewer/src/main.rs`
- Modify : `README.md` (section Visualiseur : modes, touches, `--size` ; arborescence avec les nouveaux fichiers ; retirer « Saisie de l'état du cube à la souris » des pistes, ajouter « Solveur N×N (réduction) »)

**Interfaces :**
- Consumes : `Shell::new`, `Mode` (tâche 6), `NCube`, `parse_nmoves`, `random_nscramble`, `format_nmoves`.
- Produces : `pub struct Launch { pub cube: NCube, pub mode: Mode, pub label: String }` ; `fn parse_launch(args: &[String], time_seed: u64) -> Result<Launch, String>`.

Règles : `--size N` (2..=7, sinon `Err("taille entre 2 et 7")`), défaut 3. `-f` : `NCube::from_letters` (n déduit ; `--size` ignoré), `validate()?` ; n = 3 → Solve, sinon Play ; label « etat saisi ». `-s` : `parse_nmoves(n, s)` appliqué au cube résolu ; label = texte du mélange. `--seed` ou aucune option : `random_nscramble(Rng::new(seed ou time_seed), n)` ; label = `format_nmoves`. `--size` seul (sans `-s`, `-f`, `--seed`) → cube résolu, Setup. Sinon : n = 3 → Solve, n ≠ 3 → Play.

- [ ] **Step 1 : écrire les tests qui échouent**

```rust
#[test] fn launch_default_is_3x3_solve() { /* [] -> n 3, Mode::Solve */ }
#[test] fn launch_size_alone_is_setup() { /* ["--size","5"] -> solved(5), Mode::Setup */ }
#[test] fn launch_size_out_of_range() { /* ["--size","9"] -> Err */ }
#[test] fn launch_facelets_infers_size() { /* ["-f", solved(2).to_letters()] -> n 2, Mode::Play */ }
#[test] fn launch_scramble_with_size() { /* ["-s","R U","--size","4"] -> solved(4)+R+U, Mode::Play */ }
#[test] fn launch_seed_unchanged() {
    // ["--seed","7"] -> label == format_moves(&random_scramble(&mut Rng::new(7), 25)), Mode::Solve
}
```

- [ ] **Step 2 : lancer** `cargo test -p rubik-viewer launch` → échec.
- [ ] **Step 3 : implémenter** `parse_launch` et brancher `main`.
- [ ] **Step 4 : lancer** `cargo test --workspace` puis `cargo clippy --workspace` → tout passe, pas de nouvel avertissement.
- [ ] **Step 5 : vérifier à l'écran** — `--size 7` (Setup, fluide à 60 i/s), `-s "R 2R 3Rw" --size 6`, `-f <chaîne imprimée par le Setup>` qui redonne le même cube.
- [ ] **Step 6 : mettre à jour le README** et commit — `git commit -am "viewer: options --size et -f N×N ; README"`

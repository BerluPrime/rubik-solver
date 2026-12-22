# Projet 2 — Solveur N×N par réduction, étape par étape

Date : 2026-12-19 · Suite du projet 1 ([cube N×N dans le visualiseur](2026-12-19-cube-nxn-setup-design.md))

## Intention

Voir un cube de **2×2 à 7×7** résolu **étape par étape**, comme le 3×3 aujourd'hui, pour
**apprendre la méthode des grands cubes** : chaque sous-étape dit ce qu'elle fait et
avec quels **algorithmes standards nommés**, que l'on pourrait refaire à la main.

## Objectifs

- `nsolve(&NCube) -> Result<NSolution, SolveError>` dans la crate `cube` pour N = 2…7.
- Méthode par **réduction** : centres → appariement des arêtes → (parités) → les 7 étapes
  3×3 existantes. Le 2×2 suit les étapes « coins » de la méthode débutant.
- Centres et arêtes résolus par **recherche parmi les algorithmes de l'étape** (même
  principe que le solveur 3×3 : plus courte combinaison de macros nommées).
- Visualiseur : `Entrée` résout toutes les tailles ; la lecture reste celle du 3×3.
- CLI `rubik` : `--size N`, `-f` de toute taille, `-s` en notation N×N, patron N×N avec `-n`.
- Le 3×3 garde exactement ses solutions actuelles (mêmes coups, mêmes étapes).

## Non-objectifs

- Solutions courtes ou optimales (Yau, Hoya, réduction « freeslice » avancée, Kociemba).
- Résoudre des cubes > 7 ; les supercubes (orientation des centres).
- Méthodes alternatives au choix de l'utilisateur.

## Anti-objectifs

- Une sous-étape qui ne correspond à aucun algorithme reconnaissable (« magie »).
- Le visualiseur gelé pendant le calcul d'une solution de 7×7.
- Un état valide que le solveur refuse, ou une solution qui ne résout pas le cube.

## Approches envisagées

1. **Recherche parmi les algorithmes de l'étape (retenue).** Pour chaque pièce, la plus
   courte suite de macros standards (décalées sur toutes les faces et couches) qui atteint
   l'objectif sans défaire le travail précédent. Cohérent avec le solveur 3×3, nomme
   chaque algorithme, solutions raisonnables.
2. Cas codés à la main, façon tutoriel : écarté, beaucoup de code fragile par taille.
3. Solveur optimal générique : écarté, illisible, contraire à l'objectif d'apprendre.

Choix de ton partenaire humain : approche 1, algorithmes standards pour apprendre.

## Conception

### 1. Moteur : permutations précalculées et recherche sur N×N

- **Cache de permutations** (`ncube.rs`) : pour chaque (n, `NMove`), la permutation des
  6·N² facettes, calculée une fois. `NCube::apply` l'utilise (plus de géométrie ni de
  table de hachage par facette). Une macro (suite de `NMove`) a aussi sa permutation
  composée, précalculée.
- **Recherche** (`nsearch.rs`, nouveau) : IDDFS comme `search.rs`, sur un état réduit aux
  **facettes surveillées par l'étape** (centres pour l'étape des centres, ailes et centres
  pour les arêtes). Appliquer une macro = permuter ce petit tableau. Élagage : pas deux
  macros qui s'annulent, pas deux ajustements de face d'affilée.
- **Alphabet restreint par pièce** : pour une pièce de centre, seules les macros sur les
  couches de son orbite (les deux indices de couche de la pièce) ; pour une arête, les
  couches de l'aile visée. Profondeur maximale par pièce fixée par étape.
- **Budget** : résolution complète d'un 7×7 en moins de **5 s** en `--release`.

### 2. Étapes et algorithmes

Le cube est tenu **blanc en bas, jaune en haut, vert devant**, comme pour le 3×3.

**Étape 0 — Orienter le cube** (N impair seulement, comme aujourd'hui) : rotations `x y z`.

**Étape « Centres blanc et jaune »** (N ≥ 4) : le centre blanc en D, puis le jaune en U.
Sous-étape = une face. Macros : ajustements de face (`U`, `D`, `F`, `B`…, 1 à 3 quarts) et
insertions par tranche : `kR U kR'`, `kR U' kR'`, `kR U2 kR'` et miroirs, pour chaque couche
intérieure k et chaque face, plus le commutateur de centre `[kR, U lR' U']`
(= `kR U lR' U' kR' U lR U'`) quand une insertion simple dérangerait une pièce déjà placée.

**Étape « 4 derniers centres »** : vert (F), rouge (L), bleu (B), orange (R), dans cet ordre,
sans défaire blanc et jaune. Macros : **3-cycles de centres** — les commutateurs
`[kR, U lR' U']` et leurs images par rotation du cube et par miroir —, qui ne déplacent que
trois pièces de centre ; ajustements de la face visée (un tour de face ne fait que tourner
ses propres centres). Le schéma de couleurs est le schéma standard (vert devant, rouge à
gauche, bleu derrière, orange à droite).

**Étape « Appariement des arêtes »** (N ≥ 4) : sous-étape = une arête du 3×3 réduit
(« Arête blanc-vert »…), jusqu'à ce qu'il en reste deux. Macros : la méthode
**tranche – retourner – tranche** : tranche `kUw` / `kDw` (couches 2…k), ajustements de
face, retournement de stockage `R U R' F R' F' R` et ses miroirs, tranche inverse.
Objectif : centres intacts et arêtes précédentes appariées.

**Étape « Deux dernières arêtes »** : algorithme L2E standard `Dw R F' U R' F Dw'` (et ses
versions larges pour 6×6/7×7) ; pour N impair ≥ 5, la **parité des arêtes** (aile isolée
retournée) avec l'algorithme standard
`Rw U2 Rw U2 F2 Rw F2 Lw' U2 Lw U2 Rw2` (version selon la couche).

**Parités (N pair), au moment où un humain les découvre.** La phase 3×3 accepte un cube
réduit dont la lecture 3×3 a une arête retournée seule ou deux arêtes échangées :
- **Parité OLL** : au début de l'étape « Croix jaune », si le nombre d'arêtes jaunes
  orientées est impair (aucune forme point / L / ligne ne correspond), une sous-étape
  « Parité OLL » joue `Rw U2 x Rw U2 Rw U2 Rw' U2 Lw U2 Rw' U2 Rw U2 Rw' U2 Rw'`
  (couches larges = moitié du cube pour 6×6), qui retourne l'arête en UF. Puis la croix
  jaune continue normalement.
- **Parité PLL** : au début de l'étape « Arêtes jaunes », si la permutation des arêtes a
  une parité différente de celle des coins, une sous-étape « Parité PLL » joue
  `r2 U2 r2 Uw2 r2 Uw2` (r = couches intérieures du côté R jusqu'au milieu, `Uw` = moitié
  du cube), qui échange les arêtes UF et UB. Puis l'étape continue.

Pour cela, `solver.rs` gagne un point d'entrée qui accepte ces deux défauts au lieu de les
refuser (`verify` les rejette aujourd'hui) et un **crochet de parité** appelé au début de ces
deux étapes : il reçoit le `CubieCube`, et s'il détecte la parité, applique au modèle 3×3
l'effet de l'algorithme (retourner UF / échanger UF et UB) et renvoie la sous-étape avec les
`NMove` de l'algorithme N×N. Pour N impair et pour `solve` (3×3), le crochet ne fait rien :
le 3×3 reste identique.

**Phase 3×3** : lecture du cube réduit comme un 3×3 (coins ; une aile par arête — toutes
identiques ; un centre par face) en `CubieCube` (sans rejeter les parités ci-dessus), puis
les **7 étapes existantes**, avec le crochet de parité. Leurs mouvements (`Move`) deviennent des `NMove::face_turn`.

**2×2** : étape 0 « Orienter le cube » = rotations qui mettent le coin blanc-bleu-rouge
en DBL, blanc en bas. Puis les étapes **Première couronne**, **Placement des coins
jaunes**, **Orientation des coins jaunes** avec les algorithmes actuels, objectifs qui
ignorent les arêtes (lecture des coins seuls dans un `CubieCube`, arêtes fixées résolues,
sans `verify`). Les étapes sans objet ne sont pas affichées.

Pour N = 3, `nsolve` = étape 0 si besoin + `solve` actuel, à l'identique.

### 2 bis. Cubes impossibles (N ≥ 4 et 2×2)

Au projet 1, seuls les comptes de couleurs sont vérifiés pour ces tailles. `nsolve`
commence par une **vérification des pièces** : chaque coin a trois couleurs d'un vrai coin
(dans le bon sens), chaque aile forme avec sa voisine une vraie arête, chaque couleur a
(N−2)² centres. Un défaut donne une erreur claire (`SolveError::Impossible(message)`),
jamais `Internal`. Les impossibilités restantes (coin tourné, etc.) sont détectées par la
lecture 3×3 de la phase finale et rapportées avec le message de `CubeError`.

### 3. Résultat

```rust
pub struct NStep { pub label: String, pub algorithm: String, pub moves: Vec<NMove> }
pub struct NStage { pub name: String, pub goal: String, pub steps: Vec<NStep> }
pub struct NSolution { pub n: usize, pub stages: Vec<NStage> }
```

Ces types remplacent `StageView` / `StepView` du visualiseur. Une parité absente
n'ajoute pas de sous-étape ; les étapes sans objet pour la taille ne sont pas créées.

### 4. Visualiseur

- `Entrée` en Manipulation résout toutes les tailles. Le calcul tourne dans un **thread** ;
  un message « Calcul de la solution… » s'affiche, la fenêtre reste fluide.
- Lecteur : inchangé, sauf la numérotation (0 pour l'orientation, puis 1, 2, …) et le
  bandeau du bas qui affiche une **fenêtre glissante** autour du coup courant (une
  sous-étape peut compter des centaines de coups).
- Le panneau de gauche liste les étapes ; seules les sous-étapes de l'étape courante sont
  détaillées (comme aujourd'hui).

### 5. CLI

`rubik --size N` (mélange aléatoire N×N), `-s` en notation N×N, `-f` de 6·N² lettres,
`--seed`, `-n` (patron N×N après chaque étape), `--plain`. Sortie 3×3 inchangée.

### 6. Tests

- Chaque algorithme standard a un **test d'effet** sur un cube résolu de chaque taille
  concernée : il fait exactement ce que son nom dit (ex. la parité OLL retourne une seule
  arête et ne touche ni aux centres ni aux autres arêtes) — c'est ce qui garantit que l'on
  enseigne les bons algorithmes.
- Pour N = 2…7 : mélanges aléatoires (au moins 30 pour N ≤ 5, 10 pour 6 et 7) : chaque
  étape atteint son objectif et le cube finit résolu.
- Cubes impossibles : coin inexistant, coin tourné, arête inexistante (4×4, 5×5, 2×2) →
  `SolveError::Impossible`, jamais `Internal` ni panique.
- Cas forcés : parité OLL seule, PLL seule, les deux (4×4 et 6×6) ; parité d'arêtes des
  deux dernières arêtes (5×5 et 7×7) ; 2×2 avec parité de coins impaire.
- 3×3 : `nsolve` donne exactement les mêmes coups que `solve` (60 mélanges).
- Budget : un test `#[ignore]` mesure le 7×7 (≤ 5 s en release).

## Décisions laissées au constructeur

- Profondeurs maximales de recherche par étape et ordre des pièces dans une face.
- Liste exacte des miroirs et variantes de chaque macro, tant que chacune est un
  algorithme standard reconnaissable et nommé dans la sous-étape.
- Découpage interne des modules (`nsolve.rs`, `nsearch.rs`, `ncenters.rs`, `nedges.rs`…).

## Questions tranchées

- Parités des cubes pairs : montrées **au moment où un humain les découvre** (croix jaune
  pour OLL, arêtes jaunes pour PLL), pas dans une étape à part.

## Décisions prises en relecture (à vérifier)

- **Vérification des pièces** des cubes ≥ 4 et du 2×2 avant de résoudre (section 2 bis).
- **Calcul dans un thread** dans le visualiseur, avec message d'attente.
- **Fenêtre glissante** des coups dans le bandeau du bas.
- **Ordre des centres** : blanc, jaune, puis vert, rouge, bleu, orange.
- **2×2** : orientation par le coin blanc-bleu-rouge en DBL.
- **Le 3×3 ne change pas** : mêmes coups qu'aujourd'hui, vérifié sur 60 mélanges.

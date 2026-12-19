# Projet 1 — Cube N×N dans le visualiseur : setup des couleurs et manipulation

Date : 2026-12-19 · Suite prévue : projet 2 (solveur N×N par réduction)

## Intention

Pouvoir mettre dans le visualiseur un cube de **n'importe quelle taille de 2×2 à 7×7**,
**peindre ses couleurs facette par facette**, le **manipuler soi-même**, puis le
**voir résolu étape par étape** comme le 3×3 aujourd'hui.

Ce projet pose les fondations (modèle N×N, rendu, setup, manipulation). La résolution
étape par étape des tailles autres que 3×3 est l'objet du projet 2 ; ici, seul le 3×3
peut être résolu, avec le solveur actuel.

## Objectifs

- Modèle de cube générique N×N (2 ≤ N ≤ 7) dans la crate `cube`, sans dépendance.
- Rendu 3D et animation des mouvements pour tout N, y compris les tranches internes.
- Mode **Setup** : choisir la taille, peindre les facettes à la souris avec 6 couleurs.
- Mode **Manipulation** : tourner les couches librement.
- Mode **Résolution** (l'actuel) : depuis l'état courant, lecture étape par étape.
  En projet 1, disponible pour le 3×3 uniquement.
- Le 3×3 garde exactement son comportement actuel (solveur, CLI, raccourcis de lecture).

## Non-objectifs

- Résoudre 2×2 et 4×4+ (projet 2).
- Couleurs personnalisées : on garde les 6 couleurs standard (U jaune, R orange,
  F vert, D blanc, L rouge, B bleu).
- Cubes non cubiques (2×3×4…), cubes > 7, export web.
- Changer la CLI `rubik` (elle reste 3×3 ; elle gagnera le N×N avec le projet 2).

## Anti-objectifs (échec même si « ça marche »)

- Le rendu animé ne correspond pas au modèle (une facette qui « saute » à la fin
  d'une rotation). Le test géométrie ↔ modèle doit couvrir toutes les tailles.
- Un 3×3 configuré à la main qui est impossible est accepté puis fait planter le solveur.
- Le visualiseur devient lent sur 7×7 (< 60 i/s sur une machine ordinaire).

## Approches envisagées

1. **Projet 1 puis projet 2 (retenue).** D'abord le modèle N×N, le visualiseur, le setup
   et la manipulation ; ensuite le solveur par réduction. Le projet 1 est utile tout de
   suite (un 3×3 peint à la main est résolu) et sert de base au projet 2.
2. Tout d'un bloc : même résultat final, mais rien d'utilisable avant la fin.
3. Solveurs spécialisés par taille : écarté, chaque taille serait un projet à part
   et les solutions ne seraient pas lisibles étape par étape.

Choix de ton partenaire humain : approche 1, tailles de 2 à 7.

## Conception

### 1. Modèle N×N (`crates/cube/src/ncube.rs`, nouveau)

- `NCube { n: usize, facelets: Vec<Color> }` : 6·N² facettes, ordre **U R F D L B**,
  chaque face lue ligne par ligne comme sur le patron (même convention que `-f`
  aujourd'hui ; pour N = 3, l'indexation est identique à `Facelets`).
- Géométrie en **coordonnées doublées** pour rester entier quel que soit N :
  une pièce a des coordonnées dans {-(N-1), -(N-3), …, N-1}. Généralise
  `facelet_geometry` en `facelet_geometry_n(n, i) -> (IVec3, IVec3)` ; réutilise
  `rotate90` tel quel.
- Mouvement générique `NMove { face: Face, depth: (u8, u8), turns: u8 }` : tourne les
  couches `depth.0..=depth.1` comptées depuis `face` (1 = couche extérieure).
  Notation : `R` = (1,1), `2R` = (2,2), `Rw` = (1,2), `3Rw` = (1,3), plus `'` et `2`.
  Rotations du cube entier `x y z` = (1,N) sur R, U, F.
- Application d'un mouvement : table de permutation des facettes, calculée par la
  géométrie (rotation des facettes dont la coordonnée sur l'axe est dans les couches
  visées) et mise en cache par (n, mouvement).
- Ponts avec l'existant : `Move` → `NMove` (couche 1) ; pour N = 3,
  `NCube` ↔ `Facelets` ↔ `CubieCube` via `to_facelets` / `from_facelets`.
- Parsing : `parse_nmoves(n, s)` et `parse_nfacelets(s)` (N déduit de la longueur 6·N²,
  refus si ce n'est pas un carré de 2 à 7).
- Mélange aléatoire N×N : mouvements de toutes profondeurs, sans annulations triviales.
  Longueur : 25 pour 3×3 (inchangé), environ 20·(N−2) au-delà, 11 pour le 2×2.

### 2. Validation d'un état peint

- Toutes tailles : chaque couleur apparaît exactement N² fois.
- N = 3 : en plus, `from_facelets` (pièces existantes, orientation, parité), avec ses
  messages d'erreur actuels.
- N impair ≥ 5 : les centres fixes (milieu de face) ont 6 couleurs différentes et
  opposées correctement.
- Autres tailles : seulement le comptage en projet 1. La détection complète des états
  impossibles des grands cubes arrive avec le solveur du projet 2.

### 3. Rendu (`crates/viewer/src/render.rs`)

- `draw_rubik` prend un `&NCube` et un tour en cours optionnel (`NMove`, t).
- Le cube est mis à l'échelle pour garder la même taille à l'écran quel que soit N.
- Corps noirs : seulement les pièces de surface (N³ − (N−2)³, soit 218 pour un 7×7).
- Pendant une animation, toutes les couches du mouvement tournent ensemble.

### 4. Visualiseur : trois modes

Un bandeau en haut indique le mode ; `Tab` passe de l'un à l'autre.

**Setup**
- Boutons « 2 … 7 » du panneau, ou `+` / `-` : nouvelle taille (cube résolu de cette
  taille). (Les chiffres sont réservés au pinceau, ci-dessous.)
- Palette des 6 couleurs à l'écran ; `1`…`6` ou clic sur la palette pour choisir le pinceau.
- Clic gauche sur une facette : la peindre (lancer de rayon caméra → facettes visibles).
  Glisser en dehors du cube : caméra, comme aujourd'hui.
- `Retour arrière` : annuler la dernière peinture. `Suppr` : remettre le cube résolu.
- Compteur par couleur (x / N²) pour voir ce qui manque.
- `Entrée` : valider. Si l'état est invalide, message explicite, on reste en Setup.
  Sinon on passe en Manipulation, et l'état est imprimé dans le terminal sous forme
  de chaîne `-f` pour pouvoir le relancer.

**Manipulation**
- Mouvements au clavier : `U R F D L B` (Maj = sens inverse), précédés d'un chiffre
  pour la couche (`2` puis `R` = `2R`), `W` pour la version large ; `X Y Z` rotations.
- Glisser à la souris sur une facette : tourne la couche qui passe par cette facette,
  dans le sens du geste (le geste est projeté sur les deux directions de la face ; la
  plus marquée choisit l'axe, donc la couche, et le signe donne le sens). Un quart de
  tour par geste. Glisser hors du cube : caméra.
- `Retour arrière` : annuler le dernier mouvement. `M` : mélange aléatoire de la taille courante.
- Historique des derniers coups affiché.
- `Entrée` : résoudre depuis l'état courant → mode Résolution. En projet 1, pour N ≠ 3,
  message « résolution N×N : à venir » et on reste en Manipulation.

**Résolution** : le mode actuel, inchangé (raccourcis, panneau des 7 étapes, bandeau),
mais l'état affiché est un `NCube`. `Tab` revient en Manipulation sur l'état affiché.

### 5. Lancement

- `rubik-viewer` sans option : comme aujourd'hui (3×3 mélangé, mode Résolution).
- `--size N` : cube N×N résolu, mode Setup.
- `-f` accepte 6·N² lettres (N déduit) ; `-s` accepte la notation N×N avec `--size`.

### 6. Tests

- Pour N = 2 à 7 : chaque mouvement d'ordre 4, `NMove` répété 4 fois = identité,
  chaque facette a une géométrie unique.
- N = 3 : `NCube` et `CubieCube` donnent les mêmes facettes pour les 18 mouvements et
  pour des séquences aléatoires (le pont avec le solveur est fidèle).
- Rotations `x y z` : composées avec leur inverse = identité ; une rotation de cube
  conserve l'état « résolu ».
- Parsing : notation N×N aller-retour, chaînes `-f` de longueur invalide refusées.
- Validation : comptage, centres des impairs, cas 3×3 impossibles déjà couverts.
- Les tests actuels restent verts.

## Décisions prises en relecture (à vérifier par ton partenaire humain)

- **Réorientation avant de résoudre un 3×3.** Après des tranches (`2R` = M) ou des
  rotations `x y z`, ou si les centres ont été peints ailleurs, le jaune n'est plus
  forcément en haut ni le vert devant ; or le solveur suppose cette orientation.
  Le visualiseur cherche les rotations de cube qui la rétablissent et les **anime en
  « étape 0 : orienter le cube »** avant les 7 étapes (jamais de saut silencieux). Si
  aucune rotation ne convient (centres mal disposés), l'état est refusé à la validation.
- **Coups tapés plus vite que l'animation** : mis en file d'attente, joués à la suite.
- **Changer de taille en Setup** (`+`, `-` ou boutons) remplace le cube par un cube résolu de cette
  taille ; ce changement ne s'annule pas avec `Retour arrière`.
- **Touche `M`** : elle déclenche aujourd'hui un mélange dans `main.rs` quel que soit
  l'état ; elle devient propre aux modes Manipulation et Résolution.
- **Mode de départ** : `-f` ou `-s` sur un 3×3 → Résolution (comme aujourd'hui) ;
  sur une autre taille → Manipulation.

## Décisions laissées au constructeur

- Disposition exacte de la palette, du compteur et du bandeau de mode.
- Algorithme de sélection par rayon (plan de chaque facette visible, la plus proche).
- Seuil de distance pour distinguer un clic d'un glissement.
- Structure interne des modules du visualiseur (découpage de `app.rs` en modes).

## Questions tranchées

- Manipulation : **clavier et souris** (glisser sur le cube pour tourner une couche).

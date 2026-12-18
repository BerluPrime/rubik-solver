# Rubik's Cube Solver 3D — Rust

Résout un Rubik's Cube 3x3 avec la **méthode débutant (couche par couche)** et
montre la résolution **étape par étape** : dans le terminal, ou en **3D animée**.

```
cargo run --release -p rubik-viewer        # visualiseur 3D
cargo run --release -p rubik-cli           # solveur en ligne de commande
cargo test --workspace                     # tests
```

## Organisation

```
crates/
├── cube/     bibliothèque, aucune dépendance
│   ├── moves.rs     faces, mouvements, notation Singmaster (R U R' U2)
│   ├── cubie.rs     modèle par pièces : permutation + orientation (Kociemba)
│   ├── facelet.rs   modèle par autocollants (54), conversion, validation
│   ├── geometry.rs  position 3D de chaque autocollant, rotations des couches
│   ├── scramble.rs  mélanges aléatoires reproductibles (graine)
│   ├── search.rs    IDDFS sur un alphabet d'algorithmes
│   └── solver.rs    les 7 étapes
├── cli/      binaire `rubik` : solution détaillée dans le terminal
└── viewer/   binaire `rubik-viewer` : rendu 3D animé (macroquad)
```

## Les 7 étapes

Le cube est tenu **blanc en bas, jaune en haut, vert devant**.

| # | Étape | Algorithmes | Comment le solveur la résout |
|---|---|---|---|
| 1 | Croix blanche | intuitif | tables de distances (parcours en largeur), arête par arête : chemin le plus court |
| 2 | Première couronne | `R U R'`, `F' U' F`, `R U2 R'`… | recherche de la plus courte combinaison de ces algorithmes, coin par coin |
| 3 | Deuxième couronne | `U R U' R' U' F' U F` / `U' L' U L U F U' F'` | idem, arête par arête |
| 4 | Croix jaune | `F R U R' U' F'` | point → L → ligne → croix |
| 5 | Arêtes jaunes | Sune `R U R' U R U2 R'` | aligne les arêtes avec les centres |
| 6 | Placement des coins jaunes | `U R U' L' U R' U' L` | 3-cycle de coins |
| 7 | Orientation des coins jaunes | `R' D' R D` | répété coin par coin, comme à la main |

Les étapes 2 à 6 ne cherchent pas parmi les 18 mouvements de base mais parmi
**les algorithmes de l'étape** (et leurs versions vues depuis les autres faces).
La solution s'écrit donc avec les mêmes algorithmes qu'un humain apprend, et
chaque sous-étape indique ceux qu'elle utilise.

Une solution fait en général 100 à 150 coups : c'est normal pour la méthode
débutant, qui privilégie la compréhension.

## Ligne de commande

```bash
rubik                                    # mélange aléatoire de 25 coups
rubik --seed 7                           # mélange reproductible
rubik -s "R U R' U' F2 D L2 B'"          # ton mélange
rubik -f UUUUUUUUURRRRRRRRRFFFFFFFFFDDDDDDDDDLLLLLLLLLBBBBBBBBB
rubik -n                                 # afficher le patron du cube après chaque étape
rubik --plain                            # sans couleurs ANSI
```

`-f` prend les 54 facettes face par face, dans l'ordre **U R F D L B**, chaque
face lue ligne par ligne comme sur le patron. Chaque lettre désigne la face dont
le centre a cette couleur : U jaune, R orange, F vert, D blanc, L rouge, B bleu.
Un cube impossible (coin tourné, arête retournée, deux pièces échangées) est refusé.

## Visualiseur 3D

Accepte les mêmes options `--seed`, `-s` et `-f`.

| Touche | Action |
|---|---|
| `Espace` | lecture / pause (courte pause entre deux étapes) |
| `←` / `→` | coup précédent / suivant |
| `↑` / `↓` (ou `P` / `N`) | étape précédente / suivante |
| `R` / `Fin` | revenir au mélange / aller à la fin |
| `+` / `-` | vitesse |
| `M` | nouveau mélange |
| `H` | afficher / masquer l'aide |
| souris | glisser pour tourner, molette pour zoomer |

Le panneau de gauche liste les 7 étapes avec leur nombre de coups et les
sous-étapes de l'étape en cours. Le bandeau du bas montre l'algorithme utilisé et
met en surbrillance le coup joué.

## Tests

- tables de mouvements : ordre 4 de chaque face, `(R U)` d'ordre 105, sexy move d'ordre 6 ;
- conversion pièces ↔ facettes aller-retour, détection des cubes impossibles ;
- **géométrie 3D ↔ tables de mouvements** : faire tourner les autocollants en 3D
  donne exactement les couleurs calculées par le modèle (l'animation est donc fidèle) ;
- 60 mélanges aléatoires et le superflip : chaque étape atteint bien son objectif
  et le cube finit résolu.

## Pistes

- Méthode CFOP (F2L, OLL, PLL) ou solveur optimal (Kociemba, deux phases) en mode « expert »
- Saisie de l'état du cube à la souris dans le visualiseur
- Export web (macroquad compile vers WebAssembly)

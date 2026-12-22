# Rubik's Cube Solver 3D — Rust

Résout un Rubik's Cube de **2×2 à 7×7** : la **méthode débutant (couche par couche)**
pour le 3×3, la **réduction** pour les grands cubes. La résolution se montre
**étape par étape**, dans le terminal ou en **3D animée**.

Le visualiseur accepte aussi des cubes de **2×2 à 7×7** : on peut les peindre
facette par facette et les manipuler au clavier ou à la souris.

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
│   ├── ncube.rs     cube N×N (2 à 7) par facettes, mouvements de couches
│   ├── nmove.rs     notation N×N (2R, Rw, 3Rw, x y z), mélanges N×N
│   ├── nvalidate.rs validation d'un cube peint, orientation standard, pont 3×3
│   ├── nsolve.rs    résolution N×N : 2×2, 3×3, réduction des grands cubes
│   ├── scramble.rs  mélanges aléatoires reproductibles (graine)
│   ├── search.rs    IDDFS sur un alphabet d'algorithmes
│   └── solver.rs    les 7 étapes
├── cli/      binaire `rubik` : solution détaillée dans le terminal
└── viewer/   binaire `rubik-viewer` : rendu 3D animé (macroquad)
    ├── shell.rs     les trois modes : Setup, Manipulation, Résolution
    ├── setup.rs     peinture des facettes
    ├── play.rs      manipulation au clavier
    ├── pick.rs      souris → facette visée, direction d'un glissement
    ├── anim.rs      file d'attente des mouvements animés
    ├── player.rs    lecture de la solution étape par étape
    └── render.rs    dessin du cube N×N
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

## Les étapes des grands cubes

Un cube 4×4 à 7×7 est ramené à un 3×3 (**réduction**), puis résolu comme ci-dessus.
Le 2×2 se résout en étapes sur ses coins. Pour n ≥ 4 :

1. **Centres** : chaque centre est rempli par des commutateurs sur les couches
   intérieures (`r U l' U' r' U l U'`), face après face.
2. **Arêtes** : les arêtes sont appariées par groupes (insertions `r U r'`),
   jusqu'à ce que chaque arête du 3×3 virtuel soit complète.
3. **Deux dernières arêtes** : les deux dernières arêtes se placent avec
   `Dw R F' U R' F Dw'` ; une arête retournée se corrige avec `R U R' F R' F' R`.
4. **Résolution 3×3** : le cube réduit est résolu par les 7 étapes. Deux
   **parités** n'existent que sur les cubes pairs, et sont traitées au moment où elles
   apparaissent :
   - **parité OLL**, à la **croix jaune** : une arête retournée seule,
     corrigée par `r2 B2 U2 l U2 r' U2 r U2 F2 r F2 l' B2 r2` ;
   - **parité PLL**, à l'**alignement des arêtes jaunes** : deux arêtes échangées,
     corrigées par `r2 U2 r2 Uw2 r2 u2`.
5. **2×2** : sur un 2×2 seul, les coins sont placés et orientés directement.

Chaque algorithme est annoncé avec la sous-étape qui l'utilise ; les tests vérifient
chacun par son effet sur le cube.

## Ligne de commande

```bash
rubik                                    # mélange aléatoire de 25 coups
rubik --seed 7                           # mélange reproductible
rubik --size 5 --seed 7                  # cube 5x5 (2 à 7, 3 par défaut)
rubik --size 4 -s "Rw U 2R' F"           # mélange en notation N×N
rubik -s "R U R' U' F2 D L2 B'"          # ton mélange
rubik -f UUUUUUUUURRRRRRRRRFFFFFFFFFDDDDDDDDDLLLLLLLLLBBBBBBBBB
rubik -n                                 # afficher le patron du cube après chaque étape
rubik --plain                            # sans couleurs ANSI
```

`-f` prend 6·N² facettes (54 pour un 3×3, N déduit de la longueur) face par face, dans l'ordre **U R F D L B**, chaque
face lue ligne par ligne comme sur le patron. Chaque lettre désigne la face dont
le centre a cette couleur : U jaune, R orange, F vert, D blanc, L rouge, B bleu.
Un cube impossible (coin tourné, arête retournée, deux pièces échangées) est refusé.

## Visualiseur 3D

```bash
rubik-viewer                      # 3x3 mélangé, mode Résolution
rubik-viewer --size 5             # 5x5 résolu, mode Setup (pour le peindre)
rubik-viewer -s "R 2R 3Rw x" --size 6
rubik-viewer -f <6·N² lettres>    # N déduit de la longueur (24, 54, 96, 150, 216 ou 294)
```

Accepte aussi `--seed`. Un 3×3 s'ouvre en Résolution, les autres tailles en
Manipulation. Trois modes, `Tab` pour passer de l'un à l'autre :

**Setup** — peindre le cube.

| Action | Effet |
|---|---|
| clic sur une facette | la peindre avec la couleur choisie |
| `1`…`6` ou clic sur la palette | choisir la couleur (jaune, orange, vert, blanc, rouge, bleu) |
| `+` / `-` ou boutons 2…7 | changer la taille (deux appuis si le cube est déjà peint) |
| `Retour arrière` / `Suppr` | annuler / revenir au cube résolu |
| `Entrée` ou `Tab` | valider : compte des couleurs, centres, et pour le 3×3 validité complète. L'état est imprimé dans le terminal sous forme `-f …` |

**Manipulation** — tourner les couches.

| Action | Effet |
|---|---|
| glisser sur le cube | tourne la couche sous le doigt, dans le sens du geste |
| `u r f d l b` | quart de tour horaire (majuscule = sens inverse) |
| `2`…`7` puis une lettre | une couche intérieure (`2R`) |
| `w` puis une lettre (`3 w r` = `3Rw`) | plusieurs couches |
| `x y z` | tout le cube |
| `Retour arrière` / `m` | annuler / mélanger |
| `Entrée` | résoudre depuis l'état courant (3×3) |

Les lettres et chiffres sont lus tels qu'ils sont tapés : un clavier AZERTY
fonctionne sans `Maj` (`é` = 2, `"` = 3…).

**Résolution** — lecture étape par étape. Si le cube n'est pas tenu jaune en haut
et vert devant (après des rotations ou une peinture « tournée »), une **étape 0**
anime d'abord la rotation du cube entier.

| Touche | Action |
|---|---|
| `Espace` | lecture / pause (courte pause entre deux étapes) |
| `←` / `→` | coup précédent / suivant |
| `↑` / `↓` (ou `P` / `N`) | étape précédente / suivante |
| `R` / `Fin` | revenir au mélange / aller à la fin |
| `+` / `-` | vitesse |
| `M` | nouveau mélange |
| `H` | afficher / masquer l'aide |

Partout : glisser hors du cube (ou clic droit) pour tourner la vue, molette pour zoomer.

Le panneau de gauche liste les étapes avec leur nombre de coups et les
sous-étapes de l'étape en cours. Le bandeau du bas montre l'algorithme utilisé et
met en surbrillance le coup joué.

## Tests

- tables de mouvements : ordre 4 de chaque face, `(R U)` d'ordre 105, sexy move d'ordre 6 ;
- conversion pièces ↔ facettes aller-retour, détection des cubes impossibles ;
- **géométrie 3D ↔ tables de mouvements** : faire tourner les autocollants en 3D
  donne exactement les couleurs calculées par le modèle (l'animation est donc fidèle) ;
- cube N×N : le modèle par facettes redonne le modèle 3×3 sur tous les mouvements,
  chaque mouvement de 2×2 à 7×7 est d'ordre 4, notation aller-retour, validation
  (comptage, centres miroir, cubes 3×3 impossibles), gestes de souris ;
- 60 mélanges aléatoires et le superflip : chaque étape atteint bien son objectif
  et le cube finit résolu.

## Pistes

- Méthode CFOP (F2L, OLL, PLL) ou solveur optimal (Kociemba, deux phases) en mode « expert »
- Solveur N×N plus court (méthodes avancées, tables de parités) ou 8×8 et plus
- Export web (macroquad compile vers WebAssembly)

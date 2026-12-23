# DISPLAY-P01-C1 — Résultat de capitalisation

Statut : **candidat validé localement, commit local uniquement, aucun push.**
Base : `9ea92c068795f4e924b4cb9dd50cbb9ff13d3ef5`.
Branche : `feat/display-p01-c1`.

## Périmètre exact

- `src/presentation_geometry.rs` : nouvelle primitive interne de géométrie de
  présentation (Fit historique avec deux arrondis, Integer strict, repli Fit
  explicite, mapping demi-ouvert, rejet des non-finis).
- `src/viewport.rs` : délégation de `Viewport` à la primitive commune.
- `src/presentation.rs` : résolution unique partagée entre présentation et
  `PixelGameHost` ; `PixelFitPresentation::map_point` délégué.
- `src/pixel_game_host.rs` : mapping souris/tactile de l'enfant, préservation de
  l'id, de la phase et de l'ordre ; présentation fondée sur le framebuffer
  effectif après update.
- `src/input.rs` : provenance surface privée, remapping après changement de
  géométrie, reset sur perte de focus et `CursorLeft`.
- `src/platform.rs` : mapping des événements fondé sur le viewport réellement
  présenté, fenêtre principale et fenêtres d'outil ; remapping au début de frame.
- `ARCHITECTURE.md` : documentation du contrat interne.
- `docs/investigations/display-r01-contract-review.md` : contre-revue R01.
- `docs/investigations/display-consumer-measurements.md` : mesures empiriques
  consommatrices transmises par Pirates P2-X3-S2-A1.

Aucune structure publique existante modifiée, aucune signature publique
changée, aucune dépendance ajoutée.

## Validations exécutées sur le candidat

| Contrôle | Résultat |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo test --locked` | PASS, 476 tests |
| `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| `cargo check --locked --target wasm32-unknown-unknown` | PASS |
| `cargo clippy --locked --all-targets --target wasm32-unknown-unknown -- -D warnings` | PASS |
| `git diff --check` | PASS |
| Oracle différentiel intégral | 10 741 lignes ; 1 624 lignes de diff = 812 paires, toutes NaN ; aucune autre différence |

Les journaux bruts sont dans `/tmp/opencode/display-p01/capitalization/`.
Le rapport R01 et le bundle C1 antérieur restent dans
`/tmp/opencode/display-p01/`.

## Limitations résiduelles

- La réaffectation du framebuffer enfant reste une échappatoire non supportée :
  l'input demeure dans l'espace déclaré `self.size` pour rester cohérent avec le
  `Frame` enfant, tandis que la présentation suit la taille effective après
  update. Les deux espaces peuvent diverger durablement si l'enfant conserve une
  autre taille.
- Une réaffectation de framebuffer pendant `Game::update` peut laisser une frame
  de transition entre l'input et la présentation.
- Le remapping au début de frame corrige les coordonnées stockées ; il ne
  réécrit pas les événements déjà consommés dans la frame en cours.
- `Viewport.scale` reste une observation `f64` ; la géométrie autoritaire est le
  rectangle et le mapping par axe.
- Les échelles Fit fractionnaires restent possibles et produisent des blocs de
  pixels inégaux. Ce n'est pas traité ici.
- Aucun DPR, contrôle de fenêtre ou plein écran n'est exposé.

## Qualifications runtime non effectuées

- Fenêtre native réelle : redimensionnement, plein écran, DPI 100/125/150/200,
  clic après resize sans mouvement du pointeur.
- Fenêtre d'outil réelle : resize et mapping pointeur/tactile.
- Navigateur Web réel : canvas CSS, DPR, plein écran, tactile multi-contact.
- Runtime WASM : seule la compilation et Clippy ont été validés.
- GPU, présentation, vsync et frame time : aucune mesure dans cette session.
- Mobile, orientation, safe areas et facteurs DPR élevés.

## Proposition minimale de qualification runtime

### Natif

1. Lancer un jeu représentatif (960×540) aux DPI 100 %, 125 %, 150 % et 200 %.
2. Tester une fenêtre à l'échelle entière 1×, 2× si l'écran le permet, et le
   plein écran.
3. Redimensionner sans déplacer le pointeur, puis cliquer : la cible doit
   correspondre au pixel affiché.
4. Vérifier visuellement l'uniformité des blocs en mode Integer.
5. Ouvrir une fenêtre d'outil, la redimensionner, vérifier le pointeur et un
   contact tactile simulé si disponible.

### Web

1. Servir une page avec contraintes CSS (`max-width`/`max-height`) aux DPR 1,
   1,25, 2 et 3 si accessibles.
2. Vérifier `canvas.width/height` contre la taille CSS, le mapping du pointeur et
   les frontières/letterbox.
3. Entrer et sortir du plein écran, puis redimensionner.
4. Tester multi-touch : départ dedans, sortie, `Ended`, `Cancelled` ; vérifier
   id, phase et ordre.
5. Exécuter réellement le build WASM dans Chromium avec WebGPU ; consigner
   l'adaptateur et toute erreur console.

Critères : aucun clic sur une coordonnée périmée, aucune touche terminale perdue,
aucun id réordonné, blocs uniformes en Integer, aucun crash de surface.

# DISPLAY-R01 — Contre-revue et qualification du contrat d'affichage

Statut : **rapport de qualification. Aucun code moteur ou jeu modifié. Aucune migration. HOLD après restitution.**
Révision inspectée : `9ea92c068795f4e924b4cb9dd50cbb9ff13d3ef5` (`origin/main`), arbre initialement propre.
Rapport précédent : DISPLAY-R00 (investigation, non persistée dans le dépôt).

---

## 0. Verdict

- Les conclusions factuelles de R00 sur l'état des mécanismes sont globalement confirmées, avec plusieurs corrections de précision (voir §1).
- Les décisions retenues par l'utilisateur ne sont contredites par aucune preuve objective. Deux **recommandations** de R00 sont en revanche contestées : « entier par défaut pour le pixel art » et « plafond ×1 sur WSLg / ×2 sur GPU ». Elles dépassent les mesures disponibles et l'une contredit la décision de préserver strictement Fit par défaut.
- Le plus petit contrat compatible avec les consommateurs existants est **purement additif** : une géométrie de présentation pure (`Fit` compatible + `Integer` opt-in), et le mapping d'entrée de `PixelGameHost`. Aucun champ ajouté à `EngineConfig` ou `Frame` n'est nécessaire pour cette première étape.
- Un contrôle d'affichage (plein écran, taille, DPR) reste un besoin réel, mais il doit être un contrat séparé, avec une sémantique demandé/accepté/refusé/observé, et non un champ ajouté à `Frame`.
- Aucune politique automatique de résolution ne peut être déduite des mesures WSLg. Le protocole de qualification proposé traite chaque environnement séparément.

---

## 1. État réel du dépôt et contre-revue de R00

### 1.1 État vérifié

| Vérification | Résultat |
|---|---|
| `HEAD` | `9ea92c0…` |
| `origin/main` | `9ea92c0…` (identique) |
| branche locale `main` | `7d081e7…`, ancienne (468 commits en arrière) |
| `git status` | propre avant ce rapport |
| pin GPE de `pirates-p2x1-da1deb3` | `9ea92c0…` (`Cargo.toml:43`, `Cargo.lock`) |
| pin GPE de `gpe_pirates_reborn` | `8cbceda…` (`Cargo.toml:22`, `Cargo.lock`) |
| pin GPE de `gpe_arcade` | `798ddb1…`, branche divergente : ancêtre commun `7177eb7`, 6 commits côté 9ea92c0 et 13 côté Arcade |
| `Cargo.toml` moteur | `gotoo-pixel-engine 0.2.0`, Rust 2024, wgpu 30.0.0, winit 0.30.13 |

Le diff `8cbceda..9ea92c0` ne touche, côté affichage, que `src/platform.rs` (cycle de focus) et `src/renderer.rs` (`ConfigureSurface` limité au natif). `src/viewport.rs`, `src/presentation.rs`, `src/pixel_game_host.rs`, `web/` et le manifeste sont inchangés. Les conclusions géométriques de R00 valent donc identiquement pour les deux révisions.

### 1.2 Conclusions de R00 confirmées

| Affirmation R00 | Vérification |
|---|---|
| Deux espaces : framebuffer logique `F`, surface physique `S` | `Frame.surface_size = size_from_physical(window.inner_size())` ; `EngineConfig.window_*` est logique (`platform.rs:43-50`, `126-137`, `711-718`) |
| `pixel_art_scale` ne fait pas de snapping entier | Mathématiquement identitaire : la branche entière ne s'active que si `raw` est déjà entier. Vérifié indépendamment sur 0,5 / 1,5 / 2,0 / 2,25 / 2,999… / 3,0 / 3,000…4 / 1,666… : toujours `raw` |
| Trois géométries coexistent | `Viewport` (`viewport.rs:134-204`), `PixelPresentation` (`presentation.rs:8-36`), `PixelFitPresentation` (`41-76`) |
| `PixelGameHost` ne mappe pas l'entrée enfant | `update_child` passe `host.input` inchangé et `Viewport::new(self.size, self.size)` (`pixel_game_host.rs:53-64`) |
| Aucun contrôle/état d'affichage public | Pas de DPR, plein écran ou taille de fenêtre dans `Frame` ; plein écran natif interne (`platform.rs:1162-1182`) |
| Divergence native/Web | Raccourci natif vs `web/fullscreen.js` ; CSS et boot dupliqués par consommateur |
| Pas de persistance moteur | Aucun réglage d'affichage stocké |
| Pas de mesure de présentation dans les diagnostics | Contrat diagnostics : les frames/présents réussis sont hors événements (`ENGINE_DIAGNOSTICS_ARCHITECTURE_CONTRACT.md:512`) |
| `PixelGameHost` sans test dans le dépôt | `rg PixelGameHost` ne trouve que la source et des documents |
| `Viewport`/`presentation` testés | 21 tests unitaires (17 viewport, 4 presentation) |
| Mobile partiellement hors contrat | Spec tactile : resize/orientation/safe areas préparés, intégration CSS non requise (`GPE_TOUCH_CONTROLS_SPEC_v0.3.md:805-867`) |

### 1.3 Corrections et contestations de R00

| N° | Affirmation R00 | Verdict R01 | Preuve / raison |
|---|---|---|---|
| C1 | « 16 fichiers consommateurs » construisent `EngineConfig` | **CORRIGÉ** | 34 fichiers / 39 sites littéraux sur les 9 dépôts inspectés : 17 fichiers dans le dépôt moteur (exemples/tests compris), 2 Arcade, 3 Pirates p2x1, 1 Pirates P1, 1 Druid, 8 Barbarian, 1 Boulderdash, 1 Smog, 0 Sorcery |
| C2 | « Pas de champ à ajouter à `Frame` » implicite | **CORRIGÉ** | 5 littéraux `Frame` dans les tests Arcade (`games/snake/game.rs:1660,1836,1859,1971,2418`) + `tests/frame_api.rs:16` + usages internes (`platform.rs:457`, `pixel_game_host.rs:54`, `ui/pause.rs:326`, `demo.rs:146`, `ui/menu_consumer_tests.rs:27`) |
| C3 | `Viewport` = fit fractionnaire | **CONFIRMÉ, précisé** | `Viewport.scale` est `f64` ; `PixelPresentation.scale` est `u32` ; `map_surface_position` prend des coordonnées `f64`, `PixelPresentation::map_point` des `i32` |
| C4 | `present_pixel_surface` = entier | **CONFIRMÉ, précisé** | Aucun downscale : retourne `None` si `k = 0` (`presentation.rs:96-98`) |
| C5 | Le mapping Web est géré par winit | **CONFIRMÉ, nuancé** | winit calcule la taille physique via `ResizeObserver` (`device-pixel-content-box`, ou repli `content_rect × scale_factor` sur Safari) ; GPE ne voit que `inner_size()` |
| C6 | Plein écran Web impossible en Rust | **CONTESTÉ** | winit Web implémente `set_fullscreen` via `canvas.requestFullscreen()` (`winit-0.30.13/src/platform_impl/web/window.rs:289-303`) ; la contrainte réelle est le geste utilisateur et l'asynchronisme |
| C7 | « Échelle entière par défaut pour le pixel art » (R00 R2) | **CONTESTÉ** | Contredit la décision « préserver strictement Fit par défaut ». Fit est déjà fractionnaire ; Integer doit rester opt-in |
| C8 | « WSLg ×1, GPU ×2 » (R00 R3) | **CONTESTÉ** | Repose sur des relevés ponctuels WSLg ; généraliser serait contraire à la décision retenue. Ce sont des hypothèses à qualifier, pas une politique |
| C9 | « La présentation croît superlinéairement avec la surface » | **À REQUALIFIER** | Deux points ponctuels (×1/×2) ne définissent pas une courbe ; hypothèse à tester, pas conclusion |
| C10 | Budget 60 FPS = 16,7 ms | **PRÉCISÉ** | C'est une cible, pas une mesure ; la période dépend du refresh (60/120/144 Hz) et du vsync |
| C11 | `W = F × k / DPR` | **CONFIRMÉ comme cible, nuancé** | Suppose que la taille logique demandée est honorée ; le WM, le CSS ou le zoom navigateur peuvent la borner. Il faut distinguer demandé et observé |
| C12 | Arcade WSL : fenêtre 960×612, host 1280×720 donc `k = 0,75` | **CONFIRMÉ, dérivé** | `HOST_SIZE = 1280×720` (`high_res.rs:44-47`), workaround WSL `960×612` (`gpe_arcade/src/main.rs:51-57`). Calcul : min(960/1280, 612/720) = 0,75 |
| C13 | Une API `DisplayState/DisplayRequest` dans le contrat minimal | **REQUALIFIÉ** | Prématuré : formaliser les invariants d'abord. La compatibilité impose de chercher des variantes sans champs ajoutés |

### 1.4 Décisions retenues, challengées

| Décision | Verdict R01 | Preuve / nuance |
|---|---|---|
| Préserver Fit par défaut | **MAINTENIR** | Aucune preuve ne justifie un changement de comportement ; toute modification serait une régression pour les jeux actuels. Exiger une compatibilité bit-à-bit des sorties Fit existantes |
| Integer opt-in et par surface | **MAINTENIR** | Arcade a besoin de Fit pour l'UI et d'Integer pour le jeu enfant ; une politique globale est insuffisante |
| Séparer contenu, géométrie, contrôle | **MAINTENIR** | Trois mécanismes distincts, trois lacunes distinctes ; les fusionner reproduirait la confusion actuelle |
| Ne pas généraliser WSLg | **MAINTENIR** | Les chiffres WSLg sont ponctuels et liés à un compositeur logiciel ; chaque environnement doit être qualifié séparément |
| Persistance consommateur | **MAINTENIR** | Aucun schéma de réglages moteur n'existe ; `LocalStorage` est déjà une capability par jeu |
| Choix manuel prioritaire | **MAINTENIR, nuancé** | « Prioritaire » signifie préservé et rapporté, pas nécessairement réalisable : une contrainte physique peut borner. Il ne doit jamais être écrasé silencieusement |
| Aucune migration Pirates | **MAINTENIR** | `pirates-p2x1` pinne déjà 9ea92c0 ; `gpe_pirates_reborn` pinne 8cbceda mais aucun delta de géométrie n'existe entre les deux |
| Framebuffer dynamique et Shell hors périmètre | **MAINTENIR** | Ils exigeraient de résoudre d'abord la boucle `framebuffer → request_inner_size` et l'ordre des overlays |

Aucune décision retenue n'est contredite par une preuve objective. Les contestations portent sur deux recommandations de R00, pas sur les décisions.

---

## 2. Invariants géométriques

### 2.1 Définitions

```text
F = (fw, fh)      taille de la source (framebuffer du jeu ou de l'UI), entiers > 0
R = (rx, ry, rw, rh)  bornes cibles dans l'espace hôte, rw/rh entiers >= 0
P ∈ { Fit, Integer, IntegerThenFit? }
```

La géométrie résolue est :

```text
G = {
  source: F,
  target: R,
  dest:   Rect,        // zone effectivement dessinée
  policy: P,
  outcome: Presented | EmptySource | EmptyTarget | NoIntegerScale,
  scale:  Ratio,       // observation exacte num/den, pas la vérité géométrique
}
```

La **géométrie autoritaire** est le rectangle `dest` et la formule de mapping par axe. `scale` n'est qu'une vue dérivée ; aucun calcul de pixels ne doit dépendre d'un `f64` de scale.

### 2.2 Résolution Fit

Si `fw=0` ou `fh=0` → `EmptySource`, `dest` vide.
Si `rw=0` ou `rh=0` → `EmptyTarget`, `dest` vide.

Sinon, comparaison exacte `rw * fh` vs `rh * fw` (u64/u128, sans float) :

- si `rw * fh <= rh * fw` : largeur limitante
  - `dw = rw`
  - `dh = round_half_up(fh * rw, fw)`
- sinon : hauteur limitante
  - `dh = rh`
  - `dw = round_half_up(fw * rh, fh)`

Puis : `dw = clamp(dw, 1..=rw)`, `dh = clamp(dh, 1..=rh)` (si la cible permet au moins 1).
Centrage : `dx = rx + floor((rw - dw) / 2)`, `dy = ry + floor((rh - dh) / 2)`.

Note de compatibilité : `Viewport::new` calcule aujourd'hui en `f64` puis arrondit chaque dimension. La formule entière ci-dessus doit être comparée à l'ancienne sortie sur un corpus avant substitution ; un écart de ±1 pixel est possible en cas d'erreur d'arrondi flottante. P01 doit le mesurer, pas le supposer.

### 2.3 Résolution Integer

```text
kx = rw / fw   (division entière)
ky = rh / fh
k  = min(kx, ky)
```

- si `k >= 1` : `dw = fw * k`, `dh = fh * k` (multiplication vérifiée), centrage identique, `scale = k/1`.
- si `k = 0` : aucune échelle entière ne tient (voir §2.4).

Propriété attendue : pour tout point cible du rectangle affiché, `source = ((p - dest.origin) / k)` ; chaque cellule source possède exactement `k × k` points cibles et le retour arrière est exact.

### 2.4 Comportement lorsque aucune échelle entière ne tient

C'est le cas dès qu'une dimension de la cible est inférieure à la dimension correspondante de la source (`rw < fw` ou `rh < fh`), même si l'autre dimension est grande.

Options :

| Option | Résultat | Avantages | Inconvénients |
|---|---|---|---|
| A. `Integer` strict | `NoIntegerScale`, rien n'est présenté (fond seul) | aucune dégradation cachée ; invariant pixel respecté | contenu invisible dans une petite fenêtre |
| B. `IntegerThenFit` explicite | repli Fit, outcome `PresentedViaFit` | contenu visible | downscale fractionnaire ; l'appelant doit l'avoir demandé |
| C. `IntegerClip` | `dest = R`, source rognée | remplit l'espace | nouvelle sémantique de crop, hors périmètre |
| D. `IntegerAtLeastOne` avec débordement | `k=1`, `dest` déborde la cible | taille pixel constante | contenu hors écran, invalide |

**Recommandation** : A est le comportement par défaut de la politique Integer. B est une variante opt-in distincte (`IntegerThenFit`), jamais un repli silencieux. C et D sont rejetés en v0. L'outcome doit exposer la meilleure géométrie Fit calculée (`best_fit`) pour que le consommateur puisse décider sans recalculer.

Si `k >= 1`, le letterboxing restant est normal et ne déclenche aucun repli.

### 2.5 Mapping

Domaine : rectangle `dest`, convention **demi-ouverte** :

```text
x ∈ [dx, dx + dw)  et  y ∈ [dy, dy + dh)
```

Hors de ce domaine (letterbox, bord droit/bas exact, coordonnée négative) → `None`.

Pour un point cible `(px, py)` :

```text
local_x = px - dx
sx = floor(local_x * fw / dw)
sy = floor(local_y * fh / dh)
puis clamp sx ∈ [0, fw-1], sy ∈ [0, fh-1]
```

- Pour des coordonnées entières, utiliser l'arithmétique entière (u64/u128).
- Pour des coordonnées `f64` (souris/tactile), rejeter explicitement `NaN` et `±Infinity` **avant** toute comparaison ou cast. Le code actuel ne le fait pas : `NaN` traverse les comparaisons puis `NaN as i32` vaut 0, ce qui produit `Some((0,0))`. C'est un défaut confirmé du primitive existante.
- La précision `f64` est suffisante pour les tailles usuelles ; aux valeurs extrêmes, le contrat doit définir une limite supportée et un comportement saturé sans panique.

### 2.6 Invariants

| ID | Invariant |
|---|---|
| I1 | Déterminisme : mêmes entrées → même sortie, sans dépendance à l'ordre ou à l'heure |
| I2 | Contenance : en `Presented`, `dest ⊆ R` |
| I3 | Ratio : l'écart `abs(dw*fh - dh*fw)` est borné par le max des dimensions (erreur d'arrondi d'au plus 1 pixel sur une dimension) |
| I4 | Centrage déterministe : le reste est réparti selon `floor`, jamais selon un arrondi flottant |
| I5 | Domaine demi-ouvert : `[dx, dx+dw) × [dy, dy+dh)` |
| I6 | Totalité : tout point du domaine a une image dans `[0, fw) × [0, fh)` ; tout point hors domaine a `None` |
| I7 | Non-fini : `NaN`, `+∞`, `-∞` → `None` |
| I8 | Entier upscale : chaque cellule source `s` a pour préimage exacte `[dx + s*k, dx + (s+1)*k) × …`, et le round-trip redonne `s` |
| I9 | Couverture entière : l'union des préimages des cellules source recouvre exactement `dest` en upscale entier |
| I10 | Downscale documenté : en Fit `k<1`, certaines cellules source n'ont aucune préimage ; ce n'est pas une erreur |
| I11 | Idempotence : à `F = R`, `dest = R`, mapping identité |
| I12 | Sûreté numérique : aucune panique/overflow pour des tailles `u32` extrêmes ; outcome explicite ou saturation documentée |

---

## 3. Mapping souris/tactile de PixelGameHost

### 3.1 Chaîne de coordonnées actuelle

```text
surface hôte S_h
   │ Viewport_h  (platform.rs, event-time)
   ▼
framebuffer hôte F_h  ── input stocké par Input
   │ PixelFitPresentation (dans PixelGameHost::update_and_present_fit)
   ▼
framebuffer enfant F_c
```

Aujourd'hui, `PixelGameHost::update_child` donne à l'enfant :

```text
input       = host.input          // coordonnées F_h
surface_size= F_c
viewport    = identity(F_c)
```

Le premier étage est correct (la plateforme mappe `S_h → F_h`). Le deuxième manque : l'enfant lit des coordonnées `F_h` comme si elles étaient `F_c`.

### 3.2 Contrat proposé

- Composer explicitement : `p_c = presentation.map_point(p_h)`.
- Construire un snapshot d'`Input` enfant (clone) avec :
  - souris : `mouse_position` mappée ou `None` ;
  - chaque `Touch` : `id` et `phase` conservés, `position` mappée ou `None` ;
  - clavier, boutons souris, molette, gamepad, texte : inchangés.
- `surface_size` enfant = `F_c` et `viewport` enfant = identité : l'enfant voit une surface virtuelle égale à son framebuffer. Le host possède la géométrie externe. C'est cohérent avec la définition actuelle de `Frame` et cela évite d'exposer une géométrie composite à des jeux qui n'en ont pas besoin.
- `PixelGameHost` continue de retourner la géométrie de présentation au host pour son HUD.
- Aucun changement d'API publique nécessaire : `Input` est en lecture seule pour les consommateurs, et ses setters sont `pub(crate)` (`input.rs:499-509`). Le host peut donc remapper en interne.

### 3.3 Frontières et letterboxing

- Point dans le letterbox du host : déjà `None` en entrée, donc jamais transmis.
- Point dans le letterbox de l'enfant (dest plus petit que les bornes) : `None` pour l'enfant.
- Bord droit/bas exact : exclu.
- Contact tactile commencé dedans puis sorti : position `None`, `id` et phase `Moved` conservés.
- Contact commencé dehors puis entré : `id` conservé ; position `Some` seulement dans le domaine.
- `Ended`/`Cancelled` hors domaine : ne jamais supprimer l'événement ni l'id ; position `None`.
- Multi-touch : mapper chaque contact indépendamment, préserver l'ordre.
- Boutons souris : l'état pressed/released reste transmis même si la position est `None` ; le jeu décide.

### 3.4 Resize et péremption

Défaut actuel : `Input.mouse_position` est stocké en coordonnées framebuffer et **persiste** entre les frames. Un `WindowEvent::Resized` met à jour le viewport du renderer mais ne recompute ni ne vide cette position. Un clic juste après un resize peut donc viser l'ancienne coordonnée.

Les touches, elles, sont remises à zéro à chaque frame (`advance_frame`), mais peuvent être périmées dans la frame où survient le resize.

Options, par ordre de robustesse :

| Option | Effet | Changement public |
|---|---|---|
| R-a. Conserver la position brute surface et remapper à la frame avec la géométrie courante | correct, préserve le survol | aucun (état privé d'`Input` + méthode crate) |
| R-b. Vider souris/touches sur `Resized` | sûr, perd le survol et une frame de contact | aucun (comportement) |
| R-c. Ne rien faire, documenter | one-frame stale | aucun, mais échoue le critère d'acceptation |

**Recommandation** : R-a si P01 peut le faire sans ajouter de champ public ; sinon R-b. R-c est rejeté pour un jeu qui utilise le pointeur.

Le même problème se répète un étage plus haut pendant un resize de fenêtre hôte : la géométrie de présentation enfant peut avoir changé entre l'événement d'entrée et la frame. La composition doit donc être faite au moment de la frame, avec la géométrie retournée par la présentation courante, pas avec une géométrie mémorisée à l'événement.

### 3.5 Matrice d'acceptation PixelGameHost

| ID | Entrée | Attendu |
|---|---|---|
| H01 | curseur au centre du rect enfant, k entier | coordonnée enfant exacte |
| H02 | curseur dans le letterbox du host | souris `None` |
| H03 | curseur dans le letterbox enfant | souris `None` |
| H04 | contact Started dedans | id/phase conservés, position `Some` |
| H05 | contact Moved dehors | id/phase conservés, position `None` |
| H06 | contact Ended/Cancelled dehors | événement conservé, position `None` |
| H07 | deux contacts, un dedans, un dehors | mapping indépendant, ordre préservé |
| H08 | resize entre l'événement et la frame | aucune coordonnée périmée utilisée |
| H09 | fit fractionnaire, coin droit/bas | pas d'off-by-one, bord exclus |
| H10 | enfant 1×1, host immense | tous les points dedans → (0,0) |
| H11 | bornes de présentation nulles | toutes positions `None` |
| H12 | clavier/manette/molette/texte pendant le mapping | inchangés |
| H13 | boutons souris pressés avec position `None` | boutons conservés |

---

## 4. Sémantique asynchrone des demandes d'affichage

### 4.1 Modèle

```text
Preference (persistée, consommateur) = { mode, taille?, politique? }
Request (session)                   = { generation, intent }
PlatformAck                         = Accepted | Rejected | Clamped
Observed                            = { fullscreen, window_size, surface_size, scale_factor }
```

États d'une intention : `Idle → Requested → Accepted → Observed`, ou `Requested → Rejected`, `Requested → Superseded`, `Accepted → Unfulfilled`.

`Observed` est la seule vérité pour le rendu et le mapping. `Requested` n'est jamais supposé vrai.

### 4.2 Invariants

| ID | Invariant |
|---|---|
| A1 | Rendu et entrée utilisent `Observed`, jamais `Requested` |
| A2 | Une requête ne mute jamais `Preference` |
| A3 | Un changement observé d'origine externe (Esc navigateur, WM) est rapporté, pas réécrit |
| A4 | Une préférence manuelle est lue au démarrage et sur demande ; Auto n'est consulté qu'en son absence |
| A5 | Un plein écran Web sans activation utilisateur est refusé, pas simulé |
| A6 | Une taille de fenêtre peut être bornée par le WM/CSS ; l'état observé le dit |
| A7 | Un changement de DPR invalide la géométrie sans requête ; il doit être observé (`ScaleFactorChanged` aujourd'hui ignoré par GPE) |
| A8 | Les rafales de resize sont coalescées ; la dernière génération gagne |
| A9 | Une sortie de plein écran externe met à jour `Observed` ; la persistance est décidée séparément |
| A10 | Les requêtes sont idempotentes ; une requête dupliquée retourne l'état/outcome courant |

### 4.3 Natif vs Web

| Aspect | Natif | Web |
|---|---|---|
| Plein écran | `set_fullscreen` (borderless), sans valeur de retour | `canvas.requestFullscreen()` via winit, promesse |
| Acquittement | indirect, événements `Resized`/`ScaleFactorChanged` | indirect, `fullscreenchange` + `Resized` ; rejet possible |
| Échec | WM peut ignorer ou borner | refus sans geste, `fullscreenEnabled=false`, promesse rejetée |
| Taille fenêtre | `request_inner_size` retourne une option de taille | fixe la taille CSS ; CSS max peut borner |
| DPI | événement `ScaleFactorChanged` | media query DPR + resize |
| Décoration | GPE la désactive en plein écran | gérée par le navigateur |
| « Unfulfilled » | timeout sur génération | timeout + absence de `fullscreenchange` |

### 4.4 Critères d'acceptation

- Après une demande acceptée, `Observed` finit par refléter l'état, ou l'intention passe `Unfulfilled` avec l'état réel.
- Une demande refusée ne change ni le rendu ni la préférence persistée.
- Deux demandes rapides A puis B ne peuvent pas laisser B écrasée par un événement tardif de A (génération).
- Une transition plein écran → fenêtré → plein écran pendant une seule frame est coalescée.
- Le mapping d'entrée pendant la transition utilise la géométrie `Observed` de la frame.
- Aucune boucle `request_inner_size` causée par une écriture de framebuffer (le cas dynamique est hors périmètre).

---

## 5. Plus petit contrat compatible avec les consommateurs existants

### 5.1 Options de livraison

| Option | Contenu | Rupture |
|---|---|---|
| O-Geom | Module pur `PresentationGeometry` + `ScalePolicy` + mapping | aucune |
| O-Host | O-Geom + correction interne du mapping `PixelGameHost` | aucune API ; comportement pointeur corrigé |
| O-RunOptions | Nouvelle fonction `run_with_display(config, game, options)` avec `DisplayOptions: Default` | aucune (nouvelle fonction) |
| O-GameHooks | Méthodes de `Game` avec implémentations par défaut (`display_preference`, `display_changed`) | additive pour les impls existantes |
| O-FrameField | Champ ajouté à `Frame` | casse 5 littéraux Arcade + littéraux internes |
| O-ConfigField | Champ ajouté à `EngineConfig` | casse 34 fichiers (39 sites littéraux) |
| O-ViewportField | Champ ajouté à `Viewport` | pas de littéral externe observé, mais rupture de la forme publique |

### 5.2 Matrice de compatibilité

| Option | EngineConfig | Frame | Game | Viewport | Input | Arcade/Pirates |
|---|---|---|---|---|---|---|
| O-Geom | inchangé | inchangé | inchangé | compatible additive | inchangé | aucun changement |
| O-Host | inchangé | inchangé | inchangé | inchangé | sémantique pointeur corrigée | Arcade bénéficie du mapping |
| O-RunOptions | inchangé | inchangé | inchangé | inchangé | inchangé | opt-in du binaire |
| O-GameHooks | inchangé | inchangé | default methods | inchangé | inchangé | opt-in du jeu |
| O-FrameField | inchangé | **rupture** | inchangé | inchangé | inchangé | tests à adapter |
| O-ConfigField | **rupture** | inchangé | inchangé | inchangé | inchangé | tous les binaires à adapter |
| O-ViewportField | inchangé | inchangé | inchangé | **rupture** | inchangé | risque sémantique |

Les pins étant hétérogènes (9ea92c0, 8cbceda, 798ddb1, c81955e, etc.), une rupture de forme publique se paie plusieurs fois. O-Geom + O-Host sont les seules options strictement additives pour tous.

### 5.3 Recommandation

1. **Maintenant** : O-Geom + O-Host. C'est le plus petit contrat qui corrige une erreur réelle (input enfant) et unifie trois géométries, sans toucher aux structures publiques.
2. **Ensuite, si le contrôle d'affichage est autorisé** : O-RunOptions + O-GameHooks, avec `Observed`/`Requested` et une préférence persistée par le consommateur. Pas de champ `Frame`/`EngineConfig` en v0.
3. Si une observation doit être visible dans `Frame` à chaque frame, la décision devient une rupture majeure explicite (0.3) ou une méthode d'extension fournie par le runtime ; ne pas la glisser dans une version mineure.

### 5.4 Hors contrat v0

- Framebuffer dynamique et réallocation par frame.
- Presentation Shell, overlays, HUD haute résolution.
- CSS canvas et plein écran JavaScript (peuvent rester consommateurs).
- Politique WSLg.
- Persistance moteur.
- Modification du renderer, du present mode ou du filtre.
- Migration d'un jeu.

---

## 6. Protocole de qualification des performances

### 6.1 Questions

- Q1 : pour chaque environnement, à quelle combinaison `(F, S, DPR, politique)` le frame time p95 tient-il dans la période d'affichage ?
- Q2 : quelle phase domine : rasterisation CPU, composition CPU, transfert, présentation ?
- Q3 : l'échelle entière change-t-elle mesurablement la qualité visuelle (blocs de pixels uniformes) ?
- Q4 : l'anomalie WSLg dépend-elle de la surface, et se reproduit-elle avec le même contenu ?
- Q5 : une recommandation d'un environnement est-elle transposable à un autre ? (Hypothèse par défaut : non.)

### 6.2 Environnements

| ID | Environnement | Renseigner |
|---|---|---|
| E1 | Windows natif, GPU matériel | version Windows, GPU, driver, DPI 100/125/150/200 %, refresh, plan d'énergie |
| E2 | WSLg | version WSL/kernel/WSLg/Windows, D3D12, `DISPLAY`/`WAYLAND_DISPLAY`, tailles stables connues |
| E3 | Navigateur Windows, GPU matériel | navigateur/version, DPR, résolution, WebGPU adapter (diagnostics), accélération active, flags |
| E4 | Référence logicielle dégradée | SwiftShader (navigateur) ou llvmpipe/lavapipe (WSLg/Xvfb) ; **non représentatif**, à comparer, pas à généraliser |

Chaque environnement produit sa propre table. Aucune ligne E2 ne peut fonder une politique pour E1 ou E3.

### 6.3 Charges et matrice

Charges :

- `L1` raster CPU : exemple `measure` du jeu (dessin seul, 1000 frames).
- `L2` jeu fenêtré : même scène déterministe, même nombre de ticks, sans interaction.
- `L3` host haute résolution : un jeu basse résolution composé dans un host (PixelGameHost).
- `L4` composition seule : `present_pixel_surface` / `_fit` (à instrumenter plus tard).

Cellules minimales par environnement :

```text
F = 960×540 (Pirates) ou 640×360 (autre)
S = k×F à DPR 1 pour k = 1, 2, 3 si la surface tient
S = F × 2 / DPR pour DPR = 1,25 ; 1,5 ; 2
S = Fit fractionnaire (une cellule)
S < F (une cellule downscale)
host 1280×720 + enfant 320×180 (une cellule)
fenêtré et plein écran pour la cellule k=1
```

3 répétitions minimum par cellule. Si la variance dépasse 20 %, augmenter.

### 6.4 Métriques et phases

| Métrique | Phase | Disponible aujourd'hui |
|---|---|---|
| M1 temps de dessin CPU | rasterisation | Oui : `cargo run --locked --release --example measure` |
| M2 temps de composition CPU | composition | **Non** : nécessite un harnais/bench |
| M3 `queue.write_texture` | transfert | **Non** : instrumentation requise |
| M4 acquire/encode/submit/present | présentation | **Non** : instrumentation ou PresentMon/trace navigateur |
| M5 intervalle de frame global | total | Oui : titre de fenêtre, PresentMon, `requestAnimationFrame` |
| M6 frames perdues / latence | total | Partiel : PresentMon, trace navigateur |
| M7 RSS / mémoire GPU | ressources | Oui : outils OS / navigateur |

Tant que M2–M4 ne sont pas instrumentés, le protocole ne peut séparer que M1 et M5. Toute conclusion sur la phase dominante reste donc provisoire. Une instrumentation future doit être feature-gated et hors du contrat public.

### 6.5 Procédure par run

1. Machine au repos, secteur branché, plan de performance ; fermer navigateurs/processus lourds.
2. Enregistrer un manifeste d'environnement (JSON) : OS, build, GPU, driver, DPI, refresh, navigateur, flags, pin du jeu, pin GPE, hash du contenu.
3. Construire en release verrouillé au pin exact.
4. Régler DPI/DPR et taille d'affichage ; vérifier `canvas.width/height`, `getBoundingClientRect`, `devicePixelRatio`.
5. Lancer, attendre ≥ 10 s (warm-up), capturer ≥ 30 s ou ≥ 1800 frames.
6. Sauvegarder la trace brute, le CSV PresentMon ou la trace navigateur, une capture PNG, le journal du titre de fenêtre.
7. Répéter 3 fois, en alternant l'ordre des cellules.
8. Vérifier visuellement : aucun crash, aucun écran noir, blocs de pixels uniformes en Integer.

### 6.6 Seuils d'acceptation

Période `T = 1 / refresh`. Pour une cellule :

- **PASS** : p95(intervalle) ≤ `T` et frames perdues < 1 %.
- **CONFORTABLE** : p95 ≤ 0,8 × `T` (marge pour le pire cas).
- **MARGINAL** : médiane ≤ `T` mais p95 > `T`.
- **FAIL** : médiane > `T`, crash, ou corruption visuelle.

En Integer, un second critère visuel est obligatoire : capture au facteur natif, chaque pixel source doit occuper exactement `k × k` pixels device uniformes. En Fit, l'irrégularité des blocs est documentée, pas « acceptée » implicitement.

Les seuils sont des critères de qualification, pas une politique automatique. Un choix manuel de l'utilisateur reste possible même en MARGINAL ; il doit être signalé.

### 6.7 Commandes de référence

```sh
# rasterisation CPU du jeu (pin 9ea92c0)
cd /home/gduval/dev/pirates-p2x1-da1deb3
cargo run --locked --release --example measure

# primitives CPU du moteur
cd /home/gduval/dev/gpe-display-r00
cargo bench --bench primitives

# jeu natif (depuis le dépôt du jeu)
cd /home/gduval/dev/pirates-p2x1-da1deb3
cargo run --locked --release --bin pirates-reborn

# paquet Web du jeu (même dépôt)
python3 -B scripts/package_web.py
python3 -m http.server 8000 --bind 127.0.0.1 --directory dist

# instrumentation externe Windows (exemple, outil à installer séparément)
presentmon --process_name pirates-reborn.exe --output_file capture.csv
```

Les commandes Web de performance navigateur (tracing Chrome/Edge) et les flags logiciels exacts dépendent des versions : les consigner avec les résultats.

### 6.8 Menaces sur la validité

- Vsync masque le temps CPU disponible ; sans M4, un PASS peut cacher peu de marge.
- Le titre de fenêtre est lissé sur 0,5 s et ne donne pas p95.
- Le zoom navigateur n'est pas le DPR : les deux doivent être relevés.
- WSLg/Weston est un compositeur logiciel ; ses limites ne sont pas celles de Windows GPU.
- Les DPI Windows changent la taille physique sans changer la taille logique.
- Échauffement, fréquence CPU, charge de fond, autres fenêtres.
- Une seule machine par environnement ; pas de généralisation matérielle.
- Le premier dessin inclut un cache d'art à froid : ne pas le comparer à un dessin chaud.

---

## 7. Matrice de cas limites et critères d'acceptation

### 7.1 Géométrie

| ID | Cas | Attendu |
|---|---|---|
| G01 | F=480×204, R=960×408 | Fit exact k=2, dest=R |
| G02 | F=480×204, R=1200×408 | pillarbox, dest 960×408 centré, x=120 |
| G03 | F=480×204, R=960×600 | letterbox, dest 960×408, y=96 |
| G04 | F=480×204, R=800×408 | Fit fractionnaire, dest 800×340, y=34 |
| G05 | F=960×540, R=1366×768 | Fit fractionnaire, ratio conservé |
| G06 | F=320×180, R=1280×720 | Integer k=4, dest=R |
| G07 | F=320×180, R=1000×700 | Integer k=3, dest 960×540 centré |
| G08 | F=320×180, R=200×100 | Integer k=0 → `NoIntegerScale` ; Fit 177×100 |
| G09 | F=320×180, R=0×100 | `EmptyTarget` |
| G10 | F=0×180, R=100×100 | `EmptySource` |
| G11 | F=1×1, R=5×5 | Integer k=5, Fit 5×5 |
| G12 | F=1×100, R=100×100 | Fit 1×100 ; Integer k=1, dest 1×100 |
| G13 | F=u32::MAX×1, R=u32::MAX×1 | pas de panique, résultat borné |
| G14 | F=3×3, R=4×4 | Fit : k=4/3, dest 4×4 ; vérifier l'arrondi |
| G15 | F=480×204, R=1440×612 | k=3 exact |

### 7.2 Mapping

| ID | Cas | Attendu |
|---|---|---|
| M01 | point (0,0) dans dest à origine 0 | Some(0,0) |
| M02 | point (dx, dy) exact | Some(0,0) |
| M03 | point (dx+dw-1, dy+dh-1) | Some(fw-1, fh-1) |
| M04 | point (dx+dw, dy) | None (bord droit exclus) |
| M05 | point (dx, dy+dh) | None (bord bas exclus) |
| M06 | point dans le letterbox gauche | None |
| M07 | point négatif hors dest | None |
| M08 | NaN, +∞, -∞ | None |
| M09 | Fit fractionnaire, centre | cellule attendue par la formule exacte |
| M10 | Integer k=2, cellule source s | tous les points [2s,2s+2) → s |
| M11 | Downscale Fit, source plus grande | mapping défini, non surjectif documenté |
| M12 | 1000 résolutions identiques | résultat identique (déterminisme) |

### 7.3 Affichage (état asynchrone)

| ID | Cas | Attendu |
|---|---|---|
| D01 | requête plein écran acceptée | Observed.fullscreen=true après événements |
| D02 | requête refusée (Web sans geste) | Rejected ; Observed inchangé |
| D03 | requête bornée par le WM | Clamped(actual) ; Observed=actual |
| D04 | Esc navigateur | Observed=false ; préférence non réécrite sans décision consommateur |
| D05 | deux requêtes A puis B | B gagne ; un événement tardif de A ne l'écrase pas |
| D06 | changement de DPR sans resize | Observed.scale_factor mis à jour ; géométrie invalidée |
| D07 | rafale de Resized | une seule résolution finale |
| D08 | demande de taille identique | idempotente |
| D09 | plein écran puis perte de focus | état préservé ou transition rapportée, pas de valeur inventée |
| D10 | timeout sans événement | Unfulfilled avec Observed réel |

---

## 8. Proposition de mandat DISPLAY-P01

### Objectif

Unifier la géométrie de présentation et corriger le mapping d'entrée de `PixelGameHost`, sans aucun changement de comportement par défaut ni de structure publique existante.

### Périmètre autorisé

1. Ajouter une primitive pure de géométrie (nom à décider) avec :
   - `Fit` reproduisant strictement `Viewport::new`, `present_pixel_surface_fit` et `PixelFitPresentation` ;
   - `Integer` opt-in, résultat explicite `NoIntegerScale` ;
   - mapping entier et `f64`, domaine demi-ouvert, non-finis → `None` ;
   - arithmétique entière pour la géométrie autoritaire.
2. Faire déléguer `Viewport` (Fit) et les deux primitives de présentation à cette primitive, en conservant les valeurs publiques existantes.
3. Composer dans `PixelGameHost` : `Viewport` hôte × présentation enfant, avec snapshot d'`Input` enfant remappé (id/phase tactiles conservés, clavier/manette/boutons inchangés).
4. Traiter la péremption au resize (remap ou clear documenté).
5. Tests : les 21 tests existants inchangés, matrice G/M/H, propriétés de round-trip entier, cas non finis, compilation WASM.

### Hors périmètre

- Toute demande d'affichage (plein écran, taille, DPR) et tout ajout de champ à `EngineConfig`, `Frame` ou `Viewport`.
- Toute politique WSLg.
- Tout framebuffer dynamique.
- Tout Presentation Shell, overlay, HUD, menu.
- Toute modification du renderer, du present mode ou du filtre.
- Toute migration d'un jeu ou d'Arcade.
- Toute nouvelle dépendance.

### Critères d'acceptation

- `cargo test` passe, y compris les 21 tests géométrie/présentation existants.
- Clippy strict natif et `wasm32-unknown-unknown` passe.
- Aucune nouvelle dépendance ; aucune modification de `EngineConfig`, `Frame`, `Game`.
- Les sorties Fit sont identiques à l'existant sur un corpus golden (y compris les cas des tests actuels).
- En Integer upscale, round-trip exact et couverture complète.
- En Integer sans facteur, `NoIntegerScale` explicite, aucun repli silencieux.
- `NaN`/∞ → `None`.
- La matrice H01–H13 passe.
- Aucun changement observable pour un jeu non hébergé.

### Conditions d'arrêt

- Si préserver Fit exige de changer une sortie existante → **STOP** et rapport.
- Si le mapping enfant exige un nouveau champ public de `Frame` → **STOP** et proposition.
- Si une sémantique tactile (id/phase hors domaine) ne peut être préservée → **STOP**.
- Si une modification de comportement touche les jeux non hébergés → **STOP**.

### Livrables

Code + tests + un court `DISPLAY-P01_RESULT` (pas un rapport de performance). Aucune mesure GPU n'est requise pour P01 ; la géométrie est pure et déterministe.

---

## 9. Conclusion

- R00 reste une base factuelle utile, mais ses deux recommandations de politique (entier par défaut, plafonds par environnement) doivent être écartées telles quelles.
- Les décisions retenues sont cohérentes avec les preuves ; la seule nuance est que « choix manuel prioritaire » signifie préserver et rapporter, pas garantir.
- Le plus petit contrat compatible est la géométrie commune + le mapping d'entrée hébergé. Il corrige un défaut réel et ne casse aucun consommateur.
- Le contrôle d'affichage (plein écran, taille, DPR) est un second contrat, asynchrone, à formaliser séparément.
- Les performances ne peuvent pas encore être séparées par phase sans instrumentation ; le protocole définit ce qui est mesurable aujourd'hui et ce qui devra l'être plus tard.

**HOLD.**

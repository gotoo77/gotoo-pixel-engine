# GPE Scene Composer (GSC) — P00

Statut : **expérimental, format v0 non stable**. Aucune capacité n'est déclarée
acquise au-delà de cette livraison P00.

- Dépôt : `gotoo-pixel-engine`
- Base retenue : `9ea92c068795f4e924b4cb9dd50cbb9ff13d3ef5` (`origin/main`, commit
  « feat(ui): add caller-resolved spatial controls and focus lifecycle (#118) »)
- Branche : `exp/gpe-scene-composer-p00`
- Worktree : `~/dev/gpe-scene-composer-p00`
- Module : `src/scene_composer/` (exporté par `pub mod scene_composer;` dans `src/lib.rs`)

GSC est une brique de composition déclarative au-dessus du framebuffer, des images,
des polices et du noyau d'interaction de GPE. Le jeu garde ses règles, sa simulation
et ses données. Aucune connaissance de Pirates, de marchandises ou d'économie n'est
présente dans `src/scene_composer/`.

## Commandes de lancement

```sh
cd ~/dev/gpe-scene-composer-p00

# Démo native avec les polices outline existantes
cargo run --locked --example gpe_scene_composer --features outline-fonts

# Variante native sans feature (polices bitmap GPE intégrées)
cargo run --locked --example gpe_scene_composer

# Captures PNG hors écran (mêmes scènes, même runtime GSC)
cargo run --locked --example gpe_scene_composer_capture --features outline-fonts -- docs/scene_composer

# Comparaison direct GPE / GSC et coût résolution/dessin
cargo run --release --locked --example gpe_scene_composer_cost

# Tests ciblés
cargo test --locked --test scene_composer
cargo test --locked --example gpe_scene_composer

# Build Web/WASM de la démo
cargo build --locked --release --target wasm32-unknown-unknown \
  --example gpe_scene_composer --features outline-fonts
wasm-bindgen --target web --out-dir web/pkg \
  target/wasm32-unknown-unknown/release/examples/gpe_scene_composer.wasm

# Servir puis ouvrir http://127.0.0.1:8000/scene_composer.html
python3 scripts/dev.py serve-web --port 8000
```

Contrôles de la démo :

| Action | Clavier | Manette logique | Souris / tactile |
| --- | --- | --- | --- |
| Naviguer | Flèches / WASD | D-pad | survol |
| Activer | Entrée / Espace | South | clic / tap |
| Annuler | Échap | East | — |
| Changer de scène | Tab | Start | — |
| Modale (Market) | M | Select | — |
| Désactiver la 3e carte | X | West | — |
| Seed —1 / +1 (Island) | Gauche / Droite | D-pad gauche/droite | — |
| Seed par défaut 4242 | R | LeftShoulder | — |

## API v0 illustrée

Le cycle est : **définition** (`SceneDocument`) + **catalogue hôte**
(`ResourceCatalog`) → **résolution** (`SceneRuntime`, `SceneLayout`) →
**interaction** (`SceneRuntime::update` → `SceneOutput`) → **dessin**
(`SceneRuntime::draw(&mut Framebuffer)`).

```rust
use std::collections::BTreeMap;
use gotoo_pixel_engine::scene_composer::{
    ParamValue, ResourceCatalog, SceneDocument, SceneRuntime,
};
use gotoo_pixel_engine::{Font, Image, Size};

// 1. Définition JSON v0 (données, pas de code arbitraire)
let document = SceneDocument::from_json_str(include_str!("scene.def.json"))?;

// 2. Ressources décodées une fois et possédées par le catalogue
let mut catalog = ResourceCatalog::new();
catalog.register_image("icons", Image::decode_png(icon_bytes)?)?;
catalog.register_bitmap_font("ui", Font::Pixel5x7, 2)?;
catalog.register_procedural("island", MyGenerator)?;

// 3. Résolution unique (layout, identités, paramètres typés)
let mut runtime = SceneRuntime::new(
    document,
    catalog,
    "market",
    &BTreeMap::from([("modal".to_string(), ParamValue::Bool(false))]),
    Size { width: 960, height: 540 },
)?;

// 4. Boucle : entrée native/Web -> UiInput GPE, événement sémantique -> jeu
runtime.synchronize_input(frame.input);
let output = runtime.update(UiInput {
    nav: UiNavInput { confirm: confirm_pressed, ..Default::default() },
    pointer: UiPointerInput {
        position: frame.input.mouse_position(),
        pressed: frame.input.mouse_button(MouseButton::Left).pressed(),
        released: frame.input.mouse_button(MouseButton::Left).released(),
    },
    touches: frame.input.touches(),
})?;
if let Some(activation) = output.activation {
    // Le jeu décide : GSC n'a rien muté dans le monde.
    handle(&activation.instance_id, &activation.action);
}

// 5. Dessin avec le même layout que le hit-test
runtime.draw(frame.framebuffer);

// Mise à jour de données d'une seule instance, sans reconstruire le moteur
runtime.set_instance_param("card_crate", "selected", ParamValue::Bool(true))?;

// Mise à jour de la composition/des paramètres de scène
runtime.rebuild("market", &BTreeMap::from([
    ("modal".to_string(), ParamValue::Bool(true)),
]))?;
runtime.resize(Size { width: 1280, height: 720 })?;
```

Points contractuels :

- **Définition / instance / layout** sont séparés : `SceneDocument` est réutilisable,
  chaque `Instance` a ses `params`, `SceneLayout` expose les rectangles absolus et
  les `UiId` stables.
- **Paramètres typés** : `ParamValue::{Text, Number, Bool, Color, Region}`. Les nœuds
  les référencent par `{"param": "nom"}`. Aucun `eval`, aucune expression, aucun
  accès au monde. Un paramètre non référencé est refusé (`UnknownParam`), un
  paramètre manquant ou de mauvais type est refusé.
- **Mise à jour d'instance v0 (`set_instance_param`)** : seule une instance
  déclarée et résolue dans une couche visible de la scène courante, identifiée
  uniquement par son `id` d'instance, peut être modifiée. Une instance de couche
  invisible (ou imbriquée dans une définition de composant) est refusée avec
  `UnknownInstance` ; aucune mutation n'a lieu. Un identifiant homonyme dans une
  couche invisible n'est jamais ciblé : la résolution part de la couche visible
  compilée correspondante. Toute erreur (paramètre inconnu, type incorrect, valeur
  invalide, échec de compilation) restaure exactement la valeur précédente et ne
  remplace ni la compilation courante ni le compteur de résolutions. Un appel
  réussi ne réinitialise pas l'interaction locale.
- **Paramètres réservés d'instance** : `selected: bool` et `disabled: bool`
  (optionnels, défaut `false`), utilisés pour les états visuels et l'activation.
- **États visuels** : `hovered`, `selected`, `focused`, `pressed`, `disabled`.
  Précédence fixe, de la plus faible à la plus forte : `hovered` < `selected` <
  `focused` < `pressed` < `disabled`.
- **Dérivation des états** : `focused`, `hovered`, `pressed` viennent exclusivement
  du noyau `ui::resolved` (capture souris/tactile pour `pressed`) ; `selected` et
  `disabled` viennent des paramètres réservés de l'instance.
- **Identifiants** : les identifiants d'instances sont uniques parmi les couches
  visibles de la scène ; les `id` de couches sont uniques dans une scène (couches
  invisibles comprises) mais peuvent être réutilisés dans une autre scène. Les
  `UiId` sont dérivés par FNV-1a du nom de scène et du chemin stable
  couche/instance/nœud, distincts entre scènes et conservés à travers
  resize/recomposition intra-scène.
- **Transitions de scène/couche** : un `rebuild` réussi qui change de scène ou de
  couche active appelle la primitive existante `ResolvedState::suspend` avant
  d'installer la nouvelle scène : captures souris/tactiles annulées, barrière
  neutre respectée, focus réparé dans la nouvelle surface ; un ancien geste ne
  peut pas activer la nouvelle surface. Le suivi plateforme des resets/focus
  (`synchronize_input`) est conservé. Un `resize`, un `set_instance_param` ou un
  `rebuild` réussi dans la même scène et la même couche active ne réinitialisent
  pas l'interaction locale. Un `rebuild` ou `resize` en échec laisse la scène
  courante, sa compilation et son état d'interaction intacts.
- **Rendu pur** : `draw` ne reparse rien, ne décode aucune image, n'appelle aucun
  générateur et ne mute ni le document ni le monde.
- **Une seule couche active** : les couches sont dessinées de l'arrière vers
  l'avant ; seule la couche visible la plus haute fournit les cibles interactives.
  Les cibles des couches inférieures ne reçoivent aucun événement.
- **Cibles disjointes** : chaque instance interactive produit une cible
  non-vide et les rectangles interactifs d'une couche doivent être disjoints,
  sinon `SceneError::OverlappingTargets` (contrat `ui::resolved`).

## Format JSON v0

Exemple complet minimal couvrant tous les types de nœuds et liaisons :

```json
{
  "version": 0,
  "components": {
    "badge": {
      "root": {
        "kind": "group",
        "id": "badge_root",
        "children": [
          {
            "kind": "rect",
            "id": "bg",
            "placement": { "anchor": "top_left" },
            "size": { "width": { "percent": 100 }, "height": { "percent": 100 } },
            "fill": { "param": "panel" },
            "fill_states": {
              "hovered": "#1f3143",
              "selected": "#243b52",
              "focused": "#1d3448",
              "pressed": "#2c5d50",
              "disabled": "#20252b"
            },
            "stroke": "#3a4d60",
            "stroke_states": { "focused": "#78ebff", "selected": "#ffb44a" },
            "border_width": 2
          },
          {
            "kind": "image",
            "id": "icon",
            "placement": { "anchor": "top_left", "x": 12, "y": 12 },
            "size": { "width": { "px": 32 }, "height": { "px": 32 } },
            "asset": "icons",
            "region": { "param": "icon" },
            "fit": "contain",
            "filter": "nearest"
          },
          {
            "kind": "text",
            "id": "title",
            "placement": { "anchor": "top_left", "x": 52, "y": 14 },
            "size": { "width": { "percent": 100 }, "height": { "px": 24 } },
            "text": { "param": "title" },
            "font": "ui",
            "px": 18.0,
            "align": "left",
            "color": "#f0f4f8",
            "color_states": { "disabled": "#8393a3" }
          }
        ]
      }
    }
  },
  "scenes": {
    "world": {
      "layers": [
        {
          "id": "base",
          "root": {
            "kind": "group",
            "id": "base_root",
            "children": [
              {
                "kind": "rect",
                "id": "sky",
                "placement": { "anchor": "top_left" },
                "size": { "width": { "percent": 100 }, "height": { "percent": 100 } },
                "fill": "#0b1f2e"
              },
              {
                "kind": "instance",
                "id": "badge_a",
                "component": "badge",
                "action": "select_badge",
                "placement": { "anchor": "top_left", "x": 20, "y": 20 },
                "size": { "width": { "px": 260 }, "height": { "px": 76 } },
                "params": {
                  "title": { "kind": "text", "value": "Alpha" },
                  "panel": { "kind": "color", "value": "#17222e" },
                  "icon": {
                    "kind": "region",
                    "value": { "x": 0, "y": 0, "width": 16, "height": 16 }
                  },
                  "selected": { "kind": "bool", "value": false },
                  "disabled": { "kind": "bool", "value": false }
                }
              },
              {
                "kind": "procedural",
                "id": "generated",
                "generator": "island",
                "seed": { "param": "seed" },
                "placement": { "anchor": "top_left", "x": 20, "y": 120 },
                "size": { "width": { "px": 600 }, "height": { "px": 300 } }
              }
            ]
          }
        },
        {
          "id": "modal",
          "visible": { "param": "show_modal" },
          "root": {
            "kind": "group",
            "id": "modal_root",
            "children": [
              {
                "kind": "instance",
                "id": "modal_close",
                "component": "badge",
                "action": "close_modal",
                "placement": { "anchor": "center" },
                "size": { "width": { "px": 220 }, "height": { "px": 70 } },
                "params": {
                  "title": { "kind": "text", "value": "Close" },
                  "panel": { "kind": "color", "value": "#243b52" },
                  "icon": {
                    "kind": "region",
                    "value": { "x": 16, "y": 0, "width": 16, "height": 16 }
                  }
                }
              }
            ]
          }
        }
      ]
    }
  }
}
```

Référence des champs :

- `version` : doit valoir `0` (`SCENE_FORMAT_VERSION`).
- `components` : dictionnaire nom → composant ; `root` doit être un `group`.
- `scenes` : dictionnaire nom → `{ "layers": [...] }` ; au moins une couche.
- `layers[].id` : identifiant stable de couche, unique dans la scène (y compris
  couches invisibles ; un doublon est refusé avec `DuplicateId`) et réutilisable
  comme identité locale dans une autre scène ; `visible` : booléen littéral ou
  `{"param": "..."}` de type booléen ; la couche la plus haute visible est la seule
  couche interactive. Les couches invisibles sont compilées paresseusement : leurs
  ressources, paramètres et générateurs ne sont résolus qu'au moment où elles
  deviennent visibles (un générateur de couche invisible n'est pas exécuté pour
  valider un paramètre).
- Nœuds : `id`, `placement` (`anchor` par défaut `top_left`, `x`, `y`), `size`
  (`width`/`height` en `{"px": n}` ou `{"percent": n}`), `z` (tri stable des
  frères par ordre croissant).
- Ancres : `top_left`, `top_center`, `top_right`, `left_center`, `center`,
  `right_center`, `bottom_left`, `bottom_center`, `bottom_right`.
- `kind` :
  - `group` : `children` ordonnés ; le groupe prend sa taille explicite (sauf racine
    de couche ou de composant, qui remplit son rectangle parent).
  - `instance` : `component`, `action` optionnelle, `params` typés. Sans `action`,
    l'instance est décorative et n'entre pas dans le noyau interactif.
  - `rect` : `fill`, `fill_states`, `stroke`, `stroke_states`, `border_width` (0..=64).
  - `image` : `asset`, `region` optionnelle (littérale ou paramètre `Region`),
    `fit` ∈ `contain|cover|stretch`, `filter` ∈ `nearest|linear`.
  - `text` : `text`, `color`, `color_states`, `font`, `px` (0..=256),
    `align` ∈ `left|center|right`. `px` est utilisé par les polices outline
    (`outline-fonts`) ; pour une police bitmap enregistrée par
    `register_bitmap_font`, l'échelle enregistrée est utilisée et `px` est ignoré.
  - `procedural` : `generator`, `seed` (nombre entier non négatif).
- Bornes : `MAX_SCENE_JSON_BYTES = 262144`, `MAX_SCENE_DEPTH = 16`,
  `MAX_SCENE_NODES = 256`, `MAX_LAYOUT_EXTENT = 16384`.
- Erreurs publiques (`SceneError`) : `DocumentTooLarge`, `Parse`,
  `UnsupportedVersion`, `InvalidComposition`, `UnknownScene`, `UnknownComponent`,
  `ComponentRootNotGroup`, `ComponentCycle`, `DuplicateId`, `MissingId`,
  `MissingSize`, `InvalidSize`, `InvalidValue`, `TooDeep`, `TooManyNodes`,
  `UnknownAsset`, `UnknownFont`, `UnknownGenerator`, `UnknownParam`, `MissingParam`,
  `ParamTypeMismatch`, `InvalidColor`, `InvalidRegion`, `InvalidSeed`,
  `OverlappingTargets`, `DuplicateResource`, `UnknownInstance`, `Resolved`.

Descriptions réelles complètes :

- `examples/scene_composer/market.def.json` (composants `goods_card` et
  `dialog_button`, scène `market` avec couche `cards` et couche `modal`) ;
- `examples/scene_composer/island.def.json` (scène `island`).

## Réutilisations GPE réelles

| Capacité GSC | Brique GPE réutilisée | Fichier |
| --- | --- | --- |
| Grille de pixels, primitives `rect`/`procedural` | `Framebuffer::{fill_rect, draw_rect, fill_circle, draw_circle, draw_line}` | `src/framebuffer.rs` |
| Images et régions d'atlas avec fit/filtre | `Image::decode_png`, `Framebuffer::{draw_image_fit, draw_image_region_fit}`, `ImageFit`, `ImageFilter`, `ImageRegion` | `src/image.rs`, `src/image_fit.rs` |
| Texte bitmap | `TextRenderer`, `Font::{Pixel5x7, Mini3x5}` | `src/text.rs`, `src/framebuffer.rs` |
| Texte outline optionnel | `OutlineFont::{from_bytes, measure, draw}` (feature `outline-fonts`) | `src/outline_text.rs` |
| Géométrie, couleurs, types | `Rect`, `Size`, `Pixel`, `Image` | `src/viewport.rs`, `src/pixel.rs` |
| Interaction, focus, hover, capture souris/tactile, activation unique, annulation, barrière neutre | `ui::resolved::{ResolvedState, ResolvedTarget, UiInput, UiId, ResolvedOutput, update}` et noyau `src/ui/kernel.rs` | `src/ui/resolved.rs`, `src/ui/kernel.rs` |
| Mapping clavier/manette de la démo | `ControlMap`, `ActionId`, `ControlBinding` | `src/control.rs` |
| Sérialisation | `serde`, `serde_json` déjà présents dans `Cargo.toml` | `Cargo.toml` |

GSC ne réimplémente pas les règles de focus/capture/activation. Il construit des
`ResolvedTarget` et appelle `ui::resolved::update`. L'`ActionId` transmis au noyau
est une constante interne (`gpe.scene_composer.activate`) ; GSC retrouve ensuite
l'instance et son `action` sémantique déclarée pour construire `SceneActivation`.

## Démonstrateurs

### B1 — Market (composant UI déclaratif interactif)

- Composant réutilisable `goods_card` instancié trois fois : `card_crate`,
  `card_lens`, `card_coil`.
- Chaque instance a un nom, une quantité affichée (`Stock 12`, `Stock 04`,
  `Stock 27`), un prix, une région d'atlas (pictogramme), une palette et un état
  `selected` distincts.
- La troisième instance utilise l'autre palette/thème (`#2b1c2f` / `#ffd166`) et un
  autre contenu.
- Fond, cadre, pictogramme d'atlas, textes, états et règle d'accent sont décrits
  dans le JSON.
- La souris, le tactile, le clavier et la manette logique passent par le même
  `UiInput` → `ui::resolved` → `SceneActivation { instance_id, action, component,
  rect }`. Le jeu seul décide de modifier `selected`.
- La modale (`M`) active une seconde couche : seules ses cibles
  (`modal_close`) sont transmises au noyau ; les cartes restent dessinées mais ne
  reçoivent aucun événement.
- Changer une donnée d'instance : `runtime.set_instance_param(...)` ou éditer
  `params` dans le JSON. Changer la composition : éditer le JSON (ordre, `z`,
  `placement`, `size`, styles) sans modifier le Rust du consommateur.

### B2 — Island (composition graphique hybride)

- Générateur Rust du démonstrateur : `IslandGenerator` dans
  `examples/scene_composer/island.rs`, enregistré sous le nom `"island"`.
- Entrée déclarée : `ProceduralInput { rect, seed }`. Sortie : `ProceduralOutput`
  de commandes de dessin (`FillRect`, `BorderRect`, `FillCircle`, `Circle`, `Line`,
  `Image`).
- La silhouette est l'union de trois monticules calculés depuis un PRNG
  SplitMix64 déterministe. L'habillage place 10 à 14 instances de sprites d'atlas
  (`island_sprites.png`) strictement à l'intérieur de la silhouette (marge de
  12 px, testée sur les lignes haute/médiane/basse) ; le texte marqueur
  `SEED <n>` est un nœud `text` déclaratif.
- Deux seeds produisent deux silhouettes et deux placements différents ; le même
  seed reproduit exactement les mêmes commandes et les mêmes pixels.
- Le composeur ne connaît ni l'île ni Pirates : il appelle le générateur enregistré
  pendant la résolution, valide les assets référencés en sortie, met en cache le
  résultat compilé et ne rappelle jamais le générateur pendant `draw`.

Provenance graphique :

- `examples/scene_composer/assets/goods_icons.png` et `island_sprites.png` :
  fixtures déterministes générées par `scripts/generate_scene_composer_fixtures.py`
  (stdlib Python, aucun asset tiers). Chaque atlas fait 64×16 pixels RGBA :
  4 tuiles de 16×16.
- `assets/fonts/p4/figtree/font.ttf` et `assets/fonts/p4/unbounded/font.ttf` :
  polices déjà présentes dans GPE (SIL Open Font License, voir les `OFL.txt`
  respectifs et `assets/fonts/p4/sources.json`). Aucun pack Pirates n'est embarqué.

## Test de valeur (acceptation métier)

Le test automatisé
`component_definition_edit_reaches_all_instances_without_rust_change` (dans
`examples/gpe_scene_composer.rs`) et le test
`instance_data_edit_changes_only_that_instance_pixels` vérifient :

1. modification de `goods_card` : `icon.placement.x` `14` → `44` dans
   `examples/scene_composer/market.def.json` ; les trois instances voient
   l'icône déplacée à `30+44`, `340+44`, `650+44` sans modifier le Rust ;
2. modification des données de `card_crate` (`title` → `"Crate X"`) : seuls les
   pixels de `card_crate` changent ; les pixels de `card_lens` et `card_coil`
   restent identiques.

Procédure manuelle réalisée (édition JSON uniquement, puis reconstruction de
l'exemple) :

```sh
# 1. Editer examples/scene_composer/market.def.json :
#    goods_card -> icon -> placement.x : 14 -> 44
# 2. Regénérer les captures dans un dossier temporaire
cargo run --locked --example gpe_scene_composer_capture --features outline-fonts -- /tmp/opencode/gsc-value-test
# 3. La capture montrant les icônes déplacées est conservée dans
#    docs/scene_composer/value-test-icon-moved.png
# 4. Restaurer placement.x à 14 (le fichier livré reste à 14)
```

Résultat observé : les trois cartes affichent leur icône 30 px plus à droite, sans
aucune modification de `examples/gpe_scene_composer.rs` ni de `src/scene_composer/`.

## Validation, tests et mesures

### Baseline moteur (avant modifications)

À la base `9ea92c068795f4e924b4cb9dd50cbb9ff13d3ef5`, dans le worktree :

```sh
cargo test --locked --lib --bins --examples --tests
```

Résultat : code de retour `0`, toutes les suites OK (27 lignes
`test result: ok`), aucune panne préexistante observée.

### Gate final et tests ciblés

```sh
python3 scripts/dev.py check   # fmt --check, tests, clippy -D warnings, git diff --check
python3 scripts/dev.py check-web
cargo clippy --locked --all-targets --features outline-fonts -- -D warnings
cargo test --locked --test scene_composer
cargo test --locked --example gpe_scene_composer
```

Résultats mesurés : `scripts/dev.py check` → `EXIT:0` (`TIME:78.86`) ;
`clippy --all-targets --features outline-fonts` → `EXIT:0` ;
`cargo test --locked --lib --examples --tests --features outline-fonts` → `EXIT:0` ;
`scripts/dev.py check-web` → `EXIT:0`. Détails et sorties ci-dessous.

Couverture des tests `tests/scene_composer.rs` (29 tests) :

- identités distinctes et stables entre instances ;
- géométrie à deux résolutions et après `resize` ;
- ordre de dessin `z` puis ordre de déclaration ;
- résolution typée des paramètres, changement isolé d'une instance ;
- états visuels et précédence fixe ;
- erreurs de version, JSON, taille, profondeur, nombre de nœuds, paramètres,
  couleur, région, seed, ressource, composant, cycle ;
- déterminisme du générateur et non-appel pendant le dessin ;
- absence de mutation au dessin, ressources réutilisées ;
- activation souris, tactile, clavier, annulation, ambiguïté multi-touch ;
- couche modale unique et non-propagation aux cibles derrière ;
- instance désactivée peinte mais non activable ;
- cibles interactives qui se chevauchent refusées ;
- cycle de vie focus via `synchronize_input` ;
- changement de scène pendant un appui souris ou tactile : aucune activation
  héritée, identités `UiId` distinctes entre scènes, clic/geste frais fonctionnel
  après neutralité ;
- transition de couche active (modale) : confirmation suspendue pendant la
  transition, focus réparé dans la nouvelle surface, reprise clavier/manette
  sémantique ;
- échec de `rebuild`/`resize` : scène, layout, métriques et interaction conservés ;
- `resize` et `set_instance_param` visibles : interaction locale non réinitialisée ;
- instance de couche invisible : mise à jour refusée avec état document/layout/
  métriques inchangé, puis ouverture et mise à jour valide ;
- homonyme invisible/visible : seule l'instance visible est modifiée ;
- instance visible : rollback exact sur paramètre inconnu ou mauvais type ;
- identifiants de couches dupliqués refusés (y compris couche invisible) ;
- réutilisation d'un composant contenant une instance imbriquée : `DuplicateId`
  conservé comme limite v0 documentée.

Tests de la démo (`examples/gpe_scene_composer.rs`, 6 tests avec ceux du générateur
`island`) :

- résolution des deux scènes, bascule modale, seed identique/différent ;
- édition de définition de composant propagée aux instances ;
- édition de données d'une instance limitée à ses pixels ;
- générateur : même seed identique, seeds différents, décorations strictement dans
  la silhouette.

### Mesures P00

**Gate final (2026-12-31, worktree `~/dev/gpe-scene-composer-p00`)**

```text
$ python3 scripts/dev.py check
==> OK
TIME:78.86
EXIT:0
```

Le gate exécute `scripts/check_separation.py`, `cargo fmt --check`,
`cargo test --lib --bins --examples --tests`, `cargo clippy --all-targets -- -D
warnings` et `git diff --check`. Tous les nouveaux tests et les suites existantes
passent.

```text
$ cargo clippy --locked --all-targets --features outline-fonts -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.28s
EXIT:0

$ cargo test --locked --lib --examples --tests --features outline-fonts
...
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
...
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
...
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
...
EXIT:0

$ python3 scripts/dev.py check-web
==> cargo build --target wasm32-unknown-unknown --example web_demo
==> OK
EXIT:0
```

**Build Web/WASM GSC (release, feature `outline-fonts`)**

```sh
cargo build --locked --release --target wasm32-unknown-unknown   --example gpe_scene_composer --features outline-fonts
wasm-bindgen --target web --out-dir web/pkg   target/wasm32-unknown-unknown/release/examples/gpe_scene_composer.wasm
```

Tailles observées :

| Artefact | Taille |
| --- | --- |
| `target/wasm32-unknown-unknown/release/examples/gpe_scene_composer.wasm` | 3 744 277 octets (~3,6 Mio) |
| `web/pkg/gpe_scene_composer_bg.wasm` (optimisé wasm-bindgen) | 2 478 803 octets (~2,4 Mio) |
| `web/pkg/gpe_scene_composer.js` | 90 444 octets (~89 Kio) |

Le build debug wasm-bindgen observé pendant le développement était d'environ
8,0 Mio ; la taille release ci-dessus est celle du paquet final.

**Coût résolution/dessin — `cargo run --release --locked --example
gpe_scene_composer_cost`**

Le même petit rendu (fond, panneau bordé, image d'atlas, texte) est dessiné
directement via `Framebuffer` puis via GSC ; l'exemple vérifie d'abord que les
framebuffers sont **identiques octet pour octet**.

```text
GSC cost probe (same primitives, byte-identical framebuffer check)
1280x720: resolve=0.013 ms  gsc_draw=1.339 ms/frame  direct_draw=1.412 ms/frame  identical=true
1920x1080: resolve=0.013 ms  gsc_draw=2.830 ms/frame  direct_draw=2.837 ms/frame  identical=true
2560x1440: resolve=0.013 ms  gsc_draw=5.463 ms/frame  direct_draw=5.587 ms/frame  identical=true
```

Ce sont des mesures CPU sur framebuffer logiciel (durée moyenne sur 120 trames
dans le binaire release local), pas une promesse de FPS. On observe un coût de
résolution sub-milliseconde et un surcoût de dessin GSC quasi nul face aux mêmes
primitives directes ; le coût dominant à 1440p est le remplissage pixels.

**Navigateur réellement chargé**

Le navigateur headless de cet environnement produit une capture de canvas WebGPU
blanche même pour l'exemple `web_demo` existant ; le playtest a donc été refait
dans Chromium **headed** (Playwright, `DISPLAY=:0`, `--enable-unsafe-webgpu`) contre
`http://127.0.0.1:8123/web/scene_composer.html`. Mesures de chargement sur 3
contextes neufs (serveur HTTP local, Chromium local, non normalisé) :

```text
run1: handoff_ms=247 canvas_ready_ms=839
run2: handoff_ms=226 canvas_ready_ms=366
run3: handoff_ms=246 canvas_ready_ms=315
```

Interactions vérifiées dans le navigateur, sans erreur de page ni d'erreur console
(`pageerrors: []`, `console_errors: []`) :

- survol, appui maintenu (état `pressed`) puis clic souris sur `card_crate` →
  `LAST CARD_CRATE -> SELECT_GOODS [GOODS_CARD]` ;
- `ArrowRight` puis `Enter` au clavier → focus `card_lens`, activation
  `CARD_LENS -> SELECT_GOODS [GOODS_CARD]` ;
- `M` → modale sur la seconde couche ; clic sur la carte située derrière → aucun
  événement, la modale reste active ; `Enter` → fermeture ;
- `Tab` → scène Island ; `ArrowRight` → `SEED 4243`, île différente ; `Tab` →
  retour Market ;
- tap tactile émulé via CDP `Input.dispatchTouchEvent` sur `card_coil` →
  `CARD_COIL -> SELECT_GOODS [GOODS_CARD]` ;
- `X` → `card_coil` désactivée, état visuel grisé et toujours dessinée.

Captures navigateur (Chromium headed, 1280×720) dans `docs/scene_composer/` :
`browser-market.png`, `browser-market-hover.png`, `browser-market-pressed.png`,
`browser-market-click.png`, `browser-market-keyboard.png`, `browser-modal.png`,
`browser-modal-base-click.png`, `browser-modal-closed.png`, `browser-island.png`,
`browser-island-4243.png`, `browser-touch.png`, `browser-market-disabled.png`.

Limites de ce playtest : le tactile a été émulé (pas d'écran tactile physique) et
la manette logique est couverte par les tests Rust/`ControlMap` ; aucun pad
physique n'a été utilisé. Le canvas headless ne compose pas WebGPU dans cet
environnement (constat identique sur `web_demo`), d'où l'utilisation de Chromium
headed.

**Playtest natif**

Lancement natif : `env -u WAYLAND_DISPLAY DISPLAY=:0
./target/debug/examples/gpe_scene_composer` (binaire construit avec
`--features outline-fonts`). `xwininfo -root -tree` observe la fenêtre
`"GPE Scene Composer P00 | 39.9 ms | 26 FPS": ("gpe_scene_composer"
"gpe_scene_composer") 1280x720` : la boucle native tourne. L'entrée native n'a
pas été automatisée (pas d'outil `xdotool` ; le rendu X11 capturé par `ffmpeg
x11grab` sort noir dans cet environnement). Les captures de scènes sont produites
hors écran avec le même `Framebuffer` GPE via l'exemple de capture ; les preuves
d'entrée réelles proviennent du navigateur headed ci-dessus.

Résultats de l'exemple de capture
(`cargo run --locked --example gpe_scene_composer_capture --features
outline-fonts -- docs/scene_composer`) :

```text
market: layer=cards focused=Some("card_crate") targets=3
market click at (170, 166) -> activation=Some("card_crate")
market selected focused=Some("card_crate")
market hover -> Some("card_lens")
market modal: layer=modal focused=Some("modal_close") targets=1
island seed 4242 replay identical=true
island seed 4243 differs from 4242=true
market keyboard right -> focused=Some("card_lens")
wrote captures to docs/scene_composer
```

Captures hors écran : `market-default.png` (deux thèmes visibles : cartes 1/2 et
carte 3), `market-alt-selected.png`, `market-hover.png`, `market-disabled.png`,
`market-modal.png`, `island-seed-4242.png`, `island-seed-4243.png`,
`value-test-icon-moved.png`.

**Test de valeur exécuté**

Diff appliqué temporairement à `examples/scene_composer/market.def.json` :

```diff
--- examples/scene_composer/market.def.json
+++ examples/scene_composer/market.def.json
@@
           {
             "kind": "image",
             "id": "icon",
-            "placement": { "anchor": "top_left", "x": 14, "y": 30 },
+            "placement": { "anchor": "top_left", "x": 44, "y": 30 },
             "size": {
               "width": { "px": 48 },
               "height": { "px": 48 }
             }
```

Commande exécutée pendant cette modification :

```sh
cargo run --locked --example gpe_scene_composer_capture --features outline-fonts -- /tmp/opencode/gsc-value-test
```

Sortie observée : identique aux captures (3 instances, clic, hover, modale, replay
identique, seed différent). La capture `/tmp/opencode/gsc-value-test/market-default.png`
est conservée sous `docs/scene_composer/value-test-icon-moved.png` : les trois
icônes sont décalées de 30 px dans toutes les instances, sans aucune modification
de `examples/gpe_scene_composer.rs` ni de `src/scene_composer/`. Le fichier JSON
livré a ensuite été restauré (SHA-256 vérifié identique avant/après :
`6b5c32f386713e6d3db8ca24b61f9521fc9fe595006a0ed57d7a3eb21fb35667`).

## Supporté / non supporté

Supporté en v0 :

- groupes imbriqués avec coordonnées locales, tailles explicites, ordre d'affichage
  (`z` par groupe puis ordre de déclaration) ;
- rectangles remplis avec cadre et largeur de bordure ;
- images et régions d'atlas avec `contain`/`cover`/`stretch` et
  `nearest`/`linear` ;
- texte bitmap GPE et texte outline optionnel (feature `outline-fonts`) ;
- sources procédurales Rust enregistrées par l'hôte ;
- composants réutilisables et instances paramétrées ;
- paramètres typés `Text`, `Number`, `Bool`, `Color`, `Region` ;
- états `hovered`, `selected`, `focused`, `pressed`, `disabled` ;
- couches ordonnées, une seule couche interactive (la plus haute visible) ;
- cibles interactives disjointes, focus/hover/activation/annulation via
  `ui::resolved` ;
- resize et re-résolution sans rechargement des ressources ;
- erreurs explicites et bornes de taille/profondeur.

Non supporté en v0 (hors périmètre) :

- DSL/expressions/scripting, accès fichiers ou réseau depuis une description ;
- animations temporelles, transitions, easing, timeline (le temps n'est pas une
  entrée du runtime) ;
- ancrages entre frères, scolaires/flow layout généraliste, scroll, wrapping
  bitmap, texte enrichi ;
- clipping/masques arbitraires (hors `ImageFit` et régions d'atlas), rotation,
  transformations, effets, filtres de couleur, ombres ;
- widgets généraux au-delà des cibles résolues ; sliders/texte éditable non fournis ;
- superposition interactive dans une même couche (refusée par `OverlappingTargets`,
  conformément au contrat `ui::resolved`) ;
- hot reload de fichiers ; un rebuild de l'exemple/paquet statique est nécessaire
  après édition JSON ;
- composition réutilisable d'un composant contenant lui-même une instance
  imbriquée : deux instances d'un tel composant échouent actuellement avec
  `DuplicateId` (test `component_with_nested_instance_reuse_reports_duplicate_id`).
  C'est une limite connue du modèle d'identité v0, à traiter séparément avec un
  contrat de chemins d'instance ;
- stabilisation de l'API ou intégration Pirates (aucune modification de Pirates
  dans P00).

## Risques, limites et suite éventuelle

- Le format JSON v0 est expérimental et peut évoluer ; les champs inconnus ne sont
  pas systématiquement rejetés sur `NodeDef` (Serde + `flatten`), même si les
  champs principaux sont validés à la résolution.
- Les couches invisibles sont validées paresseusement : leurs références de
  ressources, paramètres, identifiants d'instances et générateurs ne sont
  contrôlés que lors de leur première compilation visible. Les identifiants de
  couches dupliqués et les mises à jour d'instances invisibles sont en revanche
  refusés immédiatement.
- Frontière de confiance des générateurs hôtes : GSC vérifie que le générateur est
  enregistré sous le nom déclaré, l'appelle à chaque compilation (jamais pendant
  `draw`), met en cache sa sortie et vérifie pour chaque commande `Image` que
  l'asset existe et que la région est dans les bornes de l'image. GSC ne borne ni
  le nombre de commandes, ni les coordonnées/tailles/rayons/largeurs de bordure des
  commandes, ni la durée, la mémoire ou les paniques éventuelles du générateur :
  c'est un contrat de confiance, pas un sandbox. Le déterminisme pour un même
  `ProceduralInput { rect, seed }` est la responsabilité du générateur hôte.
- Le benchmark `examples/gpe_scene_composer_cost.rs` mesure une scène simple de
  4 nœuds (rectangle, panneau bordé, image d'atlas, texte bitmap) en CPU sur
  framebuffer logiciel : résolution initiale puis 120 dessins par résolution. Il ne
  mesure ni `update`, ni `rebuild`/`resize`/`set_instance_param`, ni les
  générateurs, ni les polices outline, ni les scènes complexes, ni WASM. Ce n'est
  pas une preuve de performance générale ni une promesse de FPS.
- `OutlineFont` garde son cache de glyphes interne ; le premier rendu d'un glyphe
  effectue sa rastérisation, comme dans le reste de GPE.
- Les mesures de coût sont CPU (framebuffer logiciel), pas une promesse de FPS.
- `resolved::update` alloue ses petits vecteurs par frame comme l'adaptateur GPE
  existant ; GSC n'ajoute pas de chargement/de dépendance et réutilise les images
  décodées.
- Proposition de plus petit raccord Pirates à décider après stabilisation de P05 :
  exposer `SceneRuntime` dans un écran de menu isolé, mapper les actions
  sémantiques (`select_goods`, etc.) vers les règles Pirates existantes, sans
  déplacer de code GPE stable ni modifier les worktrees Pirates.

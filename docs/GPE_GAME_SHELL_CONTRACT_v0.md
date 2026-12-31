# GPE Game Shell — contrat v0 (`gpe-game-shell`)

Date : 2026-12-31
Branche : `exp/gpe-game-baseline-p00`
Base moteur épinglée : `9ea92c068795f4e924b4cb9dd50cbb9ff13d3ef5` (`origin/main` au début de la mission)
Implémentation : `gotoo_pixel_engine::shell` (`src/shell/`), générateur `python3 scripts/dev.py new-game`

## 1. Objet et séparation des responsabilités

Le socle commun fournit à tout nouveau jeu GPE :

- le menu principal (`PLAY`, `OPTIONS`, `QUIT`) ;
- le menu pause (`RESUME`, `OPTIONS`, `MAIN MENU`, `QUIT` selon la plateforme) ;
- les options affichage, audio et commandes ;
- le mapping sémantique clavier/manette, la réassignation avec détection de conflit,
  l'annulation de capture et la restauration des défauts ;
- les contrôles tactiles communs pour le gameplay ;
- la persistance versionnée des préférences par identité de jeu ;
- le thème, la police, les labels et les hooks de cycle de vie.

Le jeu fournit uniquement : son identité (`GameIdentity`), ses actions sémantiques
(`ActionSpec`), ses bindings par défaut clavier/manette et tactiles, son thème
(`ShellTheme`), sa police (`ShellFont`), ses entrées de menu supplémentaires
éventuelles, ses hooks (`draw_backdrop`, `on_new_session`, `on_pause`, `on_resume`,
`on_main_menu`, `on_shell_entry`) et son gameplay (`ShellGame::update`).

Aucune référence à un jeu précis, à ses règles, à son économie ou à son identité
n'existe dans `src/shell/`. Le générateur ne produit que deux starters de
démonstration génériques (`mover`, `counter`), dans des dossiers temporaires.

### Briques GPE réutilisées (aucune duplication du noyau)

| Brique existante | Usage par le shell |
| --- | --- |
| `ui::experimental::run_with_input_styled*` | Transactions UI, focus, hover, pressed, pointer, touch, clavier/manette |
| `ui::menu::MenuStack` | Pile de pages, identité de page, restauration du focus, invalidation des captures |
| `ui::experimental::UiPointerInput` / `UiInput` / `UiNavInput` | Entrées normalisées du noyau |
| `ui::menu::AudioSettings` | Source unique master / music / sfx / ui |
| `ControlConfiguration`, `ControlAction`, `BindingSlot`, `ControlContext`, `ControlMap`, `ActionId`, `ControlBinding`, `ConfigurationError` | Mapping sémantique, slots clavier/manette, conflits, réservés, `restore_defaults`, `apply_to` |
| `ui::TouchControls` | D-pad / face buttons tactiles communs pendant le gameplay |
| `Frame::storage` (`LocalStorage`) | Persistance des préférences |
| `Audio`, `AudioBus`, `pcm16_mono_wav` | Application immédiate des volumes, mute, sonde WAV originale de 80 ms |
| `present_pixel_surface` / `present_pixel_surface_fit` | Composition de la surface de rendu logique dans le framebuffer hôte (nearest, ratio conservé, letterbox) |
| `Viewport` | Conversion surface / framebuffer / DPR / hitboxes |
| `outline_text::OutlineFont`, `ui::fonts::BuiltinOutlineFont` | Typographie contour OFL (Figtree par défaut) quand `outline-fonts` est activé |
| `PlatformApp` / `request_fullscreen` | Plein écran natif à l'exécution ; Web : viewport navigateur |

Aucune dépendance nouvelle n'a été ajoutée au moteur (`serde`/`serde_json` sont déjà
présents). Aucun fichier de Pirates, GSC, GPE Agent, FGH ou COG-LINK n'a été modifié.

## 2. Commandes exactes

### Créer un jeu

```bash
cd /home/gduval/dev/gpe-game-baseline-p00
python3 scripts/dev.py new-game /tmp/opencode/gpe-p00-final/game-a \
  --name "Mover Demo" --id demo-mover --starter mover
python3 scripts/dev.py new-game /tmp/opencode/gpe-p00-final/game-b \
  --name "Counter Demo" --id demo-counter --starter counter
```

Le générateur :

- refuse un dossier existant (`refusing to overwrite`) et tout chemin situé dans
  un dépôt Git existant ;
- valide `--name` et `--id` (minuscules, chiffres, `-`/`_`, 2–40 caractères,
  commençant par une lettre) ;
- écrit d'abord dans un dossier temporaire voisin puis renomme atomiquement ;
- calcule un chemin `path` relatif correct vers le checkout moteur ;
- lance `cargo generate-lockfile` dans le projet créé (désactivable par
  `--no-lockfile`) ;
- n'effectue aucune création GitHub ni service permanent ;
- produit les mêmes fichiers octet pour octet avec les mêmes arguments (test
  Python `test_generation_is_deterministic`).

### Lancer le jeu généré

```bash
cd /tmp/opencode/gpe-p00-final/game-a
cargo run
```

### Construire et servir la version Web/WASM

```bash
cd /tmp/opencode/gpe-p00-final/game-a
python3 scripts/build_web.py
python3 scripts/serve_web.py
# ouvrir http://127.0.0.1:8000/
```

### Gate de conformité du projet

```bash
cd /tmp/opencode/gpe-p00-final/game-a
python3 scripts/gate.py          # tests contrat + suite Cargo complète
python3 scripts/gate.py --web    # + compilation Web/WASM et wasm-bindgen
```

### Gate canonique du moteur GPE

```bash
cd /home/gduval/dev/gpe-game-baseline-p00
python3 scripts/dev.py check
python3 scripts/dev.py check-web
cargo clippy --locked --all-targets --target wasm32-unknown-unknown -- -D warnings
```

### Sélectionner une révision du moteur (dépendance Git reproductible)

```bash
python3 scripts/dev.py new-game <dossier> --name "Mon Jeu" --id mon-jeu \
  --engine-git https://github.com/gotoo77/gotoo-pixel-engine.git \
  --engine-rev <sha-complet-40-caracteres>
```

`--engine-git` et `--engine-rev` sont obligatoires ensemble ; le SHA doit être
complet (40 caractères hexadécimaux minuscules). Sans ces options, le générateur
utilise par défaut un `path` relatif de développement vers ce checkout. Le README
du projet généré et `gpe-game.json` indiquent la dépendance choisie. Aucune
version publiée fictive n'est utilisée.

## 3. API consommateur concise

```rust
use gotoo_pixel_engine::{
    ActionId, GamepadButton, GameResult, Key, Pixel, Size,
    shell::{
        ActionSpec, GameIdentity, ShellConfig, ShellGame, ShellGameContext, ShellTheme,
        ShellTouchBindings, launch,
    },
};

pub const MOVE_LEFT: ActionId = ActionId::new("move_left");
pub const STAMP: ActionId = ActionId::new("stamp");

pub fn shell_config() -> ShellConfig {
    ShellConfig::new(
        GameIdentity::new("demo-mover"),
        "Mover Demo",
        Size { width: 320, height: 180 }, // résolution logique de simulation
    )
    .with_actions(vec![
        ActionSpec::new(MOVE_LEFT, "LEFT", Key::A, GamepadButton::DPadLeft),
        ActionSpec::new(STAMP, "STAMP", Key::Space, GamepadButton::South),
    ])
    .with_touch(ShellTouchBindings {
        left: Some(MOVE_LEFT),
        primary: Some(STAMP),
        ..ShellTouchBindings::default()
    })
    .with_theme(ShellTheme::default()) // couleurs personnalisables
    .with_font(ShellFont::Figtree);    // Figtree | Exo2 | Unbounded
}

pub struct MonJeu { /* état du jeu */ }

impl ShellGame for MonJeu {
    fn update(&mut self, context: &mut ShellGameContext<'_, '_>) -> GameResult {
        if context.action(MOVE_LEFT).held() { /* déplacer en coordonnées logiques */ }
        if context.action(STAMP).pressed() { /* action métier */ }
        context.clear(Pixel::BLACK);
        context.fill_logical(10, 10, 8, 8, Pixel::WHITE);
        GameResult::Continue
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    launch(shell_config(), MonJeu::default())?;
    Ok(())
}
```

Types publics principaux (`gotoo_pixel_engine::shell`) :

- `CONTRACT_VERSION = 0`, `PREFERENCES_SCHEMA_VERSION = 1` ;
- `GameIdentity`, `ShellPlatform::{Desktop, Web}` ;
- `DisplayProfile::{Hd720, FullHd1080, Qhd1440}`, `RenderScale::{X1, X2, X4}`,
  `WindowMode::{Windowed, Fullscreen}`, `DisplaySettings`, `Preferences`,
  `SavedBinding`, `LoadedPreferences` ;
- `DisplayProfile::ALL`, `RenderScale::ALL`, `DisplayProfile::size()`,
  `RenderScale::surface_size(logical)` ;
- `ActionSpec`, `KeyCodec`, `ShellTouchBindings`, `key_label`,
  `gamepad_button_label`, `binding_label`, `binding_summary` ;
- `ShellTheme`, `ShellFont`, `ShellExtraEntry` ;
- `ShellConfig::{new, with_subtitle, with_actions, with_action, with_touch,
  with_theme, with_font, with_platform, with_default_profile, with_extra_entry,
  validate}` ;
- `ShellGame`, `ShellGameContext::{action, binding_label, fill_logical,
  outline_logical, clear}` ;
- `GameShell::{new, load, update_frame, config, game, game_mut, preferences,
  active_profile, restart_required, logical_size, render_surface_size,
  render_scale, storage_key, notice, startup_notices, last_storage_error,
  last_audio_error, binding_label, item_rect, hud_pause_rect, menu_depth,
  touch_controls, screen}` ;
- `ShellScreen::{MainMenu, Playing, PauseMenu, Options, DisplayOptions,
  AudioOptions, Controls, BindingCapture, Confirm}` ;
- `startup_engine_config`, `launch`, `ShellError`, `ShellConfigError` ;
- `audio_probe_wav()` ;
- `testkit::{MemoryStorage, ShellHarness, rect_center}` pour les tests
  consommateurs réels ;
- `encode_preferences`, `decode_preferences`, `load_preferences`.

## 4. Comportements du contrat v0

| Domaine | Comportement livré | Preuve |
| --- | --- | --- |
| Accueil | `PLAY`, `OPTIONS`, `QUIT` ; en Web `QUIT` ne force pas la fermeture et affiche « CLOSE THIS BROWSER TAB TO QUIT » | Tests moteur et contrat A/B, navigateur Web A |
| Pause | `ESC`/`Start` ou bouton HUD `PAUSE` ; `RESUME`, `OPTIONS`, `MAIN MENU` (confirmation), `QUIT` (confirmation, desktop uniquement) ; aucun tick de jeu sous une page modale ; frame de relâchement retenue à la reprise (pas de fuite d'input) | `pause_freezes_simulation_and_resume_gate_does_not_leak_input`, `modal_pages_never_advance_the_game`, `simulation_never_ticks_under_any_modal_page` |
| Affichage | Profils `720p` 1280×720, `1080p` 1920×1080, `1440p` 2560×1440 ; défaut desktop `1080p`, défaut Web `720p` ; render scale `1x`/`2x`/`4x` appliqué immédiatement à la surface de jeu ; profil hôte appliqué au prochain démarrage avec indication explicite `RESTART REQUIRED`; plein écran natif runtime (`request_fullscreen`, fenêtre déplacée en 1920×1080+0+0) ; Web = viewport navigateur ; distinction affichée LOGICAL / RENDER / FRAMEBUFFER / SURFACE ; ratio conservé par `present_pixel_surface` (letterbox) ; géométrie logique inchangée | `display_profiles_offer_720_1080_1440_and_render_scale_preserves_logical_size`, `startup_config_uses_persisted_profile_without_changing_active_host`, `letterboxed_surface_converts_pointer_to_framebuffer_hitbox`, captures native/Web |
| Entrées | Actions sémantiques `ActionSpec` avec slots clavier + manette éditables ; réassignation par capture, conflit rejeté atomiquement, entrée réservée `ESC`/`Start` rejetée, annulation `ESC` ou bouton `CANCEL`, `RESET DEFAULTS` ; libellés HUD et menu issus des bindings actifs ; manette logique et axes analogiques préservés ; souris, tactile et clavier couvrent tous les menus sans clavier | `controls_remap_conflict_cancel_reserved_and_reset_defaults`, `capture_cancel_button_works_without_keyboard`, `gamepad_actions_and_analog_axis_remain_available`, `pointer_click_touch_tap_and_gamepad_navigate_all_menus` |
| Anti-double activation | Clic/tap : capture sur press/start, activation sur release/end ; changement de page invalide les captures ; quand un toucher est présent le pointeur est ignoré et la frame suivante l'est aussi (pas de click-through du mouse émulé) ; drag dehors et touch cancel n'activent rien | `touch_and_mouse_duplicate_events_activate_once_without_click_through`, `pointer_drag_away_and_touch_cancel_do_not_activate`, test contrat `mouse_click_touch_tap_and_pointer_capture_are_single_activation` |
| Audio | `master`, `music`, `sfx`, `ui` bornés `0..=1`, source unique `Preferences.audio`, application immédiate à chaque changement, mute via `set_master_muted`, `RESET AUDIO`, sonde WAV originale de 80 ms sur le bus `Ui` ; fonctionne sans périphérique (`NoopAudio`) | `audio_sliders_apply_immediately_are_bounded_and_reset_persists`, `audio_probe_is_original_valid_wav_and_plays_on_ui_bus` |
| Préférences | Clé `gpe.game.<id>.preferences.v1`, JSON schéma 1 avec `schema`, `game`, `audio`, `display`, `bindings` ; chargement au démarrage avant l'EngineConfig ; sauvegarde après chaque changement ; valeurs invalides/trop grandes/types faux/schéma inconnu/JSON cassé/identité étrangère → défauts avec notices explicites, sans crash ; erreur d'écriture → `SAVE FAILED` et `last_storage_error` ; isolation par clé + contrôle du champ `game` | `preferences_reload_and_isolate_distinct_games`, `invalid_preferences_values_fall_back_without_crashing`, `conflicting_saved_binding_falls_back_with_notice`, `foreign_game_preferences_are_rejected_explicitly`, `storage_write_failure_is_reported_without_crash` |
| Identité visuelle | Thème par défaut sombre lisible, `ShellTheme` personnalisable, `ShellFont` parmi trois polices OFL embarquées, focus/hover/pressed via `UiStyleSheet`, labels textuels, entrées indisponibles en texte non interactif (pas de faux bouton) | Captures variées A/B, `extra_main_entry_calls_game_hook_without_new_menu_code`, `config_validation_rejects_bad_declarations` |
| Livraison | Projet Cargo autonome, entrypoints natif `src/main.rs` et Web `examples/web.rs`, page `web/index.html` responsive, scripts build/serve/gate, workflow CI généré | Gates A et B PASS, builds natifs et Web, captures |
| Contrat/profil | Manifeste `gpe-game.json` : `contract: gpe-game-shell`, `contract_version: 0`, `profile: standard` (ou `specialized` avec `profile_justification` non vide obligatoire), `required_tests` non vide, `business_tests` ; le gate exécute réellement les tests et vérifie chaque nom déclaré | Preuve négative ci-dessous |
| Tests cumulés | 12 tests de contrat commun + 1 test métier starter distinct par jeu ; le gate et les tests moteur restent séparés | 13/13 pour A et B ; mutation gameplay fait échouer le test métier |
| Raccord futur | Hooks de cycle de vie et `ShellConfig`/`ShellTheme`/`ShellFont` permettent au jeu de conserver son identité et ses modules sans recoder les menus | Doc API et A/B |

### Résolutions et sémantique

- **Résolution logique de simulation** : `ShellConfig::logical_size` (320×180 dans
  les starters). Toute règle et tout dessin métier passent par
  `ShellGameContext::{fill_logical, outline_logical}` ou `logical_size`. Elle ne
  change jamais avec l'affichage.
- **Résolution de rendu du jeu** : `RenderScale` × taille logique (`1x` = 320×180,
  `2x` = 640×360, `4x` = 1280×720). C'est la taille réelle du `Framebuffer`
  hors-écran fourni au jeu ; elle change immédiatement sans redémarrage.
- **Résolution du framebuffer hôte** : taille du `Frame::framebuffer` fourni par
  GPE, égale au profil au démarrage (1280×720, 1920×1080 ou 2560×1440). Un
  changement de profil est sauvegardé et affiché comme nécessitant un redémarrage ;
  il n'est pas prétendu appliqué à chaud.
- **Dimensions fenêtre/canvas/surface** : `Frame::surface_size`, affichée sur la page
  DISPLAY à côté du framebuffer. La présentation conserve le ratio et letterboxe
  via `Viewport` ; `Viewport::map_surface_position` convertit les coordonnées de
  pointeur/toucher en coordonnées framebuffer pour les hitboxes.
- **Web** : défaut `720p`, canvas borné par `100vw`/`100vh`, bouton navigateur
  `FULLSCREEN` séparé ; la page DISPLAY indique `WINDOW: BROWSER VIEWPORT`.

## 5. Générateur de projet

Fichiers créés dans un projet neuf :

```text
Cargo.toml
Cargo.lock                    (sauf --no-lockfile)
gpe-game.json                 manifeste du contrat v0
README.md
.gitignore
src/lib.rs
src/main.rs                   lanceur natif -> shell::launch(...)
src/game.rs                   gameplay + shell_config() du starter
examples/web.rs               entrée wasm-bindgen -> shell::launch(...)
web/index.html                canvas responsive + erreur WebGPU + bouton FULLSCREEN
scripts/gate.py               gate de conformité (tests + vérification des noms déclarés)
scripts/build_web.py          build wasm + wasm-bindgen vers web/pkg
scripts/serve_web.py          serveur local web/
tests/contract.rs             12 tests de contrat commun + test métier starter
.github/workflows/gpe-compliance.yml
```

Starters :

- `mover` : actions `move_left`, `move_right`, `move_up`, `move_down`,
  `stamp` (défauts `A/D/W/S/Space`, manette `DPadLeft/Right/Up/Down/South`,
  tactile D-pad + A) ; déplace un marqueur et incrémente un compteur de tampons.
- `counter` : actions `increase`, `decrease`, `reset` (défauts `E/F/R`, manette
  `South/East/West`, tactile A/B/X) ; compteur borné avec barre proportionnelle.

Les jeux générés A et B sont servis sur des origines différentes pendant la
démo ; l'isolation de leurs préférences est en plus prouvée dans le test contrat
avec un même `MemoryStorage` : chaque jeu utilise
`gpe.game.<id>.preferences.v1` et le second jeu retombe sur ses défauts quand on
lui présente un stockage contenant les préférences du premier.

## 6. Gate de conformité et preuves négatives

Le gate lit `gpe-game.json` (contrôle de contrat/version/profil/justification/ids/listes),
exige `Cargo.lock`, exécute `cargo test --locked`, vérifie que chaque test de
`required_tests` et `business_tests` apparaît réellement en `... ok` dans la sortie
et qu'aucun n'a échoué, puis affiche `GPE GAME SHELL CONTRACT v0 (<profil>): PASS`
ou `GPE GAME SHELL CONTRACT v0: FAIL` + `reason: ...` avec code de sortie 1.

Un manifeste seul ne suffit pas : le gate échoue si les tests ne tournent pas, si
un test déclaré manque, ou si le comportement observé est mauvais.

Preuves réelles exécutées (copies temporaires sous `/tmp/opencode/ggb-negative/`) :

| Scénario | Commande | Résultat réel |
| --- | --- | --- |
| Shell cassé : pause `ESC`/`Start` neutralisée dans une copie du moteur (`if false && ...`) | `cd /tmp/opencode/ggb-negative/game-a-mutant && python3 scripts/gate.py` | **FAIL**, exit 1 ; 10 passed / **3 failed** (`modal_pages_never_advance_the_game`, `pause_freezes_simulation_and_resume_gate_does_not_leak_input`, `web_profile_shows_honest_quit_and_720p_default`) ; reason `cargo test failed with exit code 101` |
| Restauration de la condition de pause | même commande | **PASS**, exit 0, `13 passed`, `GPE GAME SHELL CONTRACT v0 (standard): PASS` |
| Gameplay cassé : action `STAMP` ignorée dans `src/game.rs` | même commande | **FAIL**, exit 1 ; 11 passed / **2 failed** (`starter_mover_responds_to_semantic_actions`, `touch_controls_drive_gameplay_and_hud_pause`) |
| Manifeste seul, sans Cargo.lock ni tests | `cd /tmp/opencode/ggb-negative/manifest-only && python3 scripts/gate.py` | **FAIL**, exit 1 ; reason `missing Cargo.lock; run 'cargo generate-lockfile' ...` |
| Profil spécialisé sans justification | `cd /tmp/opencode/ggb-negative/specialized-no-justification && python3 scripts/gate.py` | **FAIL**, exit 1 ; reason `specialized profile requires a non-empty profile_justification; the standard contract is never silently waived` |
| Test déclaré supprimé/absent (`missing_contract_test` ajouté au manifeste) | `cd /tmp/opencode/ggb-negative/game-a-mutant && python3 scripts/gate.py` | **FAIL**, exit 1 ; reason `declared contract tests did not run and pass: missing_contract_test` |

Logs : `/tmp/opencode/ggb-negative/mutant-pause-gate.log`,
`/tmp/opencode/ggb-negative/restored-pause-gate.log`,
`/tmp/opencode/ggb-negative/mutant-gameplay-gate.log`,
`/tmp/opencode/ggb-negative/missing-test-gate.log`.

## 7. Validation exécutée

### Baseline et gate moteur

- État initial vérifié : `git rev-parse HEAD` dans le worktree = base
  `9ea92c068795f4e924b4cb9dd50cbb9ff13d3ef5` ; worktree isolé
  `/home/gduval/dev/gpe-game-baseline-p00`, branche `exp/gpe-game-baseline-p00`.
- `python3 scripts/dev.py check` : **EXIT=0**, `498 passed`, 0 failed
  (434 tests lib dont 39 tests shell, plus binaires/exemples/tests d'intégration),
  Clippy strict natif OK, `git diff --check` OK — log
  `/tmp/opencode/ggb-final-engine-check.log`.
- `python3 scripts/dev.py check-web` : **EXIT=0** (compilation WASM de `web_demo`) —
  log `/tmp/opencode/ggb-engine-check-web.log`.
- `cargo clippy --locked --all-targets --target wasm32-unknown-unknown -- -D warnings` :
  **EXIT=0** ; également **EXIT=0** avec `--features outline-fonts` (natif et WASM) —
  logs `/tmp/opencode/ggb-engine-clippy-wasm.log`,
  `/tmp/opencode/ggb-clippy-native-outline.log`,
  `/tmp/opencode/ggb-clippy-wasm-outline.log`.
- `cargo test --lib --features outline-fonts shell::` : **39 passed**, 0 failed.
- Tests générateur : `python3 -m unittest discover -s scripts/tests -v` :
  **8 tests, OK** (génération, déterminisme, non-écrasement, refus dans dépôt Git,
  noms invalides, pin Git/SHA complet, starters distincts, aide CLI).

### Projets générés A et B (sans retoucher leur code)

| Jeu | Commande | Résultat |
| --- | --- | --- |
| A `demo-mover` (`mover`) | `cd /tmp/opencode/gpe-p00-final/game-a && python3 scripts/gate.py --web` | **EXIT=0**, `13 passed`, `WEB/WASM BUILD: ok`, `GPE GAME SHELL CONTRACT v0 (standard): PASS` — `/tmp/opencode/ggb-final-a.log` |
| B `demo-counter` (`counter`) | `cd /tmp/opencode/gpe-p00-final/game-b && python3 scripts/gate.py --web` | **EXIT=0**, `13 passed`, `WEB/WASM BUILD: ok`, `GPE GAME SHELL CONTRACT v0 (standard): PASS` — `/tmp/opencode/ggb-final-b.log` |
| Pin Git depuis la branche poussée | `python3 scripts/dev.py new-game /tmp/opencode/gpe-p00-final/game-git --name "Git Pin Demo" --id git-pin-demo --starter mover --engine-git https://github.com/gotoo77/gotoo-pixel-engine.git --engine-rev 1cfdd3e0b7b04dfde6c8ae82dbabaa7bf2439530` puis `cd /tmp/opencode/gpe-p00-final/game-git && python3 scripts/gate.py --web` | **EXIT=0** (génération et gate), `13 passed`, `WEB/WASM BUILD: ok`, `GPE GAME SHELL CONTRACT v0 (standard): PASS` — `/tmp/opencode/ggb-gitpin-gate.log` ; `cargo metadata --locked` donne `source = git+https://github.com/gotoo77/gotoo-pixel-engine.git?rev=1cfdd3e…#1cfdd3e…` (le dossier `target` a été réutilisé depuis `game-a` pour la vitesse ; GPE a bien été recompilé depuis le clone Git épinglé) |

### Playtest navigateur réellement chargé

Navigateur : Chromium headed (Playwright 1.55, `--enable-unsafe-webgpu`, WebGPU
SwiftShader) sous X11 :0. Le Web/WASM est réellement chargé et rendu (pas seulement
`cargo check`). Scénario A desktop 1280×720 : menu → PLAY → déplacement (`D`, `S`) +
`STAMP` (`Space`) → pause → Options → Display → changement de profil 1080p
(`RESTART REQUIRED`) → render 2x (640×360 appliqué) → Audio (master 0.95, music 0.95)
→ Controls → capture/rebind `LEFT = F` → conflit `RIGHT = F` →
`CONFLICT: F ALREADY USED BY LEFT (FOR RIGHT)` → rechargement de page et preuve de
persistance (profil 1080p, render 2x, audio 0.95, bindings `F`) → resize 1024×576 et
navigation souris. `localStorage` relevé :

```json
"gpe.game.demo-mover.preferences.v1": "{\"audio\":{\"master\":0.949999988079071,\"music\":0.949999988079071,\"muted\":false,\"sfx\":1.0,\"ui\":1.0},\"bindings\":{\"move_down\":{\"gamepad\":\"DPadDown\",\"key\":\"S\"},\"move_left\":{\"gamepad\":\"DPadLeft\",\"key\":\"F\"},\"move_right\":{\"gamepad\":\"DPadRight\",\"key\":\"D\"},\"move_up\":{\"gamepad\":\"DPadUp\",\"key\":\"W\"},\"stamp\":{\"gamepad\":\"South\",\"key\":\"Space\"}},\"display\":{\"profile\":\"1080p\",\"render_scale\":\"2x\",\"window_mode\":\"windowed\"},\"game\":\"demo-mover\",\"schema\":1}"
```

- Mobile paysage 844×390, tactile émulé (`hasTouch`/`isMobile`, événements touch
  CDP maintenus plusieurs frames, `deviceScaleFactor: 1`) : tap PLAY, maintien du
  D-pad droite → marqueur déplacé, maintien bouton A → tampon compté, tap bouton
  HUD PAUSE → menu pause, tap OPTIONS. Captures
  `docs/evidence/gpe-game-shell-p00/web-a-mobile-*.png`.
- Portrait 390×844 : UI letterboxée et fonctionnelle, texte petit (limite visuelle
  documentée), capture `web-a-mobile-07-portrait-options.png`.
- Jeu B chargé séparément sur le port 8093 : identité `Counter Demo`, actions
  `ADD E / PAD A`, `SUB F / PAD B`, `RESET R / PAD X`, rendu état compteur distinct
  (`web-b-*.png`).
- Distinction explicite : le tactile ci-dessus est **émulé** ; la manette est
  **logique** (injection `Input::set_gamepad_button` via `ShellHarness`) ; aucun
  périphérique tactile ou manette physique n'a été testé. Le DPR > 1 tactile réel
  reste à valider sur appareil (voir limites).

### Démarrage natif réel

- `cargo build --locked` puis `/tmp/opencode/gpe-p00-final/game-a/target/debug/demo-mover`
  avec `DISPLAY=:0` (et `XDG_DATA_HOME` isolé) : fenêtre X réelle `1920×1080`
  au profil desktop par défaut.
- Piloté par XTest (souris + clavier) et capturé via `XGetImage` de la fenêtre
  (la capture racine X11/WSLg est noire, limitation d'environnement déjà connue).
- Captures natives : accueil, jeu minimal déplacé + tampon, pause, options,
  affichage, changement de render scale, commandes, remap `LEFT = F`, conflit,
  et fenêtre native passée en `FULLSCREEN` (géométrie `1920x1080+0+0`, page
  DISPLAY `WINDOW: FULLSCREEN`).
- Le processus moteur `shell::launch` utilise le vrai `LocalStorage` natif et
  `PlatformAudio` (rodio) ; aucune erreur d'audio ou de stockage n'a été observée au
  lancement.

### Captures (dans `docs/evidence/gpe-game-shell-p00/`)

Natif (fenêtre réelle 1920×1080) :

- `native-a-01-main.png`
- `native-a-02-game.png`
- `native-a-03-game-actions.png`
- `native-a-04-pause.png`
- `native-a-05-options.png`
- `native-a-06-display.png`
- `native-a-07-display-render.png`
- `native-a-08-controls.png`
- `native-a-10-controls-remapped.png`
- `native-a-11-controls-conflict.png`
- `native-a-12-display-fullscreen.png`

Navigateur desktop (Chromium WebGPU, 1280×720 puis redimensionné 1024×576) :

- `web-a-01-main.png`, `web-a-02-game.png`, `web-a-03-game-actions.png`
- `web-a-04-pause.png`, `web-a-05-options.png`, `web-a-06-display.png`
- `web-a-07-display-profile.png`, `web-a-08-display-render.png`
- `web-a-09-audio.png`, `web-a-10-audio-changed.png`
- `web-a-11-controls.png`, `web-a-12-capture.png`,
  `web-a-13-controls-remapped.png`, `web-a-14-controls-conflict.png`
- `web-a-15-reloaded-main.png`, `web-a-16-reloaded-display.png`,
  `web-a-17-reloaded-audio.png`
- `web-a-18-resized-main.png`, `web-a-19-resized-options.png`

Navigateur mobile paysage 844×390 (tactile émulé) et portrait :

- `web-a-mobile-01-main.png`, `web-a-mobile-02-game.png`,
  `web-a-mobile-03-game-moved-touch.png`, `web-a-mobile-04-game-stamp-touch.png`,
  `web-a-mobile-05-pause.png`, `web-a-mobile-06-options.png`,
  `web-a-mobile-07-portrait-options.png`

Jeu B :

- `web-b-01-main.png`, `web-b-03-game-actions.png`

## 8. Statut PASS / PARTIAL / BLOCKED et limites

| Fonctionnalité | Statut | Détail |
| --- | --- | --- |
| Shell commun compilé/testé dans GPE | **PASS** | 39 tests shell + 498 tests gate moteur |
| Accueil, options, jeu, pause, retours | **PASS** | Moteur, contrat A/B, natif, navigateur |
| Gel simulation / absence de fuite d'input | **PASS** | Tests moteur + contrat ; frames de relâchement retenues |
| Affichage profils 720p/1080p/1440p, render scale, ratio/letterbox | **PASS** | Tests + captures natif/Web ; changement de profil = prochain démarrage, signalé |
| Plein écran natif runtime | **PASS** | `request_fullscreen` + capture `native-a-12-display-fullscreen.png` |
| Plein écran Web | **PARTIAL** | Bouton navigateur `FULLSCREEN` fourni ; non cliqué dans le test automatisé ; pas de contrôle plein écran du shell (viewport navigateur) |
| Clavier / souris / tactile émulé / manette logique | **PASS** | Tests moteur et contrat ; navigateur souris/clavier/tactile émulé |
| Manette physique / tactile physique / DPR > 1 réel | **NON VALIDÉ** | Non testé matériellement ; DPR>1 tactile émulé sous Chromium présente un décalage des coordonnées lié à l'émulation (`devicePixelContentBoxSize` en px CSS) ; DPR 1 tactile et desktop validés |
| Audio logique (4 bus, mute, reset, sonde WAV) | **PASS** | `NoopAudio` + WebAudio/natif compilé ; sortie acoustique physique non mesurée |
| Préférences / rechargement / valeurs invalides / isolation | **PASS** | Moteur, contrat, `localStorage` navigateur, stockage natif |
| Thème / police / labels / états visuels | **PASS** | Captures A/B, styles UI |
| Gate de conformité et preuves négatives | **PASS** | FAIL explicites et PASS restauré documentés ci-dessus |
| Build/projet Web et natif neuf | **PASS** | Gates `--web` A/B, lancements réels |
| Windows natif / autres OS | **NON VALIDÉ** | Non testé dans cet environnement Linux/WSL |

Travaux restants / limites honnêtes :

- tester manette physique, tactile matériel, DPR > 1 sur navigateur mobile réel, et
  éventuellement Windows ;
- le plein écran Web reste celui du navigateur (bouton `FULLSCREEN` de la page) ;
- le profil spécialisé n'a pas de dérogation automatique en v0 : il exige une
  justification explicite et exécute toujours les tests déclarés ;
- les contrôles tactiles des starters utilisent les icônes A/B/X/Y génériques et
  les tailles GPE adaptées à la résolution hôte ; les jeux avancés peuvent
  personnaliser les libellés/layout via `TouchControlsConfig` au niveau du jeu s'ils
  ont des besoins plus poussés ;
- aucun mécanisme de hot-reload du framebuffer hôte n'est prétendu : le changement
  de profil est persisté pour le prochain lancement, le changement de résolution de
  rendu est immédiat.

## 9. Raccord minimal ultérieur proposé (aucune migration effectuée)

- **Pirates Reborn après P05** : la branche expérimentale disponible
  `exp/pirates-dev-autonome-05` (`9fef57506f7ffba63747a356c25495e55b51ee3b`) utilise
  déjà GPE `9ea92c0` avec `outline-fonts`, `MenuStack`, `ControlConfiguration`,
  `AudioSettings`, `LocalStorage` et ses propres pages/menus (`src/menu.rs`,
  `docs/p5-gpe-baseline.md`, `docs/p6-hd.md`). Après stabilisation P05, le raccord
  minimal serait de remplacer sa composition locale `src/menu.rs` par
  `GameShell<App>` : déclarer les 11 actions et leurs défauts dans `shell_config()`,
  déplacer les préférences `pirates.audio.v1`/`pirates.controls.v1`/`pirates.display.v1`
  vers le codec commun `gpe.game.<id>.preferences.v1` avec migration de lecture,
  implémenter `ShellGame::update` en déléguant les entrées `context.action(...)`
  aux actions existantes, et brancher les hooks pour le briefing/la carte/le journal.
  Les règles de navigation, collision, économie et assets restent dans Pirates.
- **Second jeu existant** : `gpe_sixseven` (`main` `721c7434fd5642270bfdb26f14804e9431c1c644`,
  pin GPE `c81ed09ec20d945e26d2bba9e585fbc1d6bade13`, petit projet `six-seven`)
  est un bon second candidat : aligner son pin GPE sur une révision contenant le shell,
  déclarer ses actions d'énigme, et laisser `GameShell` fournir accueil/pause/options/
  contrôles sans modifier sa logique métier. Aucune de ces deux intégrations n'est
  réalisée dans P00.

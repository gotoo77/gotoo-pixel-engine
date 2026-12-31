use super::testkit::{MemoryStorage, ShellHarness};
use super::*;
use crate::{
    Audio, AudioBus, Frame, GameResult, GamepadAxis, GamepadButton, GamepadId, Key, LocalStorage,
    MouseButton, NoopAudio, Pixel, Size, StorageError, Viewport,
};
use std::time::Duration;

const LEFT: ActionId = ActionId::new("test.left");
const RIGHT: ActionId = ActionId::new("test.right");
const UP: ActionId = ActionId::new("test.up");
const DOWN: ActionId = ActionId::new("test.down");
const STAMP: ActionId = ActionId::new("test.stamp");

const GAME_ID: &str = "com.gotoo.shell-test";
const OTHER_ID: &str = "com.gotoo.shell-test-other";

#[derive(Debug, Default)]
struct TestGame {
    ticks: usize,
    moved: i32,
    stamps: usize,
    entries: Vec<String>,
    new_sessions: usize,
    pauses: usize,
    resumes: usize,
    main_menus: usize,
}

impl ShellGame for TestGame {
    fn update(&mut self, context: &mut ShellGameContext<'_, '_>) -> GameResult {
        self.ticks += 1;
        if context.action(LEFT).held() {
            self.moved -= 1;
        }
        if context.action(RIGHT).held() {
            self.moved += 1;
        }
        if context.action(UP).pressed() {
            self.moved += 10;
        }
        if context.action(DOWN).pressed() {
            self.moved -= 10;
        }
        if context.action(STAMP).pressed() {
            self.stamps += 1;
        }
        context.clear(Pixel::rgb(4, 8, 14));
        context.fill_logical(10, 10, 12, 12, Pixel::rgb(200, 220, 240));
        context.outline_logical(0, 0, 320, 180, Pixel::rgb(40, 80, 90));
        GameResult::Continue
    }

    fn on_new_session(&mut self) {
        self.new_sessions += 1;
    }

    fn on_pause(&mut self) {
        self.pauses += 1;
    }

    fn on_resume(&mut self) {
        self.resumes += 1;
    }

    fn on_main_menu(&mut self) {
        self.main_menus += 1;
    }

    fn on_shell_entry(&mut self, key: &str) {
        self.entries.push(key.to_owned());
    }
}

fn actions() -> Vec<ActionSpec> {
    vec![
        ActionSpec::new(LEFT, "LEFT", Key::A, GamepadButton::DPadLeft),
        ActionSpec::new(RIGHT, "RIGHT", Key::D, GamepadButton::DPadRight),
        ActionSpec::new(UP, "UP", Key::W, GamepadButton::DPadUp),
        ActionSpec::new(DOWN, "DOWN", Key::S, GamepadButton::DPadDown),
        ActionSpec::new(STAMP, "STAMP", Key::Space, GamepadButton::South),
    ]
}

fn touch() -> ShellTouchBindings {
    ShellTouchBindings {
        up: Some(UP),
        down: Some(DOWN),
        left: Some(LEFT),
        right: Some(RIGHT),
        primary: Some(STAMP),
        ..ShellTouchBindings::default()
    }
}

fn config() -> ShellConfig {
    ShellConfig::new(
        GameIdentity::new(GAME_ID),
        "Shell Test",
        Size {
            width: 320,
            height: 180,
        },
    )
    .with_actions(actions())
    .with_touch(touch())
    .with_default_profile(DisplayProfile::Hd720)
}

fn desktop_config() -> ShellConfig {
    config()
}

fn web_config() -> ShellConfig {
    config()
        .with_platform(ShellPlatform::Web)
        .with_default_profile(DisplayProfile::Hd720)
}

fn start_game(harness: &mut ShellHarness<TestGame>) {
    harness.tick();
    harness.tap_key(Key::Space);
    assert_eq!(harness.shell.screen(), ShellScreen::Playing);
    harness.tick();
}

fn open_options(harness: &mut ShellHarness<TestGame>) {
    harness.tick();
    harness.click_item("main.options");
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::Options);
}

fn open_display(harness: &mut ShellHarness<TestGame>) {
    open_options(harness);
    harness.click_item("options.display");
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::DisplayOptions);
}

fn open_audio(harness: &mut ShellHarness<TestGame>) {
    open_options(harness);
    harness.click_item("options.audio");
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::AudioOptions);
}

fn open_controls(harness: &mut ShellHarness<TestGame>) {
    open_options(harness);
    harness.click_item("options.controls");
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::Controls);
}

#[test]
fn contract_and_preferences_versions_are_explicit() {
    assert_eq!(CONTRACT_VERSION, 0);
    assert_eq!(PREFERENCES_SCHEMA_VERSION, 1);
    assert_eq!(
        GameIdentity::new(GAME_ID).preferences_key(),
        "gpe.game.com.gotoo.shell-test.preferences.v1"
    );
}

#[test]
fn shell_font_selection_is_declared_and_configurable() {
    assert_eq!(ShellFont::ALL.len(), 3);
    assert_eq!(desktop_config().font, ShellFont::Figtree);
    assert_eq!(
        desktop_config().with_font(ShellFont::Exo2).font,
        ShellFont::Exo2
    );
    assert_eq!(ShellFont::Unbounded.label(), "UNBOUNDED");
}

#[test]
fn main_menu_exposes_play_options_quit_and_starts_game_with_keyboard() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    assert_eq!(harness.shell.screen(), ShellScreen::MainMenu);
    harness.tick();
    assert!(harness.shell.item_rect("main.play").is_some());
    assert!(harness.shell.item_rect("main.options").is_some());
    assert!(harness.shell.item_rect("main.quit").is_some());

    harness.tap_key(Key::Space);
    assert_eq!(harness.shell.screen(), ShellScreen::Playing);
    assert_eq!(harness.shell.game().new_sessions, 1);

    harness.tick();
    assert_eq!(harness.shell.game().ticks, 1);
    harness.tap_key(Key::Space);
    assert_eq!(harness.shell.game().stamps, 1);
    assert_eq!(harness.shell.game().ticks, 3);
}

#[test]
fn pause_freezes_simulation_and_resume_waits_for_release_without_input_leak() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    start_game(&mut harness);
    assert_eq!(harness.shell.game().ticks, 1);

    harness.tap_key(Key::Escape);
    assert_eq!(harness.shell.screen(), ShellScreen::PauseMenu);
    assert_eq!(harness.shell.game().pauses, 1);
    let frozen_ticks = harness.shell.game().ticks;

    // Hold Space (also the STAMP action) while pressing Resume. The release
    // frame must be withheld so the action cannot leak into the simulation.
    harness.press_key(Key::Space);
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::Playing);
    harness.tick();
    assert_eq!(harness.shell.game().ticks, frozen_ticks);
    assert_eq!(harness.shell.game().stamps, 0);
    harness.release_key(Key::Space);
    harness.tick();
    assert_eq!(harness.shell.game().ticks, frozen_ticks);
    assert_eq!(harness.shell.game().stamps, 0);

    harness.tick();
    assert_eq!(harness.shell.game().ticks, frozen_ticks + 1);
    assert_eq!(harness.shell.game().resumes, 1);
}

#[test]
fn simulation_never_ticks_under_any_modal_page() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    start_game(&mut harness);
    harness.tick();
    let frozen = harness.shell.game().ticks;

    harness.tap_key(Key::Escape);
    assert_eq!(harness.shell.screen(), ShellScreen::PauseMenu);
    harness.tap_key(Key::Down);
    harness.tap_key(Key::Space);
    assert_eq!(harness.shell.screen(), ShellScreen::Options);
    harness.tap_key(Key::Space);
    assert_eq!(harness.shell.screen(), ShellScreen::DisplayOptions);
    harness.tap_key(Key::Space);
    assert_eq!(harness.shell.game().ticks, frozen);
    harness.tap_key(Key::Escape);
    harness.tap_key(Key::Down);
    harness.tap_key(Key::Space);
    assert_eq!(harness.shell.screen(), ShellScreen::AudioOptions);
    harness.tap_key(Key::Right);
    assert_eq!(harness.shell.game().ticks, frozen);
    harness.tap_key(Key::Escape);
    harness.tap_key(Key::Down);
    harness.tap_key(Key::Space);
    assert_eq!(harness.shell.screen(), ShellScreen::Controls);
    harness.tap_key(Key::Space);
    assert_eq!(harness.shell.screen(), ShellScreen::BindingCapture);
    harness.tap_key(Key::Escape);
    assert_eq!(harness.shell.screen(), ShellScreen::Controls);
    assert_eq!(harness.shell.game().ticks, frozen);
    harness.tap_key(Key::Escape);
    harness.tap_key(Key::Escape);
    assert_eq!(harness.shell.screen(), ShellScreen::PauseMenu);
    harness.tap_key(Key::Down);
    harness.tap_key(Key::Down);
    harness.tap_key(Key::Space);
    assert_eq!(harness.shell.screen(), ShellScreen::Confirm);
    assert_eq!(harness.shell.game().ticks, frozen);
}

#[test]
fn pause_menu_has_resume_options_main_menu_quit_and_escape_resumes() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    start_game(&mut harness);
    harness.tap_key(Key::Escape);
    assert!(harness.shell.item_rect("pause.resume").is_some());
    assert!(harness.shell.item_rect("pause.options").is_some());
    assert!(harness.shell.item_rect("pause.main_menu").is_some());
    assert!(harness.shell.item_rect("pause.quit").is_some());

    harness.tap_key(Key::Escape);
    assert_eq!(harness.shell.screen(), ShellScreen::Playing);
    assert_eq!(harness.shell.game().resumes, 1);
}

#[test]
fn pointer_click_touch_tap_and_gamepad_navigate_all_menus() {
    // Mouse click path.
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    harness.tick();
    harness.click_item("main.options");
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::Options);
    harness.click_item("options.display");
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::DisplayOptions);
    harness.click_item("display.back");
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::Options);

    // Touch tap path.
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    harness.tick();
    harness.touch_item("main.options");
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::Options);
    harness.touch_item("options.audio");
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::AudioOptions);

    // Logical gamepad path.
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    harness.tick();
    harness.tap_gamepad(GamepadButton::DPadDown);
    harness.tap_gamepad(GamepadButton::South);
    assert_eq!(harness.shell.screen(), ShellScreen::Options);
    harness.tap_gamepad(GamepadButton::DPadDown);
    harness.tap_gamepad(GamepadButton::DPadDown);
    harness.tap_gamepad(GamepadButton::South);
    assert_eq!(harness.shell.screen(), ShellScreen::Controls);
}

#[test]
fn touch_and_mouse_duplicate_events_activate_once_without_click_through() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    harness.tick();
    let (x, y) = harness.item_center("main.options").expect("options item");

    // Same gesture delivered as touch plus emulated mouse press.
    harness.touch_start(1, x, y);
    harness.mouse_press();
    harness.move_mouse(x, y);
    harness.tick();
    harness.touch_end(1, x, y);
    harness.mouse_release();
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::Options);
    assert_eq!(harness.shell.menu_depth(), 2);

    // Emulated mouse press on the following frame must be ignored; without the
    // cooldown it would hit AUDIO (same row as OPTIONS on the previous page).
    harness.move_mouse(x, y);
    harness.mouse_press();
    harness.tick();
    harness.mouse_release();
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::Options);
    assert_eq!(harness.shell.menu_depth(), 2);
}

#[test]
fn pointer_drag_away_and_touch_cancel_do_not_activate() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    harness.tick();
    let (x, y) = harness.item_center("main.options").expect("options item");

    harness.move_mouse(x, y);
    harness.mouse_press();
    harness.tick();
    harness.move_mouse(1, 1);
    harness.tick();
    harness.mouse_release();
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::MainMenu);

    harness.touch_start(1, x, y);
    harness.tick();
    harness.touch_cancel(1);
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::MainMenu);
}

#[test]
fn display_profiles_offer_720_1080_1440_and_render_scale_preserves_logical_size() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    open_display(&mut harness);
    assert_eq!(harness.shell.active_profile(), DisplayProfile::Hd720);
    assert_eq!(
        harness.shell.preferences().display.profile,
        DisplayProfile::Hd720
    );
    assert_eq!(
        harness.shell.logical_size(),
        Size {
            width: 320,
            height: 180
        }
    );
    assert_eq!(
        harness.shell.render_surface_size(),
        Size {
            width: 320,
            height: 180
        }
    );
    assert!(harness.shell.item_rect("display.profile").is_some());
    assert!(harness.shell.item_rect("display.render").is_some());
    assert!(harness.shell.item_rect("display.window").is_some());

    harness.click_item("display.profile");
    harness.tick();
    assert_eq!(
        harness.shell.preferences().display.profile,
        DisplayProfile::FullHd1080
    );
    assert_eq!(harness.shell.active_profile(), DisplayProfile::Hd720);
    assert!(harness.shell.restart_required());
    assert!(harness.shell.notice().unwrap().contains("RESTART REQUIRED"));

    harness.click_item("display.profile");
    harness.tick();
    assert_eq!(
        harness.shell.preferences().display.profile,
        DisplayProfile::Qhd1440
    );
    harness.click_item("display.profile");
    harness.tick();
    assert_eq!(
        harness.shell.preferences().display.profile,
        DisplayProfile::Hd720
    );
    assert!(!harness.shell.restart_required());

    harness.click_item("display.render");
    harness.tick();
    assert_eq!(
        harness.shell.preferences().display.render_scale,
        RenderScale::X2
    );
    assert_eq!(harness.shell.render_scale(), 2);
    assert_eq!(
        harness.shell.logical_size(),
        Size {
            width: 320,
            height: 180
        }
    );
    assert_eq!(
        harness.shell.render_surface_size(),
        Size {
            width: 640,
            height: 360
        }
    );
    assert!(
        harness
            .shell
            .notice()
            .unwrap()
            .contains("RENDER RESOLUTION")
    );
}

#[test]
fn startup_config_uses_persisted_profile_without_changing_active_host() {
    let actions = actions();
    let mut prefs = Preferences::defaults(GAME_ID, DisplayProfile::FullHd1080, &actions);
    prefs.display.profile = DisplayProfile::Qhd1440;
    let config = ShellConfig::new(
        GameIdentity::new(GAME_ID),
        "Shell Test",
        Size {
            width: 320,
            height: 180,
        },
    )
    .with_actions(actions)
    .with_platform(ShellPlatform::Desktop);
    let engine = startup_engine_config(&config, &prefs);
    assert_eq!(engine.framebuffer_width, 2560);
    assert_eq!(engine.framebuffer_height, 1440);
    assert_eq!(engine.window_width, 2560);
    assert_eq!(engine.window_height, 1440);
}

#[test]
fn web_profile_has_720p_default_honest_quit_and_browser_window_mode() {
    let mut harness = ShellHarness::new(web_config(), TestGame::default());
    assert_eq!(harness.shell.active_profile(), DisplayProfile::Hd720);
    harness.tick();
    assert!(harness.shell.item_rect("main.play").is_some());
    assert!(harness.shell.item_rect("main.options").is_some());
    assert!(harness.shell.item_rect("main.quit").is_some());
    let result = harness.click_item("main.quit");
    assert_eq!(result, GameResult::Continue);
    assert_eq!(harness.shell.screen(), ShellScreen::MainMenu);
    assert!(
        harness
            .shell
            .notice()
            .unwrap()
            .contains("CLOSE THIS BROWSER TAB")
    );

    open_display(&mut harness);
    assert!(harness.shell.item_rect("display.window").is_none());
    assert!(harness.shell.item_rect("display.profile").is_some());
    assert!(harness.shell.item_rect("display.render").is_some());
    harness.tap_key(Key::Escape);
    harness.tap_key(Key::Escape);
    open_options(&mut harness);
    harness.tap_key(Key::Escape);
    assert_eq!(
        harness.shell.preferences().display.window_mode,
        WindowMode::Windowed
    );
}

#[test]
fn letterboxed_surface_converts_pointer_to_framebuffer_hitbox() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    let surface = Size {
        width: 1024,
        height: 768,
    };
    harness.set_surface_size(surface);
    harness.tick();
    let target = harness.item_center("main.options").expect("options item");
    let host = harness.host_size();
    let viewport = Viewport::new(surface, host);
    assert_ne!(viewport.rect.width, host.width);
    let surface_x = f64::from(viewport.rect.x)
        + (f64::from(target.0) + 0.5) * f64::from(viewport.rect.width) / f64::from(host.width);
    let surface_y = f64::from(viewport.rect.y)
        + (f64::from(target.1) + 0.5) * f64::from(viewport.rect.height) / f64::from(host.height);
    let mapped = viewport
        .map_surface_position(surface_x, surface_y)
        .expect("surface point maps into framebuffer");
    assert_eq!(mapped, target);
    harness.move_mouse(mapped.0, mapped.1);
    harness.mouse_press();
    harness.tick();
    harness.mouse_release();
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::Options);
}

#[test]
fn audio_sliders_apply_immediately_are_bounded_and_reset_persists() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    open_audio(&mut harness);
    harness.tick();
    assert_eq!(harness.audio.master_volume(), 1.0);
    harness.tap_key(Key::Left);
    let master = harness.shell.preferences().audio.master;
    assert!((master - 0.95).abs() < 1e-4, "master={master}");
    assert!((harness.audio.master_volume() - 0.95).abs() < 1e-4);

    // Focus order: master, music, sfx, ui, mute, reset, back.
    harness.tap_key(Key::Down);
    harness.tap_key(Key::Left);
    let music = harness.shell.preferences().audio.music;
    assert!((music - 0.95).abs() < 1e-4, "music={music}");
    assert!((harness.audio.bus_volume(AudioBus::Music) - 0.95).abs() < 1e-4);

    harness.tap_key(Key::Down);
    harness.tap_key(Key::Down);
    harness.tap_key(Key::Down);
    harness.tap_key(Key::Space);
    assert!(harness.shell.preferences().audio_muted);
    assert!(harness.audio.master_muted());
    assert!(harness.shell.last_audio_error().is_none());

    harness.tap_key(Key::Down);
    harness.tap_key(Key::Space);
    assert_eq!(harness.shell.preferences().audio.master, 1.0);
    assert_eq!(harness.shell.preferences().audio.music, 1.0);
    assert!(!harness.shell.preferences().audio_muted);
    assert_eq!(harness.audio.master_volume(), 1.0);
    assert!(!harness.audio.master_muted());

    // From RESET, move up to UI and lower it; then reload in a fresh shell.
    harness.tap_key(Key::Up);
    harness.tap_key(Key::Up);
    harness.tap_key(Key::Left);
    let saved_ui = harness.shell.preferences().audio.ui;
    assert!((saved_ui - 0.95).abs() < 1e-4, "ui={saved_ui}");
    let storage = harness.storage.clone();
    let mut reloaded = ShellHarness::load(desktop_config(), TestGame::default(), storage);
    assert!((reloaded.shell.preferences().audio.ui - saved_ui).abs() < 1e-4);
    reloaded.tick();
    assert!((reloaded.audio.bus_volume(AudioBus::Ui) - saved_ui).abs() < 1e-4);
}

#[test]
fn controls_remap_conflict_cancel_reserved_and_reset_defaults() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    open_controls(&mut harness);
    harness.tick();
    assert_eq!(harness.shell.binding_label(LEFT), "A / D-LEFT");

    // Remap LEFT to F.
    harness.click_item("controls.action.test.left");
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::BindingCapture);
    harness.tap_key(Key::F);
    assert_eq!(harness.shell.screen(), ShellScreen::Controls);
    assert_eq!(harness.shell.binding_label(LEFT), "F / D-LEFT");

    // Conflict with LEFT is rejected and RIGHT keeps its default.
    harness.click_item("controls.action.test.right");
    harness.tick();
    harness.tap_key(Key::F);
    assert_eq!(harness.shell.screen(), ShellScreen::Controls);
    assert!(
        harness.shell.notice().unwrap().contains("CONFLICT"),
        "{:?}",
        harness.shell.notice()
    );
    assert!(
        harness.shell.notice().unwrap().contains("LEFT"),
        "{:?}",
        harness.shell.notice()
    );
    assert_eq!(harness.shell.binding_label(RIGHT), "D / D-RIGHT");

    // Reserved Start is rejected too.
    harness.click_item("controls.action.test.right");
    harness.tick();
    harness.tap_gamepad(GamepadButton::Start);
    assert!(harness.shell.notice().unwrap().contains("RESERVED"));
    assert_eq!(harness.shell.binding_label(RIGHT), "D / D-RIGHT");

    // Gamepad remap.
    harness.click_item("controls.action.test.right");
    harness.tick();
    harness.tap_gamepad(GamepadButton::North);
    assert_eq!(harness.shell.binding_label(RIGHT), "D / PAD Y");

    // Escape cancels a capture and leaves the binding unchanged.
    harness.click_item("controls.action.test.right");
    harness.tick();
    harness.tap_key(Key::Escape);
    assert_eq!(harness.shell.screen(), ShellScreen::Controls);
    assert!(harness.shell.notice().unwrap().contains("CANCELLED"));
    assert_eq!(harness.shell.binding_label(RIGHT), "D / PAD Y");

    // Reset defaults restores every default binding.
    harness.click_item("controls.reset");
    harness.tick();
    assert_eq!(harness.shell.binding_label(LEFT), "A / D-LEFT");
    assert_eq!(harness.shell.binding_label(RIGHT), "D / D-RIGHT");
}

#[test]
fn capture_cancel_button_works_without_keyboard() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    open_controls(&mut harness);
    harness.tick();
    harness.click_item("controls.action.test.stamp");
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::BindingCapture);
    harness.click_item("capture.cancel");
    harness.tick();
    assert_eq!(harness.shell.screen(), ShellScreen::Controls);
    assert_eq!(harness.shell.binding_label(STAMP), "SPACE / PAD A");
}

#[test]
fn preferences_reload_and_isolate_distinct_games() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    open_display(&mut harness);
    harness.click_item("display.render");
    harness.tick();
    harness.tap_key(Key::Escape);
    harness.tap_key(Key::Down);
    harness.tap_key(Key::Space);
    assert_eq!(harness.shell.screen(), ShellScreen::AudioOptions);
    harness.tap_key(Key::Left);
    let storage = harness.storage.clone();
    let key = harness.shell.storage_key().to_owned();
    assert!(storage.get_value(&key).is_some());

    let reloaded = ShellHarness::load(desktop_config(), TestGame::default(), storage.clone());
    assert_eq!(
        reloaded.shell.preferences().display.render_scale,
        RenderScale::X2
    );
    assert!((reloaded.shell.preferences().audio.master - 0.95).abs() < 1e-4);

    let other_config = ShellConfig::new(
        GameIdentity::new(OTHER_ID),
        "Other Game",
        Size {
            width: 320,
            height: 180,
        },
    )
    .with_actions(actions())
    .with_default_profile(DisplayProfile::Hd720);
    let other = ShellHarness::load(other_config, TestGame::default(), storage);
    assert_eq!(
        other.shell.preferences().display.render_scale,
        RenderScale::X1
    );
    assert_eq!(other.shell.preferences().audio.master, 1.0);
    assert_eq!(other.shell.preferences().game_id, OTHER_ID);
    assert_ne!(other.shell.storage_key(), key);
}

#[test]
fn invalid_preferences_values_fall_back_without_crashing() {
    let config = desktop_config();
    let key = GameIdentity::new(GAME_ID).preferences_key();
    let mut storage = MemoryStorage::new();
    storage.insert(&key, "{ definitely not json");
    let harness = ShellHarness::load(config.clone(), TestGame::default(), storage);
    assert!(harness.shell.screen() == ShellScreen::MainMenu);
    assert!(
        harness
            .shell
            .startup_notices()
            .iter()
            .any(|notice| notice.contains("INVALID PREFERENCES JSON"))
    );
    assert_eq!(harness.shell.preferences().audio.master, 1.0);

    let mut storage = MemoryStorage::new();
    storage.insert(
        &key,
        r#"{"schema":1,"game":"com.gotoo.shell-test","audio":{"master":-3.0,"music":"loud","sfx":0.5,"ui":0.25,"muted":"yes"},"display":{"profile":"999p","render_scale":"3x","window_mode":"weird"},"bindings":{"test.left":{"key":"Nope","gamepad":"Start"},"ghost":{"key":"A","gamepad":"South"}}}"#,
    );
    let harness = ShellHarness::load(config.clone(), TestGame::default(), storage);
    assert_eq!(harness.shell.preferences().audio.master, 1.0);
    assert_eq!(harness.shell.preferences().audio.music, 1.0);
    assert_eq!(harness.shell.preferences().audio.sfx, 0.5);
    assert_eq!(harness.shell.preferences().audio.ui, 0.25);
    assert!(!harness.shell.preferences().audio_muted);
    assert_eq!(
        harness.shell.preferences().display.profile,
        DisplayProfile::Hd720
    );
    assert_eq!(
        harness.shell.preferences().display.render_scale,
        RenderScale::X1
    );
    assert_eq!(
        harness.shell.preferences().display.window_mode,
        WindowMode::Windowed
    );
    assert_eq!(harness.shell.binding_label(LEFT), "A / D-LEFT");
    assert!(!harness.shell.startup_notices().is_empty());
}

#[test]
fn conflicting_saved_binding_falls_back_with_notice() {
    let config = desktop_config();
    let key = GameIdentity::new(GAME_ID).preferences_key();
    let mut storage = MemoryStorage::new();
    storage.insert(
        &key,
        r#"{"schema":1,"game":"com.gotoo.shell-test","bindings":{"test.left":{"key":"D","gamepad":"DPadLeft"},"test.right":{"key":"D","gamepad":"DPadRight"}}}"#,
    );
    let harness = ShellHarness::load(config, TestGame::default(), storage);
    assert_eq!(harness.shell.binding_label(LEFT), "A / D-LEFT");
    assert_eq!(harness.shell.binding_label(RIGHT), "D / D-RIGHT");
    assert!(
        harness
            .shell
            .startup_notices()
            .iter()
            .any(|notice| notice.contains("CONFLICT"))
    );
}

#[test]
fn foreign_game_preferences_are_rejected_explicitly() {
    let config = desktop_config();
    let key = GameIdentity::new(GAME_ID).preferences_key();
    let mut storage = MemoryStorage::new();
    storage.insert(
        &key,
        r#"{"schema":1,"game":"com.gotoo.other","audio":{"master":0.1}}"#,
    );
    let harness = ShellHarness::load(config, TestGame::default(), storage);
    assert_eq!(harness.shell.preferences().game_id, GAME_ID);
    assert_eq!(harness.shell.preferences().audio.master, 1.0);
    assert!(
        harness
            .shell
            .startup_notices()
            .iter()
            .any(|notice| notice.contains("BELONG TO"))
    );
}

struct FailingStorage {
    inner: MemoryStorage,
}

impl LocalStorage for FailingStorage {
    fn get(&mut self, key: &str) -> Result<Option<String>, StorageError> {
        self.inner.get(key)
    }

    fn set(&mut self, _key: &str, _value: &str) -> Result<(), StorageError> {
        Err(StorageError::new("disk is read-only"))
    }
}

fn tick_with_storage<G: ShellGame>(
    shell: &mut GameShell<G>,
    input: &mut crate::Input,
    framebuffer: &mut Framebuffer,
    storage: &mut dyn LocalStorage,
    audio: &mut NoopAudio,
    host: Size,
) -> GameResult {
    let mut frame = Frame {
        framebuffer,
        input,
        delta_time: Duration::from_millis(16),
        storage,
        audio,
        surface_size: host,
        viewport: Viewport::new(host, host),
    };
    let result = shell.update_frame(&mut frame);
    input.advance_frame();
    result
}

#[test]
fn storage_write_failure_is_reported_without_crash() {
    let config = desktop_config();
    let mut storage = FailingStorage {
        inner: MemoryStorage::new(),
    };
    let mut shell =
        GameShell::load(config, TestGame::default(), &mut storage).expect("valid config");
    let host = Size {
        width: 1280,
        height: 720,
    };
    let mut framebuffer = Framebuffer::new(host.width, host.height);
    let mut input = crate::Input::default();
    let mut audio = NoopAudio::default();

    for _ in 0..3 {
        tick_with_storage(
            &mut shell,
            &mut input,
            &mut framebuffer,
            &mut storage,
            &mut audio,
            host,
        );
    }
    // Main -> Options -> Audio -> change master slider.
    for key in [Key::Down, Key::Space, Key::Down, Key::Space, Key::Left] {
        input.press_key(key);
        tick_with_storage(
            &mut shell,
            &mut input,
            &mut framebuffer,
            &mut storage,
            &mut audio,
            host,
        );
        input.release_key(key);
        tick_with_storage(
            &mut shell,
            &mut input,
            &mut framebuffer,
            &mut storage,
            &mut audio,
            host,
        );
    }
    assert_eq!(shell.screen(), ShellScreen::AudioOptions);
    assert_eq!(shell.last_storage_error(), Some("disk is read-only"));
    assert!(shell.notice().unwrap().contains("SAVE FAILED"));
    assert!((shell.preferences().audio.master - 0.95).abs() < 1e-4);
}

#[test]
fn touch_controls_drive_gameplay_and_hud_pause_is_tappable() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    start_game(&mut harness);
    let movement = harness
        .shell
        .touch_controls()
        .expect("touch controls")
        .resolved()
        .movement
        .expect("dpad")
        .visual_rect();
    let right_x = movement.x + (movement.width as i32) * 5 / 6;
    let center_y = movement.y + (movement.height as i32) / 2;
    harness.touch_start(1, right_x, center_y);
    harness.tick();
    assert!(
        harness.shell.game().moved > 0,
        "moved={}",
        harness.shell.game().moved
    );
    harness.touch_end(1, right_x, center_y);
    harness.tick();

    let pause = harness.shell.hud_pause_rect().expect("hud pause rect");
    let (px, py) = super::testkit::rect_center(pause);
    harness.tap_touch(px, py);
    assert_eq!(harness.shell.screen(), ShellScreen::PauseMenu);
}

#[test]
fn gamepad_actions_and_analog_axis_remain_available() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    start_game(&mut harness);
    harness.tap_gamepad(GamepadButton::DPadRight);
    assert_eq!(harness.shell.game().moved, 1);
    harness.tap_gamepad(GamepadButton::South);
    assert_eq!(harness.shell.game().stamps, 1);
    assert_eq!(harness.shell.binding_label(STAMP), "SPACE / PAD A");

    // Analog axes stay readable directly from Frame::input; the shell does not
    // consume or normalize them.
    let pad = GamepadId::new(0);
    harness.set_gamepad_axis(pad, GamepadAxis::LeftStickX, 0.75);
    harness.tick();
    assert_eq!(
        harness.input.gamepad_axis(pad, GamepadAxis::LeftStickX),
        0.75
    );
}

#[test]
fn extra_main_entry_calls_game_hook_without_new_menu_code() {
    let mut config = desktop_config();
    config = config.with_extra_entry("about", "ABOUT");
    let mut harness = ShellHarness::new(config, TestGame::default());
    harness.tick();
    assert!(harness.shell.item_rect("main.extra.about").is_some());
    harness.click_item("main.extra.about");
    harness.tick();
    assert_eq!(harness.shell.game().entries, vec!["about".to_owned()]);
    assert!(harness.shell.notice().unwrap().contains("ABOUT"));
}

#[test]
fn main_menu_return_from_pause_calls_lifecycle_hooks() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    start_game(&mut harness);
    harness.tap_key(Key::Escape);
    harness.tap_key(Key::Down);
    harness.tap_key(Key::Down);
    harness.tap_key(Key::Space);
    assert_eq!(harness.shell.screen(), ShellScreen::Confirm);
    harness.tap_key(Key::Space);
    assert_eq!(harness.shell.screen(), ShellScreen::MainMenu);
    assert_eq!(harness.shell.game().main_menus, 1);
    assert_eq!(harness.shell.game().ticks, 1);
}

#[test]
fn audio_probe_is_original_valid_wav_and_plays_on_ui_bus() {
    let wav = audio_probe_wav().expect("probe should encode");
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
    assert!(wav.len() > 44);
    let mut audio = NoopAudio::default();
    audio
        .register_wav(AUDIO_PROBE_SOUND, &wav)
        .expect("probe should register");
    audio
        .play_on_bus(AUDIO_PROBE_SOUND, AudioBus::Ui)
        .expect("probe should play");
}

#[test]
fn config_validation_rejects_bad_declarations() {
    let bad_identity = ShellConfig::new(
        GameIdentity::new("Bad/Identity"),
        "Bad",
        Size {
            width: 320,
            height: 180,
        },
    )
    .with_actions(actions());
    assert_eq!(
        bad_identity.validate(),
        Err(ShellConfigError::InvalidIdentity)
    );

    let empty_actions = ShellConfig::new(
        GameIdentity::new(GAME_ID),
        "Empty",
        Size {
            width: 320,
            height: 180,
        },
    );
    assert_eq!(
        empty_actions.validate(),
        Err(ShellConfigError::EmptyActions)
    );

    let partial_touch = desktop_config().with_touch(ShellTouchBindings {
        left: Some(LEFT),
        ..ShellTouchBindings::default()
    });
    assert_eq!(
        partial_touch.validate(),
        Err(ShellConfigError::PartialTouchMovement)
    );

    let unknown_touch = desktop_config().with_touch(ShellTouchBindings {
        primary: Some(ActionId::new("test.unknown")),
        ..ShellTouchBindings::default()
    });
    assert!(matches!(
        unknown_touch.validate(),
        Err(ShellConfigError::UnknownTouchAction(_))
    ));

    let duplicate_extra = desktop_config()
        .with_extra_entry("about", "ABOUT")
        .with_extra_entry("about", "ABOUT 2");
    assert_eq!(
        duplicate_extra.validate(),
        Err(ShellConfigError::DuplicateExtraEntry("about".to_owned()))
    );
}

#[test]
fn fullscreen_request_is_reported_by_platform_capability() {
    assert_eq!(
        crate::fullscreen_control_supported(),
        !cfg!(target_arch = "wasm32")
    );
    assert_eq!(
        crate::request_fullscreen(false),
        !cfg!(target_arch = "wasm32")
    );
}

#[test]
fn pause_menu_confirm_cancel_keeps_game_paused() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    start_game(&mut harness);
    harness.tap_key(Key::Escape);
    harness.tap_key(Key::Down);
    harness.tap_key(Key::Down);
    harness.tap_key(Key::Space);
    assert_eq!(harness.shell.screen(), ShellScreen::Confirm);
    harness.tap_key(Key::Escape);
    assert_eq!(harness.shell.screen(), ShellScreen::PauseMenu);
    assert_eq!(harness.shell.game().ticks, 1);
}

#[test]
fn mouse_button_state_is_forwarded_to_game_only_when_playing() {
    let mut harness = ShellHarness::new(desktop_config(), TestGame::default());
    start_game(&mut harness);
    let before = harness.shell.game().ticks;
    harness.move_mouse(100, 100);
    harness.mouse_press();
    harness.tick();
    harness.mouse_release();
    harness.tick();
    assert_eq!(harness.shell.game().ticks, before + 2);
    assert!(!harness.input.mouse_button(MouseButton::Left).held());
}

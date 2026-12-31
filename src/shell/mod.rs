//! Shared GPE game shell: the common entry menus, pause flow, options,
//! semantic controls, audio and versioned preferences used by GPE games.
//!
//! A game supplies its identity, actions, default bindings, touch bindings,
//! theme and one gameplay `ShellGame` implementation. The shell owns menu
//! navigation, modal suspension, settings persistence and input adaptation.
//! Gameplay geometry remains owned by the game and is expressed in its
//! logical simulation resolution, independently of the display profile.

mod controls;
mod preferences;
pub mod testkit;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fmt;

#[cfg(feature = "outline-fonts")]
use crate::outline_text::OutlineFont;
use crate::ui::experimental::{
    UiBuilder, UiInput, UiNavInput, UiOutput, UiPointerInput, UiStateStore,
};
use crate::ui::menu::{AudioSettings, MenuStack};
use crate::ui::{
    UiComponentStyle, UiStyleOverride, UiStyleSheet, UiTheme, experimental::WidgetRef,
};
use crate::{
    ActionId, Audio, AudioBus, AudioError, ButtonState, ConfigurationError, ControlBinding,
    ControlConfiguration, ControlMap, EngineConfig, EngineError, Frame, Framebuffer, Game,
    GameResult, GamepadButton, Input, Key, LocalStorage, MouseButton, Pixel, Rect, Size,
    TouchPhase, Viewport, present_pixel_surface, present_pixel_surface_fit,
};

pub use controls::{
    ActionSpec, KeyCodec, ShellTouchBindings, binding_label, binding_summary,
    describe_configuration_error, gamepad_button_label, key_label,
};
pub use preferences::{
    CONTRACT_VERSION, DisplayProfile, DisplaySettings, GameIdentity, LoadedPreferences,
    PREFERENCES_SCHEMA_VERSION, Preferences, RenderScale, SavedBinding, ShellPlatform, WindowMode,
    decode_preferences, encode_preferences, load_preferences,
};

/// Actions used internally by the shell navigation layer. Gameplay actions are
/// declared separately by the game through `ActionSpec`.
const SHELL_UP: ActionId = ActionId::new("gpe.shell.nav.up");
const SHELL_DOWN: ActionId = ActionId::new("gpe.shell.nav.down");
const SHELL_LEFT: ActionId = ActionId::new("gpe.shell.nav.left");
const SHELL_RIGHT: ActionId = ActionId::new("gpe.shell.nav.right");
const SHELL_CONFIRM: ActionId = ActionId::new("gpe.shell.nav.confirm");
const SHELL_BACK: ActionId = ActionId::new("gpe.shell.nav.back");
const SHELL_PAUSE: ActionId = ActionId::new("gpe.shell.nav.pause");

const AUDIO_PROBE_SOUND: crate::SoundId = crate::SoundId::new("gpe.shell.audio.probe");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellScreen {
    MainMenu,
    Playing,
    PauseMenu,
    Options,
    DisplayOptions,
    AudioOptions,
    Controls,
    BindingCapture,
    Confirm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShellPage {
    Main,
    Pause,
    Options,
    Display,
    Audio,
    Controls,
    Capture,
    Confirm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConfirmKind {
    Quit,
    MainMenu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellExtraEntry {
    pub key: &'static str,
    pub label: &'static str,
}

/// Bundled outline font selected by the game for its shell typography.
///
/// The font is used when GPE is built with the `outline-fonts` feature (the
/// generated projects enable it); otherwise the bitmap fallback is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ShellFont {
    #[default]
    Figtree,
    Exo2,
    Unbounded,
}

impl ShellFont {
    pub const ALL: [Self; 3] = [Self::Figtree, Self::Exo2, Self::Unbounded];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Figtree => "FIGTREE",
            Self::Exo2 => "EXO 2",
            Self::Unbounded => "UNBOUNDED",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellTheme {
    pub backdrop: Pixel,
    pub panel: Pixel,
    pub panel_border: Pixel,
    pub text: Pixel,
    pub muted_text: Pixel,
    pub accent: Pixel,
    pub button: Pixel,
    pub button_focused: Pixel,
    pub button_pressed: Pixel,
    pub hover_border: Pixel,
    pub success: Pixel,
    pub warning: Pixel,
    pub error: Pixel,
}

impl Default for ShellTheme {
    fn default() -> Self {
        Self {
            backdrop: Pixel::rgb(7, 11, 18),
            panel: Pixel::rgb(12, 18, 29),
            panel_border: Pixel::rgb(55, 78, 108),
            text: Pixel::rgb(228, 236, 246),
            muted_text: Pixel::rgb(148, 164, 185),
            accent: Pixel::rgb(92, 220, 190),
            button: Pixel::rgb(18, 28, 43),
            button_focused: Pixel::rgb(24, 76, 82),
            button_pressed: Pixel::rgb(34, 108, 102),
            hover_border: Pixel::rgb(120, 170, 200),
            success: Pixel::rgb(120, 235, 160),
            warning: Pixel::rgb(246, 196, 83),
            error: Pixel::rgb(245, 110, 110),
        }
    }
}

impl ShellTheme {
    pub fn ui_theme(&self, scale: u32) -> UiTheme {
        let scale = scale.clamp(1, 4);
        UiTheme {
            text_scale: scale,
            padding: 14_u32.saturating_mul(scale),
            row_height: 30_u32.saturating_mul(scale),
            row_spacing: 6_u32.saturating_mul(scale),
            text: self.text,
            muted_text: self.muted_text,
            control_background: self.button,
            border: self.panel_border,
            accent: self.accent,
            ..UiTheme::default()
        }
    }

    pub fn stylesheet(&self, scale: u32) -> UiStyleSheet {
        let scale = scale.clamp(1, 4);
        let button = UiComponentStyle {
            base: UiStyleOverride {
                background: Some(self.button),
                border: Some(self.panel_border),
                text: Some(self.text),
                ..UiStyleOverride::default()
            },
            focused: UiStyleOverride {
                background: Some(self.button_focused),
                border: Some(self.accent),
                text: Some(self.text),
                ..UiStyleOverride::default()
            },
            hovered: UiStyleOverride {
                border: Some(self.hover_border),
                ..UiStyleOverride::default()
            },
            active: UiStyleOverride {
                background: Some(self.button_pressed),
                border: Some(self.accent),
                ..UiStyleOverride::default()
            },
        };
        UiStyleSheet {
            panel: UiComponentStyle {
                base: UiStyleOverride {
                    background: Some(self.panel),
                    border: Some(self.panel_border),
                    padding: Some(14_u32.saturating_mul(scale)),
                    vertical_gap: Some(6_u32.saturating_mul(scale)),
                    ..UiStyleOverride::default()
                },
                ..UiComponentStyle::default()
            },
            text: UiComponentStyle {
                base: UiStyleOverride {
                    text: Some(self.text),
                    ..UiStyleOverride::default()
                },
                ..UiComponentStyle::default()
            },
            button,
            toggle_bool: button,
            slider_f32: button,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellConfigError {
    InvalidIdentity,
    EmptyTitle,
    InvalidLogicalSize,
    EmptyActions,
    TooManyActions(usize),
    InvalidActionId(ActionId),
    EmptyActionLabel(ActionId),
    Control(ConfigurationError),
    UnknownTouchAction(ActionId),
    PartialTouchMovement,
    EmptyExtraEntryKey,
    EmptyExtraEntryLabel,
    DuplicateExtraEntry(String),
}

impl fmt::Display for ShellConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentity => {
                write!(
                    formatter,
                    "game identity must use lowercase letters, digits, '.', '_' or '-'"
                )
            }
            Self::EmptyTitle => write!(formatter, "game title must not be empty"),
            Self::InvalidLogicalSize => {
                write!(
                    formatter,
                    "logical simulation size must be between 1 and 4096 pixels"
                )
            }
            Self::EmptyActions => write!(formatter, "at least one game action must be declared"),
            Self::TooManyActions(count) => {
                write!(
                    formatter,
                    "too many game actions declared: {count} (max 12)"
                )
            }
            Self::InvalidActionId(action) => {
                write!(formatter, "invalid action id '{}'", action.as_str())
            }
            Self::EmptyActionLabel(action) => {
                write!(formatter, "action '{}' has an empty label", action.as_str())
            }
            Self::Control(error) => write!(formatter, "invalid default controls: {error:?}"),
            Self::UnknownTouchAction(action) => {
                write!(
                    formatter,
                    "touch binding references unknown action '{}'",
                    action.as_str()
                )
            }
            Self::PartialTouchMovement => write!(
                formatter,
                "touch movement requires all four directions (up, down, left, right)"
            ),
            Self::EmptyExtraEntryKey => write!(formatter, "extra main-menu entry key is empty"),
            Self::EmptyExtraEntryLabel => {
                write!(formatter, "extra main-menu entry label is empty")
            }
            Self::DuplicateExtraEntry(key) => {
                write!(formatter, "duplicate extra main-menu entry '{key}'")
            }
        }
    }
}

impl std::error::Error for ShellConfigError {}

#[derive(Debug, Clone)]
pub struct ShellConfig {
    pub identity: GameIdentity,
    pub title: String,
    pub subtitle: String,
    pub logical_size: Size,
    pub actions: Vec<ActionSpec>,
    pub touch: ShellTouchBindings,
    pub theme: ShellTheme,
    pub font: ShellFont,
    pub platform: ShellPlatform,
    pub default_profile: DisplayProfile,
    pub extra_main_entries: Vec<ShellExtraEntry>,
}

impl ShellConfig {
    pub fn new(identity: GameIdentity, title: impl Into<String>, logical_size: Size) -> Self {
        let platform = ShellPlatform::current();
        let title = title.into();
        Self {
            identity,
            subtitle: title.clone(),
            title,
            logical_size,
            actions: Vec::new(),
            touch: ShellTouchBindings::default(),
            theme: ShellTheme::default(),
            font: ShellFont::default(),
            platform,
            default_profile: platform.default_profile(),
            extra_main_entries: Vec::new(),
        }
    }

    pub fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    pub fn with_actions(mut self, actions: Vec<ActionSpec>) -> Self {
        self.actions = actions;
        self
    }

    pub fn with_action(mut self, action: ActionSpec) -> Self {
        self.actions.push(action);
        self
    }

    pub fn with_touch(mut self, touch: ShellTouchBindings) -> Self {
        self.touch = touch;
        self
    }

    pub fn with_theme(mut self, theme: ShellTheme) -> Self {
        self.theme = theme;
        self
    }

    pub fn with_font(mut self, font: ShellFont) -> Self {
        self.font = font;
        self
    }

    pub fn with_platform(mut self, platform: ShellPlatform) -> Self {
        self.platform = platform;
        self.default_profile = platform.default_profile();
        self
    }

    pub fn with_default_profile(mut self, profile: DisplayProfile) -> Self {
        self.default_profile = profile;
        self
    }

    pub fn with_extra_entry(mut self, key: &'static str, label: &'static str) -> Self {
        self.extra_main_entries.push(ShellExtraEntry { key, label });
        self
    }

    pub fn validate(&self) -> Result<(), ShellConfigError> {
        if !self.identity.is_valid() {
            return Err(ShellConfigError::InvalidIdentity);
        }
        if self.title.trim().is_empty() {
            return Err(ShellConfigError::EmptyTitle);
        }
        if self.logical_size.width == 0
            || self.logical_size.height == 0
            || self.logical_size.width > 4096
            || self.logical_size.height > 4096
        {
            return Err(ShellConfigError::InvalidLogicalSize);
        }
        if self.actions.is_empty() {
            return Err(ShellConfigError::EmptyActions);
        }
        if self.actions.len() > 12 {
            return Err(ShellConfigError::TooManyActions(self.actions.len()));
        }
        for action in &self.actions {
            let id = action.id.as_str();
            if id.is_empty()
                || !id.bytes().all(|byte| {
                    byte.is_ascii_lowercase()
                        || byte.is_ascii_digit()
                        || matches!(byte, b'.' | b'_' | b'-')
                })
            {
                return Err(ShellConfigError::InvalidActionId(action.id));
            }
            if action.label.trim().is_empty() {
                return Err(ShellConfigError::EmptyActionLabel(action.id));
            }
        }
        controls::build_configuration(&self.actions).map_err(ShellConfigError::Control)?;
        let movement = [
            self.touch.up,
            self.touch.down,
            self.touch.left,
            self.touch.right,
        ];
        let movement_count = movement.iter().filter(|entry| entry.is_some()).count();
        if movement_count > 0 && movement_count < 4 {
            return Err(ShellConfigError::PartialTouchMovement);
        }
        for action in self.touch.actions().into_iter().flatten() {
            if !self.actions.iter().any(|spec| spec.id == action) {
                return Err(ShellConfigError::UnknownTouchAction(action));
            }
        }
        let mut seen = Vec::new();
        for entry in &self.extra_main_entries {
            if entry.key.trim().is_empty() {
                return Err(ShellConfigError::EmptyExtraEntryKey);
            }
            if entry.label.trim().is_empty() {
                return Err(ShellConfigError::EmptyExtraEntryLabel);
            }
            if seen.contains(&entry.key) {
                return Err(ShellConfigError::DuplicateExtraEntry(entry.key.to_owned()));
            }
            seen.push(entry.key);
        }
        Ok(())
    }
}

/// Context supplied to the game only while simulation is allowed to advance.
pub struct ShellGameContext<'a, 'b> {
    pub frame: &'a mut Frame<'b>,
    controls: &'a ControlMap,
    bindings: &'a ControlConfiguration,
    pub logical_size: Size,
    pub render_size: Size,
    pub render_scale: u32,
    pub theme: ShellTheme,
}

impl ShellGameContext<'_, '_> {
    pub fn action(&self, action: ActionId) -> ButtonState {
        self.controls.action(action)
    }

    pub fn binding_label(&self, action: ActionId) -> String {
        binding_summary(self.bindings, action)
    }

    /// Fill a rectangle expressed in the game's logical simulation resolution.
    /// The shell maps it onto the currently selected render resolution without
    /// ever changing the logical geometry of game rules.
    pub fn fill_logical(&mut self, x: i32, y: i32, width: u32, height: u32, color: Pixel) {
        let scale = self.render_scale.max(1);
        let scaled_x = x.saturating_mul(scale as i32);
        let scaled_y = y.saturating_mul(scale as i32);
        self.frame.framebuffer.fill_rect(
            scaled_x,
            scaled_y,
            width.saturating_mul(scale),
            height.saturating_mul(scale),
            color,
        );
    }

    pub fn outline_logical(&mut self, x: i32, y: i32, width: u32, height: u32, color: Pixel) {
        let scale = self.render_scale.max(1);
        self.frame.framebuffer.draw_rect(
            x.saturating_mul(scale as i32),
            y.saturating_mul(scale as i32),
            width.saturating_mul(scale),
            height.saturating_mul(scale),
            color,
        );
    }

    pub fn clear(&mut self, color: Pixel) {
        self.frame.framebuffer.clear(color);
    }
}

pub trait ShellGame {
    fn update(&mut self, context: &mut ShellGameContext<'_, '_>) -> GameResult;

    fn draw_backdrop(&mut self, _framebuffer: &mut Framebuffer) {}

    fn on_new_session(&mut self) {}

    fn on_pause(&mut self) {}

    fn on_resume(&mut self) {}

    fn on_main_menu(&mut self) {}

    fn on_shell_entry(&mut self, _key: &str) {}
}

fn menu_control_map() -> ControlMap {
    let mut map = ControlMap::new();
    for binding in [
        ControlBinding::Key(Key::Up),
        ControlBinding::Key(Key::W),
        ControlBinding::Gamepad(GamepadButton::DPadUp),
        ControlBinding::Gamepad(GamepadButton::LeftStickUp),
    ] {
        map.bind(SHELL_UP, binding);
    }
    for binding in [
        ControlBinding::Key(Key::Down),
        ControlBinding::Key(Key::S),
        ControlBinding::Gamepad(GamepadButton::DPadDown),
        ControlBinding::Gamepad(GamepadButton::LeftStickDown),
    ] {
        map.bind(SHELL_DOWN, binding);
    }
    for binding in [
        ControlBinding::Key(Key::Left),
        ControlBinding::Key(Key::A),
        ControlBinding::Gamepad(GamepadButton::DPadLeft),
        ControlBinding::Gamepad(GamepadButton::LeftStickLeft),
    ] {
        map.bind(SHELL_LEFT, binding);
    }
    for binding in [
        ControlBinding::Key(Key::Right),
        ControlBinding::Key(Key::D),
        ControlBinding::Gamepad(GamepadButton::DPadRight),
        ControlBinding::Gamepad(GamepadButton::LeftStickRight),
    ] {
        map.bind(SHELL_RIGHT, binding);
    }
    for binding in [
        ControlBinding::Key(Key::Enter),
        ControlBinding::Key(Key::Space),
        ControlBinding::Gamepad(GamepadButton::South),
    ] {
        map.bind(SHELL_CONFIRM, binding);
    }
    for binding in [
        ControlBinding::Key(Key::Escape),
        ControlBinding::Gamepad(GamepadButton::East),
    ] {
        map.bind(SHELL_BACK, binding);
    }
    map.bind(SHELL_PAUSE, ControlBinding::Key(Key::Escape));
    map.bind(SHELL_PAUSE, ControlBinding::Gamepad(GamepadButton::Start));
    map
}

fn any_source_held(input: &Input) -> bool {
    controls::KEYS.into_iter().any(|key| input.key(key).held())
        || controls::GAMEPAD_BUTTONS
            .into_iter()
            .any(|button| input.gamepad_button_any(button).held())
}

pub fn layout_scale(size: Size) -> u32 {
    ((size.width / 640).min(size.height / 360)).clamp(1, 4)
}

fn hud_pause_rect(size: Size, scale: u32) -> Rect {
    let margin = 9_u32.saturating_mul(scale);
    let height = 26_u32.saturating_mul(scale);
    let width = 70_u32
        .saturating_mul(scale)
        .min(size.width.saturating_sub(margin.saturating_mul(2)));
    Rect {
        x: size.width.saturating_sub(width + margin) as i32,
        y: margin as i32,
        width,
        height,
    }
}

/// Short original sine probe encoded with GPE's PCM encoder. No external asset.
pub fn audio_probe_wav() -> Result<Vec<u8>, AudioError> {
    let sample_rate = 44_100_u32;
    let sample_count = (sample_rate as usize * 80) / 1000;
    let samples = (0..sample_count)
        .map(|index| {
            let t = index as f32 / sample_rate as f32;
            let duration = sample_count as f32 / sample_rate as f32;
            let attack = (t / 0.006).clamp(0.0, 1.0);
            let release = ((duration - t) / 0.02).clamp(0.0, 1.0);
            let envelope = attack.min(release);
            let wave = (std::f32::consts::TAU * 880.0 * t).sin();
            (wave * envelope * 0.25 * f32::from(i16::MAX)) as i16
        })
        .collect::<Vec<_>>();
    crate::pcm16_mono_wav(sample_rate, &samples)
}

fn build_touch_controls(
    config: &ShellConfig,
    surface: Size,
) -> (Option<crate::ui::TouchControls>, Option<String>) {
    use crate::ui::{
        ControlPlacement, DPadConfig, DirectionMode, DirectionalActions, FaceButtonArrangement,
        FaceButtons, FaceButtonsPlacement, Insets, MovementControl, TouchAnchor, TouchButtonConfig,
        TouchControls, TouchControlsConfig, TouchControlsLayout, TouchNavigationConfig,
        TouchVisibility,
    };
    if !config.touch.has_any() {
        return (None, None);
    }
    let scale = layout_scale(surface);
    let movement = if config.touch.has_movement() {
        MovementControl::DPad(DPadConfig {
            actions: DirectionalActions::new(
                config.touch.up.expect("validated touch up"),
                config.touch.down.expect("validated touch down"),
                config.touch.left.expect("validated touch left"),
                config.touch.right.expect("validated touch right"),
            ),
            direction_mode: DirectionMode::FourWay,
            placement: Some(ControlPlacement {
                anchor: TouchAnchor::BottomLeft,
                offset: (0, 0),
                visual_size: Size {
                    width: 104_u32.saturating_mul(scale),
                    height: 104_u32.saturating_mul(scale),
                },
                hit_padding: Insets::uniform(8_u32.saturating_mul(scale)),
            }),
        })
    } else {
        MovementControl::None
    };
    let buttons = FaceButtons {
        a: config
            .touch
            .primary
            .map(|action| TouchButtonConfig::new(action, "A")),
        b: config
            .touch
            .secondary
            .map(|action| TouchButtonConfig::new(action, "B")),
        x: config
            .touch
            .tertiary
            .map(|action| TouchButtonConfig::new(action, "X")),
        y: config
            .touch
            .quaternary
            .map(|action| TouchButtonConfig::new(action, "Y")),
    };
    let layout = TouchControlsLayout {
        safe_margin: Insets::uniform(8_u32.saturating_mul(scale)),
        movement: ControlPlacement {
            anchor: TouchAnchor::BottomLeft,
            offset: (0, 0),
            visual_size: Size {
                width: 104_u32.saturating_mul(scale),
                height: 104_u32.saturating_mul(scale),
            },
            hit_padding: Insets::uniform(8_u32.saturating_mul(scale)),
        },
        face_buttons: FaceButtonsPlacement {
            anchor: TouchAnchor::BottomRight,
            offset: (0, 0),
            button_size: Size {
                width: 44_u32.saturating_mul(scale),
                height: 44_u32.saturating_mul(scale),
            },
            center_offset: Size {
                width: 58_u32.saturating_mul(scale),
                height: 58_u32.saturating_mul(scale),
            },
            hit_padding: Insets::uniform(5_u32.saturating_mul(scale)),
            arrangement: FaceButtonArrangement::Diamond,
        },
        back: ControlPlacement {
            anchor: TouchAnchor::TopRight,
            offset: (0, 0),
            visual_size: Size {
                width: 72_u32.saturating_mul(scale),
                height: 28_u32.saturating_mul(scale),
            },
            hit_padding: Insets::uniform(4_u32.saturating_mul(scale)),
        },
    };
    let touch_config = TouchControlsConfig {
        movement,
        buttons,
        navigation: TouchNavigationConfig::default(),
        layout,
        style: crate::ui::TouchControlsStyle::default(),
        visibility: TouchVisibility::AfterFirstTouch,
    };
    match TouchControls::new(touch_config, surface) {
        Ok(touch) => (Some(touch), None),
        Err(error) => (None, Some(format!("TOUCH CONTROLS UNAVAILABLE: {error}"))),
    }
}

enum UiHandle {
    Button(String, WidgetRef<()>),
    Toggle(String, WidgetRef<bool>),
    Slider(String, WidgetRef<f32>),
}

fn run_shell_ui<'a, R>(
    framebuffer: &mut Framebuffer,
    state: &mut UiStateStore,
    input: UiInput<'_>,
    theme: UiTheme,
    stylesheet: UiStyleSheet,
    #[cfg_attr(not(feature = "outline-fonts"), allow(unused_variables))] outline_font: &mut Option<
        OutlineFontSlot,
    >,
    build: impl FnOnce(&mut UiBuilder<'a>) -> R,
) -> (UiOutput, R) {
    #[cfg(feature = "outline-fonts")]
    if let Some(font) = outline_font.as_mut() {
        return crate::ui::experimental::run_with_input_styled_outline(
            framebuffer,
            state,
            input,
            theme,
            stylesheet,
            crate::ui::experimental::UiOutlineText {
                font,
                text_px: 14.0,
                raster_scale: 2,
            },
            build,
        );
    }
    crate::ui::experimental::run_with_input_styled(
        framebuffer,
        state,
        input,
        theme,
        stylesheet,
        build,
    )
}

#[cfg(feature = "outline-fonts")]
type OutlineFontSlot = OutlineFont;
#[cfg(not(feature = "outline-fonts"))]
type OutlineFontSlot = ();

fn load_outline_font(font: ShellFont) -> Option<OutlineFontSlot> {
    #[cfg(feature = "outline-fonts")]
    {
        use crate::ui::fonts::BuiltinOutlineFont;
        let selected = match font {
            ShellFont::Figtree => BuiltinOutlineFont::Figtree,
            ShellFont::Exo2 => BuiltinOutlineFont::Exo2,
            ShellFont::Unbounded => BuiltinOutlineFont::Unbounded,
        };
        selected.load().ok()
    }
    #[cfg(not(feature = "outline-fonts"))]
    {
        let _ = font;
        None
    }
}

pub struct GameShell<G: ShellGame> {
    config: ShellConfig,
    game: G,
    preferences: Preferences,
    storage_key: String,
    startup_notices: Vec<String>,
    notice: Option<String>,
    stack: MenuStack<ShellPage>,
    playing: bool,
    resume_gate: bool,
    controls: ControlConfiguration,
    game_controls: ControlMap,
    menu_controls: ControlMap,
    game_surface: Framebuffer,
    touch_controls: Option<crate::ui::TouchControls>,
    item_rects: HashMap<String, Rect>,
    hud_pause_rect: Option<Rect>,
    hud_pointer_capture: bool,
    hud_touch_capture: Option<u64>,
    pending_confirm: Option<ConfirmKind>,
    capture_index: Option<usize>,
    capture_wait_release: bool,
    controls_page: usize,
    active_profile: DisplayProfile,
    audio_dirty: bool,
    fullscreen_pending_apply: bool,
    suppress_menu_input_once: bool,
    outline_font: Option<OutlineFontSlot>,
    frame_counter: u64,
    ignore_pointer_until_frame: u64,
    last_storage_error: Option<String>,
    last_audio_error: Option<String>,
    probe_registered: bool,
}

impl<G: ShellGame> GameShell<G> {
    pub fn new(config: ShellConfig, game: G) -> Result<Self, ShellConfigError> {
        config.validate()?;
        let preferences = Preferences::defaults(
            config.identity.as_str(),
            config.default_profile,
            &config.actions,
        );
        Self::from_loaded(
            config,
            game,
            LoadedPreferences {
                preferences,
                notices: Vec::new(),
                found: false,
            },
        )
    }

    pub fn load(
        config: ShellConfig,
        game: G,
        storage: &mut dyn LocalStorage,
    ) -> Result<Self, ShellConfigError> {
        config.validate()?;
        let loaded = load_preferences(
            config.identity.as_str(),
            config.platform,
            config.default_profile,
            &config.actions,
            storage,
        );
        Self::from_loaded(config, game, loaded)
    }

    fn from_loaded(
        config: ShellConfig,
        game: G,
        mut loaded: LoadedPreferences,
    ) -> Result<Self, ShellConfigError> {
        let (controls, binding_notices) =
            controls::configuration_with_preferences(&loaded.preferences, &config.actions)
                .map_err(ShellConfigError::Control)?;
        loaded.notices.extend(binding_notices);
        loaded.preferences.bindings = controls::saved_bindings(&controls, &config.actions);
        let mut game_controls = ControlMap::new();
        controls.apply_to(&mut game_controls);
        let active_profile = loaded.preferences.display.profile;
        let startup_size = active_profile.size();
        let (touch_controls, touch_error) = build_touch_controls(&config, startup_size);
        if let Some(error) = touch_error {
            loaded.notices.push(error);
        }
        let render_size = loaded
            .preferences
            .display
            .render_scale
            .surface_size(config.logical_size);
        let game_surface = Framebuffer::new(render_size.width, render_size.height);
        let storage_key = config.identity.preferences_key();
        let font = config.font;
        let notice = if loaded.notices.is_empty() {
            None
        } else {
            Some(loaded.notices.join(" | "))
        };
        let startup_notices = loaded.notices;
        Ok(Self {
            config,
            game,
            preferences: loaded.preferences,
            storage_key,
            startup_notices,
            notice,
            stack: MenuStack::new(ShellPage::Main),
            playing: false,
            resume_gate: false,
            controls,
            game_controls,
            menu_controls: menu_control_map(),
            game_surface,
            touch_controls,
            item_rects: HashMap::new(),
            hud_pause_rect: None,
            hud_pointer_capture: false,
            hud_touch_capture: None,
            pending_confirm: None,
            capture_index: None,
            capture_wait_release: false,
            controls_page: 0,
            active_profile,
            audio_dirty: true,
            fullscreen_pending_apply: true,
            suppress_menu_input_once: false,
            outline_font: load_outline_font(font),
            frame_counter: 0,
            ignore_pointer_until_frame: 0,
            last_storage_error: None,
            last_audio_error: None,
            probe_registered: false,
        })
    }

    pub fn config(&self) -> &ShellConfig {
        &self.config
    }

    pub fn game(&self) -> &G {
        &self.game
    }

    pub fn game_mut(&mut self) -> &mut G {
        &mut self.game
    }

    pub fn preferences(&self) -> &Preferences {
        &self.preferences
    }

    pub fn active_profile(&self) -> DisplayProfile {
        self.active_profile
    }

    pub fn restart_required(&self) -> bool {
        self.preferences.display.profile != self.active_profile
    }

    pub fn logical_size(&self) -> Size {
        self.config.logical_size
    }

    pub fn render_surface_size(&self) -> Size {
        Size {
            width: self.game_surface.width(),
            height: self.game_surface.height(),
        }
    }

    pub fn render_scale(&self) -> u32 {
        self.preferences.display.render_scale.factor()
    }

    pub fn storage_key(&self) -> &str {
        &self.storage_key
    }

    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn startup_notices(&self) -> &[String] {
        &self.startup_notices
    }

    pub fn last_storage_error(&self) -> Option<&str> {
        self.last_storage_error.as_deref()
    }

    pub fn last_audio_error(&self) -> Option<&str> {
        self.last_audio_error.as_deref()
    }

    pub fn binding_label(&self, action: ActionId) -> String {
        binding_summary(&self.controls, action)
    }

    pub fn item_rect(&self, key: &str) -> Option<Rect> {
        self.item_rects.get(key).copied()
    }

    pub fn hud_pause_rect(&self) -> Option<Rect> {
        self.hud_pause_rect
    }

    pub fn menu_depth(&self) -> usize {
        self.stack.depth()
    }

    pub fn touch_controls(&self) -> Option<&crate::ui::TouchControls> {
        self.touch_controls.as_ref()
    }

    pub fn screen(&self) -> ShellScreen {
        if self.playing {
            return ShellScreen::Playing;
        }
        match self.stack.current() {
            ShellPage::Main => ShellScreen::MainMenu,
            ShellPage::Pause => ShellScreen::PauseMenu,
            ShellPage::Options => ShellScreen::Options,
            ShellPage::Display => ShellScreen::DisplayOptions,
            ShellPage::Audio => ShellScreen::AudioOptions,
            ShellPage::Controls => ShellScreen::Controls,
            ShellPage::Capture => ShellScreen::BindingCapture,
            ShellPage::Confirm => ShellScreen::Confirm,
        }
    }

    pub fn update_frame(&mut self, frame: &mut Frame<'_>) -> GameResult {
        self.frame_counter = self.frame_counter.saturating_add(1);
        self.item_rects.clear();
        self.menu_controls.update(frame.input);

        if self.audio_dirty {
            self.apply_audio(frame.audio);
            self.audio_dirty = false;
        }
        if self.fullscreen_pending_apply {
            self.fullscreen_pending_apply = false;
            if self.config.platform.supports_fullscreen() {
                crate::request_fullscreen(
                    self.preferences.display.window_mode == WindowMode::Fullscreen,
                );
            }
        }

        if self.playing {
            self.step_playing(frame)
        } else {
            self.step_menu(frame)
        }
    }

    fn apply_audio(&mut self, audio: &mut dyn Audio) {
        let results = [
            audio.set_master_volume(self.preferences.audio.master),
            audio.set_master_muted(self.preferences.audio_muted),
            audio.set_bus_volume(AudioBus::Music, self.preferences.audio.music),
            audio.set_bus_volume(AudioBus::Sfx, self.preferences.audio.sfx),
            audio.set_bus_volume(AudioBus::Ui, self.preferences.audio.ui),
        ];
        let first_error = results.into_iter().find_map(Result::err);
        match first_error {
            Some(error) => {
                self.last_audio_error = Some(error.to_string());
                self.notice = Some(format!("AUDIO ERROR: {error}"));
            }
            None => self.last_audio_error = None,
        }
    }

    fn play_probe(&mut self, audio: &mut dyn Audio) {
        if !self.probe_registered {
            let wav = match audio_probe_wav() {
                Ok(wav) => wav,
                Err(error) => {
                    self.last_audio_error = Some(error.to_string());
                    return;
                }
            };
            match audio.register_wav(AUDIO_PROBE_SOUND, &wav) {
                Ok(()) => self.probe_registered = true,
                Err(error) => {
                    self.last_audio_error = Some(error.to_string());
                    return;
                }
            }
        }
        if let Err(error) = audio.play_on_bus(AUDIO_PROBE_SOUND, AudioBus::Ui) {
            self.last_audio_error = Some(error.to_string());
        }
    }

    fn persist(&mut self, frame: &mut Frame<'_>) {
        self.preferences.bindings = controls::saved_bindings(&self.controls, &self.config.actions);
        let encoded = encode_preferences(&self.preferences);
        match frame.storage.set(&self.storage_key, &encoded) {
            Ok(()) => self.last_storage_error = None,
            Err(error) => {
                self.last_storage_error = Some(error.to_string());
                self.notice = Some(format!("SAVE FAILED: {error}"));
            }
        }
    }

    fn present_game(&self, framebuffer: &mut Framebuffer) {
        framebuffer.clear(self.config.theme.backdrop);
        let bounds = Rect {
            x: 0,
            y: 0,
            width: framebuffer.width(),
            height: framebuffer.height(),
        };
        if present_pixel_surface(framebuffer, &self.game_surface, bounds).is_none() {
            let _ = present_pixel_surface_fit(framebuffer, &self.game_surface, bounds);
        }
    }

    fn step_playing(&mut self, frame: &mut Frame<'_>) -> GameResult {
        if self.menu_controls.action(SHELL_PAUSE).pressed() {
            self.enter_pause();
            self.suppress_menu_input_once = true;
            return self.step_menu(frame);
        }

        let pause_rect = hud_pause_rect(
            Size {
                width: frame.framebuffer.width(),
                height: frame.framebuffer.height(),
            },
            layout_scale(Size {
                width: frame.framebuffer.width(),
                height: frame.framebuffer.height(),
            }),
        );
        self.hud_pause_rect = Some(pause_rect);
        if self.update_hud_pause(frame.input, pause_rect) {
            self.enter_pause();
            self.suppress_menu_input_once = true;
            return self.step_menu(frame);
        }

        if self.resume_gate {
            self.game_controls.update(frame.input);
            if !any_source_held(frame.input) {
                self.resume_gate = false;
            }
            self.present_game(frame.framebuffer);
            self.draw_game_hud(frame.framebuffer);
            return GameResult::Continue;
        }

        if let Some(touch) = self.touch_controls.as_mut() {
            touch.update(frame.input, &mut self.game_controls);
        }
        self.game_controls.update(frame.input);

        let render_size = Size {
            width: self.game_surface.width(),
            height: self.game_surface.height(),
        };
        let result = {
            let shell = &mut *self;
            let mut child = Frame {
                framebuffer: &mut shell.game_surface,
                input: frame.input,
                delta_time: frame.delta_time,
                storage: &mut *frame.storage,
                audio: &mut *frame.audio,
                surface_size: render_size,
                viewport: Viewport::new(render_size, render_size),
            };
            let mut context = ShellGameContext {
                frame: &mut child,
                controls: &shell.game_controls,
                bindings: &shell.controls,
                logical_size: shell.config.logical_size,
                render_size,
                render_scale: shell.preferences.display.render_scale.factor(),
                theme: shell.config.theme,
            };
            shell.game.update(&mut context)
        };

        self.present_game(frame.framebuffer);
        if let Some(touch) = self.touch_controls.as_ref() {
            touch.draw(frame.framebuffer);
        }
        self.draw_game_hud(frame.framebuffer);
        result
    }

    fn enter_pause(&mut self) {
        self.playing = false;
        self.resume_gate = false;
        self.hud_pointer_capture = false;
        self.hud_touch_capture = None;
        if let Some(touch) = self.touch_controls.as_mut() {
            touch.reset(&mut self.game_controls);
        }
        self.stack = MenuStack::new(ShellPage::Pause);
        self.pending_confirm = None;
        self.capture_index = None;
        self.capture_wait_release = false;
        self.game.on_pause();
    }

    fn enter_playing(&mut self) {
        self.playing = true;
        self.resume_gate = true;
        self.stack = MenuStack::new(ShellPage::Main);
        self.hud_pointer_capture = false;
        self.hud_touch_capture = None;
    }

    fn update_hud_pause(&mut self, input: &Input, rect: Rect) -> bool {
        let touches = input.touches();
        if !touches.is_empty() {
            self.hud_pointer_capture = false;
            for touch in touches {
                match touch.phase {
                    TouchPhase::Started => {
                        if touch
                            .position
                            .is_some_and(|position| rect.contains(position))
                        {
                            self.hud_touch_capture = Some(touch.id);
                        }
                    }
                    TouchPhase::Moved => {
                        if self.hud_touch_capture == Some(touch.id)
                            && !touch
                                .position
                                .is_some_and(|position| rect.contains(position))
                        {
                            self.hud_touch_capture = None;
                        }
                    }
                    TouchPhase::Ended => {
                        let activated = self.hud_touch_capture == Some(touch.id)
                            && touch
                                .position
                                .is_some_and(|position| rect.contains(position));
                        if self.hud_touch_capture == Some(touch.id) {
                            self.hud_touch_capture = None;
                        }
                        if activated {
                            return true;
                        }
                    }
                    TouchPhase::Cancelled => {
                        if self.hud_touch_capture == Some(touch.id) {
                            self.hud_touch_capture = None;
                        }
                    }
                }
            }
            self.ignore_pointer_until_frame = self.frame_counter.saturating_add(1);
            return false;
        }

        if self.frame_counter <= self.ignore_pointer_until_frame {
            return false;
        }

        let left = input.mouse_button(MouseButton::Left);
        if left.pressed() {
            self.hud_pointer_capture = input
                .mouse_position()
                .is_some_and(|position| rect.contains(position));
        }
        if left.released() {
            let activated = self.hud_pointer_capture
                && input
                    .mouse_position()
                    .is_some_and(|position| rect.contains(position));
            self.hud_pointer_capture = false;
            return activated;
        }
        false
    }

    fn build_ui_input<'a>(&mut self, input: &'a Input) -> UiInput<'a> {
        let touches = input.touches();
        let pointer = if touches.is_empty() && self.frame_counter > self.ignore_pointer_until_frame
        {
            UiPointerInput {
                position: input.mouse_position(),
                pressed: input.mouse_button(MouseButton::Left).pressed(),
                released: input.mouse_button(MouseButton::Left).released(),
            }
        } else {
            UiPointerInput::default()
        };
        if !touches.is_empty() {
            self.ignore_pointer_until_frame = self.frame_counter.saturating_add(1);
        }
        UiInput {
            nav: UiNavInput {
                up: self.menu_controls.action(SHELL_UP).pressed(),
                down: self.menu_controls.action(SHELL_DOWN).pressed(),
                left: self.menu_controls.action(SHELL_LEFT).pressed(),
                right: self.menu_controls.action(SHELL_RIGHT).pressed(),
                confirm: self.menu_controls.action(SHELL_CONFIRM).pressed(),
                cancel: self.menu_controls.action(SHELL_BACK).pressed(),
            },
            pointer,
            touches,
        }
    }

    fn step_menu(&mut self, frame: &mut Frame<'_>) -> GameResult {
        let page = *self.stack.current();
        let skip_input = self.suppress_menu_input_once;
        self.suppress_menu_input_once = false;
        let size = Size {
            width: frame.framebuffer.width(),
            height: frame.framebuffer.height(),
        };
        let scale = layout_scale(size);
        let cancel_pressed = !skip_input
            && self.menu_controls.action(SHELL_BACK).pressed()
            && page != ShellPage::Capture;
        let capture_cancel = !skip_input
            && page == ShellPage::Capture
            && self.menu_controls.action(SHELL_BACK).pressed();

        let mut ui_input = if skip_input || cancel_pressed || capture_cancel {
            UiInput::default()
        } else {
            self.build_ui_input(frame.input)
        };
        if capture_cancel {
            ui_input = UiInput::default();
        }

        frame.framebuffer.clear(self.config.theme.backdrop);
        if page == ShellPage::Main {
            self.game.draw_backdrop(frame.framebuffer);
        }

        let view = PageView {
            subtitle: self.config.subtitle.clone(),
            platform: self.config.platform,
            actions: self.config.actions.clone(),
            action_bindings: self
                .config
                .actions
                .iter()
                .map(|action| binding_summary(&self.controls, action.id))
                .collect(),
            display: self.preferences.display,
            active_profile: self.active_profile,
            logical: self.config.logical_size,
            framebuffer: size,
            surface: frame.surface_size,
            render_size: self.render_surface_size(),
            audio: self.preferences.audio,
            audio_muted: self.preferences.audio_muted,
            extra_entries: self.config.extra_main_entries.clone(),
            capture_label: self
                .capture_index
                .and_then(|index| self.config.actions.get(index))
                .map(|action| action.label.to_owned())
                .unwrap_or_else(|| "ACTION".to_owned()),
            capture_binding: self
                .capture_index
                .and_then(|index| self.config.actions.get(index))
                .map(|action| binding_summary(&self.controls, action.id))
                .unwrap_or_default(),
            confirm_kind: self.pending_confirm,
            notice: self.notice.clone(),
            controls_page: self.controls_page,
            restart_required: self.preferences.display.profile != self.active_profile,
        };

        let ui_theme = self.config.theme.ui_theme(scale);
        let stylesheet = self.config.theme.stylesheet(scale);
        let state = self.stack.ui_state_mut();
        let (output, handles) = run_shell_ui(
            frame.framebuffer,
            state,
            ui_input,
            ui_theme,
            stylesheet,
            &mut self.outline_font,
            |ui| build_page(ui, page, &view, &self.config.theme),
        );

        let mut activated = Vec::new();
        let mut toggles = Vec::new();
        let mut sliders = Vec::new();
        for handle in handles {
            match handle {
                UiHandle::Button(key, widget) => {
                    if let Some(rect) = output.rect(widget) {
                        self.item_rects.insert(key.clone(), rect);
                    }
                    if output.activated(widget) {
                        activated.push(key);
                    }
                }
                UiHandle::Toggle(key, widget) => {
                    if let Some(rect) = output.rect(widget) {
                        self.item_rects.insert(key.clone(), rect);
                    }
                    if let Some(value) = output.changed(widget) {
                        toggles.push((key, value));
                    }
                }
                UiHandle::Slider(key, widget) => {
                    if let Some(rect) = output.rect(widget) {
                        self.item_rects.insert(key.clone(), rect);
                    }
                    if let Some(value) = output.changed(widget) {
                        sliders.push((key, value));
                    }
                }
            }
        }

        if cancel_pressed {
            return self.handle_cancel(frame);
        }

        if page == ShellPage::Capture {
            if capture_cancel {
                self.end_capture();
                self.notice = Some("REBIND CANCELLED".to_owned());
                return GameResult::Continue;
            }
            if activated.iter().any(|key| key == "capture.cancel") {
                self.end_capture();
                self.notice = Some("REBIND CANCELLED".to_owned());
                return GameResult::Continue;
            }
            self.process_capture(frame);
            return GameResult::Continue;
        }

        // Apply value edits before page actions so a change and a transition in
        // the same frame are both deterministic.
        for (key, value) in sliders {
            self.apply_slider_change(&key, value, frame);
        }
        for (key, value) in toggles {
            self.apply_toggle_change(&key, value, frame);
        }

        for key in activated {
            if let Some(result) = self.handle_page_action(page, &key, frame) {
                return result;
            }
            if self.playing {
                return GameResult::Continue;
            }
        }

        GameResult::Continue
    }

    fn apply_cancel(&mut self, page: ShellPage) {
        self.notice = None;
        match page {
            ShellPage::Main => {}
            ShellPage::Pause => {
                if self.stack.depth() == 1 {
                    self.enter_playing();
                    self.game.on_resume();
                } else {
                    self.stack.back();
                }
            }
            ShellPage::Options => {
                self.stack.back();
            }
            ShellPage::Display => {
                self.stack.back();
            }
            ShellPage::Audio => {
                self.stack.back();
            }
            ShellPage::Controls => {
                self.stack.back();
            }
            ShellPage::Capture => {
                self.end_capture();
                self.notice = Some("REBIND CANCELLED".to_owned());
            }
            ShellPage::Confirm => {
                self.stack.back();
                self.pending_confirm = None;
            }
        }
    }

    fn handle_cancel(&mut self, _frame: &mut Frame<'_>) -> GameResult {
        let page = *self.stack.current();
        self.apply_cancel(page);
        GameResult::Continue
    }

    fn apply_slider_change(&mut self, key: &str, value: f32, frame: &mut Frame<'_>) {
        let bounded = if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            return;
        };
        match key {
            "audio.master" => self.preferences.audio.master = bounded,
            "audio.music" => self.preferences.audio.music = bounded,
            "audio.sfx" => self.preferences.audio.sfx = bounded,
            "audio.ui" => self.preferences.audio.ui = bounded,
            _ => return,
        }
        self.apply_audio(frame.audio);
        self.persist(frame);
    }

    fn apply_toggle_change(&mut self, key: &str, value: bool, frame: &mut Frame<'_>) {
        if key != "audio.mute" {
            return;
        }
        self.preferences.audio_muted = value;
        self.apply_audio(frame.audio);
        self.play_probe(frame.audio);
        self.persist(frame);
        self.notice = Some(if value {
            "AUDIO MUTED".to_owned()
        } else {
            "AUDIO UNMUTED".to_owned()
        });
    }

    fn handle_page_action(
        &mut self,
        page: ShellPage,
        key: &str,
        frame: &mut Frame<'_>,
    ) -> Option<GameResult> {
        self.notice = None;
        match page {
            ShellPage::Main => match key {
                "main.play" => {
                    self.notice = None;
                    self.game.on_new_session();
                    self.enter_playing();
                }
                "main.options" => self.stack.push(ShellPage::Options),
                "main.quit" => {
                    if self.config.platform.supports_quit() {
                        self.pending_confirm = Some(ConfirmKind::Quit);
                        self.stack.push(ShellPage::Confirm);
                    } else {
                        self.notice = Some("CLOSE THIS BROWSER TAB TO QUIT".to_owned());
                    }
                }
                other if other.starts_with("main.extra.") => {
                    let entry_key = other.trim_start_matches("main.extra.");
                    if let Some(entry) = self
                        .config
                        .extra_main_entries
                        .iter()
                        .find(|entry| entry.key == entry_key)
                    {
                        self.game.on_shell_entry(entry.key);
                        self.notice = Some(format!("ENTRY: {}", entry.label));
                    }
                }
                _ => {}
            },
            ShellPage::Pause => match key {
                "pause.resume" => {
                    self.enter_playing();
                    self.game.on_resume();
                }
                "pause.options" => self.stack.push(ShellPage::Options),
                "pause.main_menu" => {
                    self.pending_confirm = Some(ConfirmKind::MainMenu);
                    self.stack.push(ShellPage::Confirm);
                }
                "pause.quit" => {
                    if self.config.platform.supports_quit() {
                        self.pending_confirm = Some(ConfirmKind::Quit);
                        self.stack.push(ShellPage::Confirm);
                    } else {
                        self.notice = Some("CLOSE THIS BROWSER TAB TO QUIT".to_owned());
                    }
                }
                _ => {}
            },
            ShellPage::Options => match key {
                "options.display" => self.stack.push(ShellPage::Display),
                "options.audio" => self.stack.push(ShellPage::Audio),
                "options.controls" => {
                    self.controls_page = 0;
                    self.stack.push(ShellPage::Controls)
                }
                "options.back" => {
                    self.stack.back();
                }
                _ => {}
            },
            ShellPage::Display => match key {
                "display.profile" => {
                    self.preferences.display.profile = self.preferences.display.profile.next();
                    self.persist(frame);
                    self.notice = Some(if self.restart_required() {
                        format!(
                            "PROFILE {} SAVED - RESTART REQUIRED",
                            self.preferences.display.profile.label()
                        )
                    } else {
                        format!(
                            "PROFILE {} MATCHES ACTIVE",
                            self.preferences.display.profile.label()
                        )
                    });
                }
                "display.render" => {
                    self.preferences.display.render_scale =
                        self.preferences.display.render_scale.next();
                    let size = self
                        .preferences
                        .display
                        .render_scale
                        .surface_size(self.config.logical_size);
                    self.game_surface = Framebuffer::new(size.width, size.height);
                    self.persist(frame);
                    self.notice = Some(format!(
                        "RENDER RESOLUTION {} ({}X{}) APPLIED",
                        self.preferences.display.render_scale.label(),
                        size.width,
                        size.height
                    ));
                }
                "display.window" => {
                    if self.config.platform.supports_fullscreen() {
                        let next = self.preferences.display.window_mode.toggled();
                        if crate::request_fullscreen(next == WindowMode::Fullscreen) {
                            self.preferences.display.window_mode = next;
                            self.persist(frame);
                            self.notice = Some(format!("WINDOW MODE: {}", next.label()));
                        } else {
                            self.notice = Some("FULLSCREEN NOT SUPPORTED".to_owned());
                        }
                    } else {
                        self.notice = Some("FULLSCREEN UNAVAILABLE IN BROWSER".to_owned());
                    }
                }
                "display.back" => {
                    self.stack.back();
                }
                _ => {}
            },
            ShellPage::Audio => match key {
                "audio.reset" => {
                    self.preferences.audio = AudioSettings::default();
                    self.preferences.audio_muted = false;
                    self.apply_audio(frame.audio);
                    self.play_probe(frame.audio);
                    self.persist(frame);
                    self.notice = Some("AUDIO RESET".to_owned());
                }
                "audio.back" => {
                    self.stack.back();
                }
                _ => {}
            },
            ShellPage::Controls => {
                if let Some(action_id) = key.strip_prefix("controls.action.") {
                    if let Some(index) = self
                        .config
                        .actions
                        .iter()
                        .position(|action| action.id.as_str() == action_id)
                    {
                        self.capture_index = Some(index);
                        self.capture_wait_release = true;
                        self.stack.push(ShellPage::Capture);
                    }
                } else {
                    match key {
                        "controls.reset" => {
                            self.controls.restore_defaults();
                            self.controls.apply_to(&mut self.game_controls);
                            self.persist(frame);
                            self.notice = Some("CONTROLS RESET TO DEFAULTS".to_owned());
                        }
                        "controls.back" => {
                            self.stack.back();
                        }
                        "controls.prev" => {
                            self.controls_page = self.controls_page.saturating_sub(1);
                        }
                        "controls.next" => {
                            let pages = self.controls_page_count();
                            if self.controls_page + 1 < pages {
                                self.controls_page += 1;
                            }
                        }
                        _ => {}
                    }
                }
            }
            ShellPage::Confirm => match key {
                "confirm.yes" => match self.pending_confirm {
                    Some(ConfirmKind::Quit) => {
                        if self.config.platform.supports_quit() {
                            return Some(GameResult::Exit);
                        }
                        self.notice = Some("CLOSE THIS BROWSER TAB TO QUIT".to_owned());
                        self.stack.back();
                        self.pending_confirm = None;
                    }
                    Some(ConfirmKind::MainMenu) => {
                        self.pending_confirm = None;
                        self.playing = false;
                        self.resume_gate = false;
                        self.stack = MenuStack::new(ShellPage::Main);
                        self.game.on_main_menu();
                    }
                    None => {
                        self.stack.back();
                    }
                },
                "confirm.no" => {
                    self.stack.back();
                    self.pending_confirm = None;
                }
                _ => {}
            },
            ShellPage::Capture => {}
        }
        None
    }

    fn controls_page_count(&self) -> usize {
        let per_page = controls_per_page();
        if self.config.actions.len() <= per_page {
            1
        } else {
            self.config.actions.len().div_ceil(per_page)
        }
    }

    fn end_capture(&mut self) {
        self.capture_index = None;
        self.capture_wait_release = false;
        if *self.stack.current() == ShellPage::Capture && self.stack.depth() > 1 {
            self.stack.back();
        }
    }

    fn process_capture(&mut self, frame: &mut Frame<'_>) {
        if self.capture_index.is_none() {
            return;
        }
        if self.capture_wait_release {
            if any_source_held(frame.input) {
                return;
            }
            self.capture_wait_release = false;
            return;
        }
        let pressed_key = controls::KEYS
            .into_iter()
            .find(|key| frame.input.key(*key).pressed());
        if let Some(key) = pressed_key {
            if key == Key::Escape {
                self.end_capture();
                self.notice = Some("REBIND CANCELLED".to_owned());
                return;
            }
            self.try_rebind(frame, 0, ControlBinding::Key(key));
            return;
        }
        let pressed_button = controls::GAMEPAD_BUTTONS
            .into_iter()
            .find(|button| frame.input.gamepad_button_any(*button).pressed());
        if let Some(button) = pressed_button {
            self.try_rebind(frame, 1, ControlBinding::Gamepad(button));
        }
    }

    fn try_rebind(&mut self, frame: &mut Frame<'_>, slot: usize, binding: ControlBinding) {
        let Some(index) = self.capture_index else {
            return;
        };
        let Some(spec) = self.config.actions.get(index).copied() else {
            self.end_capture();
            return;
        };
        match self.controls.replace(&[(spec.id, slot, binding)]) {
            Ok(()) => {
                self.controls.apply_to(&mut self.game_controls);
                self.persist(frame);
                self.play_probe(frame.audio);
                self.notice = Some(format!("{} = {}", spec.label, binding_label(binding)));
            }
            Err(error) => {
                self.notice = Some(describe_configuration_error(&error, &self.config.actions));
            }
        }
        self.end_capture();
    }

    fn draw_game_hud(&mut self, framebuffer: &mut Framebuffer) {
        let size = Size {
            width: framebuffer.width(),
            height: framebuffer.height(),
        };
        let scale = layout_scale(size);
        let theme = self.config.theme;
        let padding = 8_u32.saturating_mul(scale);
        let title_px = 11_u32.saturating_mul(scale);
        let hint_px = 9_u32.saturating_mul(scale);
        let top_height = padding
            .saturating_add(title_px)
            .saturating_add(4_u32.saturating_mul(scale))
            .saturating_add(hint_px)
            .saturating_add(padding)
            .min(size.height / 3);
        framebuffer.fill_rect(0, 0, size.width, top_height, theme.panel);
        framebuffer.fill_rect(
            0,
            top_height.saturating_sub(2_u32.saturating_mul(scale)) as i32,
            size.width,
            2_u32.saturating_mul(scale),
            theme.accent,
        );
        let title_rect = Rect {
            x: padding as i32,
            y: padding as i32,
            width: size.width.saturating_sub(padding.saturating_mul(2)),
            height: title_px,
        };
        let title = self.config.title.clone();
        self.draw_direct_text(
            framebuffer,
            &title,
            title_rect,
            theme.accent,
            title_px as f32,
            false,
        );
        let pause_rect = self
            .hud_pause_rect
            .unwrap_or_else(|| hud_pause_rect(size, scale));
        framebuffer.fill_rect(
            pause_rect.x,
            pause_rect.y,
            pause_rect.width,
            pause_rect.height,
            theme.button,
        );
        framebuffer.draw_rect(
            pause_rect.x,
            pause_rect.y,
            pause_rect.width,
            pause_rect.height,
            theme.accent,
        );
        self.draw_direct_text(
            framebuffer,
            "PAUSE",
            pause_rect,
            theme.text,
            11.0_f32 * scale as f32,
            true,
        );
        let hints = self
            .config
            .actions
            .iter()
            .map(|action| {
                format!(
                    "{} {}",
                    action.label,
                    binding_summary(&self.controls, action.id)
                )
            })
            .collect::<Vec<_>>()
            .join("  ");
        let hint_rect = Rect {
            x: padding as i32,
            y: padding
                .saturating_add(title_px)
                .saturating_add(4_u32.saturating_mul(scale)) as i32,
            width: size.width.saturating_sub(padding.saturating_mul(2)),
            height: hint_px,
        };
        self.draw_direct_text(
            framebuffer,
            &hints,
            hint_rect,
            theme.muted_text,
            hint_px as f32,
            false,
        );
    }

    fn draw_direct_text(
        &mut self,
        framebuffer: &mut Framebuffer,
        text: &str,
        rect: Rect,
        color: Pixel,
        px: f32,
        centered: bool,
    ) {
        #[cfg(feature = "outline-fonts")]
        if let Some(font) = self.outline_font.as_mut() {
            if centered {
                let measured = font.measure(text, px, rect);
                let x = rect.x + ((i64::from(rect.width) - i64::from(measured.width)) / 2) as i32;
                let y = rect.y + ((i64::from(rect.height) - i64::from(measured.height)) / 2) as i32;
                let centered_rect = Rect {
                    x,
                    y,
                    width: rect
                        .width
                        .saturating_sub(x.saturating_sub(rect.x).max(0) as u32),
                    height: rect
                        .height
                        .saturating_sub(y.saturating_sub(rect.y).max(0) as u32),
                };
                let _ = font.draw(framebuffer, text, px, centered_rect, color);
            } else {
                let _ = font.draw(framebuffer, text, px, rect, color);
            }
            return;
        }
        let scale = ((px / 7.0).round() as u32).max(1);
        if centered {
            let (width, height) = Framebuffer::text_size(text, scale);
            let x = rect.x + ((i64::from(rect.width) - i64::from(width)) / 2) as i32;
            let y = rect.y + ((i64::from(rect.height) - i64::from(height)) / 2) as i32;
            framebuffer.draw_text_scaled(x, y, text, scale, color);
        } else {
            framebuffer.draw_text_scaled(rect.x, rect.y, text, scale, color);
        }
    }
}

fn controls_per_page() -> usize {
    5
}

struct PageView {
    subtitle: String,
    platform: ShellPlatform,
    actions: Vec<ActionSpec>,
    action_bindings: Vec<String>,
    display: DisplaySettings,
    active_profile: DisplayProfile,
    logical: Size,
    framebuffer: Size,
    surface: Size,
    render_size: Size,
    audio: AudioSettings,
    audio_muted: bool,
    extra_entries: Vec<ShellExtraEntry>,
    capture_label: String,
    capture_binding: String,
    confirm_kind: Option<ConfirmKind>,
    notice: Option<String>,
    controls_page: usize,
    restart_required: bool,
}

fn push_button(
    ui: &mut UiBuilder<'_>,
    handles: &mut Vec<UiHandle>,
    key: &str,
    label: impl Into<String>,
) {
    let label = label.into();
    let widget = ui.keyed(key, |ui| ui.button(label));
    handles.push(UiHandle::Button(key.to_owned(), widget));
}

fn push_text(ui: &mut UiBuilder<'_>, text: &str, color: Option<Pixel>) {
    match color {
        Some(color) => {
            ui.text_styled(
                text.to_owned(),
                UiStyleOverride {
                    text: Some(color),
                    ..UiStyleOverride::default()
                },
            );
        }
        None => {
            ui.text(text.to_owned());
        }
    }
}

fn build_page(
    ui: &mut UiBuilder<'_>,
    page: ShellPage,
    view: &PageView,
    theme: &ShellTheme,
) -> Vec<UiHandle> {
    let mut handles = Vec::new();
    match page {
        ShellPage::Main => {
            push_text(ui, &view.subtitle, Some(theme.accent));
            push_button(ui, &mut handles, "main.play", "PLAY");
            push_button(ui, &mut handles, "main.options", "OPTIONS");
            for entry in &view.extra_entries {
                push_button(
                    ui,
                    &mut handles,
                    &format!("main.extra.{}", entry.key),
                    entry.label,
                );
            }
            push_button(ui, &mut handles, "main.quit", "QUIT");
            if let Some(notice) = view.notice.as_deref() {
                push_text(ui, notice, Some(theme.warning));
            }
        }
        ShellPage::Pause => {
            push_text(ui, "PAUSED", Some(theme.accent));
            push_button(ui, &mut handles, "pause.resume", "RESUME");
            push_button(ui, &mut handles, "pause.options", "OPTIONS");
            push_button(ui, &mut handles, "pause.main_menu", "MAIN MENU");
            if view.platform.supports_quit() {
                push_button(ui, &mut handles, "pause.quit", "QUIT");
            }
            if let Some(notice) = view.notice.as_deref() {
                push_text(ui, notice, Some(theme.warning));
            }
        }
        ShellPage::Options => {
            push_text(ui, "OPTIONS", Some(theme.accent));
            push_button(ui, &mut handles, "options.display", "DISPLAY");
            push_button(ui, &mut handles, "options.audio", "AUDIO");
            push_button(ui, &mut handles, "options.controls", "CONTROLS");
            push_button(ui, &mut handles, "options.back", "BACK");
            if let Some(notice) = view.notice.as_deref() {
                push_text(ui, notice, Some(theme.warning));
            }
        }
        ShellPage::Display => {
            push_text(ui, "DISPLAY", Some(theme.accent));
            push_button(
                ui,
                &mut handles,
                "display.profile",
                format!("PROFILE: {}", view.display.profile.full_label()),
            );
            push_button(
                ui,
                &mut handles,
                "display.render",
                format!(
                    "RENDER: {} ({}X{})",
                    view.display.render_scale.label(),
                    view.render_size.width,
                    view.render_size.height
                ),
            );
            if view.platform.supports_fullscreen() {
                push_button(
                    ui,
                    &mut handles,
                    "display.window",
                    format!("WINDOW: {}", view.display.window_mode.label()),
                );
            } else {
                push_text(ui, "WINDOW: BROWSER VIEWPORT", Some(theme.muted_text));
            }
            push_text(
                ui,
                &format!(
                    "LOGICAL: {}X{}  RENDER: {}X{}",
                    view.logical.width,
                    view.logical.height,
                    view.render_size.width,
                    view.render_size.height
                ),
                Some(theme.muted_text),
            );
            push_text(
                ui,
                &format!(
                    "FRAMEBUFFER: {}X{}  SURFACE: {}X{}",
                    view.framebuffer.width,
                    view.framebuffer.height,
                    view.surface.width,
                    view.surface.height
                ),
                Some(theme.muted_text),
            );
            if view.restart_required {
                push_text(
                    ui,
                    &format!(
                        "RESTART REQUIRED: PROFILE {} ACTIVE IS {}",
                        view.display.profile.label(),
                        view.active_profile.label()
                    ),
                    Some(theme.warning),
                );
            }
            push_button(ui, &mut handles, "display.back", "BACK");
            if let Some(notice) = view.notice.as_deref() {
                push_text(ui, notice, Some(theme.warning));
            }
        }
        ShellPage::Audio => {
            push_text(ui, "AUDIO", Some(theme.accent));
            let master = ui.keyed("audio.master", |ui| {
                ui.slider_f32("MASTER", view.audio.master, 0.0..=1.0, 0.05)
            });
            handles.push(UiHandle::Slider("audio.master".to_owned(), master));
            let music = ui.keyed("audio.music", |ui| {
                ui.slider_f32("MUSIC", view.audio.music, 0.0..=1.0, 0.05)
            });
            handles.push(UiHandle::Slider("audio.music".to_owned(), music));
            let sfx = ui.keyed("audio.sfx", |ui| {
                ui.slider_f32("SFX", view.audio.sfx, 0.0..=1.0, 0.05)
            });
            handles.push(UiHandle::Slider("audio.sfx".to_owned(), sfx));
            let ui_volume = ui.keyed("audio.ui", |ui| {
                ui.slider_f32("UI", view.audio.ui, 0.0..=1.0, 0.05)
            });
            handles.push(UiHandle::Slider("audio.ui".to_owned(), ui_volume));
            let mute = ui.keyed("audio.mute", |ui| ui.toggle("MUTE", view.audio_muted));
            handles.push(UiHandle::Toggle("audio.mute".to_owned(), mute));
            push_button(ui, &mut handles, "audio.reset", "RESET AUDIO");
            push_button(ui, &mut handles, "audio.back", "BACK");
            if let Some(notice) = view.notice.as_deref() {
                push_text(ui, notice, Some(theme.warning));
            }
        }
        ShellPage::Controls => {
            push_text(ui, "CONTROLS", Some(theme.accent));
            let per_page = controls_per_page();
            let start = view.controls_page.saturating_mul(per_page);
            let end = (start + per_page).min(view.actions.len());
            for (index, action) in view.actions.iter().enumerate().take(end).skip(start) {
                let label = format!(
                    "{}: {}",
                    action.label,
                    view.action_bindings
                        .get(index)
                        .map(String::as_str)
                        .unwrap_or("")
                );
                push_button(
                    ui,
                    &mut handles,
                    &format!("controls.action.{}", action.id.as_str()),
                    label,
                );
            }
            if view.actions.len() > per_page {
                if view.controls_page > 0 {
                    push_button(ui, &mut handles, "controls.prev", "PREV");
                }
                if end < view.actions.len() {
                    push_button(ui, &mut handles, "controls.next", "NEXT");
                }
            }
            push_button(ui, &mut handles, "controls.reset", "RESET DEFAULTS");
            push_button(ui, &mut handles, "controls.back", "BACK");
            if let Some(notice) = view.notice.as_deref() {
                push_text(ui, notice, Some(theme.warning));
            }
        }
        ShellPage::Capture => {
            push_text(
                ui,
                &format!("REMAP: {}", view.capture_label),
                Some(theme.accent),
            );
            push_text(ui, "PRESS A KEY OR GAMEPAD BUTTON", Some(theme.text));
            push_text(
                ui,
                &format!("CURRENT: {}", view.capture_binding),
                Some(theme.muted_text),
            );
            push_text(ui, "ESC CANCELS THE CAPTURE", Some(theme.muted_text));
            push_button(ui, &mut handles, "capture.cancel", "CANCEL");
            if let Some(notice) = view.notice.as_deref() {
                push_text(ui, notice, Some(theme.warning));
            }
        }
        ShellPage::Confirm => {
            let question = match view.confirm_kind {
                Some(ConfirmKind::Quit) => "QUIT GAME?",
                Some(ConfirmKind::MainMenu) => "RETURN TO MAIN MENU?",
                None => "CONFIRM?",
            };
            push_text(ui, question, Some(theme.accent));
            push_button(ui, &mut handles, "confirm.yes", "YES");
            push_button(ui, &mut handles, "confirm.no", "CANCEL");
            if let Some(notice) = view.notice.as_deref() {
                push_text(ui, notice, Some(theme.warning));
            }
        }
    }
    handles
}

impl<G: ShellGame> Game for GameShell<G> {
    fn update(&mut self, frame: &mut Frame<'_>) -> GameResult {
        self.update_frame(frame)
    }
}

/// Builds the native/Web startup configuration from persisted display preferences.
pub fn startup_engine_config(config: &ShellConfig, preferences: &Preferences) -> EngineConfig {
    let size = preferences.display.profile.size();
    EngineConfig {
        title: config.title.clone(),
        framebuffer_width: size.width,
        framebuffer_height: size.height,
        window_width: size.width,
        window_height: size.height,
    }
}

#[derive(Debug)]
pub enum ShellError {
    Config(ShellConfigError),
    Engine(EngineError),
}

impl fmt::Display for ShellError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(error) => write!(formatter, "shell configuration error: {error}"),
            Self::Engine(error) => write!(formatter, "engine error: {error}"),
        }
    }
}

impl std::error::Error for ShellError {}

/// Launches a shell-backed game natively or in the browser.
///
/// Persisted display preferences select the initial host framebuffer and
/// window/canvas size. A profile change made inside options is saved and
/// reported as requiring a restart; render-scale changes apply immediately.
pub fn launch<G: ShellGame + 'static>(config: ShellConfig, game: G) -> Result<(), ShellError> {
    config.validate().map_err(ShellError::Config)?;
    let mut storage = crate::open_platform_storage();
    let loaded = load_preferences(
        config.identity.as_str(),
        config.platform,
        config.default_profile,
        &config.actions,
        &mut *storage,
    );
    let engine_config = startup_engine_config(&config, &loaded.preferences);
    let shell = GameShell::from_loaded(config, game, loaded).map_err(ShellError::Config)?;
    crate::run(engine_config, shell).map_err(ShellError::Engine)
}

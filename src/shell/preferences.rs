//! Versioned preferences persisted through GPE's `LocalStorage`.

use serde_json::{Value, json};

use super::controls::{ActionSpec, KeyCodec};
use crate::ui::menu::AudioSettings;
use crate::{GamepadButton, Key, LocalStorage, Size};

/// Version of the shared GPE game-shell contract implemented by this crate.
pub const CONTRACT_VERSION: u32 = 0;
/// Version of the persisted preferences schema owned by the shell.
pub const PREFERENCES_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GameIdentity(&'static str);

impl GameIdentity {
    pub const fn new(value: &'static str) -> Self {
        Self(value)
    }

    pub const fn as_str(self) -> &'static str {
        self.0
    }

    pub fn is_valid(self) -> bool {
        valid_identity(self.0)
    }

    pub fn preferences_key(self) -> String {
        format!(
            "gpe.game.{}.preferences.v{}",
            self.0, PREFERENCES_SCHEMA_VERSION
        )
    }
}

fn valid_identity(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value != "."
        && value != ".."
        && !value.starts_with('.')
        && !value.ends_with('.')
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShellPlatform {
    Desktop,
    Web,
}

impl ShellPlatform {
    pub const fn current() -> Self {
        if cfg!(target_arch = "wasm32") {
            Self::Web
        } else {
            Self::Desktop
        }
    }

    pub const fn default_profile(self) -> DisplayProfile {
        match self {
            Self::Desktop => DisplayProfile::FullHd1080,
            Self::Web => DisplayProfile::Hd720,
        }
    }

    pub const fn supports_fullscreen(self) -> bool {
        matches!(self, Self::Desktop)
    }

    pub const fn supports_quit(self) -> bool {
        matches!(self, Self::Desktop)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DisplayProfile {
    Hd720,
    FullHd1080,
    Qhd1440,
}

impl DisplayProfile {
    pub const ALL: [Self; 3] = [Self::Hd720, Self::FullHd1080, Self::Qhd1440];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Hd720 => "720P",
            Self::FullHd1080 => "1080P",
            Self::Qhd1440 => "1440P",
        }
    }

    pub const fn setting_name(self) -> &'static str {
        match self {
            Self::Hd720 => "720p",
            Self::FullHd1080 => "1080p",
            Self::Qhd1440 => "1440p",
        }
    }

    pub const fn size(self) -> Size {
        match self {
            Self::Hd720 => Size {
                width: 1280,
                height: 720,
            },
            Self::FullHd1080 => Size {
                width: 1920,
                height: 1080,
            },
            Self::Qhd1440 => Size {
                width: 2560,
                height: 1440,
            },
        }
    }

    pub const fn full_label(self) -> &'static str {
        match self {
            Self::Hd720 => "720P (1280X720)",
            Self::FullHd1080 => "1080P (1920X1080)",
            Self::Qhd1440 => "1440P (2560X1440)",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Hd720 => Self::FullHd1080,
            Self::FullHd1080 => Self::Qhd1440,
            Self::Qhd1440 => Self::Hd720,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "720p" => Some(Self::Hd720),
            "1080p" => Some(Self::FullHd1080),
            "1440p" => Some(Self::Qhd1440),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderScale {
    X1,
    X2,
    X4,
}

impl RenderScale {
    pub const ALL: [Self; 3] = [Self::X1, Self::X2, Self::X4];

    pub const fn factor(self) -> u32 {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::X1 => "1X",
            Self::X2 => "2X",
            Self::X4 => "4X",
        }
    }

    pub const fn setting_name(self) -> &'static str {
        match self {
            Self::X1 => "1x",
            Self::X2 => "2x",
            Self::X4 => "4x",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::X1 => Self::X2,
            Self::X2 => Self::X4,
            Self::X4 => Self::X1,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "1x" => Some(Self::X1),
            "2x" => Some(Self::X2),
            "4x" => Some(Self::X4),
            _ => None,
        }
    }

    pub fn surface_size(self, logical: Size) -> Size {
        Size {
            width: logical.width.saturating_mul(self.factor()),
            height: logical.height.saturating_mul(self.factor()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowMode {
    Windowed,
    Fullscreen,
}

impl WindowMode {
    pub const fn setting_name(self) -> &'static str {
        match self {
            Self::Windowed => "windowed",
            Self::Fullscreen => "fullscreen",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Windowed => "WINDOWED",
            Self::Fullscreen => "FULLSCREEN",
        }
    }

    pub const fn toggled(self) -> Self {
        match self {
            Self::Windowed => Self::Fullscreen,
            Self::Fullscreen => Self::Windowed,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "windowed" => Some(Self::Windowed),
            "fullscreen" => Some(Self::Fullscreen),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplaySettings {
    pub profile: DisplayProfile,
    pub render_scale: RenderScale,
    pub window_mode: WindowMode,
}

impl DisplaySettings {
    pub const fn new(profile: DisplayProfile) -> Self {
        Self {
            profile,
            render_scale: RenderScale::X1,
            window_mode: WindowMode::Windowed,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Preferences {
    pub schema_version: u32,
    pub game_id: String,
    pub audio: AudioSettings,
    pub audio_muted: bool,
    pub display: DisplaySettings,
    pub bindings: Vec<SavedBinding>,
}

impl Preferences {
    pub fn defaults(
        config_id: &str,
        default_profile: DisplayProfile,
        actions: &[ActionSpec],
    ) -> Self {
        Self {
            schema_version: PREFERENCES_SCHEMA_VERSION,
            game_id: config_id.to_owned(),
            audio: AudioSettings::default(),
            audio_muted: false,
            display: DisplaySettings::new(default_profile),
            bindings: actions
                .iter()
                .map(|action| SavedBinding {
                    action: action.id.as_str().to_owned(),
                    key: action.key,
                    gamepad: action.gamepad,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedBinding {
    pub action: String,
    pub key: Key,
    pub gamepad: GamepadButton,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadedPreferences {
    pub preferences: Preferences,
    pub notices: Vec<String>,
    pub found: bool,
}

pub fn load_preferences(
    game_id: &str,
    platform: ShellPlatform,
    default_profile: DisplayProfile,
    actions: &[ActionSpec],
    storage: &mut dyn LocalStorage,
) -> LoadedPreferences {
    let key = format!("gpe.game.{game_id}.preferences.v{PREFERENCES_SCHEMA_VERSION}");
    let defaults = Preferences::defaults(game_id, default_profile, actions);
    match storage.get(&key) {
        Ok(Some(raw)) => decode_preferences(game_id, platform, default_profile, actions, &raw),
        Ok(None) => LoadedPreferences {
            preferences: defaults,
            notices: Vec::new(),
            found: false,
        },
        Err(error) => LoadedPreferences {
            preferences: defaults,
            notices: vec![format!("PREFERENCES LOAD FAILED: {error}")],
            found: false,
        },
    }
}

pub fn encode_preferences(preferences: &Preferences) -> String {
    let mut bindings = serde_json::Map::new();
    for binding in &preferences.bindings {
        bindings.insert(
            binding.action.clone(),
            json!({
                "key": KeyCodec::key_name(binding.key),
                "gamepad": KeyCodec::gamepad_name(binding.gamepad),
            }),
        );
    }
    let document = json!({
        "schema": preferences.schema_version,
        "game": preferences.game_id,
        "audio": {
            "master": preferences.audio.master,
            "music": preferences.audio.music,
            "sfx": preferences.audio.sfx,
            "ui": preferences.audio.ui,
            "muted": preferences.audio_muted,
        },
        "display": {
            "profile": preferences.display.profile.setting_name(),
            "render_scale": preferences.display.render_scale.setting_name(),
            "window_mode": preferences.display.window_mode.setting_name(),
        },
        "bindings": Value::Object(bindings),
    });
    document.to_string()
}

pub fn decode_preferences(
    game_id: &str,
    platform: ShellPlatform,
    default_profile: DisplayProfile,
    actions: &[ActionSpec],
    raw: &str,
) -> LoadedPreferences {
    let defaults = Preferences::defaults(game_id, default_profile, actions);
    let mut notices = Vec::new();
    let value: Value = match serde_json::from_str(raw) {
        Ok(value) => value,
        Err(error) => {
            notices.push(format!("INVALID PREFERENCES JSON: {error}"));
            return LoadedPreferences {
                preferences: defaults,
                notices,
                found: true,
            };
        }
    };
    let Some(object) = value.as_object() else {
        notices.push("INVALID PREFERENCES: EXPECTED OBJECT".to_owned());
        return LoadedPreferences {
            preferences: defaults,
            notices,
            found: true,
        };
    };

    match object.get("schema").and_then(Value::as_u64) {
        Some(schema) if schema == u64::from(PREFERENCES_SCHEMA_VERSION) => {}
        Some(schema) => {
            notices.push(format!(
                "UNSUPPORTED PREFERENCES SCHEMA {schema}; USING DEFAULTS"
            ));
            return LoadedPreferences {
                preferences: defaults,
                notices,
                found: true,
            };
        }
        None => {
            notices.push("MISSING PREFERENCES SCHEMA; USING DEFAULTS".to_owned());
            return LoadedPreferences {
                preferences: defaults,
                notices,
                found: true,
            };
        }
    }

    match object.get("game").and_then(Value::as_str) {
        Some(value) if value == game_id => {}
        Some(other) => {
            notices.push(format!(
                "PREFERENCES BELONG TO '{other}', NOT '{game_id}'; USING DEFAULTS"
            ));
            return LoadedPreferences {
                preferences: defaults,
                notices,
                found: true,
            };
        }
        None => {
            notices.push("MISSING PREFERENCES GAME ID; USING DEFAULTS".to_owned());
            return LoadedPreferences {
                preferences: defaults,
                notices,
                found: true,
            };
        }
    }

    let mut preferences = defaults;

    if let Some(audio) = object.get("audio").and_then(Value::as_object) {
        preferences.audio.master = read_volume(audio, "master", &mut notices);
        preferences.audio.music = read_volume(audio, "music", &mut notices);
        preferences.audio.sfx = read_volume(audio, "sfx", &mut notices);
        preferences.audio.ui = read_volume(audio, "ui", &mut notices);
        if let Some(muted) = audio.get("muted") {
            match muted.as_bool() {
                Some(value) => preferences.audio_muted = value,
                None => {
                    notices.push("audio.muted invalid (expected boolean); using default".to_owned())
                }
            }
        }
    } else if object.get("audio").is_some() {
        notices.push("audio invalid (expected object); using defaults".to_owned());
    }

    if let Some(display) = object.get("display").and_then(Value::as_object) {
        if let Some(value) = display.get("profile") {
            match value.as_str().and_then(DisplayProfile::parse) {
                Some(profile) => preferences.display.profile = profile,
                None => notices.push(
                    "display.profile invalid (expected 720p, 1080p or 1440p); using default"
                        .to_owned(),
                ),
            }
        }
        if let Some(value) = display.get("render_scale") {
            match value.as_str().and_then(RenderScale::parse) {
                Some(scale) => preferences.display.render_scale = scale,
                None => notices.push(
                    "display.render_scale invalid (expected 1x, 2x or 4x); using default"
                        .to_owned(),
                ),
            }
        }
        if let Some(value) = display.get("window_mode") {
            match value.as_str().and_then(WindowMode::parse) {
                Some(mode) => preferences.display.window_mode = mode,
                None => notices.push(
                    "display.window_mode invalid (expected windowed or fullscreen); using default"
                        .to_owned(),
                ),
            }
        }
    } else if object.get("display").is_some() {
        notices.push("display invalid (expected object); using defaults".to_owned());
    }

    if let Some(bindings) = object.get("bindings") {
        if let Some(saved) = bindings.as_object() {
            for saved_action in saved.keys() {
                if !actions
                    .iter()
                    .any(|action| action.id.as_str() == saved_action)
                {
                    notices.push(format!("bindings.{saved_action} ignored (unknown action)"));
                }
            }
            for binding in &mut preferences.bindings {
                let Some(entry) = saved.get(&binding.action).and_then(Value::as_object) else {
                    continue;
                };
                if let Some(key) = entry.get("key") {
                    match key.as_str().and_then(KeyCodec::parse_key) {
                        Some(parsed) => binding.key = parsed,
                        None => notices.push(format!(
                            "bindings.{}.key invalid; using default",
                            binding.action
                        )),
                    }
                }
                if let Some(gamepad) = entry.get("gamepad") {
                    match gamepad.as_str().and_then(KeyCodec::parse_gamepad_button) {
                        Some(parsed) => binding.gamepad = parsed,
                        None => notices.push(format!(
                            "bindings.{}.gamepad invalid; using default",
                            binding.action
                        )),
                    }
                }
            }
        } else {
            notices.push("bindings invalid (expected object); using defaults".to_owned());
        }
    }

    if platform == ShellPlatform::Web && preferences.display.window_mode == WindowMode::Fullscreen {
        notices.push("FULLSCREEN UNAVAILABLE ON WEB; USING BROWSER VIEWPORT".to_owned());
        preferences.display.window_mode = WindowMode::Windowed;
    }

    LoadedPreferences {
        preferences,
        notices,
        found: true,
    }
}

fn read_volume(
    audio: &serde_json::Map<String, Value>,
    key: &str,
    notices: &mut Vec<String>,
) -> f32 {
    match audio.get(key) {
        Some(value) => match value.as_f64() {
            Some(number) if number.is_finite() && (0.0..=1.0).contains(&number) => number as f32,
            _ => {
                notices.push(format!(
                    "audio.{key} invalid (expected 0..=1); using default"
                ));
                1.0
            }
        },
        None => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ActionId, GamepadButton};

    fn actions() -> Vec<ActionSpec> {
        vec![ActionSpec::new(
            ActionId::new("shell.test.move"),
            "MOVE",
            Key::A,
            GamepadButton::DPadLeft,
        )]
    }

    #[test]
    fn identity_validation_rejects_unsafe_or_empty_values() {
        assert!(GameIdentity::new("com.gotoo.game-a").is_valid());
        assert!(GameIdentity::new("game_b").is_valid());
        assert!(!GameIdentity::new("").is_valid());
        assert!(!GameIdentity::new("..").is_valid());
        assert!(!GameIdentity::new("Game").is_valid());
        assert!(!GameIdentity::new("bad/id").is_valid());
    }

    #[test]
    fn preferences_key_is_stable_and_namespaced() {
        assert_eq!(
            GameIdentity::new("com.gotoo.demo").preferences_key(),
            "gpe.game.com.gotoo.demo.preferences.v1"
        );
    }

    #[test]
    fn codec_round_trips_all_common_preferences() {
        let mut prefs =
            Preferences::defaults("com.gotoo.demo", DisplayProfile::FullHd1080, &actions());
        prefs.audio.master = 0.25;
        prefs.audio.music = 0.5;
        prefs.audio.sfx = 0.75;
        prefs.audio.ui = 0.1;
        prefs.audio_muted = true;
        prefs.display.profile = DisplayProfile::Qhd1440;
        prefs.display.render_scale = RenderScale::X4;
        prefs.display.window_mode = WindowMode::Fullscreen;
        prefs.bindings[0].key = Key::E;
        prefs.bindings[0].gamepad = GamepadButton::North;

        let encoded = encode_preferences(&prefs);
        let loaded = decode_preferences(
            "com.gotoo.demo",
            ShellPlatform::Desktop,
            DisplayProfile::FullHd1080,
            &actions(),
            &encoded,
        );

        assert!(loaded.notices.is_empty(), "{:?}", loaded.notices);
        assert_eq!(loaded.preferences, prefs);
    }

    #[test]
    fn invalid_values_fall_back_field_by_field_with_explicit_notices() {
        let raw = r#"{
            "schema": 1,
            "game": "com.gotoo.demo",
            "audio": {"master": 9.0, "music": "loud", "sfx": 0.5, "ui": 0.25, "muted": 3},
            "display": {"profile": "4320p", "render_scale": "8x", "window_mode": "kiosk"},
            "bindings": {"com.gotoo.demo.move": {"key": "Unknown", "gamepad": "Start2"}, "ghost": {}}
        }"#;
        let loaded = decode_preferences(
            "com.gotoo.demo",
            ShellPlatform::Desktop,
            DisplayProfile::FullHd1080,
            &actions(),
            raw,
        );

        assert_eq!(loaded.preferences.audio.master, 1.0);
        assert_eq!(loaded.preferences.audio.music, 1.0);
        assert_eq!(loaded.preferences.audio.sfx, 0.5);
        assert_eq!(loaded.preferences.audio.ui, 0.25);
        assert!(!loaded.preferences.audio_muted);
        assert_eq!(
            loaded.preferences.display.profile,
            DisplayProfile::FullHd1080
        );
        assert_eq!(loaded.preferences.display.render_scale, RenderScale::X1);
        assert_eq!(loaded.preferences.display.window_mode, WindowMode::Windowed);
        assert_eq!(loaded.preferences.bindings[0].key, Key::A);
        assert_eq!(
            loaded.preferences.bindings[0].gamepad,
            GamepadButton::DPadLeft
        );
        assert!(
            loaded
                .notices
                .iter()
                .any(|notice| notice.contains("audio.master"))
        );
        assert!(loaded.notices.iter().any(|notice| notice.contains("ghost")));
        assert!(loaded.notices.len() >= 6, "{:?}", loaded.notices);
    }

    #[test]
    fn malformed_json_and_foreign_game_never_crash() {
        let malformed = decode_preferences(
            "com.gotoo.demo",
            ShellPlatform::Desktop,
            DisplayProfile::FullHd1080,
            &actions(),
            "{not json",
        );
        assert_eq!(
            malformed.preferences,
            Preferences::defaults("com.gotoo.demo", DisplayProfile::FullHd1080, &actions())
        );
        assert!(malformed.notices[0].contains("INVALID PREFERENCES JSON"));

        let foreign_raw = encode_preferences(&Preferences::defaults(
            "com.gotoo.other",
            DisplayProfile::FullHd1080,
            &actions(),
        ));
        let foreign = decode_preferences(
            "com.gotoo.demo",
            ShellPlatform::Desktop,
            DisplayProfile::FullHd1080,
            &actions(),
            &foreign_raw,
        );
        assert_eq!(
            foreign.preferences,
            Preferences::defaults("com.gotoo.demo", DisplayProfile::FullHd1080, &actions())
        );
        assert!(foreign.notices[0].contains("BELONG TO"));
    }

    #[test]
    fn unsupported_schema_uses_defaults_explicitly() {
        let raw = r#"{"schema": 99, "game": "com.gotoo.demo"}"#;
        let loaded = decode_preferences(
            "com.gotoo.demo",
            ShellPlatform::Desktop,
            DisplayProfile::FullHd1080,
            &actions(),
            raw,
        );
        assert_eq!(
            loaded.preferences,
            Preferences::defaults("com.gotoo.demo", DisplayProfile::FullHd1080, &actions())
        );
        assert!(loaded.notices[0].contains("UNSUPPORTED PREFERENCES SCHEMA"));
    }

    #[test]
    fn platform_default_profile_is_1080p_desktop_and_720p_web() {
        assert_eq!(
            ShellPlatform::Desktop.default_profile(),
            DisplayProfile::FullHd1080
        );
        assert_eq!(ShellPlatform::Web.default_profile(), DisplayProfile::Hd720);
        assert_eq!(DisplayProfile::Hd720.size().width, 1280);
        assert_eq!(DisplayProfile::FullHd1080.size().height, 1080);
        assert_eq!(DisplayProfile::Qhd1440.size().width, 2560);
    }
}

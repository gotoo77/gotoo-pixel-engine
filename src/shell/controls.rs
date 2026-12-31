//! Semantic game actions, default bindings and consumer-facing labels.

use super::preferences::Preferences;
use crate::{
    ActionId, BindingSlot, ConfigurationError, ControlAction, ControlBinding, ControlConfiguration,
    ControlContext, GamepadButton, Key,
};

pub const KEYS: [Key; 24] = [
    Key::Escape,
    Key::Space,
    Key::Up,
    Key::Down,
    Key::Left,
    Key::Right,
    Key::A,
    Key::D,
    Key::E,
    Key::F,
    Key::R,
    Key::S,
    Key::W,
    Key::X,
    Key::LeftShift,
    Key::RightShift,
    Key::LeftControl,
    Key::RightControl,
    Key::C,
    Key::L,
    Key::M,
    Key::H,
    Key::Enter,
    Key::Tab,
];

pub const GAMEPAD_BUTTONS: [GamepadButton; 25] = [
    GamepadButton::South,
    GamepadButton::East,
    GamepadButton::North,
    GamepadButton::West,
    GamepadButton::LeftShoulder,
    GamepadButton::RightShoulder,
    GamepadButton::Start,
    GamepadButton::Select,
    GamepadButton::DPadUp,
    GamepadButton::DPadDown,
    GamepadButton::DPadLeft,
    GamepadButton::DPadRight,
    GamepadButton::LeftStickUp,
    GamepadButton::LeftStickDown,
    GamepadButton::LeftStickLeft,
    GamepadButton::LeftStickRight,
    GamepadButton::LeftTrigger,
    GamepadButton::RightTrigger,
    GamepadButton::LeftStickPress,
    GamepadButton::RightStickPress,
    GamepadButton::Guide,
    GamepadButton::RightStickUp,
    GamepadButton::RightStickDown,
    GamepadButton::RightStickLeft,
    GamepadButton::RightStickRight,
];

/// One gameplay action and its consumer-provided defaults.
///
/// Both a keyboard key and a gamepad button are declared because a generated
/// standard-profile game must work on both input families. Analog axes remain
/// owned by the game and are read directly from `Frame::input`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionSpec {
    pub id: ActionId,
    pub label: &'static str,
    pub key: Key,
    pub gamepad: GamepadButton,
}

impl ActionSpec {
    pub const fn new(id: ActionId, label: &'static str, key: Key, gamepad: GamepadButton) -> Self {
        Self {
            id,
            label,
            key,
            gamepad,
        }
    }
}

/// Optional on-screen touch controls mapped onto declared gameplay actions.
///
/// At least one action enables the shared GPE `TouchControls` while playing.
/// Movement requires all four directions; face buttons can be used independently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ShellTouchBindings {
    pub up: Option<ActionId>,
    pub down: Option<ActionId>,
    pub left: Option<ActionId>,
    pub right: Option<ActionId>,
    pub primary: Option<ActionId>,
    pub secondary: Option<ActionId>,
    pub tertiary: Option<ActionId>,
    pub quaternary: Option<ActionId>,
}

impl ShellTouchBindings {
    pub fn has_movement(&self) -> bool {
        self.up.is_some() && self.down.is_some() && self.left.is_some() && self.right.is_some()
    }

    pub fn has_any(&self) -> bool {
        self.up.is_some()
            || self.down.is_some()
            || self.left.is_some()
            || self.right.is_some()
            || self.primary.is_some()
            || self.secondary.is_some()
            || self.tertiary.is_some()
            || self.quaternary.is_some()
    }

    pub fn actions(&self) -> [Option<ActionId>; 8] {
        [
            self.up,
            self.down,
            self.left,
            self.right,
            self.primary,
            self.secondary,
            self.tertiary,
            self.quaternary,
        ]
    }
}

pub struct KeyCodec;

impl KeyCodec {
    pub const fn key_name(key: Key) -> &'static str {
        match key {
            Key::Escape => "Escape",
            Key::Space => "Space",
            Key::Up => "Up",
            Key::Down => "Down",
            Key::Left => "Left",
            Key::Right => "Right",
            Key::A => "A",
            Key::D => "D",
            Key::E => "E",
            Key::F => "F",
            Key::R => "R",
            Key::S => "S",
            Key::W => "W",
            Key::X => "X",
            Key::LeftShift => "LeftShift",
            Key::RightShift => "RightShift",
            Key::LeftControl => "LeftControl",
            Key::RightControl => "RightControl",
            Key::C => "C",
            Key::L => "L",
            Key::M => "M",
            Key::H => "H",
            Key::Enter => "Enter",
            Key::Tab => "Tab",
        }
    }

    pub fn key_label(key: Key) -> &'static str {
        match key {
            Key::Escape => "ESC",
            Key::Space => "SPACE",
            Key::Up => "UP",
            Key::Down => "DOWN",
            Key::Left => "LEFT",
            Key::Right => "RIGHT",
            Key::A => "A",
            Key::D => "D",
            Key::E => "E",
            Key::F => "F",
            Key::R => "R",
            Key::S => "S",
            Key::W => "W",
            Key::X => "X",
            Key::LeftShift => "L-SHIFT",
            Key::RightShift => "R-SHIFT",
            Key::LeftControl => "L-CTRL",
            Key::RightControl => "R-CTRL",
            Key::C => "C",
            Key::L => "L",
            Key::M => "M",
            Key::H => "H",
            Key::Enter => "ENTER",
            Key::Tab => "TAB",
        }
    }

    pub const fn gamepad_name(button: GamepadButton) -> &'static str {
        match button {
            GamepadButton::South => "South",
            GamepadButton::East => "East",
            GamepadButton::North => "North",
            GamepadButton::West => "West",
            GamepadButton::LeftShoulder => "LeftShoulder",
            GamepadButton::RightShoulder => "RightShoulder",
            GamepadButton::Start => "Start",
            GamepadButton::Select => "Select",
            GamepadButton::DPadUp => "DPadUp",
            GamepadButton::DPadDown => "DPadDown",
            GamepadButton::DPadLeft => "DPadLeft",
            GamepadButton::DPadRight => "DPadRight",
            GamepadButton::LeftStickUp => "LeftStickUp",
            GamepadButton::LeftStickDown => "LeftStickDown",
            GamepadButton::LeftStickLeft => "LeftStickLeft",
            GamepadButton::LeftStickRight => "LeftStickRight",
            GamepadButton::LeftTrigger => "LeftTrigger",
            GamepadButton::RightTrigger => "RightTrigger",
            GamepadButton::LeftStickPress => "LeftStickPress",
            GamepadButton::RightStickPress => "RightStickPress",
            GamepadButton::Guide => "Guide",
            GamepadButton::RightStickUp => "RightStickUp",
            GamepadButton::RightStickDown => "RightStickDown",
            GamepadButton::RightStickLeft => "RightStickLeft",
            GamepadButton::RightStickRight => "RightStickRight",
        }
    }

    pub fn gamepad_label(button: GamepadButton) -> &'static str {
        match button {
            GamepadButton::South => "PAD A",
            GamepadButton::East => "PAD B",
            GamepadButton::North => "PAD Y",
            GamepadButton::West => "PAD X",
            GamepadButton::LeftShoulder => "PAD LB",
            GamepadButton::RightShoulder => "PAD RB",
            GamepadButton::Start => "PAD START",
            GamepadButton::Select => "PAD SELECT",
            GamepadButton::DPadUp => "D-UP",
            GamepadButton::DPadDown => "D-DOWN",
            GamepadButton::DPadLeft => "D-LEFT",
            GamepadButton::DPadRight => "D-RIGHT",
            GamepadButton::LeftStickUp => "L-UP",
            GamepadButton::LeftStickDown => "L-DOWN",
            GamepadButton::LeftStickLeft => "L-LEFT",
            GamepadButton::LeftStickRight => "L-RIGHT",
            GamepadButton::LeftTrigger => "LT",
            GamepadButton::RightTrigger => "RT",
            GamepadButton::LeftStickPress => "L3",
            GamepadButton::RightStickPress => "R3",
            GamepadButton::Guide => "GUIDE",
            GamepadButton::RightStickUp => "R-UP",
            GamepadButton::RightStickDown => "R-DOWN",
            GamepadButton::RightStickLeft => "R-LEFT",
            GamepadButton::RightStickRight => "R-RIGHT",
        }
    }

    pub fn parse_key(value: &str) -> Option<Key> {
        KEYS.into_iter().find(|key| Self::key_name(*key) == value)
    }

    pub fn parse_gamepad_button(value: &str) -> Option<GamepadButton> {
        GAMEPAD_BUTTONS
            .into_iter()
            .find(|button| Self::gamepad_name(*button) == value)
    }
}

pub fn key_label(key: Key) -> &'static str {
    KeyCodec::key_label(key)
}

pub fn gamepad_button_label(button: GamepadButton) -> &'static str {
    KeyCodec::gamepad_label(button)
}

pub fn binding_label(binding: ControlBinding) -> String {
    match binding {
        ControlBinding::Key(key) => KeyCodec::key_label(key).to_owned(),
        ControlBinding::Gamepad(button) => KeyCodec::gamepad_label(button).to_owned(),
        ControlBinding::GamepadDevice(_, button) => {
            format!("PAD {}", KeyCodec::gamepad_label(button))
        }
    }
}

pub fn describe_configuration_error(error: &ConfigurationError, actions: &[ActionSpec]) -> String {
    let label = |action: ActionId| {
        actions
            .iter()
            .find(|spec| spec.id == action)
            .map(|spec| spec.label)
            .unwrap_or_else(|| action.as_str())
    };
    match error {
        ConfigurationError::DuplicateAction(action) => {
            format!("DUPLICATE ACTION: {}", action.as_str())
        }
        ConfigurationError::UnknownAction(action) => {
            format!("UNKNOWN ACTION: {}", action.as_str())
        }
        ConfigurationError::UnknownSlot(action, slot) => {
            format!("UNKNOWN SLOT: {} #{}", action.as_str(), slot)
        }
        ConfigurationError::FixedSlot(action, slot) => {
            format!("FIXED SLOT: {} #{}", action.as_str(), slot)
        }
        ConfigurationError::WrongSource(action, slot) => {
            format!("WRONG INPUT SOURCE: {} #{}", action.as_str(), slot)
        }
        ConfigurationError::Reserved(binding) => {
            format!("RESERVED INPUT: {}", binding_label(*binding))
        }
        ConfigurationError::Conflict(first, second, _, binding) => format!(
            "CONFLICT: {} ALREADY USED BY {} (FOR {})",
            binding_label(*binding),
            label(*first),
            label(*second)
        ),
        ConfigurationError::InvalidExclusivity(left, right) => {
            format!("INVALID CONTEXT EXCLUSIVITY: {} / {}", left.0, right.0)
        }
        ConfigurationError::InvalidAxis(action) => format!("INVALID AXIS: {}", action.as_str()),
        ConfigurationError::AxisConflict(first, second, _, _) => {
            format!("AXIS CONFLICT: {} / {}", label(*first), label(*second))
        }
    }
}

pub const RESERVED_SHELL_KEYS: [Key; 1] = [Key::Escape];
pub const RESERVED_SHELL_PAD_BUTTONS: [GamepadButton; 1] = [GamepadButton::Start];

pub fn reserved_bindings() -> Vec<ControlBinding> {
    RESERVED_SHELL_KEYS
        .into_iter()
        .map(ControlBinding::Key)
        .chain(
            RESERVED_SHELL_PAD_BUTTONS
                .into_iter()
                .map(ControlBinding::Gamepad),
        )
        .collect()
}

pub fn build_configuration(
    actions: &[ActionSpec],
) -> Result<ControlConfiguration, ConfigurationError> {
    let context = ControlContext("gameplay");
    let actions = actions
        .iter()
        .map(|spec| ControlAction {
            id: spec.id,
            label: spec.label,
            context,
            slots: vec![
                BindingSlot {
                    default: ControlBinding::Key(spec.key),
                    editable: true,
                },
                BindingSlot {
                    default: ControlBinding::Gamepad(spec.gamepad),
                    editable: true,
                },
            ],
        })
        .collect();
    ControlConfiguration::new(actions, Vec::new(), reserved_bindings())
}

/// Apply persisted bindings one action at a time, falling back to defaults for
/// any entry rejected by `ControlConfiguration` with an explicit notice.
pub fn configuration_with_preferences(
    preferences: &Preferences,
    actions: &[ActionSpec],
) -> Result<(ControlConfiguration, Vec<String>), ConfigurationError> {
    let mut configuration = build_configuration(actions)?;
    let mut notices = Vec::new();
    for (index, spec) in actions.iter().enumerate() {
        let Some(saved) = preferences.bindings.get(index) else {
            continue;
        };
        if saved.action != spec.id.as_str() {
            notices.push(format!(
                "bindings mismatch for {}; using defaults",
                spec.id.as_str()
            ));
            continue;
        }
        if saved.key != spec.key
            && let Err(error) =
                configuration.replace(&[(spec.id, 0, ControlBinding::Key(saved.key))])
        {
            notices.push(format!(
                "{}: {}; kept default {}",
                spec.label,
                describe_configuration_error(&error, actions),
                key_label(spec.key)
            ));
        }
        if saved.gamepad != spec.gamepad
            && let Err(error) =
                configuration.replace(&[(spec.id, 1, ControlBinding::Gamepad(saved.gamepad))])
        {
            notices.push(format!(
                "{}: {}; kept default {}",
                spec.label,
                describe_configuration_error(&error, actions),
                gamepad_button_label(spec.gamepad)
            ));
        }
    }
    Ok((configuration, notices))
}

pub fn saved_bindings(
    configuration: &ControlConfiguration,
    actions: &[ActionSpec],
) -> Vec<super::preferences::SavedBinding> {
    actions
        .iter()
        .map(|spec| {
            let bindings = configuration.bindings(spec.id).unwrap_or(&[]);
            let key = bindings
                .iter()
                .find_map(|binding| match binding {
                    ControlBinding::Key(key) => Some(*key),
                    _ => None,
                })
                .unwrap_or(spec.key);
            let gamepad = bindings
                .iter()
                .find_map(|binding| match binding {
                    ControlBinding::Gamepad(button) => Some(*button),
                    _ => None,
                })
                .unwrap_or(spec.gamepad);
            super::preferences::SavedBinding {
                action: spec.id.as_str().to_owned(),
                key,
                gamepad,
            }
        })
        .collect()
}

pub fn binding_summary(configuration: &ControlConfiguration, action: ActionId) -> String {
    configuration
        .bindings(action)
        .unwrap_or(&[])
        .iter()
        .map(|binding| binding_label(*binding))
        .collect::<Vec<_>>()
        .join(" / ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_and_gamepad_names_round_trip_exhaustively() {
        for key in KEYS {
            assert_eq!(KeyCodec::parse_key(KeyCodec::key_name(key)), Some(key));
            assert!(!KeyCodec::key_label(key).is_empty());
        }
        for button in GAMEPAD_BUTTONS {
            assert_eq!(
                KeyCodec::parse_gamepad_button(KeyCodec::gamepad_name(button)),
                Some(button)
            );
            assert!(!KeyCodec::gamepad_label(button).is_empty());
        }
        assert_eq!(KEYS.len(), 24);
        assert_eq!(GAMEPAD_BUTTONS.len(), 25);
    }

    #[test]
    fn configuration_rejects_duplicate_and_reserved_defaults() {
        let actions = vec![
            ActionSpec::new(
                ActionId::new("shell.test.a"),
                "A",
                Key::A,
                GamepadButton::South,
            ),
            ActionSpec::new(
                ActionId::new("shell.test.b"),
                "B",
                Key::A,
                GamepadButton::South,
            ),
        ];
        assert!(matches!(
            build_configuration(&actions),
            Err(ConfigurationError::Conflict(..))
        ));

        let reserved = vec![ActionSpec::new(
            ActionId::new("shell.test.pause"),
            "PAUSE",
            Key::Escape,
            GamepadButton::South,
        )];
        assert!(matches!(
            build_configuration(&reserved),
            Err(ConfigurationError::Reserved(_))
        ));
    }
}

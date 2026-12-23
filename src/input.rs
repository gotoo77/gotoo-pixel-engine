use std::cell::RefCell;
use std::collections::HashMap;

use crate::gamepad_profile::{GamepadProfile, GamepadProfiles};
use crate::viewport::Viewport;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Escape,
    Space,
    Up,
    Down,
    Left,
    Right,
    A,
    D,
    E,
    F,
    R,
    S,
    W,
    X,
    LeftShift,
    RightShift,
    LeftControl,
    RightControl,
    C,
    L,
    M,
    H,
    Enter,
    Tab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GamepadId(usize);

impl GamepadId {
    pub const fn new(id: usize) -> Self {
        Self(id)
    }

    pub const fn as_usize(self) -> usize {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GamepadDeviceInfo {
    pub id: GamepadId,
    pub name: String,
    pub os_name: Option<String>,
    pub mapping_name: Option<String>,
    pub mapping_source: GamepadMappingSource,
    pub guid: Option<String>,
    pub vendor_id: Option<u16>,
    pub product_id: Option<u16>,
    pub capabilities: GamepadCapabilities,
}

impl GamepadDeviceInfo {
    pub fn new(id: GamepadId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            os_name: None,
            mapping_name: None,
            mapping_source: GamepadMappingSource::Unknown,
            guid: None,
            vendor_id: None,
            product_id: None,
            capabilities: GamepadCapabilities::unknown(),
        }
    }

    fn unknown(id: GamepadId) -> Self {
        Self::new(id, format!("Gamepad {}", id.as_usize()))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GamepadMappingSource {
    SdlMappings,
    Driver,
    BrowserStandard,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GamepadCapability {
    Available,
    Unavailable,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GamepadCapabilities {
    buttons: [GamepadCapability; GAMEPAD_BUTTON_COUNT],
    axes: [GamepadCapability; GAMEPAD_AXIS_COUNT],
}

impl GamepadCapabilities {
    pub const fn unknown() -> Self {
        Self {
            buttons: [GamepadCapability::Unknown; GAMEPAD_BUTTON_COUNT],
            axes: [GamepadCapability::Unknown; GAMEPAD_AXIS_COUNT],
        }
    }

    pub const fn standard() -> Self {
        Self {
            buttons: [GamepadCapability::Available; GAMEPAD_BUTTON_COUNT],
            axes: [GamepadCapability::Available; GAMEPAD_AXIS_COUNT],
        }
    }

    pub fn button(&self, button: GamepadButton) -> GamepadCapability {
        self.buttons[gamepad_button_index(button)]
    }

    pub fn axis(&self, axis: GamepadAxis) -> GamepadCapability {
        self.axes[gamepad_axis_index(axis)]
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn set_button(&mut self, button: GamepadButton, capability: GamepadCapability) {
        self.buttons[gamepad_button_index(button)] = capability;
    }

    #[cfg(any(not(target_arch = "wasm32"), test))]
    pub(crate) fn set_axis(&mut self, axis: GamepadAxis, capability: GamepadCapability) {
        self.axes[gamepad_axis_index(axis)] = capability;
    }
}

impl Default for GamepadCapabilities {
    fn default() -> Self {
        Self::unknown()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GamepadConnectionEvent {
    Connected(GamepadDeviceInfo),
    Disconnected(GamepadDeviceInfo),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GamepadButton {
    South,
    East,
    North,
    West,
    LeftShoulder,
    RightShoulder,
    Start,
    Select,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
    LeftStickUp,
    LeftStickDown,
    LeftStickLeft,
    LeftStickRight,
    LeftTrigger,
    RightTrigger,
    LeftStickPress,
    RightStickPress,
    Guide,
    RightStickUp,
    RightStickDown,
    RightStickLeft,
    RightStickRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GamepadAxis {
    LeftStickX,
    LeftStickY,
    RightStickX,
    RightStickY,
    LeftTrigger,
    RightTrigger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TouchPhase {
    Started,
    Moved,
    Ended,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Touch {
    pub id: u64,
    pub phase: TouchPhase,
    pub position: Option<(i32, i32)>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ButtonState {
    bits: u8,
}

impl ButtonState {
    const PRESSED: u8 = 1;
    const HELD: u8 = 1 << 1;
    const RELEASED: u8 = 1 << 2;

    pub fn pressed(self) -> bool {
        self.bits & Self::PRESSED != 0
    }

    pub fn held(self) -> bool {
        self.bits & Self::HELD != 0
    }

    pub fn released(self) -> bool {
        self.bits & Self::RELEASED != 0
    }

    pub(crate) fn from_transition(was_held: bool, held: bool) -> Self {
        let mut bits = 0;
        if held {
            bits |= Self::HELD;
        }
        if held && !was_held {
            bits |= Self::PRESSED;
        }
        if !held && was_held {
            bits |= Self::RELEASED;
        }
        Self { bits }
    }

    fn set_pressed(&mut self) {
        if !self.held() {
            self.bits |= Self::PRESSED;
        }
        self.bits |= Self::HELD;
        self.bits &= !Self::RELEASED;
    }

    fn set_released(&mut self) {
        if self.held() {
            self.bits |= Self::RELEASED;
        }
        self.bits &= !Self::HELD;
    }

    fn set_held(&mut self, held: bool) {
        if held {
            self.set_pressed();
        } else {
            self.set_released();
        }
    }

    fn advance_frame(&mut self) {
        self.bits &= Self::HELD;
    }
}

#[derive(Debug, Clone)]
struct GamepadState {
    info: GamepadDeviceInfo,
    buttons: [ButtonState; GAMEPAD_BUTTON_COUNT],
    axes: [f32; GAMEPAD_AXIS_COUNT],
}

impl GamepadState {
    fn new(info: GamepadDeviceInfo) -> Self {
        Self {
            info,
            buttons: [ButtonState::default(); GAMEPAD_BUTTON_COUNT],
            axes: [0.0; GAMEPAD_AXIS_COUNT],
        }
    }
}

impl PartialEq for GamepadState {
    fn eq(&self, other: &Self) -> bool {
        self.info == other.info
            && self.buttons == other.buttons
            && self
                .axes
                .iter()
                .zip(other.axes.iter())
                .all(|(left, right)| left.to_bits() == right.to_bits())
    }
}

impl Eq for GamepadState {}

/// Committed text and editing commands, separate from physical game keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextInputEvent {
    Insert(String),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
}

#[derive(Debug, Clone)]
pub struct Input {
    window_focused: bool,
    window_reset_generation: u64,
    text_events: Vec<TextInputEvent>,
    keys: [ButtonState; KEY_COUNT],
    mouse_buttons: [ButtonState; MOUSE_BUTTON_COUNT],
    mouse_position: Option<(i32, i32)>,
    mouse_wheel_steps: i32,
    touches: Vec<Touch>,
    gamepads: HashMap<GamepadId, GamepadState>,
    gamepad_connection_events: Vec<GamepadConnectionEvent>,
    gamepad_profiles: RefCell<GamepadProfiles>,
    // Surface-space provenance used to remap pointer/touch coordinates when
    // the presentation geometry changes. Deliberately excluded from the
    // public snapshot equality: it is derived from the same physical events.
    mouse_surface_position: Option<(f64, f64)>,
    touch_surface_positions: Vec<Option<(f64, f64)>>,
}

impl PartialEq for Input {
    fn eq(&self, other: &Self) -> bool {
        self.window_focused == other.window_focused
            && self.window_reset_generation == other.window_reset_generation
            && self.keys == other.keys
            && self.text_events == other.text_events
            && self.mouse_buttons == other.mouse_buttons
            && self.mouse_position == other.mouse_position
            && self.mouse_wheel_steps == other.mouse_wheel_steps
            && self.touches == other.touches
            && self.gamepads == other.gamepads
            && self.gamepad_connection_events == other.gamepad_connection_events
    }
}

impl Eq for Input {}

impl Input {
    /// Last window focus reported by the snapshot producer. Defaults to true
    /// for standalone semantic producers; the platform supplies actual focus.
    pub const fn window_focused(&self) -> bool {
        self.window_focused
    }

    /// Durable reset generation, preserved across frames and clones. Compare
    /// for inequality, not ordering (wraps after u64::MAX resets). Detects a
    /// loss and gain even when both happen before the next game update.
    pub const fn window_reset_generation(&self) -> u64 {
        self.window_reset_generation
    }

    /// Snapshot producers must forward real window focus notifications here.
    /// A loss clears window devices without synthesizing release/end events;
    /// gamepads and their connection metadata remain intact. Gain does not
    /// invent physical held state. Hosted consumers should forward or clone
    /// the source snapshot, preserving this lifecycle information.
    pub fn set_window_focused(&mut self, focused: bool) {
        self.window_focused = focused;
        if !focused {
            self.reset_window_devices();
        }
    }

    pub(crate) fn resolved_devices_neutral(&self) -> bool {
        self.keys
            .iter()
            .chain(&self.mouse_buttons)
            .all(|b| b.bits == 0)
            && self.touches.is_empty()
            && self.gamepads.values().all(|pad| {
                pad.buttons.iter().all(|b| b.bits == 0) && pad.axes.iter().all(|axis| *axis == 0.0)
            })
    }

    /// Ordered text edits received this frame, using the active keyboard layout.
    pub fn text_events(&self) -> &[TextInputEvent] {
        &self.text_events
    }

    pub(crate) fn push_text_event(&mut self, event: TextInputEvent) {
        self.text_events.push(event);
    }
    pub fn key(&self, key: Key) -> ButtonState {
        self.keys[key_index(key)]
    }

    pub fn mouse_button(&self, button: MouseButton) -> ButtonState {
        self.mouse_buttons[mouse_button_index(button)]
    }

    pub fn mouse_position(&self) -> Option<(i32, i32)> {
        self.mouse_position
    }

    /// Signed wheel notches accumulated during the current frame.
    /// Positive values mean wheel-up; negative values mean wheel-down.
    pub const fn mouse_wheel_steps(&self) -> i32 {
        self.mouse_wheel_steps
    }

    pub fn touches(&self) -> &[Touch] {
        &self.touches
    }

    pub fn gamepad_button(&self, id: GamepadId, button: GamepadButton) -> ButtonState {
        self.gamepads
            .get(&id)
            .map(|gamepad| gamepad.buttons[gamepad_button_index(button)])
            .unwrap_or_default()
    }

    pub fn gamepad_button_any(&self, button: GamepadButton) -> ButtonState {
        let bits = self
            .gamepads
            .values()
            .map(|gamepad| gamepad.buttons[gamepad_button_index(button)].bits)
            .fold(0, |acc, bits| acc | bits);
        ButtonState { bits }
    }

    pub fn gamepad_axis(&self, id: GamepadId, axis: GamepadAxis) -> f32 {
        self.gamepads
            .get(&id)
            .map(|gamepad| gamepad.axes[gamepad_axis_index(axis)])
            .unwrap_or(0.0)
    }

    pub fn gamepad_button_capability(
        &self,
        id: GamepadId,
        button: GamepadButton,
    ) -> GamepadCapability {
        self.gamepad_info(id)
            .map(|info| info.capabilities.button(button))
            .unwrap_or(GamepadCapability::Unknown)
    }

    pub fn gamepad_axis_capability(&self, id: GamepadId, axis: GamepadAxis) -> GamepadCapability {
        self.gamepad_info(id)
            .map(|info| info.capabilities.axis(axis))
            .unwrap_or(GamepadCapability::Unknown)
    }

    pub fn gamepad_ids(&self) -> impl Iterator<Item = GamepadId> + '_ {
        self.gamepads.keys().copied()
    }

    pub fn gamepad_connected(&self, id: GamepadId) -> bool {
        self.gamepads.contains_key(&id)
    }

    pub fn gamepad_info(&self, id: GamepadId) -> Option<&GamepadDeviceInfo> {
        self.gamepads.get(&id).map(|gamepad| &gamepad.info)
    }

    pub fn gamepad_connection_events(&self) -> &[GamepadConnectionEvent] {
        &self.gamepad_connection_events
    }

    pub(crate) fn gamepad_profile(&self, id: GamepadId) -> GamepadProfile {
        self.gamepad_profiles.borrow().profile(id)
    }

    pub(crate) fn set_gamepad_profile(&self, id: GamepadId, profile: GamepadProfile) {
        self.gamepad_profiles.borrow_mut().set_profile(id, profile);
    }

    pub(crate) fn remove_gamepad_profile(&self, id: GamepadId) {
        self.gamepad_profiles.borrow_mut().remove_profile(id);
    }

    pub(crate) fn press_key(&mut self, key: Key) {
        self.keys[key_index(key)].set_pressed();
    }

    pub(crate) fn release_key(&mut self, key: Key) {
        self.keys[key_index(key)].set_released();
    }

    pub(crate) fn press_mouse_button(&mut self, button: MouseButton) {
        self.mouse_buttons[mouse_button_index(button)].set_pressed();
    }

    pub(crate) fn release_mouse_button(&mut self, button: MouseButton) {
        self.mouse_buttons[mouse_button_index(button)].set_released();
    }

    #[cfg(test)]
    pub(crate) fn set_mouse_position(&mut self, position: Option<(i32, i32)>) {
        self.mouse_position = position;
    }

    pub(crate) fn set_mouse_surface_position(
        &mut self,
        position: Option<(f64, f64)>,
        viewport: Viewport,
    ) {
        self.mouse_surface_position = position;
        self.mouse_position = position.and_then(|(x, y)| viewport.map_surface_position(x, y));
    }

    pub(crate) fn clear_mouse_position(&mut self) {
        self.mouse_position = None;
        self.mouse_surface_position = None;
    }

    /// Recomputes pointer and touch positions from their surface-space
    /// provenance using the geometry that is now actually presented.
    pub(crate) fn remap_positions_to(&mut self, viewport: Viewport) {
        if let Some((x, y)) = self.mouse_surface_position {
            self.mouse_position = viewport.map_surface_position(x, y);
        }

        for (touch, surface_position) in self
            .touches
            .iter_mut()
            .zip(self.touch_surface_positions.iter().copied())
        {
            touch.position =
                surface_position.and_then(|(x, y)| viewport.map_surface_position(x, y));
        }
    }

    /// Returns a snapshot whose pointer/touch positions are remapped by
    /// `map`, preserving touch ids, phases and order. All other input state
    /// (keyboard, gamepad, buttons, wheel, text) is shared unchanged.
    pub(crate) fn map_positions(&self, map: impl Fn((i32, i32)) -> Option<(i32, i32)>) -> Self {
        let mut mapped = self.clone();
        mapped.mouse_position = self.mouse_position.and_then(&map);
        mapped.mouse_surface_position = None;
        mapped.touches = self
            .touches
            .iter()
            .map(|touch| Touch {
                id: touch.id,
                phase: touch.phase,
                position: touch.position.and_then(&map),
            })
            .collect();
        mapped.touch_surface_positions = vec![None; mapped.touches.len()];
        mapped
    }

    pub(crate) fn add_mouse_wheel_steps(&mut self, steps: i32) {
        self.mouse_wheel_steps = self.mouse_wheel_steps.saturating_add(steps);
    }

    #[cfg(test)]
    pub(crate) fn push_touch(&mut self, touch: Touch) {
        self.push_touch_with_surface_position(touch, None);
    }

    pub(crate) fn push_touch_with_surface_position(
        &mut self,
        touch: Touch,
        surface_position: Option<(f64, f64)>,
    ) {
        self.touches.push(touch);
        self.touch_surface_positions.push(surface_position);
    }

    pub(crate) fn connect_gamepad(&mut self, id: GamepadId, name: impl Into<String>) {
        self.connect_gamepad_info(GamepadDeviceInfo::new(id, name));
    }

    pub(crate) fn connect_gamepad_info(&mut self, info: GamepadDeviceInfo) {
        let id = info.id;
        if let Some(gamepad) = self.gamepads.get_mut(&id) {
            gamepad.info = info;
            return;
        }

        self.gamepads.insert(id, GamepadState::new(info.clone()));
        self.gamepad_connection_events
            .push(GamepadConnectionEvent::Connected(info));
    }

    pub(crate) fn set_gamepad_axis(&mut self, id: GamepadId, axis: GamepadAxis, value: f32) {
        if !self.gamepads.contains_key(&id) {
            self.connect_gamepad(id, format!("Gamepad {}", id.as_usize()));
        }
        let value = if value.is_finite() { value } else { 0.0 };
        let range = match axis {
            GamepadAxis::LeftTrigger | GamepadAxis::RightTrigger => 0.0..=1.0,
            _ => -1.0..=1.0,
        };
        self.gamepads
            .get_mut(&id)
            .expect("gamepad state should exist after insertion")
            .axes[gamepad_axis_index(axis)] = value.clamp(*range.start(), *range.end());
    }

    pub(crate) fn set_gamepad_button(&mut self, id: GamepadId, button: GamepadButton, held: bool) {
        if let std::collections::hash_map::Entry::Vacant(entry) = self.gamepads.entry(id) {
            let info = GamepadDeviceInfo::unknown(id);
            entry.insert(GamepadState::new(info.clone()));
            self.gamepad_connection_events
                .push(GamepadConnectionEvent::Connected(info));
        }

        let state = self
            .gamepads
            .get_mut(&id)
            .expect("gamepad state should exist after insertion");
        state.buttons[gamepad_button_index(button)].set_held(held);
    }

    pub(crate) fn disconnect_gamepad(&mut self, id: GamepadId) {
        if let Some(gamepad) = self.gamepads.remove(&id) {
            self.gamepad_connection_events
                .push(GamepadConnectionEvent::Disconnected(gamepad.info));
        }
    }

    pub(crate) fn reset_window_devices(&mut self) {
        self.window_reset_generation = self.window_reset_generation.wrapping_add(1);
        self.text_events.clear();
        self.keys = [ButtonState::default(); KEY_COUNT];
        self.mouse_buttons = [ButtonState::default(); MOUSE_BUTTON_COUNT];
        self.mouse_position = None;
        self.mouse_surface_position = None;
        self.mouse_wheel_steps = 0;
        self.touches.clear();
        self.touch_surface_positions.clear();
    }

    pub(crate) fn advance_frame(&mut self) {
        self.text_events.clear();
        for key in &mut self.keys {
            key.advance_frame();
        }
        for button in &mut self.mouse_buttons {
            button.advance_frame();
        }
        for gamepad in self.gamepads.values_mut() {
            for button in &mut gamepad.buttons {
                button.advance_frame();
            }
        }
        self.mouse_wheel_steps = 0;
        self.touches.clear();
        self.touch_surface_positions.clear();
        self.gamepad_connection_events.clear();
    }
}

impl Default for Input {
    fn default() -> Self {
        Self {
            window_focused: true,
            window_reset_generation: 0,
            text_events: Vec::new(),
            keys: [ButtonState::default(); KEY_COUNT],
            mouse_buttons: [ButtonState::default(); MOUSE_BUTTON_COUNT],
            mouse_position: None,
            mouse_wheel_steps: 0,
            touches: Vec::new(),
            gamepads: HashMap::new(),
            gamepad_connection_events: Vec::new(),
            gamepad_profiles: RefCell::new(GamepadProfiles::default()),
            mouse_surface_position: None,
            touch_surface_positions: Vec::new(),
        }
    }
}

const KEY_COUNT: usize = 24;
const MOUSE_BUTTON_COUNT: usize = 3;
const GAMEPAD_BUTTON_COUNT: usize = 25;
const GAMEPAD_AXIS_COUNT: usize = 6;

fn key_index(key: Key) -> usize {
    match key {
        Key::Escape => 0,
        Key::Space => 1,
        Key::Up => 2,
        Key::Down => 3,
        Key::Left => 4,
        Key::Right => 5,
        Key::A => 6,
        Key::D => 7,
        Key::E => 8,
        Key::F => 9,
        Key::R => 10,
        Key::S => 11,
        Key::W => 12,
        Key::X => 13,
        Key::LeftShift => 14,
        Key::C => 15,
        Key::RightShift => 16,
        Key::LeftControl => 17,
        Key::RightControl => 18,
        Key::L => 19,
        Key::M => 20,
        Key::H => 21,
        Key::Enter => 22,
        Key::Tab => 23,
    }
}

fn mouse_button_index(button: MouseButton) -> usize {
    match button {
        MouseButton::Left => 0,
        MouseButton::Right => 1,
        MouseButton::Middle => 2,
    }
}

fn gamepad_button_index(button: GamepadButton) -> usize {
    match button {
        GamepadButton::South => 0,
        GamepadButton::East => 1,
        GamepadButton::North => 2,
        GamepadButton::West => 3,
        GamepadButton::LeftShoulder => 4,
        GamepadButton::RightShoulder => 5,
        GamepadButton::Start => 6,
        GamepadButton::Select => 7,
        GamepadButton::DPadUp => 8,
        GamepadButton::DPadDown => 9,
        GamepadButton::DPadLeft => 10,
        GamepadButton::DPadRight => 11,
        GamepadButton::LeftStickUp => 12,
        GamepadButton::LeftStickDown => 13,
        GamepadButton::LeftStickLeft => 14,
        GamepadButton::LeftStickRight => 15,
        GamepadButton::LeftTrigger => 16,
        GamepadButton::RightTrigger => 17,
        GamepadButton::LeftStickPress => 18,
        GamepadButton::RightStickPress => 19,
        GamepadButton::Guide => 20,
        GamepadButton::RightStickUp => 21,
        GamepadButton::RightStickDown => 22,
        GamepadButton::RightStickLeft => 23,
        GamepadButton::RightStickRight => 24,
    }
}

fn gamepad_axis_index(axis: GamepadAxis) -> usize {
    match axis {
        GamepadAxis::LeftStickX => 0,
        GamepadAxis::LeftStickY => 1,
        GamepadAxis::RightStickX => 2,
        GamepadAxis::RightStickY => 3,
        GamepadAxis::LeftTrigger => 4,
        GamepadAxis::RightTrigger => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GamepadAxis, GamepadButton, GamepadCapabilities, GamepadCapability, GamepadConnectionEvent,
        GamepadDeviceInfo, GamepadId, GamepadMappingSource, Input, Key, MouseButton, Touch,
        TouchPhase,
    };
    use crate::GamepadProfile;
    use crate::viewport::{Size, Viewport};

    #[test]
    fn key_transitions_pressed_held_released() {
        let mut input = Input::default();

        input.press_key(Key::Space);
        let state = input.key(Key::Space);
        assert!(state.pressed());
        assert!(state.held());
        assert!(!state.released());

        input.advance_frame();
        let state = input.key(Key::Space);
        assert!(!state.pressed());
        assert!(state.held());
        assert!(!state.released());

        input.release_key(Key::Space);
        let state = input.key(Key::Space);
        assert!(!state.pressed());
        assert!(!state.held());
        assert!(state.released());

        input.advance_frame();
        let state = input.key(Key::Space);
        assert!(!state.pressed());
        assert!(!state.held());
        assert!(!state.released());
    }

    #[test]
    fn held_key_is_not_pressed_again_on_repeat_press() {
        let mut input = Input::default();

        input.press_key(Key::A);
        input.advance_frame();
        input.press_key(Key::A);

        let state = input.key(Key::A);
        assert!(!state.pressed());
        assert!(state.held());
        assert!(!state.released());
    }

    #[test]
    fn modifiers_and_gameplay_keys_use_independent_key_slots() {
        let mut input = Input::default();

        input.press_key(Key::LeftShift);
        input.press_key(Key::RightShift);
        input.press_key(Key::LeftControl);
        input.press_key(Key::RightControl);

        assert!(input.key(Key::LeftShift).held());
        assert!(input.key(Key::RightShift).held());
        assert!(input.key(Key::LeftControl).held());
        assert!(input.key(Key::RightControl).held());
        assert!(!input.key(Key::X).held());
        assert!(!input.key(Key::C).held());

        input.press_key(Key::X);
        input.press_key(Key::C);
        assert!(input.key(Key::LeftShift).held());
        assert!(input.key(Key::RightShift).held());
        assert!(input.key(Key::LeftControl).held());
        assert!(input.key(Key::RightControl).held());
        assert!(input.key(Key::X).pressed());
        assert!(input.key(Key::C).pressed());
    }

    #[test]
    fn tool_shortcut_keys_use_independent_key_slots() {
        let mut input = Input::default();

        input.press_key(Key::L);
        input.press_key(Key::M);
        input.press_key(Key::H);

        assert!(input.key(Key::L).pressed());
        assert!(input.key(Key::M).pressed());
        assert!(input.key(Key::H).pressed());
        assert!(!input.key(Key::F).held());
        assert!(!input.key(Key::R).held());
    }

    #[test]
    fn mouse_button_uses_same_transition_model() {
        let mut input = Input::default();

        input.press_mouse_button(MouseButton::Left);
        assert!(input.mouse_button(MouseButton::Left).pressed());
        assert!(input.mouse_button(MouseButton::Left).held());

        input.advance_frame();
        input.release_mouse_button(MouseButton::Left);
        assert!(input.mouse_button(MouseButton::Left).released());
        assert!(!input.mouse_button(MouseButton::Left).held());
    }

    #[test]
    fn mouse_position_is_explicitly_optional() {
        let mut input = Input::default();
        assert_eq!(input.mouse_position(), None);

        input.set_mouse_position(Some((12, 34)));
        assert_eq!(input.mouse_position(), Some((12, 34)));

        input.set_mouse_position(None);
        assert_eq!(input.mouse_position(), None);
    }

    #[test]
    fn mouse_wheel_steps_accumulate_and_are_frame_scoped() {
        let mut input = Input::default();
        input.add_mouse_wheel_steps(1);
        input.add_mouse_wheel_steps(2);
        input.add_mouse_wheel_steps(-1);
        assert_eq!(input.mouse_wheel_steps(), 2);

        input.advance_frame();
        assert_eq!(input.mouse_wheel_steps(), 0);
    }

    #[test]
    fn touch_events_preserve_phase_order_and_ids() {
        let mut input = Input::default();

        input.push_touch(Touch {
            id: 7,
            phase: TouchPhase::Started,
            position: Some((10, 20)),
        });
        input.push_touch(Touch {
            id: 7,
            phase: TouchPhase::Moved,
            position: Some((11, 21)),
        });

        assert_eq!(input.touches().len(), 2);
        assert_eq!(input.touches()[0].phase, TouchPhase::Started);
        assert_eq!(input.touches()[1].phase, TouchPhase::Moved);

        input.advance_frame();
        assert!(input.touches().is_empty());
    }

    #[test]
    fn remapping_recomputes_pointer_and_touch_from_surface_provenance() {
        let framebuffer = Size {
            width: 10,
            height: 10,
        };
        let first = Viewport::new(
            Size {
                width: 100,
                height: 100,
            },
            framebuffer,
        );
        let second = Viewport::new(
            Size {
                width: 200,
                height: 200,
            },
            framebuffer,
        );

        let mut input = Input::default();
        input.set_mouse_surface_position(Some((50.0, 50.0)), first);
        input.push_touch_with_surface_position(
            Touch {
                id: 1,
                phase: TouchPhase::Started,
                position: Some((5, 5)),
            },
            Some((50.0, 50.0)),
        );
        input.push_touch_with_surface_position(
            Touch {
                id: 2,
                phase: TouchPhase::Ended,
                position: None,
            },
            Some((150.0, 50.0)),
        );

        assert_eq!(input.mouse_position(), Some((5, 5)));
        assert_eq!(input.touches()[0].position, Some((5, 5)));
        assert_eq!(input.touches()[1].position, None);

        input.remap_positions_to(second);

        assert_eq!(input.mouse_position(), Some((2, 2)));
        assert_eq!(input.touches()[0].id, 1);
        assert_eq!(input.touches()[0].phase, TouchPhase::Started);
        assert_eq!(input.touches()[0].position, Some((2, 2)));
        assert_eq!(input.touches()[1].id, 2);
        assert_eq!(input.touches()[1].phase, TouchPhase::Ended);
        assert_eq!(input.touches()[1].position, Some((7, 2)));
    }

    #[test]
    fn focus_loss_and_cursor_leave_clear_surface_provenance() {
        let viewport = Viewport::new(
            Size {
                width: 100,
                height: 100,
            },
            Size {
                width: 10,
                height: 10,
            },
        );

        let mut input = Input::default();
        input.set_mouse_surface_position(Some((50.0, 50.0)), viewport);
        input.push_touch_with_surface_position(
            Touch {
                id: 1,
                phase: TouchPhase::Started,
                position: Some((5, 5)),
            },
            Some((50.0, 50.0)),
        );

        input.set_window_focused(false);
        input.remap_positions_to(viewport);

        assert_eq!(input.mouse_position(), None);
        assert!(input.touches().is_empty());

        input.set_mouse_surface_position(Some((50.0, 50.0)), viewport);
        input.clear_mouse_position();
        input.remap_positions_to(viewport);
        assert_eq!(input.mouse_position(), None);
    }

    #[test]
    fn frame_advance_clears_touch_provenance_with_the_touches() {
        let viewport = Viewport::new(
            Size {
                width: 100,
                height: 100,
            },
            Size {
                width: 10,
                height: 10,
            },
        );
        let mut input = Input::default();
        input.push_touch_with_surface_position(
            Touch {
                id: 3,
                phase: TouchPhase::Ended,
                position: Some((5, 5)),
            },
            Some((50.0, 50.0)),
        );

        input.advance_frame();
        input.remap_positions_to(viewport);

        assert!(input.touches().is_empty());
    }

    #[test]
    fn mapped_snapshot_preserves_identity_and_shared_input_state() {
        let mut input = Input::default();
        input.press_key(Key::A);
        input.press_mouse_button(MouseButton::Left);
        input.add_mouse_wheel_steps(2);
        input.set_mouse_position(Some((10, 10)));
        input.push_touch(Touch {
            id: 7,
            phase: TouchPhase::Moved,
            position: Some((10, 10)),
        });

        let mapped = input.map_positions(|(x, y)| Some((x / 2, y / 2)));

        assert_eq!(mapped.mouse_position(), Some((5, 5)));
        assert_eq!(mapped.touches()[0].id, 7);
        assert_eq!(mapped.touches()[0].phase, TouchPhase::Moved);
        assert_eq!(mapped.touches()[0].position, Some((5, 5)));
        assert!(mapped.key(Key::A).pressed());
        assert!(mapped.mouse_button(MouseButton::Left).pressed());
        assert_eq!(mapped.mouse_wheel_steps(), 2);
        assert_eq!(input.mouse_position(), Some((10, 10)));
    }

    #[test]
    fn mapping_to_no_position_keeps_touch_identity_and_phase() {
        let mut input = Input::default();
        input.push_touch(Touch {
            id: 9,
            phase: TouchPhase::Cancelled,
            position: Some((10, 10)),
        });

        let mapped = input.map_positions(|_| None);

        assert_eq!(mapped.touches().len(), 1);
        assert_eq!(mapped.touches()[0].id, 9);
        assert_eq!(mapped.touches()[0].phase, TouchPhase::Cancelled);
        assert_eq!(mapped.touches()[0].position, None);
    }

    #[test]
    fn explicit_connection_is_visible_before_any_button_event() {
        let mut input = Input::default();
        let id = GamepadId::new(7);

        input.connect_gamepad(id, "Test Pad");

        assert!(input.gamepad_connected(id));
        assert_eq!(
            input.gamepad_info(id).map(|info| info.name.as_str()),
            Some("Test Pad")
        );
        assert_eq!(
            input.gamepad_connection_events(),
            &[GamepadConnectionEvent::Connected(
                super::GamepadDeviceInfo::new(id, "Test Pad")
            )]
        );
    }

    #[test]
    fn gamepad_buttons_follow_same_transition_model() {
        let mut input = Input::default();
        let id = GamepadId::new(2);

        input.set_gamepad_button(id, GamepadButton::South, true);
        assert!(input.gamepad_button(id, GamepadButton::South).pressed());
        assert!(input.gamepad_button(id, GamepadButton::South).held());

        input.advance_frame();
        input.set_gamepad_button(id, GamepadButton::South, false);
        assert!(input.gamepad_button(id, GamepadButton::South).released());
        assert!(!input.gamepad_button(id, GamepadButton::South).held());
    }

    #[test]
    fn any_gamepad_combines_connected_devices() {
        let mut input = Input::default();
        input.set_gamepad_button(GamepadId::new(1), GamepadButton::DPadLeft, true);
        input.set_gamepad_button(GamepadId::new(2), GamepadButton::South, true);

        assert!(input.gamepad_button_any(GamepadButton::DPadLeft).held());
        assert!(input.gamepad_button_any(GamepadButton::South).held());
    }

    #[test]
    fn runtime_profile_state_is_separate_from_input_snapshot_equality() {
        let first = Input::default();
        let second = Input::default();
        first.set_gamepad_profile(
            GamepadId::new(1),
            GamepadProfile::standard().with_digital_threshold(0.70),
        );

        assert_eq!(first, second);
    }

    #[test]
    fn disconnect_removes_gamepad_state_and_emits_lifecycle_event() {
        let mut input = Input::default();
        let id = GamepadId::new(3);
        input.connect_gamepad(id, "Disposable Pad");
        input.advance_frame();

        input.disconnect_gamepad(id);

        assert!(!input.gamepad_button(id, GamepadButton::South).held());
        assert!(input.gamepad_ids().all(|gamepad_id| gamepad_id != id));
        assert_eq!(
            input.gamepad_connection_events(),
            &[GamepadConnectionEvent::Disconnected(
                super::GamepadDeviceInfo::new(id, "Disposable Pad")
            )]
        );
    }

    #[test]
    fn gamepad_axes_are_device_scoped_clamped_and_neutral_when_unknown() {
        let mut input = Input::default();
        let first = GamepadId::new(1);
        let second = GamepadId::new(2);

        input.set_gamepad_axis(first, GamepadAxis::RightStickX, 1.5);
        input.set_gamepad_axis(second, GamepadAxis::RightStickX, -0.25);
        input.set_gamepad_axis(first, GamepadAxis::LeftTrigger, -0.5);
        input.set_gamepad_axis(first, GamepadAxis::RightTrigger, f32::NAN);

        assert_eq!(input.gamepad_axis(first, GamepadAxis::RightStickX), 1.0);
        assert_eq!(input.gamepad_axis(second, GamepadAxis::RightStickX), -0.25);
        assert_eq!(input.gamepad_axis(first, GamepadAxis::LeftTrigger), 0.0);
        assert_eq!(input.gamepad_axis(first, GamepadAxis::RightTrigger), 0.0);
        assert_eq!(
            input.gamepad_axis(GamepadId::new(99), GamepadAxis::LeftStickY),
            0.0
        );
    }

    #[test]
    fn disconnect_removes_axes_metadata_and_capabilities() {
        let mut input = Input::default();
        let id = GamepadId::new(4);
        let mut capabilities = GamepadCapabilities::unknown();
        capabilities.set_axis(GamepadAxis::RightStickX, GamepadCapability::Available);
        input.connect_gamepad_info(GamepadDeviceInfo {
            id,
            name: "Mapped Pad".to_owned(),
            os_name: Some("OS Pad".to_owned()),
            mapping_name: Some("Test Mapping".to_owned()),
            mapping_source: GamepadMappingSource::SdlMappings,
            guid: Some("001122".to_owned()),
            vendor_id: Some(0x1234),
            product_id: Some(0xabcd),
            capabilities,
        });
        input.set_gamepad_axis(id, GamepadAxis::RightStickX, 0.75);
        assert_eq!(
            input.gamepad_axis_capability(id, GamepadAxis::RightStickX),
            GamepadCapability::Available
        );

        input.disconnect_gamepad(id);

        assert_eq!(input.gamepad_axis(id, GamepadAxis::RightStickX), 0.0);
        assert!(input.gamepad_info(id).is_none());
        assert_eq!(
            input.gamepad_axis_capability(id, GamepadAxis::RightStickX),
            GamepadCapability::Unknown
        );
    }

    #[test]
    fn unknown_mapping_does_not_fabricate_capabilities() {
        let mut input = Input::default();
        let id = GamepadId::new(8);
        input.connect_gamepad(id, "Unknown Pad");

        assert_eq!(
            input.gamepad_button_capability(id, GamepadButton::Guide),
            GamepadCapability::Unknown
        );
        assert_eq!(
            input.gamepad_axis_capability(id, GamepadAxis::LeftTrigger),
            GamepadCapability::Unknown
        );
    }

    #[test]
    fn device_metadata_is_scoped_by_gamepad_id() {
        let mut input = Input::default();
        let first = GamepadId::new(1);
        let second = GamepadId::new(2);
        let mut first_info = GamepadDeviceInfo::new(first, "First");
        first_info.vendor_id = Some(0x1111);
        let mut second_info = GamepadDeviceInfo::new(second, "Second");
        second_info.vendor_id = Some(0x2222);

        input.connect_gamepad_info(first_info);
        input.connect_gamepad_info(second_info);

        assert_eq!(
            input.gamepad_info(first).and_then(|info| info.vendor_id),
            Some(0x1111)
        );
        assert_eq!(
            input.gamepad_info(second).and_then(|info| info.vendor_id),
            Some(0x2222)
        );
    }

    #[test]
    fn lifecycle_events_are_frame_scoped() {
        let mut input = Input::default();
        input.connect_gamepad(GamepadId::new(9), "Transient Pad");
        assert!(!input.gamepad_connection_events().is_empty());

        input.advance_frame();

        assert!(input.gamepad_connection_events().is_empty());
    }

    #[test]
    fn focus_reset_keeps_gamepad_state() {
        let mut input = Input::default();
        let id = GamepadId::new(4);
        input.press_key(Key::Left);
        input.set_gamepad_button(id, GamepadButton::DPadLeft, true);

        input.reset_window_devices();

        assert!(!input.key(Key::Left).held());
        assert!(input.gamepad_button(id, GamepadButton::DPadLeft).held());
    }

    #[test]
    fn window_lifecycle_is_durable_without_synthetic_releases() {
        use super::{ButtonState, TextInputEvent};
        let mut input = Input::default();
        let pad = GamepadId::new(44);
        input.press_key(Key::Space);
        input.press_mouse_button(MouseButton::Left);
        input.set_mouse_position(Some((4, 5)));
        input.add_mouse_wheel_steps(3);
        input.push_text_event(TextInputEvent::Insert("hello".into()));
        input.push_touch(Touch {
            id: 1,
            phase: TouchPhase::Started,
            position: Some((4, 5)),
        });
        input.set_gamepad_button(pad, GamepadButton::South, true);
        input.set_gamepad_axis(pad, GamepadAxis::RightStickX, 0.5);
        let pad_before = input.gamepads.clone();
        let connections = input.gamepad_connection_events.clone();
        let initial = input.clone();
        assert!(input.window_focused());
        assert_eq!(input.window_reset_generation(), 0);
        input.set_window_focused(false);
        assert!(!input.window_focused());
        assert_eq!(input.window_reset_generation(), 1);
        assert_eq!(input.key(Key::Space), ButtonState::default());
        assert_eq!(
            input.mouse_button(MouseButton::Left),
            ButtonState::default()
        );
        assert_eq!(input.mouse_position(), None);
        assert_eq!(input.mouse_wheel_steps(), 0);
        assert!(input.text_events().is_empty());
        assert!(input.touches().is_empty());
        assert_eq!(input.gamepads, pad_before);
        assert_eq!(input.gamepad_connection_events, connections);
        input.advance_frame();
        assert!(!input.window_focused());
        assert_eq!(input.window_reset_generation(), 1);
        input.set_window_focused(true);
        assert_eq!(input.window_reset_generation(), 1);
        assert_eq!(input, input.clone());
        assert_ne!(input, initial);
        let mut different_focus = input.clone();
        different_focus.window_focused = false;
        assert_ne!(input, different_focus);
        let mut different_generation = input.clone();
        different_generation.window_reset_generation = 2;
        assert_ne!(input, different_generation);
        input.set_window_focused(false);
        input.set_window_focused(true);
        input.advance_frame();
        assert_eq!(input.window_reset_generation(), 2);
    }

    #[test]
    fn resolved_reentry_waits_for_observable_held_devices_and_neutral_frame() {
        use crate::ui::resolved::{self, ResolvedState, UiInput};
        for device in 0..4 {
            let mut input = Input::default();
            let mut state = ResolvedState::default();
            let pad = GamepadId::new(4);
            input.set_window_focused(false);
            input.set_window_focused(true);
            match device {
                0 => input.press_key(Key::Enter),
                1 => input.press_mouse_button(MouseButton::Left),
                2 => input.set_gamepad_button(pad, GamepadButton::South, true),
                _ => input.set_gamepad_axis(pad, GamepadAxis::LeftStickX, 0.5),
            }
            for _ in 0..2 {
                assert!(!state.synchronize_input(&input));
                resolved::update(&mut state, UiInput::default(), &[]).unwrap();
                input.advance_frame();
            }
            match device {
                0 => input.release_key(Key::Enter),
                1 => input.release_mouse_button(MouseButton::Left),
                2 => input.set_gamepad_button(pad, GamepadButton::South, false),
                _ => input.set_gamepad_axis(pad, GamepadAxis::LeftStickX, 0.0),
            }
            assert!(!state.synchronize_input(&input));
            resolved::update(&mut state, UiInput::default(), &[]).unwrap();
            input.advance_frame();
            // The observable neutral frame is consumed, and cannot act.
            state.synchronize_input(&input);
            resolved::update(&mut state, UiInput::default(), &[]).unwrap();
            assert!(state.synchronize_input(&input));
        }
    }

    #[test]
    fn window_reset_interrupts_resolved_mouse_capture() {
        use crate::{
            ActionId, Rect,
            ui::resolved::{self, ResolvedState, ResolvedTarget, UiId, UiInput, UiPointerInput},
        };
        let target = ResolvedTarget {
            id: UiId::from_stable(1).unwrap(),
            rect: Rect {
                x: 0,
                y: 0,
                width: 30,
                height: 30,
            },
            action: ActionId::new("click"),
            enabled: true,
        };
        let mut input = Input::default();
        let mut state = ResolvedState::default();
        input.set_mouse_position(Some((10, 10)));
        input.press_mouse_button(MouseButton::Left);
        let out = resolved::update(
            &mut state,
            UiInput {
                pointer: UiPointerInput {
                    position: input.mouse_position(),
                    pressed: input.mouse_button(MouseButton::Left).pressed(),
                    released: false,
                },
                ..Default::default()
            },
            &[target],
        )
        .unwrap();
        assert!(out.active(target.id));
        input.reset_window_devices();
        assert!(!state.synchronize_input(&input));
        let out = resolved::update(&mut state, UiInput::default(), &[target]).unwrap();
        assert!(!out.active(target.id));
        assert_eq!(out.activation, None);
    }
}

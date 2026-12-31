//! Deterministic input and storage harness for consumer shell tests.
//!
//! This harness drives a real `GameShell` through `Frame` and GPE's public input
//! state transitions. It is used by the engine contract tests and by the
//! contract tests generated into new game projects.

use std::collections::BTreeMap;
use std::time::Duration;

use super::{GameShell, ShellConfig, ShellGame};
use crate::{
    Frame, Framebuffer, GameResult, GamepadAxis, GamepadButton, GamepadId, Input, LocalStorage,
    MouseButton, NoopAudio, Size, StorageError, Touch, TouchPhase, Viewport,
    storage::validate_storage_key,
};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MemoryStorage {
    entries: BTreeMap<String, String>,
}

impl MemoryStorage {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_value(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    pub fn insert(&mut self, key: &str, value: &str) {
        self.entries.insert(key.to_owned(), value.to_owned());
    }

    pub fn entries(&self) -> &BTreeMap<String, String> {
        &self.entries
    }
}

impl LocalStorage for MemoryStorage {
    fn get(&mut self, key: &str) -> Result<Option<String>, StorageError> {
        validate_storage_key(key)?;
        Ok(self.entries.get(key).cloned())
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), StorageError> {
        validate_storage_key(key)?;
        self.entries.insert(key.to_owned(), value.to_owned());
        Ok(())
    }
}

pub struct ShellHarness<G: ShellGame> {
    pub shell: GameShell<G>,
    pub input: Input,
    pub storage: MemoryStorage,
    pub audio: NoopAudio,
    framebuffer: Framebuffer,
    host_size: Size,
    surface_size: Size,
    last_result: GameResult,
    next_touch_id: u64,
}

impl<G: ShellGame> ShellHarness<G> {
    pub fn new(config: ShellConfig, game: G) -> Self {
        let host_size = config.default_profile.size();
        let shell = GameShell::new(config, game).expect("valid shell configuration");
        Self::from_shell(shell, MemoryStorage::new(), host_size)
    }

    pub fn with_host_size(config: ShellConfig, game: G, host_size: Size) -> Self {
        let shell = GameShell::new(config, game).expect("valid shell configuration");
        Self::from_shell(shell, MemoryStorage::new(), host_size)
    }

    pub fn load(config: ShellConfig, game: G, storage: MemoryStorage) -> Self {
        let mut storage = storage;
        let shell = GameShell::load(config, game, &mut storage).expect("valid shell configuration");
        let host_size = shell.active_profile().size();
        Self::from_shell(shell, storage, host_size)
    }

    fn from_shell(shell: GameShell<G>, storage: MemoryStorage, host_size: Size) -> Self {
        let framebuffer = Framebuffer::new(host_size.width, host_size.height);
        Self {
            shell,
            input: Input::default(),
            storage,
            audio: NoopAudio::default(),
            framebuffer,
            host_size,
            surface_size: host_size,
            last_result: GameResult::Continue,
            next_touch_id: 1,
        }
    }

    pub fn host_size(&self) -> Size {
        self.host_size
    }

    pub fn surface_size(&self) -> Size {
        self.surface_size
    }

    pub fn set_surface_size(&mut self, size: Size) {
        self.surface_size = size;
    }

    pub fn framebuffer(&self) -> &Framebuffer {
        &self.framebuffer
    }

    pub fn last_result(&self) -> GameResult {
        self.last_result
    }

    pub fn tick(&mut self) -> GameResult {
        let mut frame = Frame {
            framebuffer: &mut self.framebuffer,
            input: &self.input,
            delta_time: Duration::from_millis(16),
            storage: &mut self.storage,
            audio: &mut self.audio,
            surface_size: self.surface_size,
            viewport: Viewport::new(self.surface_size, self.host_size),
        };
        let result = self.shell.update_frame(&mut frame);
        self.input.advance_frame();
        self.last_result = result;
        result
    }

    pub fn ticks(&mut self, count: usize) -> GameResult {
        let mut result = GameResult::Continue;
        for _ in 0..count {
            result = self.tick();
            if result == GameResult::Exit {
                return result;
            }
        }
        result
    }

    pub fn press_key(&mut self, key: crate::Key) {
        self.input.press_key(key);
    }

    pub fn release_key(&mut self, key: crate::Key) {
        self.input.release_key(key);
    }

    pub fn tap_key(&mut self, key: crate::Key) -> GameResult {
        self.press_key(key);
        let pressed = self.tick();
        self.release_key(key);
        let released = self.tick();
        if pressed == GameResult::Exit {
            pressed
        } else {
            released
        }
    }

    pub fn move_mouse(&mut self, x: i32, y: i32) {
        self.input.set_mouse_position(Some((x, y)));
    }

    pub fn mouse_press(&mut self) {
        self.input.press_mouse_button(MouseButton::Left);
    }

    pub fn mouse_release(&mut self) {
        self.input.release_mouse_button(MouseButton::Left);
    }

    pub fn click(&mut self, x: i32, y: i32) -> GameResult {
        self.move_mouse(x, y);
        self.mouse_press();
        let pressed = self.tick();
        self.mouse_release();
        let released = self.tick();
        if pressed == GameResult::Exit {
            pressed
        } else {
            released
        }
    }

    pub fn item_center(&self, key: &str) -> Option<(i32, i32)> {
        self.shell.item_rect(key).map(rect_center)
    }

    pub fn click_item(&mut self, key: &str) -> GameResult {
        let (x, y) = self
            .item_center(key)
            .unwrap_or_else(|| panic!("menu item '{key}' is not present on the current page"));
        self.click(x, y)
    }

    pub fn touch_start(&mut self, id: u64, x: i32, y: i32) {
        self.input.push_touch(Touch {
            id,
            phase: TouchPhase::Started,
            position: Some((x, y)),
        });
    }

    pub fn touch_move(&mut self, id: u64, x: i32, y: i32) {
        self.input.push_touch(Touch {
            id,
            phase: TouchPhase::Moved,
            position: Some((x, y)),
        });
    }

    pub fn touch_end(&mut self, id: u64, x: i32, y: i32) {
        self.input.push_touch(Touch {
            id,
            phase: TouchPhase::Ended,
            position: Some((x, y)),
        });
    }

    pub fn touch_cancel(&mut self, id: u64) {
        self.input.push_touch(Touch {
            id,
            phase: TouchPhase::Cancelled,
            position: None,
        });
    }

    pub fn tap_touch(&mut self, x: i32, y: i32) -> GameResult {
        let id = self.next_touch_id;
        self.next_touch_id = self.next_touch_id.wrapping_add(1).max(1);
        self.touch_start(id, x, y);
        let started = self.tick();
        self.touch_end(id, x, y);
        let ended = self.tick();
        if started == GameResult::Exit {
            started
        } else {
            ended
        }
    }

    pub fn touch_item(&mut self, key: &str) -> GameResult {
        let (x, y) = self
            .item_center(key)
            .unwrap_or_else(|| panic!("menu item '{key}' is not present on the current page"));
        self.tap_touch(x, y)
    }

    pub fn press_gamepad(&mut self, button: GamepadButton) {
        self.input
            .set_gamepad_button(GamepadId::new(0), button, true);
    }

    pub fn release_gamepad(&mut self, button: GamepadButton) {
        self.input
            .set_gamepad_button(GamepadId::new(0), button, false);
    }

    pub fn tap_gamepad(&mut self, button: GamepadButton) -> GameResult {
        self.press_gamepad(button);
        let pressed = self.tick();
        self.release_gamepad(button);
        let released = self.tick();
        if pressed == GameResult::Exit {
            pressed
        } else {
            released
        }
    }

    pub fn set_gamepad_axis(&mut self, id: GamepadId, axis: GamepadAxis, value: f32) {
        self.input.set_gamepad_axis(id, axis, value);
    }
}

pub fn rect_center(rect: crate::Rect) -> (i32, i32) {
    (
        rect.x
            .saturating_add(i32::try_from(rect.width / 2).unwrap_or(i32::MAX)),
        rect.y
            .saturating_add(i32::try_from(rect.height / 2).unwrap_or(i32::MAX)),
    )
}

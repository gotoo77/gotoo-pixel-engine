//! GPE Scene Composer P00 demonstrator: a declarative interactive market UI
//! and a hybrid procedural/asset island, sharing the same GSC primitives.
//!
//! Controls:
//! - Tab / Start: switch between Market and Island scenes
//! - Arrow keys / D-pad: focus navigation; Left/Right change the island seed
//! - Enter / Space / South: activate the focused card or dialog button
//! - Escape / East: cancel
//! - M / Select: toggle the modal layer in the Market scene
//! - X / West: toggle the disabled state of the third Market card
//! - R / LeftShoulder: reset the island seed to 4242
//!
//! Mouse click and touch tap go through the same GPE `ui::resolved` kernel.

#[path = "scene_composer/support.rs"]
mod support;

use gotoo_pixel_engine::scene_composer::{ParamValue, SceneActivation, SceneRuntime};
use gotoo_pixel_engine::{
    ActionId, ControlMap, EngineConfig, Frame, Game, GameResult, GamepadButton, Key, MouseButton,
    Size, run,
    ui::resolved::{UiInput, UiNavInput, UiPointerInput},
};
use support::{
    DEFAULT_SEED, HEIGHT, WIDTH, build_catalog, draw_hud, island_params, load_document,
    market_params,
};

const UP: ActionId = ActionId::new("demo.up");
const DOWN: ActionId = ActionId::new("demo.down");
const LEFT: ActionId = ActionId::new("demo.left");
const RIGHT: ActionId = ActionId::new("demo.right");
const CONFIRM: ActionId = ActionId::new("demo.confirm");
const CANCEL: ActionId = ActionId::new("demo.cancel");
const SWITCH: ActionId = ActionId::new("demo.switch");
const RESEED: ActionId = ActionId::new("demo.reseed");
const MODAL: ActionId = ActionId::new("demo.modal");
const DISABLE: ActionId = ActionId::new("demo.disable");

const CARD_IDS: [&str; 3] = ["card_crate", "card_lens", "card_coil"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DemoScene {
    Market,
    Island,
}

impl DemoScene {
    fn name(self) -> &'static str {
        match self {
            Self::Market => "MARKET",
            Self::Island => "ISLAND",
        }
    }
}

struct ComposerDemo {
    runtime: SceneRuntime,
    controls: ControlMap,
    scene: DemoScene,
    modal: bool,
    seed: u64,
    disabled_coil: bool,
    last_event: String,
}

impl ComposerDemo {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let document = load_document()?;
        let catalog = build_catalog()?;
        let runtime = SceneRuntime::new(
            document,
            catalog,
            "market",
            &market_params(false),
            Size {
                width: WIDTH,
                height: HEIGHT,
            },
        )?;
        Ok(Self {
            runtime,
            controls: build_controls(),
            scene: DemoScene::Market,
            modal: false,
            seed: DEFAULT_SEED,
            disabled_coil: false,
            last_event: "ready".to_string(),
        })
    }

    fn rebuild_current(&mut self) {
        let result = match self.scene {
            DemoScene::Market => self.runtime.rebuild("market", &market_params(self.modal)),
            DemoScene::Island => self.runtime.rebuild("island", &island_params(self.seed)),
        };
        if let Err(error) = result {
            self.last_event = format!("scene error: {error}");
        }
    }

    fn switch_scene(&mut self) {
        self.scene = match self.scene {
            DemoScene::Market => DemoScene::Island,
            DemoScene::Island => DemoScene::Market,
        };
        self.rebuild_current();
        self.last_event = format!("scene: {}", self.scene.name().to_ascii_lowercase());
    }

    fn handle_activation(&mut self, activation: SceneActivation) {
        self.last_event = format!(
            "{} -> {} [{}]",
            activation.instance_id, activation.action, activation.component
        );
        if self.scene != DemoScene::Market {
            return;
        }
        if activation.action == "close_modal" {
            self.modal = false;
            self.rebuild_current();
        } else if activation.action == "select_goods" {
            for id in CARD_IDS {
                let _ = self.runtime.set_instance_param(
                    id,
                    "selected",
                    ParamValue::Bool(id == activation.instance_id),
                );
            }
        }
    }
}

impl Game for ComposerDemo {
    fn update(&mut self, frame: &mut Frame<'_>) -> GameResult {
        let ready = self.runtime.synchronize_input(frame.input);
        self.controls.update(frame.input);

        if ready {
            if self.controls.action(SWITCH).pressed() {
                self.switch_scene();
            }
            if self.scene == DemoScene::Market {
                if self.controls.action(MODAL).pressed() {
                    self.modal = !self.modal;
                    self.rebuild_current();
                    self.last_event = format!("modal: {}", self.modal);
                }
                if self.controls.action(DISABLE).pressed() {
                    self.disabled_coil = !self.disabled_coil;
                    let _ = self.runtime.set_instance_param(
                        "card_coil",
                        "disabled",
                        ParamValue::Bool(self.disabled_coil),
                    );
                    self.last_event = format!("card_coil disabled: {}", self.disabled_coil);
                }
            } else {
                if self.controls.action(LEFT).pressed() {
                    self.seed = self.seed.wrapping_sub(1);
                    self.rebuild_current();
                    self.last_event = format!("seed: {}", self.seed);
                }
                if self.controls.action(RIGHT).pressed() {
                    self.seed = self.seed.wrapping_add(1);
                    self.rebuild_current();
                    self.last_event = format!("seed: {}", self.seed);
                }
                if self.controls.action(RESEED).pressed() {
                    self.seed = DEFAULT_SEED;
                    self.rebuild_current();
                    self.last_event = format!("seed: {}", self.seed);
                }
            }
        }

        let input = UiInput {
            nav: UiNavInput {
                up: self.controls.action(UP).pressed(),
                down: self.controls.action(DOWN).pressed(),
                left: self.controls.action(LEFT).pressed(),
                right: self.controls.action(RIGHT).pressed(),
                confirm: self.controls.action(CONFIRM).pressed(),
                cancel: self.controls.action(CANCEL).pressed(),
            },
            pointer: UiPointerInput {
                position: frame.input.mouse_position(),
                pressed: frame.input.mouse_button(MouseButton::Left).pressed(),
                released: frame.input.mouse_button(MouseButton::Left).released(),
            },
            touches: frame.input.touches(),
        };
        let output = match self.runtime.update(input) {
            Ok(output) => output,
            Err(error) => {
                self.last_event = format!("interaction error: {error}");
                return GameResult::Continue;
            }
        };
        if output.cancelled {
            self.last_event = "cancelled".to_string();
        }
        if let Some(activation) = output.activation.clone() {
            self.handle_activation(activation);
        }

        let framebuffer = &mut *frame.framebuffer;
        self.runtime.draw(framebuffer);
        draw_hud(
            framebuffer,
            self.scene.name(),
            output.focused.as_deref(),
            output.hovered.as_deref(),
            &self.last_event,
        );
        GameResult::Continue
    }
}

fn build_controls() -> ControlMap {
    let mut controls = ControlMap::new();
    for (action, key) in [
        (UP, Key::Up),
        (UP, Key::W),
        (DOWN, Key::Down),
        (DOWN, Key::S),
        (LEFT, Key::Left),
        (LEFT, Key::A),
        (RIGHT, Key::Right),
        (RIGHT, Key::D),
        (CONFIRM, Key::Enter),
        (CONFIRM, Key::Space),
        (CANCEL, Key::Escape),
        (SWITCH, Key::Tab),
        (RESEED, Key::R),
        (MODAL, Key::M),
        (DISABLE, Key::X),
    ] {
        controls.bind_key(action, key);
    }
    for (action, button) in [
        (UP, GamepadButton::DPadUp),
        (DOWN, GamepadButton::DPadDown),
        (LEFT, GamepadButton::DPadLeft),
        (RIGHT, GamepadButton::DPadRight),
        (CONFIRM, GamepadButton::South),
        (CANCEL, GamepadButton::East),
        (SWITCH, GamepadButton::Start),
        (RESEED, GamepadButton::LeftShoulder),
        (MODAL, GamepadButton::Select),
        (DISABLE, GamepadButton::West),
    ] {
        controls.bind_gamepad(action, button);
    }
    controls
}

pub fn launch() -> Result<(), Box<dyn std::error::Error>> {
    let demo = ComposerDemo::new()?;
    run(
        EngineConfig {
            title: "GPE Scene Composer P00".into(),
            framebuffer_width: WIDTH,
            framebuffer_height: HEIGHT,
            window_width: 1280,
            window_height: 720,
        },
        demo,
    )?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    launch()
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() -> Result<(), wasm_bindgen::JsValue> {
    launch().map_err(|error| wasm_bindgen::JsValue::from_str(&error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gotoo_pixel_engine::scene_composer::NodeKind;
    use gotoo_pixel_engine::{Framebuffer, Pixel};

    fn render(runtime: &mut SceneRuntime) -> Vec<u8> {
        let mut framebuffer = Framebuffer::new(WIDTH, HEIGHT);
        framebuffer.clear(Pixel::rgb(8, 13, 19));
        runtime
            .update(UiInput::default())
            .expect("valid scene update");
        runtime.draw(&mut framebuffer);
        framebuffer.as_rgba8().to_vec()
    }

    #[test]
    fn demo_scenes_resolve_and_modal_isolates_layer() {
        let document = load_document().unwrap();
        let mut runtime = SceneRuntime::new(
            document,
            build_catalog().unwrap(),
            "market",
            &market_params(false),
            Size {
                width: WIDTH,
                height: HEIGHT,
            },
        )
        .unwrap();
        assert_eq!(runtime.targets().len(), 3);
        assert_eq!(runtime.active_layer(), "cards");

        runtime.rebuild("market", &market_params(true)).unwrap();
        assert_eq!(runtime.active_layer(), "modal");
        assert_eq!(runtime.targets().len(), 1);
        assert_eq!(runtime.targets()[0].instance_id, "modal_close");
        let first_card = runtime
            .layout()
            .nodes
            .iter()
            .find(|node| node.kind == "instance")
            .unwrap()
            .rect;
        let output = runtime
            .update(UiInput {
                pointer: UiPointerInput {
                    position: Some((
                        first_card.x + (first_card.width / 2) as i32,
                        first_card.y + (first_card.height / 2) as i32,
                    )),
                    pressed: true,
                    released: false,
                },
                ..UiInput::default()
            })
            .unwrap();
        assert!(output.activation.is_none());

        runtime
            .rebuild("island", &island_params(DEFAULT_SEED))
            .unwrap();
        assert_eq!(runtime.active_layer(), "world");
        let first = render(&mut runtime);
        runtime
            .rebuild("island", &island_params(DEFAULT_SEED))
            .unwrap();
        let replay = render(&mut runtime);
        assert_eq!(first, replay);
        runtime
            .rebuild("island", &island_params(DEFAULT_SEED + 1))
            .unwrap();
        let other = render(&mut runtime);
        assert_ne!(first, other);
    }

    #[test]
    fn component_definition_edit_reaches_all_instances_without_rust_change() {
        let mut document = load_document().unwrap();
        let component = document.components.get_mut("goods_card").unwrap();
        let NodeKind::Group { children } = &mut component.root.kind else {
            panic!("goods_card root is a group");
        };
        let icon = children.iter_mut().find(|node| node.id == "icon").unwrap();
        assert_eq!(icon.placement.x, 14);
        icon.placement.x = 44;

        let runtime = SceneRuntime::new(
            document,
            build_catalog().unwrap(),
            "market",
            &market_params(false),
            Size {
                width: WIDTH,
                height: HEIGHT,
            },
        )
        .unwrap();
        let icon_x = |instance: &str| {
            runtime
                .layout()
                .nodes
                .iter()
                .find(|node| node.id == format!("cards/{instance}/card_root/icon"))
                .unwrap()
                .rect
                .x
        };
        assert_eq!(icon_x("card_crate"), 30 + 44);
        assert_eq!(icon_x("card_lens"), 340 + 44);
        assert_eq!(icon_x("card_coil"), 650 + 44);
    }

    #[test]
    fn instance_data_edit_changes_only_that_instance_pixels() {
        let document = load_document().unwrap();
        let mut runtime = SceneRuntime::new(
            document,
            build_catalog().unwrap(),
            "market",
            &market_params(false),
            Size {
                width: WIDTH,
                height: HEIGHT,
            },
        )
        .unwrap();
        let original = render(&mut runtime);
        let targets = runtime.targets().to_vec();
        runtime
            .set_instance_param("card_crate", "title", ParamValue::Text("Crate X".into()))
            .unwrap();
        let modified = render(&mut runtime);
        assert_ne!(original, modified);

        let mut crate_changed = false;
        for y in 0..HEIGHT as i32 {
            for x in 0..WIDTH as i32 {
                let index = ((y as u32 * WIDTH + x as u32) * 4) as usize;
                let before = &original[index..index + 4];
                let after = &modified[index..index + 4];
                let inside = |rect: gotoo_pixel_engine::Rect| rect.contains((x, y));
                if inside(targets[0].rect) {
                    crate_changed |= before != after;
                } else if inside(targets[1].rect) || inside(targets[2].rect) {
                    assert_eq!(before, after, "other instance changed at ({x}, {y})");
                }
            }
        }
        assert!(crate_changed, "edited instance must change its own pixels");
    }
}

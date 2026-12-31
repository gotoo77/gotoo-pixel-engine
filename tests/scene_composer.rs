use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gotoo_pixel_engine::scene_composer::{
    MAX_SCENE_DEPTH, MAX_SCENE_JSON_BYTES, MAX_SCENE_NODES, ParamValue, ProceduralCommand,
    ProceduralGenerator, ProceduralInput, ProceduralOutput, ResourceCatalog, SceneDocument,
    SceneError, SceneRuntime,
};
use gotoo_pixel_engine::ui::resolved::{UiInput, UiNavInput, UiPointerInput};
use gotoo_pixel_engine::{Font, Framebuffer, Image, Pixel, Size, Touch, TouchPhase};

struct SeedGenerator {
    calls: Rc<Cell<u32>>,
}

impl ProceduralGenerator for SeedGenerator {
    fn generate(&self, input: &ProceduralInput) -> ProceduralOutput {
        self.calls.set(self.calls.get() + 1);
        let shade = (input.seed % 7) as u8;
        let mut commands = vec![ProceduralCommand::FillRect {
            rect: input.rect,
            color: Pixel::rgb(shade * 20, 40, 80),
        }];
        commands.push(ProceduralCommand::Image {
            asset: "atlas".to_string(),
            region: Some(gotoo_pixel_engine::ImageRegion::new(0, 0, 8, 8)),
            rect: input.rect,
            fit: gotoo_pixel_engine::ImageFit::Contain,
            filter: gotoo_pixel_engine::ImageFilter::Nearest,
        });
        ProceduralOutput::new(commands)
    }
}

fn catalog_with_counter() -> (ResourceCatalog, Rc<Cell<u32>>) {
    let calls = Rc::new(Cell::new(0));
    let mut catalog = ResourceCatalog::new();
    let mut rgba = Vec::new();
    for y in 0..16u8 {
        for x in 0..16u8 {
            rgba.extend_from_slice(&[x * 10, y * 10, 120, 255]);
        }
    }
    catalog
        .register_image("atlas", Image::from_rgba8(16, 16, rgba).unwrap())
        .unwrap();
    catalog
        .register_bitmap_font("ui", Font::Pixel5x7, 1)
        .unwrap();
    catalog
        .register_procedural(
            "gen",
            SeedGenerator {
                calls: calls.clone(),
            },
        )
        .unwrap();
    (catalog, calls)
}

fn catalog() -> ResourceCatalog {
    catalog_with_counter().0
}

fn card_params(label: &str, color: &str, region: (u32, u32), selected: bool) -> String {
    format!(
        r##"{{
            "label": {{"kind":"text","value":"{label}"}},
            "bg": {{"kind":"color","value":"{color}"}},
            "fg": {{"kind":"color","value":"#f0f0f0"}},
            "icon": {{"kind":"region","value":{{"x":{region0},"y":0,"width":8,"height":8}}}},
            "selected": {{"kind":"bool","value":{selected}}},
            "disabled": {{"kind":"bool","value":false}}
        }}"##,
        region0 = region.0
    )
}

fn market_json() -> String {
    format!(
        r##"{{
        "version": 0,
        "components": {{
            "card": {{
                "root": {{
                    "kind": "group", "id": "root",
                    "children": [
                        {{
                            "kind": "rect", "id": "bg",
                            "size": {{"width":{{"percent":100}},"height":{{"percent":100}}}},
                            "fill": {{"param":"bg"}},
                            "fill_states": {{
                                "hovered": "#0000ff",
                                "selected": "#ff0000",
                                "focused": "#00ff00",
                                "pressed": "#ffff00",
                                "disabled": "#333333"
                            }},
                            "stroke": "#ffffff",
                            "border_width": 1
                        }},
                        {{
                            "kind": "image", "id": "icon",
                            "placement": {{"anchor":"top_right","x":-4,"y":4}},
                            "size": {{"width":{{"px":16}},"height":{{"px":16}}}},
                            "asset": "atlas",
                            "region": {{"param":"icon"}},
                            "fit": "contain",
                            "filter": "nearest"
                        }},
                        {{
                            "kind": "text", "id": "label",
                            "placement": {{"anchor":"top_left","x":4,"y":4}},
                            "size": {{"width":{{"px":120}},"height":{{"px":12}}}},
                            "text": {{"param":"label"}},
                            "font": "ui",
                            "px": 12.0,
                            "color": {{"param":"fg"}}
                        }}
                    ]
                }}
            }}
        }},
        "scenes": {{
            "main": {{
                "layers": [
                    {{
                        "id": "base",
                        "root": {{
                            "kind": "group", "id": "base_root",
                            "children": [
                                {{
                                    "kind": "instance", "id": "a", "component": "card",
                                    "action": "pick_a",
                                    "placement": {{"anchor":"top_left"}},
                                    "size": {{"width":{{"percent":50}},"height":{{"percent":25}}}},
                                    "params": {}
                                }},
                                {{
                                    "kind": "instance", "id": "b", "component": "card",
                                    "action": "pick_b",
                                    "placement": {{"anchor":"top_right"}},
                                    "size": {{"width":{{"percent":50}},"height":{{"percent":25}}}},
                                    "params": {}
                                }},
                                {{
                                    "kind": "instance", "id": "c", "component": "card",
                                    "action": "pick_c",
                                    "placement": {{"anchor":"bottom_left"}},
                                    "size": {{"width":{{"px":200}},"height":{{"px":100}}}},
                                    "params": {}
                                }}
                            ]
                        }}
                    }}
                ]
            }}
        }}
    }}"##,
        card_params("Alpha", "#101010", (0, 0), false),
        card_params("Beta", "#202020", (8, 0), true),
        card_params("Gamma", "#303030", (0, 8), false),
    )
}

fn scene_params() -> BTreeMap<String, ParamValue> {
    BTreeMap::new()
}

fn bounds(width: u32, height: u32) -> Size {
    Size { width, height }
}

fn center(rect: gotoo_pixel_engine::Rect) -> (i32, i32) {
    (
        rect.x + (rect.width / 2) as i32,
        rect.y + (rect.height / 2) as i32,
    )
}

fn pointer_input(position: (i32, i32), pressed: bool, released: bool) -> UiInput<'static> {
    UiInput {
        pointer: UiPointerInput {
            position: Some(position),
            pressed,
            released,
        },
        ..UiInput::default()
    }
}

fn click(runtime: &mut SceneRuntime, position: (i32, i32)) -> Option<String> {
    runtime
        .update(pointer_input(position, true, false))
        .unwrap();
    runtime
        .update(pointer_input(position, false, true))
        .unwrap()
        .activation
        .map(|activation| activation.instance_id)
}

fn doc_with_generator() -> String {
    r##"{
        "version": 0,
        "components": {},
        "scenes": {
            "gen": {
                "layers": [
                    {
                        "id": "world",
                        "root": {
                            "kind": "group", "id": "root",
                            "children": [
                                {
                                    "kind": "procedural", "id": "generated",
                                    "generator": "gen",
                                    "seed": {"param": "seed"},
                                    "placement": {"anchor": "top_left", "x": 10, "y": 20},
                                    "size": {"width": {"px": 100}, "height": {"px": 60}}
                                },
                                {
                                    "kind": "text", "id": "caption",
                                    "placement": {"anchor": "bottom_right", "x": -5, "y": -5},
                                    "size": {"width": {"px": 80}, "height": {"px": 12}},
                                    "text": {"param": "caption"},
                                    "font": "ui",
                                    "color": "#ffffff"
                                }
                            ]
                        }
                    }
                ]
            }
        }
    }"##
    .to_string()
}

fn seed_params(seed: u64) -> BTreeMap<String, ParamValue> {
    let mut params = BTreeMap::new();
    params.insert("seed".to_string(), ParamValue::Number(seed as f64));
    params.insert(
        "caption".to_string(),
        ParamValue::Text(format!("seed {seed}")),
    );
    params
}

#[test]
fn json_round_trip_preserves_definitions() {
    let document = SceneDocument::from_json_str(&market_json()).unwrap();
    let encoded = document.to_json_pretty().unwrap();
    let decoded = SceneDocument::from_json_str(&encoded).unwrap();
    assert_eq!(document, decoded);
    assert_eq!(document.version, 0);
}

#[test]
fn instances_have_distinct_and_stable_identities() {
    let document = SceneDocument::from_json_str(&market_json()).unwrap();
    let mut runtime = SceneRuntime::new(
        document,
        catalog(),
        "main",
        &scene_params(),
        bounds(640, 360),
    )
    .unwrap();
    let targets = runtime.targets().to_vec();
    assert_eq!(targets.len(), 3);
    assert_eq!(
        targets
            .iter()
            .map(|target| target.instance_id.as_str())
            .collect::<Vec<_>>(),
        vec!["a", "b", "c"]
    );
    let mut ids = targets
        .iter()
        .map(|target| target.ui_id)
        .collect::<Vec<_>>();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 3);
    assert_eq!(
        targets[0].rect,
        gotoo_pixel_engine::Rect {
            x: 0,
            y: 0,
            width: 320,
            height: 90
        }
    );
    assert_eq!(
        targets[1].rect,
        gotoo_pixel_engine::Rect {
            x: 320,
            y: 0,
            width: 320,
            height: 90
        }
    );

    let before: Vec<_> = targets.iter().map(|t| t.ui_id).collect();
    runtime.resize(bounds(1280, 720)).unwrap();
    let after: Vec<_> = runtime
        .targets()
        .iter()
        .map(|target| target.ui_id)
        .collect();
    assert_eq!(before, after);
    assert_eq!(
        runtime.targets()[0].rect,
        gotoo_pixel_engine::Rect {
            x: 0,
            y: 0,
            width: 640,
            height: 180
        }
    );
    assert_eq!(runtime.targets()[0].instance_id, "a");
    assert_ne!(runtime.targets()[0].ui_id, runtime.targets()[1].ui_id);
}

#[test]
fn geometry_is_coherent_at_two_resolutions_and_after_resize() {
    let document = SceneDocument::from_json_str(&market_json()).unwrap();
    let mut runtime = SceneRuntime::new(
        document,
        catalog(),
        "main",
        &scene_params(),
        bounds(640, 360),
    )
    .unwrap();
    let small = runtime.layout().nodes.clone();
    let find = |nodes: &[gotoo_pixel_engine::scene_composer::ResolvedNode], id: &str| {
        nodes
            .iter()
            .find(|node| node.id.ends_with(id))
            .unwrap()
            .rect
    };
    assert_eq!(
        find(&small, "a/root/icon"),
        gotoo_pixel_engine::Rect {
            x: 300,
            y: 4,
            width: 16,
            height: 16
        }
    );
    assert_eq!(
        find(&small, "b/root/icon"),
        gotoo_pixel_engine::Rect {
            x: 620,
            y: 4,
            width: 16,
            height: 16
        }
    );

    runtime.resize(bounds(1280, 720)).unwrap();
    let large = runtime.layout().nodes.clone();
    assert_eq!(runtime.layout().bounds, bounds(1280, 720));
    assert_eq!(
        find(&large, "a/root/icon"),
        gotoo_pixel_engine::Rect {
            x: 620,
            y: 4,
            width: 16,
            height: 16
        }
    );
    assert_eq!(
        find(&large, "c/root/bg"),
        gotoo_pixel_engine::Rect {
            x: 0,
            y: 620,
            width: 200,
            height: 100
        }
    );

    runtime.resize(bounds(640, 360)).unwrap();
    assert_eq!(runtime.layout().nodes, small);
}

#[test]
fn typed_parameters_are_resolved_per_instance_and_can_change_independently() {
    let document = SceneDocument::from_json_str(&market_json()).unwrap();
    let mut runtime = SceneRuntime::new(
        document,
        catalog(),
        "main",
        &scene_params(),
        bounds(640, 360),
    )
    .unwrap();
    assert!(runtime.targets()[1].selected);
    assert!(!runtime.targets()[0].selected);

    runtime
        .set_instance_param("a", "selected", ParamValue::Bool(true))
        .unwrap();
    assert!(runtime.targets()[0].selected);
    assert!(runtime.targets()[1].selected);
    assert!(!runtime.targets()[2].selected);

    runtime
        .set_instance_param("b", "selected", ParamValue::Bool(false))
        .unwrap();
    assert!(runtime.targets()[0].selected);
    assert!(!runtime.targets()[1].selected);

    let error = runtime
        .set_instance_param("a", "label", ParamValue::Number(3.0))
        .unwrap_err();
    assert!(matches!(
        error,
        SceneError::ParamTypeMismatch {
            param,
            expected: "text",
            found: "number",
            ..
        } if param == "label"
    ));
    // Failed update restores the previous value.
    assert!(runtime.targets()[0].selected);
    let error = runtime
        .set_instance_param("a", "unknown", ParamValue::Bool(true))
        .unwrap_err();
    assert!(matches!(error, SceneError::UnknownParam { param, .. } if param == "unknown"));
}

#[test]
fn draw_does_not_mutate_scene_or_call_generator() {
    let (catalog, calls) = catalog_with_counter();
    let document = SceneDocument::from_json_str(&doc_with_generator()).unwrap();
    let mut runtime =
        SceneRuntime::new(document, catalog, "gen", &seed_params(7), bounds(320, 200)).unwrap();
    assert_eq!(calls.get(), 1);
    let layout_before = runtime.layout().clone();
    let mut framebuffer = Framebuffer::new(320, 200);
    framebuffer.clear(Pixel::rgb(1, 2, 3));
    let first_bytes = framebuffer.as_rgba8().to_vec();
    runtime.draw(&mut framebuffer);
    assert_ne!(framebuffer.as_rgba8(), first_bytes.as_slice());
    assert_eq!(runtime.layout(), &layout_before);
    assert_eq!(calls.get(), 1);
    let after_first = framebuffer.as_rgba8().to_vec();
    runtime.draw(&mut framebuffer);
    assert_eq!(framebuffer.as_rgba8(), after_first.as_slice());
    assert_eq!(calls.get(), 1);
    assert_eq!(runtime.metrics().generator_calls, 1);
}

#[test]
fn generator_is_deterministic_for_same_seed_and_differs_for_another_seed() {
    for seed in [0, 1, 4242] {
        let document = SceneDocument::from_json_str(&doc_with_generator()).unwrap();
        let mut first = SceneRuntime::new(
            document.clone(),
            catalog(),
            "gen",
            &seed_params(seed),
            bounds(320, 200),
        )
        .unwrap();
        let mut second = SceneRuntime::new(
            document,
            catalog(),
            "gen",
            &seed_params(seed),
            bounds(320, 200),
        )
        .unwrap();
        assert_eq!(first.layout(), second.layout());
        let mut fb1 = Framebuffer::new(320, 200);
        let mut fb2 = Framebuffer::new(320, 200);
        fb1.clear(Pixel::BLACK);
        fb2.clear(Pixel::BLACK);
        first.draw(&mut fb1);
        second.draw(&mut fb2);
        assert_eq!(fb1.as_rgba8(), fb2.as_rgba8());
    }

    let document = SceneDocument::from_json_str(&doc_with_generator()).unwrap();
    let mut first = SceneRuntime::new(
        document.clone(),
        catalog(),
        "gen",
        &seed_params(1),
        bounds(320, 200),
    )
    .unwrap();
    let mut second = SceneRuntime::new(
        document,
        catalog(),
        "gen",
        &seed_params(2),
        bounds(320, 200),
    )
    .unwrap();
    let mut fb1 = Framebuffer::new(320, 200);
    let mut fb2 = Framebuffer::new(320, 200);
    fb1.clear(Pixel::BLACK);
    fb2.clear(Pixel::BLACK);
    first.draw(&mut fb1);
    second.draw(&mut fb2);
    assert_ne!(fb1.as_rgba8(), fb2.as_rgba8());
}

#[test]
fn resources_are_registered_once_and_reused_across_resolutions_and_frames() {
    let (catalog, calls) = catalog_with_counter();
    let document = SceneDocument::from_json_str(&doc_with_generator()).unwrap();
    let mut runtime =
        SceneRuntime::new(document, catalog, "gen", &seed_params(5), bounds(320, 200)).unwrap();
    assert_eq!(runtime.catalog().image_count(), 1);
    assert_eq!(runtime.catalog().font_count(), 1);
    assert_eq!(runtime.catalog().generator_count(), 1);
    assert_eq!(calls.get(), 1);
    let mut framebuffer = Framebuffer::new(320, 200);
    for _ in 0..10 {
        runtime.update(UiInput::default()).unwrap();
        runtime.draw(&mut framebuffer);
    }
    assert_eq!(calls.get(), 1);
    assert_eq!(runtime.metrics().generator_calls, 1);
    assert_eq!(runtime.metrics().resolutions, 1);

    runtime.resize(bounds(640, 400)).unwrap();
    assert_eq!(calls.get(), 2);
    assert_eq!(runtime.metrics().resolutions, 2);
    assert_eq!(runtime.catalog().image_count(), 1);
}

#[test]
fn mouse_click_activates_once_and_touch_reuses_same_targets() {
    let document = SceneDocument::from_json_str(&market_json()).unwrap();
    let mut runtime = SceneRuntime::new(
        document,
        catalog(),
        "main",
        &scene_params(),
        bounds(640, 360),
    )
    .unwrap();
    let target_rect = runtime.targets()[0].rect;
    let position = center(target_rect);
    assert_eq!(click(&mut runtime, position).as_deref(), Some("a"));
    assert!(
        runtime
            .update(UiInput::default())
            .unwrap()
            .activation
            .is_none()
    );
    // Clicking outside every target activates nothing.
    assert_eq!(click(&mut runtime, (500, 300)), None);

    let touches = [
        Touch {
            id: 9,
            phase: TouchPhase::Started,
            position: Some(center(runtime.targets()[1].rect)),
        },
        Touch {
            id: 9,
            phase: TouchPhase::Ended,
            position: Some(center(runtime.targets()[1].rect)),
        },
    ];
    let output = runtime
        .update(UiInput {
            touches: &touches,
            ..UiInput::default()
        })
        .unwrap();
    let activation = output.activation.unwrap();
    assert_eq!(activation.instance_id, "b");
    assert_eq!(activation.action, "pick_b");
    assert_eq!(activation.component, "card");
}

#[test]
fn keyboard_navigation_and_confirm_activate_focused_target_once() {
    let document = SceneDocument::from_json_str(&market_json()).unwrap();
    let mut runtime = SceneRuntime::new(
        document,
        catalog(),
        "main",
        &scene_params(),
        bounds(640, 360),
    )
    .unwrap();
    let first = runtime.update(UiInput::default()).unwrap();
    assert_eq!(first.focused.as_deref(), Some("a"));
    let right = runtime
        .update(UiInput {
            nav: UiNavInput {
                right: true,
                ..UiNavInput::default()
            },
            ..UiInput::default()
        })
        .unwrap();
    assert_eq!(right.focused.as_deref(), Some("b"));
    assert!(right.activation.is_none());

    let confirm = runtime
        .update(UiInput {
            nav: UiNavInput {
                confirm: true,
                ..UiNavInput::default()
            },
            ..UiInput::default()
        })
        .unwrap();
    assert_eq!(confirm.activation.unwrap().instance_id, "b");
    let repeat = runtime.update(UiInput::default()).unwrap();
    assert!(repeat.activation.is_none());

    // Cancel suppresses confirm in the same frame.
    let cancelled = runtime
        .update(UiInput {
            nav: UiNavInput {
                confirm: true,
                cancel: true,
                ..UiNavInput::default()
            },
            ..UiInput::default()
        })
        .unwrap();
    assert!(cancelled.cancelled);
    assert!(cancelled.activation.is_none());
}

#[test]
fn two_distinct_touch_activations_in_one_frame_are_ambiguous() {
    let document = SceneDocument::from_json_str(&market_json()).unwrap();
    let mut runtime = SceneRuntime::new(
        document,
        catalog(),
        "main",
        &scene_params(),
        bounds(640, 360),
    )
    .unwrap();
    let pos_a = center(runtime.targets()[0].rect);
    let pos_b = center(runtime.targets()[1].rect);
    let started = [
        Touch {
            id: 1,
            phase: TouchPhase::Started,
            position: Some(pos_a),
        },
        Touch {
            id: 2,
            phase: TouchPhase::Started,
            position: Some(pos_b),
        },
    ];
    runtime
        .update(UiInput {
            touches: &started,
            ..UiInput::default()
        })
        .unwrap();
    let ended = [
        Touch {
            id: 1,
            phase: TouchPhase::Ended,
            position: Some(pos_a),
        },
        Touch {
            id: 2,
            phase: TouchPhase::Ended,
            position: Some(pos_b),
        },
    ];
    let output = runtime
        .update(UiInput {
            touches: &ended,
            ..UiInput::default()
        })
        .unwrap();
    assert!(output.activation.is_none());
}

#[test]
fn modal_layer_is_the_only_interactive_layer() {
    let json = r##"{
        "version": 0,
        "components": {
            "button": {
                "root": {"kind":"group","id":"root","children":[
                    {"kind":"rect","id":"bg","size":{"width":{"percent":100},"height":{"percent":100}},"fill":"#223344"}
                ]}
            }
        },
        "scenes": {
            "modal_demo": {
                "layers": [
                    {
                        "id": "base",
                        "root": {"kind":"group","id":"base_root","children":[
                            {"kind":"instance","id":"base_button","component":"button","action":"base_click","placement":{"anchor":"top_left"},"size":{"width":{"px":100},"height":{"px":100}}}
                        ]}
                    },
                    {
                        "id": "modal",
                        "visible": {"param":"show_modal"},
                        "root": {"kind":"group","id":"modal_root","children":[
                            {"kind":"instance","id":"modal_button","component":"button","action":"modal_click","placement":{"anchor":"center"},"size":{"width":{"px":80},"height":{"px":40}}}
                        ]}
                    }
                ]
            }
        }
    }"##;
    let document = SceneDocument::from_json_str(json).unwrap();
    let mut params = BTreeMap::new();
    params.insert("show_modal".to_string(), ParamValue::Bool(false));
    let mut runtime =
        SceneRuntime::new(document, catalog(), "modal_demo", &params, bounds(320, 200)).unwrap();
    assert_eq!(runtime.active_layer(), "base");
    assert_eq!(runtime.targets().len(), 1);
    assert_eq!(runtime.targets()[0].instance_id, "base_button");
    assert_eq!(
        click(&mut runtime, (50, 50)).as_deref(),
        Some("base_button")
    );

    let mut modal_params = BTreeMap::new();
    modal_params.insert("show_modal".to_string(), ParamValue::Bool(true));
    runtime.rebuild("modal_demo", &modal_params).unwrap();
    runtime.update(UiInput::default()).unwrap();
    assert_eq!(runtime.active_layer(), "modal");
    assert_eq!(runtime.targets().len(), 1);
    assert_eq!(runtime.targets()[0].instance_id, "modal_button");
    // The base target is painted underneath but no longer receives input.
    assert_eq!(click(&mut runtime, (50, 50)), None);
    let modal_rect = runtime.targets()[0].rect;
    assert_eq!(
        click(&mut runtime, center(modal_rect)).as_deref(),
        Some("modal_button")
    );
}

#[test]
fn disabled_instance_stays_paintable_but_is_not_activated() {
    let json = r##"{
        "version": 0,
        "components": {
            "button": {
                "root": {"kind":"group","id":"root","children":[
                    {"kind":"rect","id":"bg","size":{"width":{"percent":100},"height":{"percent":100}},"fill":"#223344","fill_states":{"disabled":"#111111"}}
                ]}
            }
        },
        "scenes": {
            "disabled_demo": {
                "layers": [{
                    "id": "base",
                    "root": {"kind":"group","id":"root","children":[
                        {"kind":"instance","id":"off","component":"button","action":"click","placement":{"anchor":"top_left"},"size":{"width":{"px":80},"height":{"px":40}},"params":{"disabled":{"kind":"bool","value":true}}}
                    ]}
                }]
            }
        }
    }"##;
    let document = SceneDocument::from_json_str(json).unwrap();
    let mut runtime = SceneRuntime::new(
        document,
        catalog(),
        "disabled_demo",
        &scene_params(),
        bounds(320, 200),
    )
    .unwrap();
    assert_eq!(runtime.targets().len(), 1);
    assert!(!runtime.targets()[0].enabled);
    let output = runtime.update(UiInput::default()).unwrap();
    assert!(output.focused.is_none());
    assert_eq!(click(&mut runtime, (20, 20)), None);
    let mut framebuffer = Framebuffer::new(320, 200);
    framebuffer.clear(Pixel::BLACK);
    runtime.draw(&mut framebuffer);
    assert_eq!(framebuffer.pixel(10, 10), Some(Pixel::rgb(17, 17, 17)));
}

#[test]
fn visual_states_use_kernel_facts_and_fixed_precedence() {
    let document = SceneDocument::from_json_str(&market_json()).unwrap();
    let mut runtime = SceneRuntime::new(
        document,
        catalog(),
        "main",
        &scene_params(),
        bounds(640, 360),
    )
    .unwrap();
    let mut framebuffer = Framebuffer::new(640, 360);
    let pixel_a = (200, 60);
    let pixel_b = (500, 60);
    let pixel_c = (100, 300);

    // Initial focus lands on the first enabled target: green focus border/fill.
    runtime.update(UiInput::default()).unwrap();
    runtime.draw(&mut framebuffer);
    assert_eq!(
        framebuffer.pixel(pixel_a.0, pixel_a.1),
        Some(Pixel::rgb(0, 255, 0))
    );
    assert_eq!(
        framebuffer.pixel(pixel_b.0, pixel_b.1),
        Some(Pixel::rgb(255, 0, 0))
    );

    // Hover on an unselected target uses the hover color.
    runtime
        .update(pointer_input(pixel_c, false, false))
        .unwrap();
    runtime.draw(&mut framebuffer);
    assert_eq!(
        framebuffer.pixel(pixel_c.0, pixel_c.1),
        Some(Pixel::rgb(0, 0, 255))
    );

    // Pressed during pointer capture wins over hover.
    runtime.update(pointer_input(pixel_c, true, false)).unwrap();
    runtime.draw(&mut framebuffer);
    assert_eq!(
        framebuffer.pixel(pixel_c.0, pixel_c.1),
        Some(Pixel::rgb(255, 255, 0))
    );
    runtime.update(pointer_input(pixel_c, false, true)).unwrap();

    // Selecting c: c keeps focus from the press, so focus wins over selected.
    runtime
        .set_instance_param("c", "selected", ParamValue::Bool(true))
        .unwrap();
    runtime.update(UiInput::default()).unwrap();
    runtime.draw(&mut framebuffer);
    assert_eq!(
        framebuffer.pixel(pixel_c.0, pixel_c.1),
        Some(Pixel::rgb(0, 255, 0))
    );

    // Selected wins over hover on an unfocused card (b was selected initially).
    runtime
        .update(pointer_input(pixel_b, false, false))
        .unwrap();
    runtime.draw(&mut framebuffer);
    assert_eq!(
        framebuffer.pixel(pixel_b.0, pixel_b.1),
        Some(Pixel::rgb(255, 0, 0))
    );

    // An unfocused selected card shows its selected color.
    runtime
        .set_instance_param("a", "selected", ParamValue::Bool(true))
        .unwrap();
    runtime.update(UiInput::default()).unwrap();
    runtime.draw(&mut framebuffer);
    assert_eq!(
        framebuffer.pixel(pixel_a.0, pixel_a.1),
        Some(Pixel::rgb(255, 0, 0))
    );

    // Disabled wins over all other states and removes the target from focus.
    runtime
        .set_instance_param("b", "disabled", ParamValue::Bool(true))
        .unwrap();
    runtime.update(UiInput::default()).unwrap();
    runtime.draw(&mut framebuffer);
    assert_eq!(
        framebuffer.pixel(pixel_b.0, pixel_b.1),
        Some(Pixel::rgb(51, 51, 51))
    );
    let output = runtime.update(UiInput::default()).unwrap();
    assert_ne!(output.focused.as_deref(), Some("b"));
}

#[test]
fn layer_draw_order_follows_z_then_declaration_order() {
    let json = r##"{
        "version": 0,
        "components": {},
        "scenes": {
            "layers": {
                "layers": [{
                    "id": "base",
                    "root": {"kind":"group","id":"root","children":[
                        {"kind":"rect","id":"top","z":5,"placement":{"anchor":"top_left"},"size":{"width":{"px":20},"height":{"px":20}},"fill":"#ff0000"},
                        {"kind":"rect","id":"bottom","z":1,"placement":{"anchor":"top_left"},"size":{"width":{"px":20},"height":{"px":20}},"fill":"#00ff00"},
                        {"kind":"rect","id":"middle","z":3,"placement":{"anchor":"top_left"},"size":{"width":{"px":20},"height":{"px":20}},"fill":"#0000ff"}
                    ]}
                }]
            }
        }
    }"##;
    let document = SceneDocument::from_json_str(json).unwrap();
    let mut runtime = SceneRuntime::new(
        document,
        catalog(),
        "layers",
        &scene_params(),
        bounds(40, 40),
    )
    .unwrap();
    let ids: Vec<_> = runtime
        .layout()
        .nodes
        .iter()
        .map(|node| node.id.as_str())
        .collect();
    assert_eq!(ids, vec!["base/bottom", "base/middle", "base/top"]);
    let mut framebuffer = Framebuffer::new(40, 40);
    runtime.draw(&mut framebuffer);
    assert_eq!(framebuffer.pixel(5, 5), Some(Pixel::rgb(255, 0, 0)));
}

#[test]
fn errors_are_explicit_for_versions_size_params_and_limits() {
    let error = SceneDocument::from_json_str(r##"{"version":1,"scenes":{}}"##).unwrap_err();
    assert!(matches!(
        error,
        SceneError::UnsupportedVersion {
            version: 1,
            supported: 0
        }
    ));

    let oversized = " ".repeat(MAX_SCENE_JSON_BYTES + 1);
    let error = SceneDocument::from_json_str(&oversized).unwrap_err();
    assert!(matches!(error, SceneError::DocumentTooLarge { .. }));

    let error = SceneDocument::from_json_str("{ not json").unwrap_err();
    assert!(matches!(error, SceneError::Parse { .. }));

    let error = SceneDocument::from_json_str(r##"{"version":0,"scenes":{}}"##).unwrap_err();
    assert!(matches!(error, SceneError::InvalidComposition { .. }));

    let error = SceneDocument::from_json_str(&market_json())
        .map(|document| {
            let mut runtime = SceneRuntime::new(
                document,
                catalog(),
                "main",
                &scene_params(),
                bounds(640, 360),
            )
            .unwrap();
            runtime
                .set_instance_param("a", "label", ParamValue::Number(1.0))
                .unwrap_err()
        })
        .unwrap();
    assert!(matches!(error, SceneError::ParamTypeMismatch { .. }));

    let error = SceneDocument::from_json_str(
        r##"{
            "version": 0,
            "components": {},
            "scenes": {"s": {"layers": [{"id":"l","root":{"kind":"group","id":"r","children":[
                {"kind":"rect","id":"x","size":{"width":{"px":0},"height":{"px":10}},"fill":"#ffffff"}
            ]}}]}}
        }"##,
    )
    .ok()
    .map(|document| {
        SceneRuntime::new(document, catalog(), "s", &scene_params(), bounds(100, 100)).unwrap_err()
    })
    .unwrap();
    assert!(matches!(error, SceneError::InvalidSize { .. }));

    let error = SceneDocument::from_json_str(
        r##"{
            "version": 0,
            "components": {},
            "scenes": {"s": {"layers": [{"id":"l","root":{"kind":"group","id":"r","children":[
                {"kind":"rect","id":"x","size":{"width":{"px":10},"height":{"px":10}},"fill":"not-a-color"}
            ]}}]}}
        }"##,
    )
    .unwrap();
    let error =
        SceneRuntime::new(error, catalog(), "s", &scene_params(), bounds(100, 100)).unwrap_err();
    assert!(matches!(error, SceneError::InvalidColor { .. }));
}

#[test]
fn resource_and_composition_errors_are_explicit() {
    // Unknown asset, font and generator.
    for (node, expected) in [
        (
            r##"{"kind":"image","id":"i","size":{"width":{"px":4},"height":{"px":4}},"asset":"missing"}"##,
            SceneError::UnknownAsset {
                asset: "missing".to_string(),
            },
        ),
        (
            r##"{"kind":"text","id":"t","size":{"width":{"px":30},"height":{"px":10}},"text":"hi","font":"missing","color":"#ffffff"}"##,
            SceneError::UnknownFont {
                font: "missing".to_string(),
            },
        ),
        (
            r##"{"kind":"procedural","id":"p","size":{"width":{"px":10},"height":{"px":10}},"generator":"missing","seed":1}"##,
            SceneError::UnknownGenerator {
                generator: "missing".to_string(),
            },
        ),
    ] {
        let json = format!(
            r##"{{"version":0,"components":{{}},"scenes":{{"s":{{"layers":[{{"id":"l","root":{{"kind":"group","id":"r","children":[{node}]}}}}]}}}}}}"##
        );
        let document = SceneDocument::from_json_str(&json).unwrap();
        let error = SceneRuntime::new(document, catalog(), "s", &scene_params(), bounds(100, 100))
            .unwrap_err();
        assert_eq!(error, expected);
    }

    // Unknown component.
    let json = r##"{"version":0,"components":{},"scenes":{"s":{"layers":[{"id":"l","root":{"kind":"group","id":"r","children":[
        {"kind":"instance","id":"i","component":"nope","size":{"width":{"px":10},"height":{"px":10}}}
    ]}}]}}}"##;
    let document = SceneDocument::from_json_str(json).unwrap();
    assert_eq!(
        SceneRuntime::new(document, catalog(), "s", &scene_params(), bounds(100, 100)).unwrap_err(),
        SceneError::UnknownComponent {
            component: "nope".to_string()
        }
    );

    // Duplicate sibling identifier.
    let json = r##"{"version":0,"components":{},"scenes":{"s":{"layers":[{"id":"l","root":{"kind":"group","id":"r","children":[
        {"kind":"rect","id":"same","size":{"width":{"px":4},"height":{"px":4}},"fill":"#ffffff"},
        {"kind":"rect","id":"same","size":{"width":{"px":4},"height":{"px":4}},"fill":"#ffffff"}
    ]}}]}}}"##;
    let document = SceneDocument::from_json_str(json).unwrap();
    assert!(matches!(
        SceneRuntime::new(document, catalog(), "s", &scene_params(), bounds(100, 100)).unwrap_err(),
        SceneError::DuplicateId { .. }
    ));

    // Component cycle.
    let json = r##"{"version":0,"components":{
        "a":{"root":{"kind":"group","id":"root","children":[
            {"kind":"instance","id":"inner","component":"b","size":{"width":{"px":10},"height":{"px":10}}}
        ]}},
        "b":{"root":{"kind":"group","id":"root","children":[
            {"kind":"instance","id":"inner","component":"a","size":{"width":{"px":10},"height":{"px":10}}}
        ]}}
    },"scenes":{"s":{"layers":[{"id":"l","root":{"kind":"group","id":"r","children":[
        {"kind":"instance","id":"outer","component":"a","size":{"width":{"px":10},"height":{"px":10}}}
    ]}}]}}}"##;
    let document = SceneDocument::from_json_str(json).unwrap();
    assert!(matches!(
        SceneRuntime::new(document, catalog(), "s", &scene_params(), bounds(100, 100)).unwrap_err(),
        SceneError::ComponentCycle { .. }
    ));

    // Component root must be a group.
    let json = r##"{"version":0,"components":{
        "bad":{"root":{"kind":"rect","id":"root","size":{"width":{"px":10},"height":{"px":10}},"fill":"#ffffff"}}
    },"scenes":{"s":{"layers":[{"id":"l","root":{"kind":"group","id":"r","children":[
        {"kind":"instance","id":"outer","component":"bad","size":{"width":{"px":10},"height":{"px":10}}}
    ]}}]}}}"##;
    let document = SceneDocument::from_json_str(json).unwrap();
    assert_eq!(
        SceneRuntime::new(document, catalog(), "s", &scene_params(), bounds(100, 100)).unwrap_err(),
        SceneError::ComponentRootNotGroup {
            component: "bad".to_string()
        }
    );

    // A missing parameter is detected through the instance parameter map.
    let mut document_value: serde_json::Value = serde_json::from_str(&market_json()).unwrap();
    document_value["scenes"]["main"]["layers"][0]["root"]["children"][0]["params"]
        .as_object_mut()
        .unwrap()
        .remove("label");
    let document = SceneDocument::from_json_str(&document_value.to_string()).unwrap();
    assert!(matches!(
        SceneRuntime::new(document, catalog(), "main", &scene_params(), bounds(100, 100))
            .unwrap_err(),
        SceneError::MissingParam { param, .. } if param == "label"
    ));

    // Unknown instance parameter.
    let mut document_value: serde_json::Value = serde_json::from_str(&market_json()).unwrap();
    document_value["scenes"]["main"]["layers"][0]["root"]["children"][0]["params"]
        .as_object_mut()
        .unwrap()
        .insert(
            "mystery".to_string(),
            serde_json::json!({"kind":"bool","value":true}),
        );
    let document = SceneDocument::from_json_str(&document_value.to_string()).unwrap();
    assert!(matches!(
        SceneRuntime::new(document, catalog(), "main", &scene_params(), bounds(100, 100))
            .unwrap_err(),
        SceneError::UnknownParam { param, .. } if param == "mystery"
    ));

    // Invalid procedural seed.
    let json = r##"{"version":0,"components":{},"scenes":{"s":{"layers":[{"id":"l","root":{"kind":"group","id":"r","children":[
        {"kind":"procedural","id":"p","size":{"width":{"px":8},"height":{"px":8}},"generator":"gen","seed":-1}
    ]}}]}}}"##;
    let document = SceneDocument::from_json_str(json).unwrap();
    assert!(matches!(
        SceneRuntime::new(document, catalog(), "s", &scene_params(), bounds(100, 100)).unwrap_err(),
        SceneError::InvalidSeed { .. }
    ));

    // Unknown region beyond image bounds.
    let json = r##"{"version":0,"components":{},"scenes":{"s":{"layers":[{"id":"l","root":{"kind":"group","id":"r","children":[
            {"kind":"image","id":"i","size":{"width":{"px":8},"height":{"px":8}},"asset":"atlas","region":{"x":12,"y":0,"width":8,"height":8}}
        ]}}]}}}"##;
    let document = SceneDocument::from_json_str(json).unwrap();
    assert!(matches!(
        SceneRuntime::new(document, catalog(), "s", &scene_params(), bounds(100, 100)).unwrap_err(),
        SceneError::InvalidRegion { .. }
    ));

    // Duplicate resource registration.
    let mut registered = catalog();
    let image = Image::from_rgba8(1, 1, vec![0, 0, 0, 255]).unwrap();
    assert_eq!(
        registered.register_image("atlas", image).unwrap_err(),
        SceneError::DuplicateResource {
            name: "atlas".to_string()
        }
    );
    // Unknown scene.
    let document = SceneDocument::from_json_str(&market_json()).unwrap();
    assert_eq!(
        SceneRuntime::new(
            document,
            registered,
            "nope",
            &scene_params(),
            bounds(100, 100)
        )
        .unwrap_err(),
        SceneError::UnknownScene {
            scene: "nope".to_string()
        }
    );
}

#[test]
fn overlapping_interactive_targets_are_rejected() {
    let json = r##"{
        "version": 0,
        "components": {"b":{"root":{"kind":"group","id":"r","children":[]}}},
        "scenes": {"s":{"layers":[{"id":"l","root":{"kind":"group","id":"root","children":[
            {"kind":"instance","id":"one","component":"b","action":"x","placement":{"anchor":"top_left"},"size":{"width":{"px":40},"height":{"px":40}}},
            {"kind":"instance","id":"two","component":"b","action":"x","placement":{"anchor":"top_left","x":20},"size":{"width":{"px":40},"height":{"px":40}}}
        ]}}]}}
    }"##;
    let document = SceneDocument::from_json_str(json).unwrap();
    let error =
        SceneRuntime::new(document, catalog(), "s", &scene_params(), bounds(100, 100)).unwrap_err();
    assert_eq!(
        error,
        SceneError::OverlappingTargets {
            first: "one".to_string(),
            second: "two".to_string()
        }
    );
}

#[test]
fn depth_and_node_count_limits_are_enforced() {
    let mut node = r##"{"kind":"rect","id":"leaf","size":{"width":{"px":2},"height":{"px":2}},"fill":"#ffffff"}"##.to_string();
    for depth in 0..MAX_SCENE_DEPTH + 2 {
        node = format!(
            r##"{{"kind":"group","id":"g{depth}","size":{{"width":{{"percent":100}},"height":{{"percent":100}}}},"children":[{node}]}}"##
        );
    }
    let json = format!(
        r##"{{"version":0,"components":{{}},"scenes":{{"s":{{"layers":[{{"id":"l","root":{{"kind":"group","id":"r","children":[{node}]}}}}]}}}}}}"##
    );
    let document = SceneDocument::from_json_str(&json).unwrap();
    assert!(matches!(
        SceneRuntime::new(document, catalog(), "s", &scene_params(), bounds(100, 100)).unwrap_err(),
        SceneError::TooDeep { .. }
    ));

    let children = (0..MAX_SCENE_NODES + 2)
        .map(|index| {
            format!(
                r##"{{"kind":"rect","id":"r{index}","size":{{"width":{{"px":1}},"height":{{"px":1}}}},"fill":"#ffffff"}}"##
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let json = format!(
        r##"{{"version":0,"components":{{}},"scenes":{{"s":{{"layers":[{{"id":"l","root":{{"kind":"group","id":"r","children":[{children}]}}}}]}}}}}}"##
    );
    let document = SceneDocument::from_json_str(&json).unwrap();
    assert!(matches!(
        SceneRuntime::new(document, catalog(), "s", &scene_params(), bounds(100, 100)).unwrap_err(),
        SceneError::TooManyNodes { .. }
    ));
}

#[test]
fn synchronize_input_exposes_platform_focus_lifecycle() {
    let document = SceneDocument::from_json_str(&market_json()).unwrap();
    let mut runtime = SceneRuntime::new(
        document,
        catalog(),
        "main",
        &scene_params(),
        bounds(640, 360),
    )
    .unwrap();
    let mut input = gotoo_pixel_engine::Input::default();
    assert!(runtime.synchronize_input(&input));
    input.set_window_focused(false);
    assert!(!runtime.synchronize_input(&input));
    input.set_window_focused(true);
    // Gain still requires one neutral semantic snapshot to be consumed.
    assert!(!runtime.synchronize_input(&input));
    runtime.update(UiInput::default()).unwrap();
    assert!(runtime.synchronize_input(&input));
}

fn button_scene_json() -> String {
    r##"{
        "version": 0,
        "components": {
            "button": {
                "root": {"kind":"group","id":"root","children":[
                    {"kind":"rect","id":"bg","size":{"width":{"percent":100},"height":{"percent":100}},"fill":"#223344"}
                ]}
            }
        },
        "scenes": {
            "a": {"layers": [{"id":"base","root":{"kind":"group","id":"root","children":[
                {"kind":"instance","id":"button","component":"button","action":"action_a",
                 "placement":{"anchor":"top_left"},"size":{"width":{"px":100},"height":{"px":100}}}
            ]}}]},
            "b": {"layers": [{"id":"base","root":{"kind":"group","id":"root","children":[
                {"kind":"instance","id":"button","component":"button","action":"action_b",
                 "placement":{"anchor":"top_left"},"size":{"width":{"px":100},"height":{"px":100}}}
            ]}}]}
        }
    }"##
    .to_string()
}

fn modal_transition_json() -> String {
    r##"{
        "version": 0,
        "components": {
            "button": {
                "root": {"kind":"group","id":"root","children":[
                    {"kind":"rect","id":"bg","size":{"width":{"percent":100},"height":{"percent":100}},"fill":"#223344"}
                ]}
            }
        },
        "scenes": {
            "modal_demo": {
                "layers": [
                    {"id":"base","root":{"kind":"group","id":"base_root","children":[
                        {"kind":"instance","id":"base_button","component":"button","action":"base_click",
                         "placement":{"anchor":"top_left"},"size":{"width":{"px":100},"height":{"px":100}}}
                    ]}},
                    {"id":"modal","visible":{"param":"show_modal"},
                     "root":{"kind":"group","id":"modal_root","children":[
                        {"kind":"instance","id":"modal_button","component":"button","action":"modal_click",
                         "placement":{"anchor":"top_left"},"size":{"width":{"px":100},"height":{"px":100}}}
                    ]}}
                ]
            }
        }
    }"##
    .to_string()
}

fn hidden_and_visible_instance_json() -> String {
    r##"{
        "version": 0,
        "components": {
            "card": {
                "root": {"kind":"group","id":"root","children":[
                    {"kind":"rect","id":"bg","size":{"width":{"percent":100},"height":{"percent":100}},"fill":"#223344"},
                    {"kind":"text","id":"label","size":{"width":{"percent":100},"height":{"px":12}},
                     "text":{"param":"label"},"font":"ui","px":12.0,"color":"#ffffff"}
                ]}
            }
        },
        "scenes": {
            "s": {
                "layers": [
                    {"id":"base",
                     "root":{"kind":"group","id":"base_root","children":[
                        {"kind":"instance","id":"visible_card","component":"card","action":"pick",
                         "placement":{"anchor":"top_left","y":60},"size":{"width":{"px":100},"height":{"px":40}},
                         "params":{"label":{"kind":"text","value":"Visible"}}}
                    ]}},
                    {"id":"hidden","visible":{"param":"show_hidden"},
                     "root":{"kind":"group","id":"hidden_root","children":[
                        {"kind":"instance","id":"hidden_card","component":"card",
                         "placement":{"anchor":"top_left"},"size":{"width":{"px":100},"height":{"px":40}},
                         "params":{"label":{"kind":"text","value":"Hidden"}}}
                    ]}}
                ]
            },
            "homonyms": {
                "layers": [
                    {"id":"hidden","visible":{"param":"show_hidden"},
                     "root":{"kind":"group","id":"hidden_root","children":[
                        {"kind":"instance","id":"card","component":"card",
                         "placement":{"anchor":"top_left"},"size":{"width":{"px":100},"height":{"px":40}},
                         "params":{"label":{"kind":"text","value":"Hidden"}}}
                    ]}},
                    {"id":"base",
                     "root":{"kind":"group","id":"base_root","children":[
                        {"kind":"instance","id":"card","component":"card","action":"pick",
                         "placement":{"anchor":"top_left","y":60},"size":{"width":{"px":100},"height":{"px":40}},
                         "params":{"label":{"kind":"text","value":"Visible"}}}
                    ]}}
                ]
            }
        }
    }"##
    .to_string()
}

fn instance_label(runtime: &SceneRuntime, scene: &str, layer_id: &str, instance: &str) -> String {
    let scene = &runtime.document().scenes[scene];
    let layer = scene
        .layers
        .iter()
        .find(|layer| layer.id == layer_id)
        .expect("layer exists");
    fn find(
        runtime_node: &gotoo_pixel_engine::scene_composer::NodeDef,
        instance: &str,
    ) -> Option<String> {
        use gotoo_pixel_engine::scene_composer::NodeKind;
        match &runtime_node.kind {
            NodeKind::Instance { params, .. } if runtime_node.id == instance => {
                match params.get("label") {
                    Some(ParamValue::Text(value)) => Some(value.clone()),
                    Some(other) => Some(format!("{other:?}")),
                    None => Some("<none>".to_string()),
                }
            }
            NodeKind::Group { children } => children.iter().find_map(|child| find(child, instance)),
            _ => None,
        }
    }
    find(&layer.root, instance).expect("instance exists")
}

#[test]
fn scene_rebuild_neutralizes_mouse_capture_and_separates_ui_identities() {
    let document = SceneDocument::from_json_str(&button_scene_json()).unwrap();
    let mut runtime =
        SceneRuntime::new(document, catalog(), "a", &BTreeMap::new(), bounds(320, 200)).unwrap();
    let old_ui = runtime.targets()[0].ui_id;
    runtime
        .update(pointer_input((50, 50), true, false))
        .unwrap();

    runtime.rebuild("b", &BTreeMap::new()).unwrap();
    let new_ui = runtime.targets()[0].ui_id;
    assert_ne!(old_ui, new_ui);

    let release = runtime
        .update(pointer_input((50, 50), false, true))
        .unwrap();
    assert!(
        release.activation.is_none(),
        "old press must not activate the rebuilt scene"
    );

    // Consume the neutral snapshot required after suspension.
    assert!(
        runtime
            .update(UiInput::default())
            .unwrap()
            .activation
            .is_none()
    );

    let fresh_press = runtime
        .update(pointer_input((50, 50), true, false))
        .unwrap();
    assert!(fresh_press.activation.is_none());
    let fresh_release = runtime
        .update(pointer_input((50, 50), false, true))
        .unwrap();
    let activation = fresh_release.activation.expect("fresh click activates");
    assert_eq!(activation.instance_id, "button");
    assert_eq!(activation.action, "action_b");
    assert!(
        runtime
            .update(pointer_input((50, 50), false, true))
            .unwrap()
            .activation
            .is_none()
    );
}

#[test]
fn scene_rebuild_neutralizes_touch_capture() {
    let document = SceneDocument::from_json_str(&button_scene_json()).unwrap();
    let mut runtime =
        SceneRuntime::new(document, catalog(), "a", &BTreeMap::new(), bounds(320, 200)).unwrap();
    let started = [Touch {
        id: 7,
        phase: TouchPhase::Started,
        position: Some((50, 50)),
    }];
    runtime
        .update(UiInput {
            touches: &started,
            ..UiInput::default()
        })
        .unwrap();

    runtime.rebuild("b", &BTreeMap::new()).unwrap();

    let ended = [Touch {
        id: 7,
        phase: TouchPhase::Ended,
        position: Some((50, 50)),
    }];
    let stale_end = runtime
        .update(UiInput {
            touches: &ended,
            ..UiInput::default()
        })
        .unwrap();
    assert!(
        stale_end.activation.is_none(),
        "old touch must not activate the rebuilt scene"
    );

    runtime.update(UiInput::default()).unwrap();

    let fresh_started = [Touch {
        id: 8,
        phase: TouchPhase::Started,
        position: Some((50, 50)),
    }];
    runtime
        .update(UiInput {
            touches: &fresh_started,
            ..UiInput::default()
        })
        .unwrap();
    let fresh_ended = [Touch {
        id: 8,
        phase: TouchPhase::Ended,
        position: Some((50, 50)),
    }];
    let activation = runtime
        .update(UiInput {
            touches: &fresh_ended,
            ..UiInput::default()
        })
        .unwrap()
        .activation
        .expect("fresh touch activates");
    assert_eq!(activation.instance_id, "button");
    assert_eq!(activation.action, "action_b");
}

#[test]
fn active_layer_transition_suspends_confirm_and_repairs_focus() {
    let document = SceneDocument::from_json_str(&modal_transition_json()).unwrap();
    let base_params = BTreeMap::from([("show_modal".to_string(), ParamValue::Bool(false))]);
    let modal_params = BTreeMap::from([("show_modal".to_string(), ParamValue::Bool(true))]);
    let mut runtime = SceneRuntime::new(
        document,
        catalog(),
        "modal_demo",
        &base_params,
        bounds(320, 200),
    )
    .unwrap();
    let first = runtime.update(UiInput::default()).unwrap();
    assert_eq!(first.focused.as_deref(), Some("base_button"));
    let base_ui = runtime.targets()[0].ui_id;

    runtime.rebuild("modal_demo", &modal_params).unwrap();
    assert_eq!(runtime.active_layer(), "modal");
    let modal_ui = runtime.targets()[0].ui_id;
    assert_ne!(base_ui, modal_ui);

    let confirm_during = runtime
        .update(UiInput {
            nav: UiNavInput {
                confirm: true,
                ..UiNavInput::default()
            },
            ..UiInput::default()
        })
        .unwrap();
    assert!(
        confirm_during.activation.is_none(),
        "confirm during layer transition must not activate"
    );
    assert_eq!(confirm_during.focused.as_deref(), Some("modal_button"));

    runtime.update(UiInput::default()).unwrap();
    let confirm_after = runtime
        .update(UiInput {
            nav: UiNavInput {
                confirm: true,
                ..UiNavInput::default()
            },
            ..UiInput::default()
        })
        .unwrap();
    assert_eq!(
        confirm_after.activation.unwrap().action,
        "modal_click".to_string()
    );

    runtime.rebuild("modal_demo", &base_params).unwrap();
    assert_eq!(runtime.active_layer(), "base");
    let confirm_during_close = runtime
        .update(UiInput {
            nav: UiNavInput {
                confirm: true,
                ..UiNavInput::default()
            },
            ..UiInput::default()
        })
        .unwrap();
    assert!(confirm_during_close.activation.is_none());
    runtime.update(UiInput::default()).unwrap();
    let confirm_after_close = runtime
        .update(UiInput {
            nav: UiNavInput {
                confirm: true,
                ..UiNavInput::default()
            },
            ..UiInput::default()
        })
        .unwrap();
    assert_eq!(
        confirm_after_close.activation.unwrap().action,
        "base_click".to_string()
    );
}

#[test]
fn failed_rebuild_and_resize_preserve_scene_and_interaction() {
    let document = SceneDocument::from_json_str(&market_json()).unwrap();
    let mut runtime = SceneRuntime::new(
        document,
        catalog(),
        "main",
        &scene_params(),
        bounds(640, 360),
    )
    .unwrap();
    let layout_before = runtime.layout().clone();
    let resolutions_before = runtime.metrics().resolutions;

    let error = runtime.rebuild("missing", &scene_params()).unwrap_err();
    assert_eq!(
        error,
        SceneError::UnknownScene {
            scene: "missing".to_string()
        }
    );
    assert_eq!(runtime.scene_name(), "main");
    assert_eq!(runtime.layout(), &layout_before);
    assert_eq!(runtime.metrics().resolutions, resolutions_before);

    let pos_a = center(runtime.targets()[0].rect);
    assert_eq!(click(&mut runtime, pos_a).as_deref(), Some("a"));

    let error = runtime
        .resize(Size {
            width: 0,
            height: 0,
        })
        .unwrap_err();
    assert!(matches!(error, SceneError::InvalidSize { .. }));
    assert_eq!(runtime.layout(), &layout_before);
    assert_eq!(runtime.metrics().resolutions, resolutions_before);

    let pos_b = center(runtime.targets()[1].rect);
    assert_eq!(click(&mut runtime, pos_b).as_deref(), Some("b"));
}

#[test]
fn resize_and_visible_instance_update_preserve_local_interaction() {
    let document = SceneDocument::from_json_str(&market_json()).unwrap();
    let mut runtime = SceneRuntime::new(
        document,
        catalog(),
        "main",
        &scene_params(),
        bounds(640, 360),
    )
    .unwrap();
    let old_c = center(runtime.targets()[2].rect);
    runtime.update(pointer_input(old_c, true, false)).unwrap();
    runtime.resize(bounds(1280, 720)).unwrap();
    let new_c = center(runtime.targets()[2].rect);
    let release = runtime.update(pointer_input(new_c, false, true)).unwrap();
    assert_eq!(release.activation.unwrap().action, "pick_c");

    let pos_a = center(runtime.targets()[0].rect);
    runtime.update(pointer_input(pos_a, true, false)).unwrap();
    runtime
        .set_instance_param("a", "selected", ParamValue::Bool(true))
        .unwrap();
    let release_a = runtime.update(pointer_input(pos_a, false, true)).unwrap();
    assert_eq!(release_a.activation.unwrap().action, "pick_a");
}

#[test]
fn hidden_instance_parameter_updates_are_refused_atomically() {
    let document = SceneDocument::from_json_str(&hidden_and_visible_instance_json()).unwrap();
    let params = BTreeMap::from([("show_hidden".to_string(), ParamValue::Bool(false))]);
    let mut runtime =
        SceneRuntime::new(document, catalog(), "s", &params, bounds(320, 200)).unwrap();
    let document_before = runtime.document().clone();
    let layout_before = runtime.layout().clone();
    let metrics_before = runtime.metrics();

    assert_eq!(
        runtime
            .set_instance_param("hidden_card", "collect", ParamValue::Bool(true))
            .unwrap_err(),
        SceneError::UnknownInstance {
            instance: "hidden_card".to_string()
        }
    );
    assert!(
        runtime
            .set_instance_param("hidden_card", "label", ParamValue::Number(3.0))
            .is_err()
    );
    assert_eq!(runtime.document(), &document_before);
    assert_eq!(runtime.layout(), &layout_before);
    assert_eq!(runtime.metrics(), metrics_before);

    let show_hidden = BTreeMap::from([("show_hidden".to_string(), ParamValue::Bool(true))]);
    runtime.rebuild("s", &show_hidden).unwrap();
    assert_eq!(runtime.active_layer(), "hidden");
    assert_eq!(
        instance_label(&runtime, "s", "hidden", "hidden_card"),
        "Hidden"
    );
    runtime
        .set_instance_param(
            "hidden_card",
            "label",
            ParamValue::Text("Shown".to_string()),
        )
        .unwrap();
    assert_eq!(
        instance_label(&runtime, "s", "hidden", "hidden_card"),
        "Shown"
    );
}

#[test]
fn visible_instance_update_does_not_mutate_hidden_homonym() {
    let document = SceneDocument::from_json_str(&hidden_and_visible_instance_json()).unwrap();
    let params = BTreeMap::from([("show_hidden".to_string(), ParamValue::Bool(false))]);
    let mut runtime =
        SceneRuntime::new(document, catalog(), "homonyms", &params, bounds(320, 200)).unwrap();
    runtime
        .set_instance_param("card", "label", ParamValue::Text("Changed".to_string()))
        .unwrap();
    assert_eq!(
        instance_label(&runtime, "homonyms", "hidden", "card"),
        "Hidden"
    );
    assert_eq!(
        instance_label(&runtime, "homonyms", "base", "card"),
        "Changed"
    );
}

#[test]
fn visible_instance_invalid_parameter_updates_rollback_exactly() {
    let document = SceneDocument::from_json_str(&market_json()).unwrap();
    let mut runtime = SceneRuntime::new(
        document,
        catalog(),
        "main",
        &scene_params(),
        bounds(640, 360),
    )
    .unwrap();
    let document_before = runtime.document().clone();
    let layout_before = runtime.layout().clone();
    let metrics_before = runtime.metrics();

    let error = runtime
        .set_instance_param("a", "label", ParamValue::Number(3.0))
        .unwrap_err();
    assert!(matches!(error, SceneError::ParamTypeMismatch { .. }));
    let error = runtime
        .set_instance_param("a", "unknown", ParamValue::Bool(true))
        .unwrap_err();
    assert!(matches!(error, SceneError::UnknownParam { .. }));
    assert_eq!(runtime.document(), &document_before);
    assert_eq!(runtime.layout(), &layout_before);
    assert_eq!(runtime.metrics(), metrics_before);

    let pos_a = center(runtime.targets()[0].rect);
    assert_eq!(click(&mut runtime, pos_a).as_deref(), Some("a"));

    runtime
        .set_instance_param("a", "selected", ParamValue::Bool(true))
        .unwrap();
    assert_eq!(
        runtime.metrics().resolutions,
        metrics_before.resolutions + 1
    );
    assert!(runtime.targets()[0].selected);
    assert_eq!(click(&mut runtime, pos_a).as_deref(), Some("a"));
}

#[test]
fn duplicate_layer_ids_are_rejected_including_invisible_layers() {
    let json = r##"{
        "version": 0,
        "components": {},
        "scenes": {"s": {"layers": [
            {"id": "base", "root": {"kind": "group", "id": "r2", "children": []}},
            {"id": "base", "visible": false, "root": {"kind": "group", "id": "r1", "children": []}}
        ]}}
    }"##;
    let error = SceneDocument::from_json_str(json).unwrap_err();
    assert_eq!(
        error,
        SceneError::DuplicateId {
            id: "base".to_string()
        }
    );

    // Deserialization bypasses SceneDocument::validate; resolution must still reject.
    let document: SceneDocument = serde_json::from_str(json).unwrap();
    let error = SceneRuntime::new(document, catalog(), "s", &BTreeMap::new(), bounds(100, 100))
        .unwrap_err();
    assert_eq!(
        error,
        SceneError::DuplicateId {
            id: "base".to_string()
        }
    );
}

#[test]
fn component_with_nested_instance_reuse_reports_duplicate_id() {
    let json = r##"{
        "version": 0,
        "components": {
            "leaf": {"root": {"kind": "group", "id": "lr", "children": [
                {"kind": "rect", "id": "bg", "size": {"width": {"percent": 100}, "height": {"percent": 100}}, "fill": "#223344"}
            ]}},
            "card": {"root": {"kind": "group", "id": "cr", "children": [
                {"kind": "instance", "id": "inner", "component": "leaf", "size": {"width": {"px": 20}, "height": {"px": 20}}}
            ]}}
        },
        "scenes": {"s": {"layers": [{"id": "base", "root": {"kind": "group", "id": "br", "children": [
            {"kind": "instance", "id": "one", "component": "card", "size": {"width": {"px": 50}, "height": {"px": 50}}},
            {"kind": "instance", "id": "two", "component": "card", "placement": {"x": 60}, "size": {"width": {"px": 50}, "height": {"px": 50}}}
        ]}}]}}
    }"##;
    let document = SceneDocument::from_json_str(json).unwrap();
    let error = SceneRuntime::new(document, catalog(), "s", &BTreeMap::new(), bounds(200, 200))
        .unwrap_err();
    assert_eq!(
        error,
        SceneError::DuplicateId {
            id: "inner".to_string()
        }
    );
}

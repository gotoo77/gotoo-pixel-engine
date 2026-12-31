//! Headless capture/verification helper for the GSC P00 demonstrators.
//!
//! Renders the real Market and Island scenes through the same GPE framebuffer
//! and GSC runtime as the live examples and writes PNG screenshots.
//!
//! Usage: cargo run --example gpe_scene_composer_capture --features outline-fonts

#[path = "scene_composer/support.rs"]
mod support;

use std::error::Error;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use gotoo_pixel_engine::scene_composer::{ParamValue, SceneOutput, SceneRuntime};
use gotoo_pixel_engine::ui::resolved::{UiInput, UiNavInput, UiPointerInput};
use gotoo_pixel_engine::{Framebuffer, Pixel, Size};
use support::{
    DEFAULT_SEED, HEIGHT, WIDTH, build_catalog, draw_hud, island_params, load_document,
    market_params,
};

fn write_png(path: &Path, framebuffer: &Framebuffer) -> Result<(), Box<dyn Error>> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = File::create(path)?;
    let mut encoder = png::Encoder::new(
        BufWriter::new(file),
        framebuffer.width(),
        framebuffer.height(),
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(framebuffer.as_rgba8())?;
    Ok(())
}

fn render_frame(
    runtime: &mut SceneRuntime,
    framebuffer: &mut Framebuffer,
    hud_scene: &str,
    hud_event: &str,
) -> SceneOutput {
    framebuffer.clear(Pixel::rgb(8, 13, 19));
    let output = runtime
        .update(UiInput::default())
        .expect("demo scene interaction is valid");
    runtime.draw(framebuffer);
    draw_hud(
        framebuffer,
        hud_scene,
        output.focused.as_deref(),
        output.hovered.as_deref(),
        hud_event,
    );
    output
}

fn main() -> Result<(), Box<dyn Error>> {
    let out_dir: PathBuf = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("docs/scene_composer"));
    let document = load_document()?;
    let catalog = build_catalog()?;
    let bounds = Size {
        width: WIDTH,
        height: HEIGHT,
    };
    let mut runtime =
        SceneRuntime::new(document, catalog, "market", &market_params(false), bounds)?;
    let mut framebuffer = Framebuffer::new(WIDTH, HEIGHT);

    let market = render_frame(&mut runtime, &mut framebuffer, "MARKET", "ready");
    println!(
        "market: layer={} focused={:?} targets={}",
        market.active_layer,
        market.focused,
        runtime.targets().len()
    );
    write_png(&out_dir.join("market-default.png"), &framebuffer)?;

    // Simulate a real pointer click on the first card through the shared kernel.
    let first = runtime.targets()[0].rect;
    let position = (
        first.x + (first.width / 2) as i32,
        first.y + (first.height / 2) as i32,
    );
    runtime
        .update(UiInput {
            pointer: UiPointerInput {
                position: Some(position),
                pressed: true,
                released: false,
            },
            ..UiInput::default()
        })
        .expect("pointer press");
    let clicked = runtime
        .update(UiInput {
            pointer: UiPointerInput {
                position: Some(position),
                pressed: false,
                released: true,
            },
            ..UiInput::default()
        })
        .expect("pointer release");
    let activated = clicked
        .activation
        .as_ref()
        .map(|activation| activation.instance_id.clone());
    println!("market click at {position:?} -> activation={activated:?}");
    for id in ["card_crate", "card_lens", "card_coil"] {
        runtime.set_instance_param(id, "selected", ParamValue::Bool(id == "card_coil"))?;
    }
    let selected = render_frame(
        &mut runtime,
        &mut framebuffer,
        "MARKET",
        "card_coil -> select_goods",
    );
    println!("market selected focused={:?}", selected.focused);
    write_png(&out_dir.join("market-alt-selected.png"), &framebuffer)?;

    // Hover the middle card to show the hover state.
    let middle = runtime.targets()[1].rect;
    let hover_position = (
        middle.x + (middle.width / 2) as i32,
        middle.y + (middle.height / 2) as i32,
    );
    let hovered = runtime
        .update(UiInput {
            pointer: UiPointerInput {
                position: Some(hover_position),
                pressed: false,
                released: false,
            },
            ..UiInput::default()
        })
        .expect("pointer hover");
    println!("market hover -> {:?}", hovered.hovered);
    runtime.draw(&mut framebuffer);
    draw_hud(
        &mut framebuffer,
        "MARKET",
        hovered.focused.as_deref(),
        hovered.hovered.as_deref(),
        "hover state",
    );
    write_png(&out_dir.join("market-hover.png"), &framebuffer)?;

    // Disabled state of the third card.
    runtime.set_instance_param("card_coil", "disabled", ParamValue::Bool(true))?;
    render_frame(
        &mut runtime,
        &mut framebuffer,
        "MARKET",
        "card_coil disabled",
    );
    write_png(&out_dir.join("market-disabled.png"), &framebuffer)?;

    // Modal layer: only its target remains interactive.
    runtime.rebuild("market", &market_params(true))?;
    let modal = render_frame(
        &mut runtime,
        &mut framebuffer,
        "MARKET",
        "modal layer active",
    );
    println!(
        "market modal: layer={} focused={:?} targets={}",
        modal.active_layer,
        modal.focused,
        runtime.targets().len()
    );
    write_png(&out_dir.join("market-modal.png"), &framebuffer)?;

    // Island: two seeds, deterministic replay.
    runtime.rebuild("island", &island_params(DEFAULT_SEED))?;
    render_frame(&mut runtime, &mut framebuffer, "ISLAND", "seed 4242");
    write_png(&out_dir.join("island-seed-4242.png"), &framebuffer)?;
    let seed_4242_pixels = framebuffer.as_rgba8().to_vec();

    runtime.rebuild("island", &island_params(DEFAULT_SEED))?;
    render_frame(&mut runtime, &mut framebuffer, "ISLAND", "seed 4242");
    let replay_equal = framebuffer.as_rgba8() == seed_4242_pixels.as_slice();
    println!("island seed {DEFAULT_SEED} replay identical={replay_equal}");

    runtime.rebuild("island", &island_params(DEFAULT_SEED + 1))?;
    render_frame(&mut runtime, &mut framebuffer, "ISLAND", "seed 4243");
    let different_seed_differs = framebuffer.as_rgba8() != seed_4242_pixels.as_slice();
    println!(
        "island seed {} differs from {DEFAULT_SEED}={different_seed_differs}",
        DEFAULT_SEED + 1
    );
    write_png(&out_dir.join("island-seed-4243.png"), &framebuffer)?;

    // Keyboard navigation on the market scene: Right moves focus to the second card.
    runtime.rebuild("market", &market_params(false))?;
    runtime.update(UiInput::default())?;
    let navigated = runtime.update(UiInput {
        nav: UiNavInput {
            right: true,
            ..UiNavInput::default()
        },
        ..UiInput::default()
    })?;
    println!("market keyboard right -> focused={:?}", navigated.focused);

    println!("wrote captures to {}", out_dir.display());
    Ok(())
}

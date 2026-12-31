//! Measures GSC resolution/draw cost against the same primitives drawn directly
//! through GPE's framebuffer, at 720p, 1080p and 1440p.
//!
//! Both paths draw the exact same scene; the example asserts byte-identical
//! framebuffer output before reporting timings. Timings are CPU measurements
//! from this machine, not a promised frame rate.
//!
//! Usage:
//!   cargo run --release --example gpe_scene_composer_cost

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use gotoo_pixel_engine::scene_composer::{ResourceCatalog, SceneDocument, SceneRuntime};
use gotoo_pixel_engine::{
    Font, Framebuffer, Image, ImageFilter, ImageFit, ImageRegion, Pixel, Size, TextRenderer,
};

const ATLAS_PNG: &[u8] = include_bytes!("scene_composer/assets/goods_icons.png");
const SCENE_JSON: &str = r##"{
    "version": 0,
    "components": {},
    "scenes": {
        "cost": {
            "layers": [
                {
                    "id": "layer",
                    "root": {
                        "kind": "group", "id": "root",
                        "children": [
                            {
                                "kind": "rect", "id": "background",
                                "placement": {"anchor": "top_left"},
                                "size": {"width": {"percent": 100}, "height": {"percent": 100}},
                                "fill": "#0b1017"
                            },
                            {
                                "kind": "rect", "id": "panel",
                                "placement": {"anchor": "center"},
                                "size": {"width": {"px": 420}, "height": {"px": 180}},
                                "fill": "#17222e", "stroke": "#78ebff", "border_width": 2
                            },
                            {
                                "kind": "image", "id": "icon",
                                "placement": {"anchor": "top_left", "x": 40, "y": 40},
                                "size": {"width": {"px": 64}, "height": {"px": 64}},
                                "asset": "atlas",
                                "region": {"x": 0, "y": 0, "width": 16, "height": 16},
                                "fit": "contain", "filter": "nearest"
                            },
                            {
                                "kind": "text", "id": "label",
                                "placement": {"anchor": "top_left", "x": 40, "y": 120},
                                "size": {"width": {"px": 360}, "height": {"px": 24}},
                                "text": "GSC cost probe",
                                "font": "ui", "px": 16.0, "color": "#f0f4f8"
                            }
                        ]
                    }
                }
            ]
        }
    }
}"##;

fn build_catalog(image: &Image) -> ResourceCatalog {
    let mut catalog = ResourceCatalog::new();
    catalog
        .register_image("atlas", image.clone())
        .expect("atlas registration");
    catalog
        .register_bitmap_font("ui", Font::Pixel5x7, 2)
        .expect("font registration");
    catalog
}

fn draw_direct(framebuffer: &mut Framebuffer, image: &Image) {
    let width = framebuffer.width();
    let height = framebuffer.height();
    framebuffer.fill_rect(0, 0, width, height, Pixel::rgb(0x0b, 0x10, 0x17));
    let panel_x = ((i64::from(width) - 420) / 2) as i32;
    let panel_y = ((i64::from(height) - 180) / 2) as i32;
    framebuffer.fill_rect(panel_x, panel_y, 420, 180, Pixel::rgb(0x17, 0x22, 0x2e));
    for inset in 0..2 {
        framebuffer.draw_rect(
            panel_x + inset,
            panel_y + inset,
            420 - inset as u32 * 2,
            180 - inset as u32 * 2,
            Pixel::rgb(0x78, 0xeb, 0xff),
        );
    }
    framebuffer.draw_image_region_fit(
        image,
        ImageRegion::new(0, 0, 16, 16),
        gotoo_pixel_engine::Rect {
            x: 40,
            y: 40,
            width: 64,
            height: 64,
        },
        ImageFit::Contain,
        ImageFilter::Nearest,
    );
    TextRenderer::new(Font::Pixel5x7).draw_scaled(
        framebuffer,
        40,
        120,
        "GSC cost probe",
        2,
        Pixel::rgb(0xf0, 0xf4, 0xf8),
    );
}

fn average(call: &mut impl FnMut()) -> Duration {
    let iterations = 120;
    let start = Instant::now();
    for _ in 0..iterations {
        call();
    }
    start.elapsed() / iterations
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let image = Image::decode_png(ATLAS_PNG)?;
    let document = SceneDocument::from_json_str(SCENE_JSON)?;
    let params = BTreeMap::new();
    println!("GSC cost probe (same primitives, byte-identical framebuffer check)");

    for (width, height) in [(1280u32, 720u32), (1920, 1080), (2560, 1440)] {
        let bounds = Size { width, height };
        let catalog = build_catalog(&image);
        let start = Instant::now();
        let mut runtime = SceneRuntime::new(document.clone(), catalog, "cost", &params, bounds)?;
        let resolve = start.elapsed();

        let mut gsc_buffer = Framebuffer::new(width, height);
        let mut direct_buffer = Framebuffer::new(width, height);
        runtime.update(Default::default())?;
        runtime.draw(&mut gsc_buffer);
        draw_direct(&mut direct_buffer, &image);
        let identical = gsc_buffer.as_rgba8() == direct_buffer.as_rgba8();

        let gsc_draw = average(&mut || {
            runtime.draw(&mut gsc_buffer);
        });
        let direct_draw = average(&mut || {
            draw_direct(&mut direct_buffer, &image);
        });
        println!(
            "{width}x{height}: resolve={:.3} ms  gsc_draw={:.3} ms/frame  direct_draw={:.3} ms/frame  identical={}",
            resolve.as_secs_f64() * 1000.0,
            gsc_draw.as_secs_f64() * 1000.0,
            direct_draw.as_secs_f64() * 1000.0,
            identical
        );
        assert!(identical, "GSC and direct GPE must draw identical pixels");
    }
    Ok(())
}

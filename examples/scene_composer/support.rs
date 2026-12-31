//! Shared GSC P00 demo setup (definitions, resources, typed scene params, HUD).

use std::collections::BTreeMap;

#[cfg(feature = "outline-fonts")]
use gotoo_pixel_engine::outline_text::OutlineFont;
use gotoo_pixel_engine::scene_composer::{ParamValue, ResourceCatalog, SceneDocument};
use gotoo_pixel_engine::{Framebuffer, Image, Pixel};

#[path = "island.rs"]
mod island;
use island::IslandGenerator;

pub const WIDTH: u32 = 960;
pub const HEIGHT: u32 = 540;
pub const DEFAULT_SEED: u64 = 4242;

const MARKET_JSON: &str = include_str!("market.def.json");
const ISLAND_JSON: &str = include_str!("island.def.json");
const GOODS_ICONS_PNG: &[u8] = include_bytes!("assets/goods_icons.png");
const ISLAND_SPRITES_PNG: &[u8] = include_bytes!("assets/island_sprites.png");
#[cfg(feature = "outline-fonts")]
const UI_FONT_TTF: &[u8] = include_bytes!("../../assets/fonts/p4/figtree/font.ttf");
#[cfg(feature = "outline-fonts")]
const TITLE_FONT_TTF: &[u8] = include_bytes!("../../assets/fonts/p4/unbounded/font.ttf");

pub fn load_document() -> Result<SceneDocument, Box<dyn std::error::Error>> {
    let mut document = SceneDocument::from_json_str(MARKET_JSON)?;
    let island_document = SceneDocument::from_json_str(ISLAND_JSON)?;
    document.components.extend(island_document.components);
    document.scenes.extend(island_document.scenes);
    Ok(document)
}

pub fn build_catalog() -> Result<ResourceCatalog, Box<dyn std::error::Error>> {
    let mut catalog = ResourceCatalog::new();
    let goods_icons = Image::decode_png(GOODS_ICONS_PNG)?;
    catalog.register_image("goods_icons", goods_icons)?;
    let island_sprites = Image::decode_png(ISLAND_SPRITES_PNG)?;
    catalog.register_image("island_sprites", island_sprites)?;

    #[cfg(feature = "outline-fonts")]
    {
        let ui_font = OutlineFont::from_bytes(UI_FONT_TTF).map_err(std::io::Error::other)?;
        catalog.register_outline_font("ui", ui_font)?;
        let title_font = OutlineFont::from_bytes(TITLE_FONT_TTF).map_err(std::io::Error::other)?;
        catalog.register_outline_font("title", title_font)?;
    }
    #[cfg(not(feature = "outline-fonts"))]
    {
        catalog.register_bitmap_font("ui", gotoo_pixel_engine::Font::Pixel5x7, 2)?;
        catalog.register_bitmap_font("title", gotoo_pixel_engine::Font::Pixel5x7, 3)?;
    }

    catalog.register_procedural("island", IslandGenerator)?;
    Ok(catalog)
}

pub fn market_params(modal: bool) -> BTreeMap<String, ParamValue> {
    let mut params = BTreeMap::new();
    params.insert("modal".to_string(), ParamValue::Bool(modal));
    params
}

pub fn island_params(seed: u64) -> BTreeMap<String, ParamValue> {
    let mut params = BTreeMap::new();
    params.insert("seed".to_string(), ParamValue::Number(seed as f64));
    params.insert(
        "caption".to_string(),
        ParamValue::Text(format!("SEED {seed}")),
    );
    params
}

pub fn draw_hud(
    framebuffer: &mut Framebuffer,
    scene_name: &str,
    focused: Option<&str>,
    hovered: Option<&str>,
    last_event: &str,
) {
    let line1 = format!(
        "SCENE {scene_name}  FOCUS {}  HOVER {}",
        focused.unwrap_or("-"),
        hovered.unwrap_or("-")
    );
    let line2 = format!("LAST {last_event}");
    framebuffer.draw_text_scaled(30, 508, &line1, 1, Pixel::rgb(180, 198, 214));
    framebuffer.draw_text_scaled(30, 524, &line2, 1, Pixel::rgb(255, 180, 74));
}

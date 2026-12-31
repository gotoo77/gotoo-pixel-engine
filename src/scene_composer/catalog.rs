use std::{collections::BTreeMap, fmt};

#[cfg(feature = "outline-fonts")]
use crate::outline_text::OutlineFont;
use crate::{Font, Image, ImageFilter, ImageFit, ImageRegion, Pixel, Rect};

use super::SceneError;

/// Input explicitly passed by the composer to one host-registered generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProceduralInput {
    pub rect: Rect,
    pub seed: u64,
}

/// One drawing instruction returned by a procedural generator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProceduralCommand {
    FillRect {
        rect: Rect,
        color: Pixel,
    },
    BorderRect {
        rect: Rect,
        color: Pixel,
        width: u32,
    },
    FillCircle {
        center: (i32, i32),
        radius: u32,
        color: Pixel,
    },
    Circle {
        center: (i32, i32),
        radius: u32,
        color: Pixel,
    },
    Line {
        from: (i32, i32),
        to: (i32, i32),
        color: Pixel,
    },
    Image {
        asset: String,
        region: Option<ImageRegion>,
        rect: Rect,
        fit: ImageFit,
        filter: ImageFilter,
    },
}

/// Deterministic output of a procedural generator, expressed with the same
/// drawing primitives and image references as declarative nodes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProceduralOutput {
    pub commands: Vec<ProceduralCommand>,
}

impl ProceduralOutput {
    pub fn new(commands: Vec<ProceduralCommand>) -> Self {
        Self { commands }
    }

    pub fn push(&mut self, command: ProceduralCommand) {
        self.commands.push(command);
    }
}

/// Host-owned Rust generator registered under a stable resource name.
///
/// The composer only knows the declared input (`rect`, `seed`) and the output
/// commands to draw. Generators must be pure and deterministic for a given
/// input; they are called during scene resolution, never during drawing.
pub trait ProceduralGenerator {
    fn generate(&self, input: &ProceduralInput) -> ProceduralOutput;
}

pub(crate) enum FontResource {
    Bitmap {
        font: Font,
        scale: u32,
    },
    #[cfg(feature = "outline-fonts")]
    Outline(Box<OutlineFont>),
}

/// Host-owned resources registered once and reused by every resolution/frame.
pub struct ResourceCatalog {
    images: BTreeMap<String, Image>,
    fonts: BTreeMap<String, FontResource>,
    generators: BTreeMap<String, Box<dyn ProceduralGenerator>>,
}

impl Default for ResourceCatalog {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for ResourceCatalog {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ResourceCatalog")
            .field("images", &self.images.keys().collect::<Vec<_>>())
            .field("fonts", &self.fonts.keys().collect::<Vec<_>>())
            .field("generators", &self.generators.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl ResourceCatalog {
    pub fn new() -> Self {
        Self {
            images: BTreeMap::new(),
            fonts: BTreeMap::new(),
            generators: BTreeMap::new(),
        }
    }

    /// Registers an already-decoded image. Images are never decoded by GSC.
    pub fn register_image(
        &mut self,
        name: impl Into<String>,
        image: Image,
    ) -> Result<(), SceneError> {
        let name = name.into();
        validate_resource_name(&name)?;
        if self.images.contains_key(&name) {
            return Err(SceneError::DuplicateResource { name });
        }
        self.images.insert(name, image);
        Ok(())
    }

    /// Registers one of GPE's built-in bitmap fonts with an integer scale.
    pub fn register_bitmap_font(
        &mut self,
        name: impl Into<String>,
        font: Font,
        scale: u32,
    ) -> Result<(), SceneError> {
        let name = name.into();
        validate_resource_name(&name)?;
        if scale == 0 {
            return Err(SceneError::InvalidSize {
                node: format!("font '{name}'"),
                width: 0,
                height: 0,
            });
        }
        if self.fonts.contains_key(&name) {
            return Err(SceneError::DuplicateResource { name });
        }
        self.fonts
            .insert(name, FontResource::Bitmap { font, scale });
        Ok(())
    }

    /// Registers a GPE outline font (requires the `outline-fonts` feature).
    #[cfg(feature = "outline-fonts")]
    pub fn register_outline_font(
        &mut self,
        name: impl Into<String>,
        font: OutlineFont,
    ) -> Result<(), SceneError> {
        let name = name.into();
        validate_resource_name(&name)?;
        if self.fonts.contains_key(&name) {
            return Err(SceneError::DuplicateResource { name });
        }
        self.fonts
            .insert(name, FontResource::Outline(Box::new(font)));
        Ok(())
    }

    /// Registers a host-owned Rust procedural generator.
    pub fn register_procedural(
        &mut self,
        name: impl Into<String>,
        generator: impl ProceduralGenerator + 'static,
    ) -> Result<(), SceneError> {
        let name = name.into();
        validate_resource_name(&name)?;
        if self.generators.contains_key(&name) {
            return Err(SceneError::DuplicateResource { name });
        }
        self.generators.insert(name, Box::new(generator));
        Ok(())
    }

    pub fn image_count(&self) -> usize {
        self.images.len()
    }

    pub fn font_count(&self) -> usize {
        self.fonts.len()
    }

    pub fn generator_count(&self) -> usize {
        self.generators.len()
    }

    pub(crate) fn image(&self, name: &str) -> Option<&Image> {
        self.images.get(name)
    }

    pub(crate) fn font_mut(&mut self, name: &str) -> Option<&mut FontResource> {
        self.fonts.get_mut(name)
    }

    pub(crate) fn has_font(&self, name: &str) -> bool {
        self.fonts.contains_key(name)
    }

    pub(crate) fn generator(&self, name: &str) -> Option<&dyn ProceduralGenerator> {
        self.generators
            .get(name)
            .map(|generator| generator.as_ref())
    }
}

fn validate_resource_name(name: &str) -> Result<(), SceneError> {
    if name.is_empty() {
        return Err(SceneError::InvalidComposition {
            message: "resource name must not be empty".to_string(),
        });
    }
    Ok(())
}

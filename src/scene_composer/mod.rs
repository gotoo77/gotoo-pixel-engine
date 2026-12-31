//! GPE Scene Composer (GSC) v0: experimental declarative composition surface.
//!
//! A scene is described as data (JSON v0 through Serde) and resolved against
//! host-registered resources. The composer borrows GPE's framebuffer, image
//! fitting, fonts and interaction kernel; it does not own game rules, world
//! state or a second UI runtime.
//!
//! The public format is experimental and deliberately bounded. It is not yet
//! a stable API.

mod catalog;
mod definition;
mod runtime;

pub use catalog::{
    ProceduralCommand, ProceduralGenerator, ProceduralInput, ProceduralOutput, ResourceCatalog,
};
pub use definition::{
    Anchor, BoolBinding, ColorBinding, ComponentDef, FilterDef, FitDef, ImageRegionDef, LayerDef,
    Length, NodeDef, NodeKind, NumberBinding, ParamRef, ParamValue, Placement, RegionBinding,
    SceneDef, SceneDocument, SizeDef, StateKey, TextAlign, TextBinding,
};
pub use runtime::{
    ResolvedNode, ResolvedTargetInfo, SceneActivation, SceneLayout, SceneMetrics, SceneOutput,
    SceneRuntime, VisualState,
};

use std::{error::Error, fmt};

use crate::{Pixel, ui::resolved::ResolvedError};

/// Version of the JSON scene description understood by this build.
pub const SCENE_FORMAT_VERSION: u32 = 0;
/// Maximum nesting depth accepted while expanding a scene or component.
pub const MAX_SCENE_DEPTH: usize = 16;
/// Maximum expanded node count accepted for one scene resolution.
pub const MAX_SCENE_NODES: usize = 256;
/// Maximum JSON description size accepted by the loader.
pub const MAX_SCENE_JSON_BYTES: usize = 256 * 1024;
/// Maximum width or height accepted for a resolved node.
pub const MAX_LAYOUT_EXTENT: u32 = 16384;

/// Explicit failure from loading, resolving or updating a scene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneError {
    DocumentTooLarge {
        bytes: usize,
        max: usize,
    },
    Parse {
        message: String,
    },
    UnsupportedVersion {
        version: u32,
        supported: u32,
    },
    InvalidComposition {
        message: String,
    },
    UnknownScene {
        scene: String,
    },
    UnknownComponent {
        component: String,
    },
    ComponentRootNotGroup {
        component: String,
    },
    ComponentCycle {
        component: String,
    },
    DuplicateId {
        id: String,
    },
    MissingId {
        context: String,
    },
    MissingSize {
        node: String,
    },
    InvalidSize {
        node: String,
        width: u32,
        height: u32,
    },
    InvalidValue {
        field: String,
        message: String,
    },
    TooDeep {
        depth: usize,
        max: usize,
    },
    TooManyNodes {
        count: usize,
        max: usize,
    },
    UnknownAsset {
        asset: String,
    },
    UnknownFont {
        font: String,
    },
    UnknownGenerator {
        generator: String,
    },
    UnknownParam {
        context: String,
        param: String,
    },
    MissingParam {
        context: String,
        param: String,
    },
    ParamTypeMismatch {
        context: String,
        param: String,
        expected: &'static str,
        found: &'static str,
    },
    InvalidColor {
        value: String,
    },
    InvalidRegion {
        asset: String,
        message: String,
    },
    InvalidSeed {
        value: String,
    },
    OverlappingTargets {
        first: String,
        second: String,
    },
    DuplicateResource {
        name: String,
    },
    UnknownInstance {
        instance: String,
    },
    Resolved(ResolvedError),
}

impl fmt::Display for SceneError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DocumentTooLarge { bytes, max } => {
                write!(formatter, "scene document is {bytes} bytes (max {max})")
            }
            Self::Parse { message } => write!(formatter, "scene document parse error: {message}"),
            Self::UnsupportedVersion { version, supported } => write!(
                formatter,
                "unsupported scene format version {version} (supported: {supported})"
            ),
            Self::InvalidComposition { message } => {
                write!(formatter, "invalid scene composition: {message}")
            }
            Self::UnknownScene { scene } => write!(formatter, "unknown scene '{scene}'"),
            Self::UnknownComponent { component } => {
                write!(formatter, "unknown component '{component}'")
            }
            Self::ComponentRootNotGroup { component } => {
                write!(formatter, "component '{component}' root must be a group")
            }
            Self::ComponentCycle { component } => {
                write!(formatter, "component cycle detected at '{component}'")
            }
            Self::DuplicateId { id } => write!(formatter, "duplicate scene identifier '{id}'"),
            Self::MissingId { context } => write!(formatter, "missing identifier in {context}"),
            Self::MissingSize { node } => write!(formatter, "node '{node}' has no explicit size"),
            Self::InvalidSize {
                node,
                width,
                height,
            } => write!(
                formatter,
                "node '{node}' resolved to invalid size {width}x{height}"
            ),
            Self::InvalidValue { field, message } => {
                write!(formatter, "invalid value for {field}: {message}")
            }
            Self::TooDeep { depth, max } => {
                write!(formatter, "scene nesting depth {depth} exceeds max {max}")
            }
            Self::TooManyNodes { count, max } => {
                write!(formatter, "scene expands to {count} nodes (max {max})")
            }
            Self::UnknownAsset { asset } => write!(formatter, "unknown image asset '{asset}'"),
            Self::UnknownFont { font } => write!(formatter, "unknown font '{font}'"),
            Self::UnknownGenerator { generator } => {
                write!(formatter, "unknown procedural generator '{generator}'")
            }
            Self::UnknownParam { context, param } => {
                write!(formatter, "unknown parameter '{param}' in {context}")
            }
            Self::MissingParam { context, param } => {
                write!(formatter, "missing parameter '{param}' in {context}")
            }
            Self::ParamTypeMismatch {
                context,
                param,
                expected,
                found,
            } => write!(
                formatter,
                "parameter '{param}' in {context} expects {expected}, found {found}"
            ),
            Self::InvalidColor { value } => write!(formatter, "invalid color '{value}'"),
            Self::InvalidRegion { asset, message } => {
                write!(formatter, "invalid region for asset '{asset}': {message}")
            }
            Self::InvalidSeed { value } => write!(formatter, "invalid procedural seed '{value}'"),
            Self::OverlappingTargets { first, second } => {
                write!(
                    formatter,
                    "interactive targets '{first}' and '{second}' overlap"
                )
            }
            Self::DuplicateResource { name } => write!(formatter, "duplicate resource '{name}'"),
            Self::UnknownInstance { instance } => {
                write!(formatter, "unknown instance '{instance}'")
            }
            Self::Resolved(error) => write!(formatter, "interaction resolution failed: {error}"),
        }
    }
}

impl Error for SceneError {}

impl From<ResolvedError> for SceneError {
    fn from(error: ResolvedError) -> Self {
        Self::Resolved(error)
    }
}

/// Parses `#rrggbb` or `#rrggbbaa` colors. No names, expressions or CSS.
pub(crate) fn parse_color(value: &str) -> Result<Pixel, SceneError> {
    let Some(hex) = value.strip_prefix('#') else {
        return Err(SceneError::InvalidColor {
            value: value.to_string(),
        });
    };
    let bytes = hex.as_bytes();
    if !matches!(bytes.len(), 6 | 8) || !bytes.iter().all(u8::is_ascii_hexdigit) {
        return Err(SceneError::InvalidColor {
            value: value.to_string(),
        });
    }
    let component = |index: usize| -> u8 {
        u8::from_str_radix(&hex[index..index + 2], 16).expect("validated hexadecimal digits")
    };
    let alpha = if bytes.len() == 8 { component(6) } else { 255 };
    Ok(Pixel::rgba(component(0), component(2), component(4), alpha))
}

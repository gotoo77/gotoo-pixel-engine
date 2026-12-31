use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{MAX_SCENE_JSON_BYTES, SCENE_FORMAT_VERSION, SceneError};

/// Versioned JSON v0 description of reusable components and scenes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneDocument {
    pub version: u32,
    #[serde(default)]
    pub components: BTreeMap<String, ComponentDef>,
    pub scenes: BTreeMap<String, SceneDef>,
}

impl Default for SceneDocument {
    fn default() -> Self {
        Self {
            version: SCENE_FORMAT_VERSION,
            components: BTreeMap::new(),
            scenes: BTreeMap::new(),
        }
    }
}

impl SceneDocument {
    /// Parses and validates a JSON v0 document, bounding its byte size first.
    pub fn from_json_str(json: &str) -> Result<Self, SceneError> {
        Self::from_json_bytes(json.as_bytes())
    }

    /// Parses and validates a UTF-8 JSON v0 document, bounding its byte size.
    pub fn from_json_bytes(bytes: &[u8]) -> Result<Self, SceneError> {
        if bytes.len() > MAX_SCENE_JSON_BYTES {
            return Err(SceneError::DocumentTooLarge {
                bytes: bytes.len(),
                max: MAX_SCENE_JSON_BYTES,
            });
        }
        let text = std::str::from_utf8(bytes).map_err(|error| SceneError::Parse {
            message: error.to_string(),
        })?;
        let document: Self = serde_json::from_str(text).map_err(|error| SceneError::Parse {
            message: error.to_string(),
        })?;
        document.validate()?;
        Ok(document)
    }

    /// Serializes the document as compact JSON.
    pub fn to_json_string(&self) -> Result<String, SceneError> {
        serde_json::to_string(self).map_err(|error| SceneError::Parse {
            message: error.to_string(),
        })
    }

    /// Serializes the document as indented JSON.
    pub fn to_json_pretty(&self) -> Result<String, SceneError> {
        serde_json::to_string_pretty(self).map_err(|error| SceneError::Parse {
            message: error.to_string(),
        })
    }

    /// Validates top-level invariants without resolving against resources.
    pub fn validate(&self) -> Result<(), SceneError> {
        if self.version != SCENE_FORMAT_VERSION {
            return Err(SceneError::UnsupportedVersion {
                version: self.version,
                supported: SCENE_FORMAT_VERSION,
            });
        }
        if self.scenes.is_empty() {
            return Err(SceneError::InvalidComposition {
                message: "document defines no scenes".to_string(),
            });
        }
        for (name, scene) in &self.scenes {
            if scene.layers.is_empty() {
                return Err(SceneError::InvalidComposition {
                    message: format!("scene '{name}' defines no layers"),
                });
            }
            let mut layer_ids = BTreeSet::new();
            for layer in &scene.layers {
                if layer.id.is_empty() {
                    return Err(SceneError::MissingId {
                        context: format!("layer of scene '{name}'"),
                    });
                }
                if !layer_ids.insert(layer.id.as_str()) {
                    return Err(SceneError::DuplicateId {
                        id: layer.id.clone(),
                    });
                }
            }
        }
        for (name, component) in &self.components {
            if name.is_empty() {
                return Err(SceneError::MissingId {
                    context: "component definition".to_string(),
                });
            }
            if component.root.id.is_empty() {
                return Err(SceneError::MissingId {
                    context: format!("root of component '{name}'"),
                });
            }
        }
        Ok(())
    }
}

/// Reusable component: a root group laid out into each instance's rectangle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentDef {
    pub root: NodeDef,
}

/// Named scene composed of back-to-front layers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneDef {
    pub layers: Vec<LayerDef>,
}

/// One layer. The topmost visible layer is the single interactive layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayerDef {
    pub id: String,
    pub root: NodeDef,
    #[serde(default)]
    pub visible: Option<BoolBinding>,
}

/// One node: shared identity/geometry plus a tagged kind.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeDef {
    pub id: String,
    #[serde(default)]
    pub placement: Placement,
    #[serde(default)]
    pub size: Option<SizeDef>,
    #[serde(default)]
    pub z: i32,
    #[serde(flatten)]
    pub kind: NodeKind,
}

/// Orthogonal node kinds supported by GSC v0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NodeKind {
    Group {
        #[serde(default)]
        children: Vec<NodeDef>,
    },
    Instance {
        component: String,
        #[serde(default)]
        params: BTreeMap<String, ParamValue>,
        #[serde(default)]
        action: Option<String>,
    },
    Rect {
        fill: ColorBinding,
        #[serde(default)]
        fill_states: BTreeMap<StateKey, ColorBinding>,
        #[serde(default)]
        stroke: Option<ColorBinding>,
        #[serde(default)]
        stroke_states: BTreeMap<StateKey, ColorBinding>,
        #[serde(default = "default_border_width")]
        border_width: u32,
    },
    Image {
        asset: String,
        #[serde(default)]
        region: Option<RegionBinding>,
        #[serde(default)]
        fit: FitDef,
        #[serde(default)]
        filter: FilterDef,
    },
    Text {
        text: TextBinding,
        color: ColorBinding,
        #[serde(default)]
        color_states: BTreeMap<StateKey, ColorBinding>,
        font: String,
        #[serde(default = "default_text_px")]
        px: f32,
        #[serde(default)]
        align: TextAlign,
    },
    Procedural {
        generator: String,
        seed: NumberBinding,
    },
}

fn default_border_width() -> u32 {
    1
}

fn default_text_px() -> f32 {
    16.0
}

/// Simple relative placement against the parent rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    #[serde(default)]
    pub anchor: Anchor,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
}

/// Anchor point of the parent used to place the child rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    #[default]
    TopLeft,
    TopCenter,
    TopRight,
    LeftCenter,
    Center,
    RightCenter,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

/// Explicit width/height: pixels or percentage of the parent extent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Length {
    Px(u32),
    Percent(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizeDef {
    pub width: Length,
    pub height: Length,
}

/// Explicit typed value supplied by the host game to a scene or instance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ParamValue {
    Text(String),
    Number(f64),
    Bool(bool),
    Color(String),
    Region(ImageRegionDef),
}

impl ParamValue {
    pub(crate) fn kind(&self) -> ParamKind {
        match self {
            Self::Text(_) => ParamKind::Text,
            Self::Number(_) => ParamKind::Number,
            Self::Bool(_) => ParamKind::Bool,
            Self::Color(_) => ParamKind::Color,
            Self::Region(_) => ParamKind::Region,
        }
    }

    pub(crate) fn kind_name(&self) -> &'static str {
        self.kind().name()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParamKind {
    Text,
    Number,
    Bool,
    Color,
    Region,
}

impl ParamKind {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::Bool => "bool",
            Self::Color => "color",
            Self::Region => "region",
        }
    }
}

/// Explicit parameter reference, e.g. `{"param": "title"}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParamRef {
    pub param: String,
}

/// Source image region in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageRegionDef {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TextBinding {
    Literal(String),
    Param(ParamRef),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ColorBinding {
    Literal(String),
    Param(ParamRef),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum NumberBinding {
    Literal(f64),
    Param(ParamRef),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BoolBinding {
    Literal(bool),
    Param(ParamRef),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RegionBinding {
    Literal(ImageRegionDef),
    Param(ParamRef),
}

/// Visual state keys, ordered from lowest to highest override precedence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StateKey {
    Hovered,
    Selected,
    Focused,
    Pressed,
    Disabled,
}

/// Image fit modes mapped onto GPE's existing `ImageFit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FitDef {
    #[default]
    Contain,
    Cover,
    Stretch,
}

/// Sampling modes mapped onto GPE's existing `ImageFilter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FilterDef {
    #[default]
    Nearest,
    Linear,
}

/// Horizontal alignment of text within its explicit rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

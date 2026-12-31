use std::collections::{BTreeMap, HashSet};

use crate::ui::resolved::{self, ResolvedState, ResolvedTarget, UiId, UiInput};
use crate::{
    ActionId, Framebuffer, ImageFilter, ImageFit, ImageRegion, Input, Pixel, Rect, Size,
    TextRenderer,
};

use super::catalog::{FontResource, ProceduralCommand, ProceduralInput, ResourceCatalog};
use super::definition::{
    Anchor, BoolBinding, ColorBinding, ComponentDef, LayerDef, Length, NodeDef, NodeKind,
    NumberBinding, ParamKind, ParamValue, Placement, RegionBinding, SceneDef, SceneDocument,
    SizeDef, StateKey, TextAlign, TextBinding,
};
use super::{
    MAX_LAYOUT_EXTENT, MAX_SCENE_DEPTH, MAX_SCENE_NODES, SCENE_FORMAT_VERSION, SceneError,
    parse_color,
};

const KERNEL_ACTION: ActionId = ActionId::new("gpe.scene_composer.activate");

/// Visual state of one component instance for a frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VisualState {
    pub selected: bool,
    pub focused: bool,
    pub hovered: bool,
    pub pressed: bool,
    pub disabled: bool,
}

/// Semantic activation returned to the host game. GSC never mutates game data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneActivation {
    pub instance_id: String,
    pub action: String,
    pub component: String,
    pub rect: Rect,
}

/// Per-frame interaction result. At most one activation is produced.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SceneOutput {
    pub focused: Option<String>,
    pub hovered: Option<String>,
    pub active: Vec<String>,
    pub activation: Option<SceneActivation>,
    pub cancelled: bool,
    pub active_layer: String,
}

impl SceneOutput {
    pub fn active_id(&self, instance_id: &str) -> bool {
        self.active.iter().any(|active| active == instance_id)
    }
}

/// One resolved node with its absolute framebuffer rectangle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedNode {
    pub id: String,
    pub layer: String,
    pub component_instance: Option<String>,
    pub kind: &'static str,
    pub rect: Rect,
}

/// One resolved interactive target; `rect` is both painted and hit-tested.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTargetInfo {
    pub instance_id: String,
    pub component: String,
    pub action: String,
    pub ui_id: UiId,
    pub rect: Rect,
    pub enabled: bool,
    pub selected: bool,
    pub layer: String,
}

/// Geometry result shared by painting, hit-testing and debugging.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneLayout {
    pub scene: String,
    pub bounds: Size,
    pub active_layer: String,
    pub nodes: Vec<ResolvedNode>,
    pub targets: Vec<ResolvedTargetInfo>,
}

/// Counters useful for diagnostics and regression tests.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SceneMetrics {
    pub layers: usize,
    pub nodes: usize,
    pub instances: usize,
    pub targets: usize,
    pub generator_calls: usize,
    pub resolutions: u64,
}

#[derive(Debug, Clone)]
struct StateColor {
    base: Pixel,
    states: [Option<Pixel>; 5],
}

impl StateColor {
    fn resolve(&self, visual: &VisualState) -> Pixel {
        let mut color = self.base;
        let active = [
            visual.hovered,
            visual.selected,
            visual.focused,
            visual.pressed,
            visual.disabled,
        ];
        for (index, is_active) in active.into_iter().enumerate() {
            if is_active && let Some(override_color) = self.states[index] {
                color = override_color;
            }
        }
        color
    }
}

#[derive(Debug, Clone)]
enum PaintKind {
    Rect {
        fill: StateColor,
        stroke: Option<StateColor>,
        border_width: u32,
    },
    Image {
        asset: String,
        region: Option<ImageRegion>,
        fit: ImageFit,
        filter: ImageFilter,
    },
    Text {
        text: String,
        color: StateColor,
        font: String,
        px: f32,
        align: TextAlign,
    },
    Procedural {
        commands: Vec<ProceduralCommand>,
    },
}

#[derive(Debug, Clone)]
struct DrawNode {
    rect: Rect,
    owner_ui_id: Option<UiId>,
    selected: bool,
    disabled: bool,
    paint: PaintKind,
}

#[derive(Debug, Clone)]
struct CompiledInstance {
    id: String,
    component: String,
    action: Option<String>,
    ui_id: Option<UiId>,
    rect: Rect,
    enabled: bool,
    selected: bool,
}

#[derive(Debug, Clone)]
struct CompiledLayer {
    id: String,
    nodes: Vec<DrawNode>,
    instances: Vec<CompiledInstance>,
    targets: Vec<ResolvedTarget>,
}

#[derive(Debug, Clone)]
struct CompiledScene {
    layers: Vec<CompiledLayer>,
    active_layer_index: usize,
    layout: SceneLayout,
    generator_calls: usize,
}

#[derive(Clone)]
struct Owner {
    instance_id: String,
    ui_id: Option<UiId>,
    selected: bool,
    disabled: bool,
}

struct LayerBuilder {
    layer_id: String,
    nodes: Vec<DrawNode>,
    instances: Vec<CompiledInstance>,
    layout_nodes: Vec<ResolvedNode>,
}

struct CompileState<'a> {
    document: &'a SceneDocument,
    catalog: &'a ResourceCatalog,
    scene_name: &'a str,
    node_count: usize,
    instance_ids: HashSet<String>,
    ui_ids: HashSet<UiId>,
    generator_calls: usize,
}

impl<'a> CompileState<'a> {
    fn new(document: &'a SceneDocument, catalog: &'a ResourceCatalog, scene_name: &'a str) -> Self {
        Self {
            document,
            catalog,
            scene_name,
            node_count: 0,
            instance_ids: HashSet::new(),
            ui_ids: HashSet::new(),
            generator_calls: 0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_children(
        &mut self,
        children: &[NodeDef],
        parent_rect: Rect,
        params: &BTreeMap<String, ParamValue>,
        context: &str,
        path_prefix: &str,
        depth: usize,
        owner: Option<&Owner>,
        component_stack: &mut Vec<String>,
        layer: &mut LayerBuilder,
    ) -> Result<(), SceneError> {
        let mut seen = HashSet::new();
        for node in children {
            if node.id.is_empty() {
                return Err(SceneError::MissingId {
                    context: path_prefix.to_string(),
                });
            }
            if !seen.insert(node.id.as_str()) {
                return Err(SceneError::DuplicateId {
                    id: format!("{path_prefix}/{}", node.id),
                });
            }
        }
        let mut ordered: Vec<&NodeDef> = children.iter().collect();
        ordered.sort_by_key(|node| node.z);
        for node in ordered {
            self.resolve_node(
                node,
                parent_rect,
                params,
                context,
                path_prefix,
                depth,
                owner,
                component_stack,
                layer,
            )?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_node(
        &mut self,
        node: &NodeDef,
        parent_rect: Rect,
        params: &BTreeMap<String, ParamValue>,
        context: &str,
        path_prefix: &str,
        depth: usize,
        owner: Option<&Owner>,
        component_stack: &mut Vec<String>,
        layer: &mut LayerBuilder,
    ) -> Result<(), SceneError> {
        if depth > MAX_SCENE_DEPTH {
            return Err(SceneError::TooDeep {
                depth,
                max: MAX_SCENE_DEPTH,
            });
        }
        self.node_count += 1;
        if self.node_count > MAX_SCENE_NODES {
            return Err(SceneError::TooManyNodes {
                count: self.node_count,
                max: MAX_SCENE_NODES,
            });
        }
        let path = format!("{path_prefix}/{}", node.id);
        let size = node
            .size
            .as_ref()
            .ok_or_else(|| SceneError::MissingSize { node: path.clone() })?;
        let (width, height) = resolve_size(size, parent_rect, &path)?;
        let rect = place(parent_rect, width, height, node.placement);

        let owner_ui_id = owner.and_then(|owner| owner.ui_id);
        let selected = owner.is_some_and(|owner| owner.selected);
        let disabled = owner.is_some_and(|owner| owner.disabled);
        let component_instance = owner.map(|owner| owner.instance_id.clone());

        match &node.kind {
            NodeKind::Group { children } => {
                layer.layout_nodes.push(ResolvedNode {
                    id: path.clone(),
                    layer: layer.layer_id.clone(),
                    component_instance,
                    kind: "group",
                    rect,
                });
                self.resolve_children(
                    children,
                    rect,
                    params,
                    context,
                    &path,
                    depth + 1,
                    owner,
                    component_stack,
                    layer,
                )
            }
            NodeKind::Instance {
                component,
                params: instance_params,
                action,
            } => {
                let component_def = self.document.components.get(component).ok_or_else(|| {
                    SceneError::UnknownComponent {
                        component: component.clone(),
                    }
                })?;
                if component_stack.iter().any(|active| active == component) {
                    return Err(SceneError::ComponentCycle {
                        component: component.clone(),
                    });
                }
                validate_instance_params(component, component_def, instance_params)?;
                let selected = matches!(
                    instance_params.get("selected"),
                    Some(ParamValue::Bool(true))
                );
                let disabled = matches!(
                    instance_params.get("disabled"),
                    Some(ParamValue::Bool(true))
                );
                let enabled = !disabled;

                if !self.instance_ids.insert(node.id.clone()) {
                    return Err(SceneError::DuplicateId {
                        id: node.id.clone(),
                    });
                }

                let ui_id = if let Some(action) = action {
                    if action.is_empty() {
                        return Err(SceneError::InvalidValue {
                            field: format!("{path}.action"),
                            message: "action must not be empty".to_string(),
                        });
                    }
                    let id = stable_ui_id(self.scene_name, &path);
                    if !self.ui_ids.insert(id) {
                        return Err(SceneError::DuplicateId { id: path.clone() });
                    }
                    Some(id)
                } else {
                    None
                };

                layer.instances.push(CompiledInstance {
                    id: node.id.clone(),
                    component: component.clone(),
                    action: action.clone(),
                    ui_id,
                    rect,
                    enabled,
                    selected,
                });
                layer.layout_nodes.push(ResolvedNode {
                    id: path.clone(),
                    layer: layer.layer_id.clone(),
                    component_instance: Some(node.id.clone()),
                    kind: "instance",
                    rect,
                });

                let NodeKind::Group { children } = &component_def.root.kind else {
                    return Err(SceneError::ComponentRootNotGroup {
                        component: component.clone(),
                    });
                };
                let root_prefix = format!("{path}/{}", component_def.root.id);
                let instance_owner = Owner {
                    instance_id: node.id.clone(),
                    ui_id,
                    selected,
                    disabled,
                };
                component_stack.push(component.clone());
                let result = self.resolve_children(
                    children,
                    rect,
                    instance_params,
                    component,
                    &root_prefix,
                    depth + 1,
                    Some(&instance_owner),
                    component_stack,
                    layer,
                );
                component_stack.pop();
                result
            }
            NodeKind::Rect {
                fill,
                fill_states,
                stroke,
                stroke_states,
                border_width,
            } => {
                if *border_width > 64 {
                    return Err(SceneError::InvalidValue {
                        field: format!("{path}.border_width"),
                        message: "border_width must be <= 64".to_string(),
                    });
                }
                if stroke.is_none() && !stroke_states.is_empty() {
                    return Err(SceneError::InvalidValue {
                        field: format!("{path}.stroke_states"),
                        message: "stroke_states requires stroke".to_string(),
                    });
                }
                let fill = resolve_state_color(fill, fill_states, params, context)?;
                let stroke = match stroke {
                    Some(stroke) => {
                        Some(resolve_state_color(stroke, stroke_states, params, context)?)
                    }
                    None => None,
                };
                layer.nodes.push(DrawNode {
                    rect,
                    owner_ui_id,
                    selected,
                    disabled,
                    paint: PaintKind::Rect {
                        fill,
                        stroke,
                        border_width: *border_width,
                    },
                });
                layer.layout_nodes.push(ResolvedNode {
                    id: path,
                    layer: layer.layer_id.clone(),
                    component_instance,
                    kind: "rect",
                    rect,
                });
                Ok(())
            }
            NodeKind::Image {
                asset,
                region,
                fit,
                filter,
            } => {
                let image = self
                    .catalog
                    .image(asset)
                    .ok_or_else(|| SceneError::UnknownAsset {
                        asset: asset.clone(),
                    })?;
                let region = match region {
                    Some(region) => Some(resolve_region(region, params, asset, image)?),
                    None => None,
                };
                layer.nodes.push(DrawNode {
                    rect,
                    owner_ui_id,
                    selected,
                    disabled,
                    paint: PaintKind::Image {
                        asset: asset.clone(),
                        region,
                        fit: fit_to_gpe(*fit),
                        filter: filter_to_gpe(*filter),
                    },
                });
                layer.layout_nodes.push(ResolvedNode {
                    id: path,
                    layer: layer.layer_id.clone(),
                    component_instance,
                    kind: "image",
                    rect,
                });
                Ok(())
            }
            NodeKind::Text {
                text,
                color,
                color_states,
                font,
                px,
                align,
            } => {
                if !self.catalog.has_font(font) {
                    return Err(SceneError::UnknownFont { font: font.clone() });
                }
                if !px.is_finite() || *px <= 0.0 || *px > 256.0 {
                    return Err(SceneError::InvalidValue {
                        field: format!("{path}.px"),
                        message: format!("font size {px} must be in (0, 256]"),
                    });
                }
                let text = resolve_text(text, params, context)?;
                let color = resolve_state_color(color, color_states, params, context)?;
                layer.nodes.push(DrawNode {
                    rect,
                    owner_ui_id,
                    selected,
                    disabled,
                    paint: PaintKind::Text {
                        text,
                        color,
                        font: font.clone(),
                        px: *px,
                        align: *align,
                    },
                });
                layer.layout_nodes.push(ResolvedNode {
                    id: path,
                    layer: layer.layer_id.clone(),
                    component_instance,
                    kind: "text",
                    rect,
                });
                Ok(())
            }
            NodeKind::Procedural { generator, seed } => {
                let generator = self.catalog.generator(generator).ok_or_else(|| {
                    SceneError::UnknownGenerator {
                        generator: generator.clone(),
                    }
                })?;
                let seed = resolve_seed(seed, params, context)?;
                let output = generator.generate(&ProceduralInput { rect, seed });
                self.generator_calls += 1;
                for command in &output.commands {
                    if let ProceduralCommand::Image { asset, region, .. } = command {
                        let image =
                            self.catalog
                                .image(asset)
                                .ok_or_else(|| SceneError::UnknownAsset {
                                    asset: asset.clone(),
                                })?;
                        validate_image_region(asset, *region, image.width(), image.height())?;
                    }
                }
                layer.nodes.push(DrawNode {
                    rect,
                    owner_ui_id,
                    selected,
                    disabled,
                    paint: PaintKind::Procedural {
                        commands: output.commands,
                    },
                });
                layer.layout_nodes.push(ResolvedNode {
                    id: path,
                    layer: layer.layer_id.clone(),
                    component_instance,
                    kind: "procedural",
                    rect,
                });
                Ok(())
            }
        }
    }
}

impl CompiledScene {
    fn compile(
        document: &SceneDocument,
        catalog: &ResourceCatalog,
        scene_name: &str,
        scene_params: &BTreeMap<String, ParamValue>,
        bounds: Size,
    ) -> Result<Self, SceneError> {
        if document.version != SCENE_FORMAT_VERSION {
            return Err(SceneError::UnsupportedVersion {
                version: document.version,
                supported: SCENE_FORMAT_VERSION,
            });
        }
        if bounds.width == 0
            || bounds.height == 0
            || bounds.width > MAX_LAYOUT_EXTENT
            || bounds.height > MAX_LAYOUT_EXTENT
        {
            return Err(SceneError::InvalidSize {
                node: "scene".to_string(),
                width: bounds.width,
                height: bounds.height,
            });
        }
        let scene = document
            .scenes
            .get(scene_name)
            .ok_or_else(|| SceneError::UnknownScene {
                scene: scene_name.to_string(),
            })?;
        let mut layer_ids = HashSet::new();
        for layer in &scene.layers {
            if !layer_ids.insert(layer.id.as_str()) {
                return Err(SceneError::DuplicateId {
                    id: layer.id.clone(),
                });
            }
        }
        validate_scene_params(scene_name, scene, scene_params)?;

        let mut state = CompileState::new(document, catalog, scene_name);
        let mut compiled_layers = Vec::new();
        let mut layout_nodes = Vec::new();
        for layer_def in &scene.layers {
            let visible = match &layer_def.visible {
                Some(binding) => resolve_bool(binding, scene_params, scene_name)?,
                None => true,
            };
            if !visible {
                continue;
            }
            let NodeKind::Group { children } = &layer_def.root.kind else {
                return Err(SceneError::InvalidComposition {
                    message: format!("layer '{}' root must be a group", layer_def.id),
                });
            };
            let mut layer = LayerBuilder {
                layer_id: layer_def.id.clone(),
                nodes: Vec::new(),
                instances: Vec::new(),
                layout_nodes: Vec::new(),
            };
            let mut component_stack = Vec::new();
            let bounds_rect = Rect {
                x: 0,
                y: 0,
                width: bounds.width,
                height: bounds.height,
            };
            state.resolve_children(
                children,
                bounds_rect,
                scene_params,
                scene_name,
                &layer_def.id,
                1,
                None,
                &mut component_stack,
                &mut layer,
            )?;

            let mut targets = Vec::new();
            for instance in &layer.instances {
                if let Some(ui_id) = instance.ui_id {
                    targets.push(ResolvedTarget {
                        id: ui_id,
                        rect: instance.rect,
                        action: KERNEL_ACTION,
                        enabled: instance.enabled,
                    });
                }
            }
            for (index, target) in targets.iter().enumerate() {
                if let Some(other) = targets[..index]
                    .iter()
                    .find(|other| other.rect.intersects(target.rect))
                {
                    let first = layer
                        .instances
                        .iter()
                        .find(|instance| instance.ui_id == Some(other.id))
                        .map(|instance| instance.id.clone())
                        .unwrap_or_default();
                    let second = layer
                        .instances
                        .iter()
                        .find(|instance| instance.ui_id == Some(target.id))
                        .map(|instance| instance.id.clone())
                        .unwrap_or_default();
                    return Err(SceneError::OverlappingTargets { first, second });
                }
            }
            layout_nodes.extend(layer.layout_nodes.iter().cloned());
            compiled_layers.push(CompiledLayer {
                id: layer_def.id.clone(),
                nodes: layer.nodes,
                instances: layer.instances,
                targets,
            });
        }

        if compiled_layers.is_empty() {
            return Err(SceneError::InvalidComposition {
                message: format!("scene '{scene_name}' has no visible layers"),
            });
        }

        let active_layer_index = compiled_layers.len() - 1;
        let active_layer = &compiled_layers[active_layer_index];
        let targets = active_layer
            .instances
            .iter()
            .filter(|instance| instance.ui_id.is_some())
            .map(|instance| ResolvedTargetInfo {
                instance_id: instance.id.clone(),
                component: instance.component.clone(),
                action: instance.action.clone().unwrap_or_default(),
                ui_id: instance.ui_id.expect("filtered interactive instance"),
                rect: instance.rect,
                enabled: instance.enabled,
                selected: instance.selected,
                layer: active_layer.id.clone(),
            })
            .collect();
        let layout = SceneLayout {
            scene: scene_name.to_string(),
            bounds,
            active_layer: active_layer.id.clone(),
            nodes: layout_nodes,
            targets,
        };

        Ok(Self {
            layers: compiled_layers,
            active_layer_index,
            layout,
            generator_calls: state.generator_calls,
        })
    }
}

/// Runtime owning the loaded document, resource catalog, resolved layout and
/// the GPE interaction state for one scene surface.
#[derive(Debug)]
pub struct SceneRuntime {
    document: SceneDocument,
    catalog: ResourceCatalog,
    scene_name: String,
    scene_params: BTreeMap<String, ParamValue>,
    bounds: Size,
    compiled: CompiledScene,
    interaction: ResolvedState,
    last_focused: Option<UiId>,
    last_hovered: Option<UiId>,
    last_active: Vec<UiId>,
    resolution_count: u64,
}

impl SceneRuntime {
    /// Resolves a scene once against a host-owned resource catalog.
    pub fn new(
        document: SceneDocument,
        catalog: ResourceCatalog,
        scene: &str,
        scene_params: &BTreeMap<String, ParamValue>,
        bounds: Size,
    ) -> Result<Self, SceneError> {
        let compiled = CompiledScene::compile(&document, &catalog, scene, scene_params, bounds)?;
        Ok(Self {
            document,
            catalog,
            scene_name: scene.to_string(),
            scene_params: scene_params.clone(),
            bounds,
            compiled,
            interaction: ResolvedState::default(),
            last_focused: None,
            last_hovered: None,
            last_active: Vec::new(),
            resolution_count: 1,
        })
    }

    /// Re-resolves the current document for another scene/parameters.
    ///
    /// A successful change of scene or active layer suspends interaction
    /// through the existing `ui::resolved` primitive before installing the
    /// new resolution (captures cleared, neutral barrier, focus repaired).
    /// Failure leaves the current scene and interaction state untouched.
    pub fn rebuild(
        &mut self,
        scene: &str,
        scene_params: &BTreeMap<String, ParamValue>,
    ) -> Result<(), SceneError> {
        let compiled = CompiledScene::compile(
            &self.document,
            &self.catalog,
            scene,
            scene_params,
            self.bounds,
        )?;
        if scene != self.scene_name
            || compiled.layout.active_layer != self.compiled.layout.active_layer
        {
            self.interaction.suspend();
        }
        self.scene_name = scene.to_string();
        self.scene_params = scene_params.clone();
        self.compiled = compiled;
        self.resolution_count += 1;
        self.last_focused = None;
        self.last_hovered = None;
        self.last_active.clear();
        Ok(())
    }

    /// Re-resolves the current scene for a new framebuffer extent.
    pub fn resize(&mut self, bounds: Size) -> Result<(), SceneError> {
        let compiled = CompiledScene::compile(
            &self.document,
            &self.catalog,
            &self.scene_name,
            &self.scene_params,
            bounds,
        )?;
        self.bounds = bounds;
        self.compiled = compiled;
        self.resolution_count += 1;
        self.last_focused = None;
        self.last_hovered = None;
        self.last_active.clear();
        Ok(())
    }

    /// Updates one typed parameter of a declared instance and re-resolves the
    /// scene while keeping the registered resources untouched.
    ///
    /// Only an instance resolved in a visible layer of the current scene is
    /// addressable. Instances in invisible layers (or nested inside component
    /// definitions) are refused with `SceneError::UnknownInstance` before any
    /// mutation. Validation and resolution are atomic: on error the previous
    /// value, compiled scene and resolution counter are restored/unchanged.
    pub fn set_instance_param(
        &mut self,
        instance_id: &str,
        name: &str,
        value: ParamValue,
    ) -> Result<(), SceneError> {
        let layer_id = self
            .compiled
            .layers
            .iter()
            .find(|layer| {
                layer
                    .instances
                    .iter()
                    .any(|instance| instance.id == instance_id)
            })
            .map(|layer| layer.id.clone())
            .ok_or_else(|| SceneError::UnknownInstance {
                instance: instance_id.to_string(),
            })?;
        let previous = {
            let Some(scene) = self.document.scenes.get_mut(&self.scene_name) else {
                return Err(SceneError::UnknownScene {
                    scene: self.scene_name.clone(),
                });
            };
            let Some(layer) = scene.layers.iter_mut().find(|layer| layer.id == layer_id) else {
                return Err(SceneError::UnknownInstance {
                    instance: instance_id.to_string(),
                });
            };
            let Some(params) = find_instance_params(&mut layer.root, instance_id) else {
                return Err(SceneError::UnknownInstance {
                    instance: instance_id.to_string(),
                });
            };
            params.insert(name.to_string(), value)
        };
        let compiled = match CompiledScene::compile(
            &self.document,
            &self.catalog,
            &self.scene_name,
            &self.scene_params,
            self.bounds,
        ) {
            Ok(compiled) => compiled,
            Err(error) => {
                if let Some(scene) = self.document.scenes.get_mut(&self.scene_name)
                    && let Some(layer) = scene.layers.iter_mut().find(|layer| layer.id == layer_id)
                    && let Some(params) = find_instance_params(&mut layer.root, instance_id)
                {
                    match previous {
                        Some(previous) => {
                            params.insert(name.to_string(), previous);
                        }
                        None => {
                            params.remove(name);
                        }
                    }
                }
                return Err(error);
            }
        };
        self.compiled = compiled;
        self.resolution_count += 1;
        Ok(())
    }

    /// Bridges platform focus/reset lifecycle into the interaction state before
    /// processing this frame's semantic events. Call on every update.
    pub fn synchronize_input(&mut self, input: &Input) -> bool {
        let ready = self.interaction.synchronize_input(input);
        if !ready {
            self.last_focused = None;
            self.last_hovered = None;
            self.last_active.clear();
        }
        ready
    }

    /// Runs one interaction transaction through GPE's `ui::resolved` kernel.
    pub fn update(&mut self, input: UiInput<'_>) -> Result<SceneOutput, SceneError> {
        let active_layer = &self.compiled.layers[self.compiled.active_layer_index];
        let output = resolved::update(&mut self.interaction, input, &active_layer.targets)?;

        self.last_focused = output.focused;
        self.last_hovered = output.hovered;
        self.last_active.clear();
        let mut active_names = Vec::new();
        for instance in &active_layer.instances {
            let Some(ui_id) = instance.ui_id else {
                continue;
            };
            if output.active(ui_id) {
                self.last_active.push(ui_id);
                active_names.push(instance.id.clone());
            }
        }

        let find_instance = |id: UiId| {
            active_layer
                .instances
                .iter()
                .find(|instance| instance.ui_id == Some(id))
        };
        let focused = output
            .focused
            .and_then(find_instance)
            .map(|instance| instance.id.clone());
        let hovered = output
            .hovered
            .and_then(find_instance)
            .map(|instance| instance.id.clone());
        let activation = output.activation.and_then(|activation| {
            find_instance(activation.id).map(|instance| SceneActivation {
                instance_id: instance.id.clone(),
                action: instance.action.clone().unwrap_or_default(),
                component: instance.component.clone(),
                rect: instance.rect,
            })
        });

        Ok(SceneOutput {
            focused,
            hovered,
            active: active_names,
            activation,
            cancelled: output.cancelled,
            active_layer: active_layer.id.clone(),
        })
    }

    /// Paints the resolved scene. No document parsing, image decoding or
    /// generator invocation happens here.
    pub fn draw(&mut self, framebuffer: &mut Framebuffer) {
        let focused = self.last_focused;
        let hovered = self.last_hovered;
        let active = &self.last_active;
        let compiled = &self.compiled;
        let catalog = &mut self.catalog;
        for layer in &compiled.layers {
            for node in &layer.nodes {
                let visual = VisualState {
                    selected: node.selected,
                    focused: node.owner_ui_id.is_some() && node.owner_ui_id == focused,
                    hovered: node.owner_ui_id.is_some() && node.owner_ui_id == hovered,
                    pressed: node.owner_ui_id.is_some_and(|id| active.contains(&id)),
                    disabled: node.disabled,
                };
                draw_node(framebuffer, catalog, node, &visual);
            }
        }
    }

    /// Resolved geometry and stable target identities.
    pub fn layout(&self) -> &SceneLayout {
        &self.compiled.layout
    }

    pub fn targets(&self) -> &[ResolvedTargetInfo] {
        &self.compiled.layout.targets
    }

    pub fn document(&self) -> &SceneDocument {
        &self.document
    }

    pub fn catalog(&self) -> &ResourceCatalog {
        &self.catalog
    }

    pub fn scene_name(&self) -> &str {
        &self.scene_name
    }

    pub fn active_layer(&self) -> &str {
        &self.compiled.layout.active_layer
    }

    pub fn metrics(&self) -> SceneMetrics {
        let instances = self
            .compiled
            .layers
            .iter()
            .map(|layer| layer.instances.len())
            .sum();
        let nodes = self
            .compiled
            .layers
            .iter()
            .map(|layer| layer.nodes.len())
            .sum();
        SceneMetrics {
            layers: self.compiled.layers.len(),
            nodes,
            instances,
            targets: self.compiled.layout.targets.len(),
            generator_calls: self.compiled.generator_calls,
            resolutions: self.resolution_count,
        }
    }
}

fn find_instance_params<'a>(
    node: &'a mut NodeDef,
    instance_id: &str,
) -> Option<&'a mut BTreeMap<String, ParamValue>> {
    let matches_id = node.id == instance_id;
    match &mut node.kind {
        NodeKind::Instance { params, .. } if matches_id => Some(params),
        NodeKind::Group { children } => {
            for child in children {
                if let Some(params) = find_instance_params(child, instance_id) {
                    return Some(params);
                }
            }
            None
        }
        _ => None,
    }
}

fn draw_node(
    framebuffer: &mut Framebuffer,
    catalog: &mut ResourceCatalog,
    node: &DrawNode,
    visual: &VisualState,
) {
    match &node.paint {
        PaintKind::Rect {
            fill,
            stroke,
            border_width,
        } => {
            framebuffer.fill_rect(
                node.rect.x,
                node.rect.y,
                node.rect.width,
                node.rect.height,
                fill.resolve(visual),
            );
            if let Some(stroke) = stroke {
                draw_border(
                    framebuffer,
                    node.rect,
                    stroke.resolve(visual),
                    *border_width,
                );
            }
        }
        PaintKind::Image {
            asset,
            region,
            fit,
            filter,
        } => {
            if let Some(image) = catalog.image(asset) {
                match region {
                    Some(region) => {
                        framebuffer.draw_image_region_fit(image, *region, node.rect, *fit, *filter)
                    }
                    None => framebuffer.draw_image_fit(image, node.rect, *fit, *filter),
                }
            }
        }
        PaintKind::Text {
            text,
            color,
            font,
            px,
            align,
        } => {
            let _ = px;
            let color = color.resolve(visual);
            if let Some(font_resource) = catalog.font_mut(font) {
                match font_resource {
                    FontResource::Bitmap { font, scale } => {
                        let renderer = TextRenderer::new(*font);
                        let (text_width, _) = renderer.text_size(text, *scale);
                        let x = aligned_x(node.rect, text_width, *align);
                        renderer.draw_scaled(framebuffer, x, node.rect.y, text, *scale, color);
                    }
                    #[cfg(feature = "outline-fonts")]
                    FontResource::Outline(outline) => {
                        let mut bounds = node.rect;
                        let measured = outline.measure(text, *px, bounds);
                        let offset = match align {
                            TextAlign::Left => 0,
                            TextAlign::Center => {
                                ((i64::from(bounds.width) - i64::from(measured.width)) / 2).max(0)
                            }
                            TextAlign::Right => {
                                (i64::from(bounds.width) - i64::from(measured.width)).max(0)
                            }
                        };
                        let offset = offset.min(i64::from(bounds.width)) as u32;
                        bounds.x = bounds.x.saturating_add(offset as i32);
                        outline.draw(framebuffer, text, *px, bounds, color);
                    }
                }
            }
        }
        PaintKind::Procedural { commands } => {
            for command in commands {
                match command {
                    ProceduralCommand::FillRect { rect, color } => {
                        framebuffer.fill_rect(rect.x, rect.y, rect.width, rect.height, *color);
                    }
                    ProceduralCommand::BorderRect { rect, color, width } => {
                        draw_border(framebuffer, *rect, *color, *width)
                    }
                    ProceduralCommand::FillCircle {
                        center,
                        radius,
                        color,
                    } => framebuffer.fill_circle(center.0, center.1, *radius, *color),
                    ProceduralCommand::Circle {
                        center,
                        radius,
                        color,
                    } => framebuffer.draw_circle(center.0, center.1, *radius, *color),
                    ProceduralCommand::Line { from, to, color } => {
                        framebuffer.draw_line(from.0, from.1, to.0, to.1, *color);
                    }
                    ProceduralCommand::Image {
                        asset,
                        region,
                        rect,
                        fit,
                        filter,
                    } => {
                        if let Some(image) = catalog.image(asset) {
                            match region {
                                Some(region) => framebuffer
                                    .draw_image_region_fit(image, *region, *rect, *fit, *filter),
                                None => framebuffer.draw_image_fit(image, *rect, *fit, *filter),
                            }
                        }
                    }
                }
            }
        }
    }
}

fn draw_border(framebuffer: &mut Framebuffer, rect: Rect, color: Pixel, width: u32) {
    for inset in 0..width {
        let inset = i64::from(inset);
        let width_left = i64::from(rect.width) - inset * 2;
        let height_left = i64::from(rect.height) - inset * 2;
        if width_left <= 0 || height_left <= 0 {
            break;
        }
        let x = i64::from(rect.x).saturating_add(inset);
        let y = i64::from(rect.y).saturating_add(inset);
        framebuffer.draw_rect(
            x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
            y.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
            width_left as u32,
            height_left as u32,
            color,
        );
    }
}

fn aligned_x(rect: Rect, content_width: u32, align: TextAlign) -> i32 {
    let offset = match align {
        TextAlign::Left => 0,
        TextAlign::Center => (i64::from(rect.width) - i64::from(content_width)) / 2,
        TextAlign::Right => i64::from(rect.width) - i64::from(content_width),
    };
    let x = i64::from(rect.x) + offset;
    x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

fn resolve_size(size: &SizeDef, parent: Rect, node: &str) -> Result<(u32, u32), SceneError> {
    let width = resolve_length(size.width, parent.width, node, "width")?;
    let height = resolve_length(size.height, parent.height, node, "height")?;
    if width == 0 || height == 0 || width > MAX_LAYOUT_EXTENT || height > MAX_LAYOUT_EXTENT {
        return Err(SceneError::InvalidSize {
            node: node.to_string(),
            width,
            height,
        });
    }
    Ok((width, height))
}

fn resolve_length(
    length: Length,
    parent_extent: u32,
    node: &str,
    axis: &str,
) -> Result<u32, SceneError> {
    match length {
        Length::Px(px) => Ok(px),
        Length::Percent(percent) => {
            if !percent.is_finite() || percent <= 0.0 {
                return Err(SceneError::InvalidValue {
                    field: format!("{node}.{axis}"),
                    message: format!("invalid percentage {percent}"),
                });
            }
            let value = f64::from(parent_extent) * percent / 100.0;
            if !value.is_finite() || value <= 0.0 || value > f64::from(MAX_LAYOUT_EXTENT) {
                return Err(SceneError::InvalidValue {
                    field: format!("{node}.{axis}"),
                    message: format!("percentage {percent}% resolves out of range"),
                });
            }
            Ok(value.round() as u32)
        }
    }
}

fn place(parent: Rect, width: u32, height: u32, placement: Placement) -> Rect {
    let parent_width = i64::from(parent.width);
    let parent_height = i64::from(parent.height);
    let child_width = i64::from(width);
    let child_height = i64::from(height);
    let base_x = match placement.anchor {
        Anchor::TopLeft | Anchor::LeftCenter | Anchor::BottomLeft => 0,
        Anchor::TopCenter | Anchor::Center | Anchor::BottomCenter => {
            (parent_width - child_width) / 2
        }
        Anchor::TopRight | Anchor::RightCenter | Anchor::BottomRight => parent_width - child_width,
    };
    let base_y = match placement.anchor {
        Anchor::TopLeft | Anchor::TopCenter | Anchor::TopRight => 0,
        Anchor::LeftCenter | Anchor::Center | Anchor::RightCenter => {
            (parent_height - child_height) / 2
        }
        Anchor::BottomLeft | Anchor::BottomCenter | Anchor::BottomRight => {
            parent_height - child_height
        }
    };
    let x = i64::from(parent.x)
        .saturating_add(base_x)
        .saturating_add(i64::from(placement.x));
    let y = i64::from(parent.y)
        .saturating_add(base_y)
        .saturating_add(i64::from(placement.y));
    Rect {
        x: x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        y: y.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        width,
        height,
    }
}

fn stable_ui_id(scene: &str, path: &str) -> UiId {
    let mut hash = 0xcbf29ce484222325_u64;
    for part in [scene, path] {
        for byte in part.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    if hash == UiId::ROOT.raw() {
        hash = hash.wrapping_add(1);
    }
    UiId::from_stable(hash).expect("perturbed hash is not the reserved root id")
}

fn resolve_state_color(
    base: &ColorBinding,
    states: &BTreeMap<StateKey, ColorBinding>,
    params: &BTreeMap<String, ParamValue>,
    context: &str,
) -> Result<StateColor, SceneError> {
    let base = resolve_color(base, params, context)?;
    let mut resolved_states = [None; 5];
    for (key, binding) in states {
        let index = match key {
            StateKey::Hovered => 0,
            StateKey::Selected => 1,
            StateKey::Focused => 2,
            StateKey::Pressed => 3,
            StateKey::Disabled => 4,
        };
        resolved_states[index] = Some(resolve_color(binding, params, context)?);
    }
    Ok(StateColor {
        base,
        states: resolved_states,
    })
}

fn resolve_text(
    binding: &TextBinding,
    params: &BTreeMap<String, ParamValue>,
    context: &str,
) -> Result<String, SceneError> {
    match binding {
        TextBinding::Literal(text) => Ok(text.clone()),
        TextBinding::Param(reference) => {
            let value = require_param(&reference.param, params, context, ParamKind::Text)?;
            if let ParamValue::Text(text) = value {
                Ok(text.clone())
            } else {
                unreachable!("require_param validated kind")
            }
        }
    }
}

fn resolve_color(
    binding: &ColorBinding,
    params: &BTreeMap<String, ParamValue>,
    context: &str,
) -> Result<Pixel, SceneError> {
    match binding {
        ColorBinding::Literal(value) => parse_color(value),
        ColorBinding::Param(reference) => {
            let value = require_param(&reference.param, params, context, ParamKind::Color)?;
            if let ParamValue::Color(color) = value {
                parse_color(color)
            } else {
                unreachable!("require_param validated kind")
            }
        }
    }
}

fn resolve_bool(
    binding: &BoolBinding,
    params: &BTreeMap<String, ParamValue>,
    context: &str,
) -> Result<bool, SceneError> {
    match binding {
        BoolBinding::Literal(value) => Ok(*value),
        BoolBinding::Param(reference) => {
            let value = require_param(&reference.param, params, context, ParamKind::Bool)?;
            if let ParamValue::Bool(flag) = value {
                Ok(*flag)
            } else {
                unreachable!("require_param validated kind")
            }
        }
    }
}

fn resolve_seed(
    binding: &NumberBinding,
    params: &BTreeMap<String, ParamValue>,
    context: &str,
) -> Result<u64, SceneError> {
    let number = match binding {
        NumberBinding::Literal(value) => *value,
        NumberBinding::Param(reference) => {
            let value = require_param(&reference.param, params, context, ParamKind::Number)?;
            if let ParamValue::Number(number) = value {
                *number
            } else {
                unreachable!("require_param validated kind")
            }
        }
    };
    if !number.is_finite() || number < 0.0 || number.fract() != 0.0 || number > u64::MAX as f64 {
        return Err(SceneError::InvalidSeed {
            value: number.to_string(),
        });
    }
    Ok(number as u64)
}

fn resolve_region(
    binding: &RegionBinding,
    params: &BTreeMap<String, ParamValue>,
    asset: &str,
    image: &crate::Image,
) -> Result<ImageRegion, SceneError> {
    let region = match binding {
        RegionBinding::Literal(region) => *region,
        RegionBinding::Param(reference) => {
            let value = require_param(&reference.param, params, asset, ParamKind::Region)?;
            if let ParamValue::Region(region) = value {
                *region
            } else {
                unreachable!("require_param validated kind")
            }
        }
    };
    let image_region = ImageRegion::new(region.x, region.y, region.width, region.height);
    validate_image_region(asset, Some(image_region), image.width(), image.height())?;
    Ok(image_region)
}

fn validate_image_region(
    asset: &str,
    region: Option<ImageRegion>,
    image_width: u32,
    image_height: u32,
) -> Result<(), SceneError> {
    let Some(region) = region else {
        return Ok(());
    };
    let right = u64::from(region.x) + u64::from(region.width);
    let bottom = u64::from(region.y) + u64::from(region.height);
    if region.width == 0
        || region.height == 0
        || right > u64::from(image_width)
        || bottom > u64::from(image_height)
    {
        return Err(SceneError::InvalidRegion {
            asset: asset.to_string(),
            message: format!(
                "region ({}, {}, {}, {}) exceeds image {}x{}",
                region.x, region.y, region.width, region.height, image_width, image_height
            ),
        });
    }
    Ok(())
}

fn require_param<'a>(
    name: &str,
    params: &'a BTreeMap<String, ParamValue>,
    context: &str,
    expected: ParamKind,
) -> Result<&'a ParamValue, SceneError> {
    let Some(value) = params.get(name) else {
        return Err(SceneError::MissingParam {
            context: context.to_string(),
            param: name.to_string(),
        });
    };
    if value.kind() != expected {
        return Err(SceneError::ParamTypeMismatch {
            context: context.to_string(),
            param: name.to_string(),
            expected: expected.name(),
            found: value.kind_name(),
        });
    }
    Ok(value)
}

fn expect_param(
    expected: &mut BTreeMap<String, ParamKind>,
    name: &str,
    kind: ParamKind,
    context: &str,
) -> Result<(), SceneError> {
    if let Some(existing) = expected.get(name) {
        if *existing != kind {
            return Err(SceneError::ParamTypeMismatch {
                context: context.to_string(),
                param: name.to_string(),
                expected: existing.name(),
                found: kind.name(),
            });
        }
    } else {
        expected.insert(name.to_string(), kind);
    }
    Ok(())
}

fn collect_color_binding(
    binding: &ColorBinding,
    expected: &mut BTreeMap<String, ParamKind>,
    context: &str,
) -> Result<(), SceneError> {
    if let ColorBinding::Param(reference) = binding {
        expect_param(expected, &reference.param, ParamKind::Color, context)?;
    }
    Ok(())
}

fn collect_node_params(
    node: &NodeDef,
    expected: &mut BTreeMap<String, ParamKind>,
    context: &str,
) -> Result<(), SceneError> {
    match &node.kind {
        NodeKind::Group { children } => {
            for child in children {
                collect_node_params(child, expected, context)?;
            }
        }
        NodeKind::Instance { .. } => {}
        NodeKind::Rect {
            fill,
            fill_states,
            stroke,
            stroke_states,
            ..
        } => {
            collect_color_binding(fill, expected, context)?;
            for binding in fill_states.values() {
                collect_color_binding(binding, expected, context)?;
            }
            if let Some(stroke) = stroke {
                collect_color_binding(stroke, expected, context)?;
            }
            for binding in stroke_states.values() {
                collect_color_binding(binding, expected, context)?;
            }
        }
        NodeKind::Image { region, .. } => {
            if let Some(RegionBinding::Param(reference)) = region {
                expect_param(expected, &reference.param, ParamKind::Region, context)?;
            }
        }
        NodeKind::Text {
            text,
            color,
            color_states,
            ..
        } => {
            if let TextBinding::Param(reference) = text {
                expect_param(expected, &reference.param, ParamKind::Text, context)?;
            }
            collect_color_binding(color, expected, context)?;
            for binding in color_states.values() {
                collect_color_binding(binding, expected, context)?;
            }
        }
        NodeKind::Procedural { seed, .. } => {
            if let NumberBinding::Param(reference) = seed {
                expect_param(expected, &reference.param, ParamKind::Number, context)?;
            }
        }
    }
    Ok(())
}

fn validate_supplied_params(
    expected: &BTreeMap<String, ParamKind>,
    supplied: &BTreeMap<String, ParamValue>,
    context: &str,
    allow_reserved_booleans: bool,
) -> Result<(), SceneError> {
    for (name, value) in supplied {
        let is_reserved = allow_reserved_booleans && (name == "selected" || name == "disabled");
        let expected_kind = if is_reserved {
            Some(ParamKind::Bool)
        } else {
            expected.get(name).copied()
        };
        match expected_kind {
            Some(kind) => {
                if value.kind() != kind {
                    return Err(SceneError::ParamTypeMismatch {
                        context: context.to_string(),
                        param: name.clone(),
                        expected: kind.name(),
                        found: value.kind_name(),
                    });
                }
            }
            None => {
                return Err(SceneError::UnknownParam {
                    context: context.to_string(),
                    param: name.clone(),
                });
            }
        }
    }
    for (name, kind) in expected {
        let Some(value) = supplied.get(name) else {
            return Err(SceneError::MissingParam {
                context: context.to_string(),
                param: name.clone(),
            });
        };
        if value.kind() != *kind {
            return Err(SceneError::ParamTypeMismatch {
                context: context.to_string(),
                param: name.clone(),
                expected: kind.name(),
                found: value.kind_name(),
            });
        }
    }
    Ok(())
}

fn validate_instance_params(
    component: &str,
    component_def: &ComponentDef,
    supplied: &BTreeMap<String, ParamValue>,
) -> Result<(), SceneError> {
    let mut expected = BTreeMap::new();
    collect_node_params(&component_def.root, &mut expected, component)?;
    for reserved in ["selected", "disabled"] {
        if let Some(kind) = expected.get(reserved)
            && *kind != ParamKind::Bool
        {
            return Err(SceneError::ParamTypeMismatch {
                context: component.to_string(),
                param: reserved.to_string(),
                expected: "bool",
                found: kind.name(),
            });
        }
    }
    validate_supplied_params(&expected, supplied, component, true)
}

fn validate_scene_params(
    scene_name: &str,
    scene: &SceneDef,
    supplied: &BTreeMap<String, ParamValue>,
) -> Result<(), SceneError> {
    let mut expected = BTreeMap::new();
    for layer in &scene.layers {
        collect_layer_params(layer, &mut expected, scene_name)?;
    }
    validate_supplied_params(&expected, supplied, scene_name, false)
}

fn collect_layer_params(
    layer: &LayerDef,
    expected: &mut BTreeMap<String, ParamKind>,
    context: &str,
) -> Result<(), SceneError> {
    if let Some(BoolBinding::Param(reference)) = &layer.visible {
        expect_param(expected, &reference.param, ParamKind::Bool, context)?;
    }
    collect_node_params(&layer.root, expected, context)
}

fn fit_to_gpe(fit: super::definition::FitDef) -> ImageFit {
    match fit {
        super::definition::FitDef::Contain => ImageFit::Contain,
        super::definition::FitDef::Cover => ImageFit::Cover,
        super::definition::FitDef::Stretch => ImageFit::Stretch,
    }
}

fn filter_to_gpe(filter: super::definition::FilterDef) -> ImageFilter {
    match filter {
        super::definition::FilterDef::Nearest => ImageFilter::Nearest,
        super::definition::FilterDef::Linear => ImageFilter::Linear,
    }
}

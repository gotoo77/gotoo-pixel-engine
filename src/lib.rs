mod audio;
mod audio_wav;
mod bitmap_font;
#[cfg(not(target_arch = "wasm32"))]
mod capture_mirror;
#[cfg(target_arch = "wasm32")]
mod capture_mirror_stub;
mod control;
#[cfg(feature = "diagnostics")]
mod diagnostics;
pub mod framebuffer;
mod gamepad;
mod gamepad_profile;
mod image;
mod image_fit;
mod input;
#[cfg(feature = "outline-fonts")]
mod outline_font_stack;
#[cfg(feature = "outline-fonts")]
pub mod outline_text;
mod pixel;
mod pixel_game_host;
mod platform;
mod presentation;
mod renderer;
mod sfx_manifest;
pub mod shell;
mod sprite;
mod storage;
mod text;
pub mod ui;
mod viewport;
mod window_icon;

pub use audio::{
    Audio, AudioBus, AudioError, NoopAudio, PlaybackId, PlaybackState, SoundBank, SoundId,
};
pub use audio_wav::pcm16_mono_wav;
pub use bitmap_font::{BitmapFont, BitmapGlyph, BitmapTextRenderer};
#[cfg(not(target_arch = "wasm32"))]
pub use capture_mirror::ObsMirrorGame;
#[cfg(target_arch = "wasm32")]
pub use capture_mirror_stub::ObsMirrorGame;
pub use control::{
    ActionId, AxisDirection, BindingSlot, ConfigurationError, ControlAction, ControlBinding,
    ControlConfiguration, ControlContext, ControlMap, FixedAxisBinding,
};
#[cfg(all(feature = "diagnostics-fault-injection", not(target_arch = "wasm32")))]
#[doc(hidden)]
pub use diagnostics::fault_injection as diagnostics_fault_probe;
#[cfg(feature = "diagnostics")]
pub use diagnostics::{
    AdapterBackend, AdapterDeviceType, AdapterFacts, AudioBackend, AudioBackendError,
    AudioErrorCategory, AudioInitializationOutcome, AudioSummary, Availability, BuildProfile,
    BuildProvenance, CollectionMode, DeviceLostObservation, DeviceLostReason, DiagnosticEvent,
    DiagnosticEventKind, DiagnosticField, DiagnosticObservation, DiagnosticProducer,
    DiagnosticReadKind, DiagnosticSection, EngineDiagnostics, EngineDiagnosticsHandle,
    EngineDiagnosticsRegistration, EventHistory, Freshness, ObservationStamp, OpaqueText,
    PanicStrategy, PresentObservation, RendererIncarnation, RendererLifecycle,
    RendererObservations, RendererRecord, RendererRole, RendererSource, RepresentationKind,
    RuntimeLifecycle, RuntimeOutcome, RuntimeState, SaturatingCounter, StaleReason,
    SurfaceAlphaMode, SurfaceConfiguration, SurfaceFailure, SurfaceFormat, SurfacePresentMode,
    TargetFamily, WgpuErrorCategory,
};
pub use framebuffer::{Font, Framebuffer};
pub use gamepad_profile::{AxisCalibration, GamepadProfile, TriggerCalibration};
pub use image::{Image, ImageError, ImageRegion};
pub use image_fit::{ImageFilter, ImageFit};
pub use input::{
    ButtonState, GamepadAxis, GamepadButton, GamepadCapabilities, GamepadCapability,
    GamepadConnectionEvent, GamepadDeviceInfo, GamepadId, GamepadMappingSource, Input, Key,
    MouseButton, TextInputEvent, Touch, TouchPhase,
};
#[cfg(feature = "outline-fonts")]
pub use outline_font_stack::{OutlineFontRun, OutlineFontStack};
pub use pixel::Pixel;
pub use pixel_game_host::PixelGameHost;
#[cfg(feature = "diagnostics")]
pub use platform::run_with_diagnostics;
pub use platform::{
    EngineConfig, EngineError, Frame, Game, GameResult, ToolFrame, ToolWindowConfig,
    ToolWindowMode, fullscreen_control_supported, request_fullscreen, run, tool_window_supported,
};
pub use presentation::{
    PixelFitPresentation, PixelPresentation, present_pixel_surface, present_pixel_surface_fit,
};
pub use sfx_manifest::SfxManifest;
pub use sprite::{Sprite, SpriteError};
pub use storage::{LocalStorage, NoopStorage, StorageError, open_platform_storage};
pub use text::TextRenderer;
pub use viewport::{MAX_SPLIT_VIEWS, Rect, Size, Viewport, split_view_layout};
pub use window_icon::{set_window_icon, set_window_icon_png};

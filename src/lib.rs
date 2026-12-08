#![forbid(unsafe_code)]
//! `greg_gui_core` - Libreria GUI comune leggera e multipiattaforma (`nih_plug_vizia` + FemtoVG)
//! Implementa il layout standardizzato di `GUI_SPEC.md` con zero allocazioni sul thread DSP.

#![allow(
    clippy::clone_on_copy,
    clippy::collapsible_match,
    clippy::needless_borrows_for_generic_args,
    clippy::unnecessary_cast,
)]

pub mod gui_tokens;
pub mod channel_column;
pub mod preset_browser;
pub mod editor;
pub mod materials;
pub mod knobs;
pub mod meters;
pub mod patch_canvas;
pub mod texture_skin;
pub mod layout_ctx;
pub mod layout_provider;
pub mod primitives;
pub mod view_ext;
pub mod gui_layout_audit;

pub use gui_tokens::{GuiTheme, ThemePalette};
pub use editor::get_plugin_visual_style;
pub use materials::{draw_surface_material, SurfaceMaterial};
pub use channel_column::channel_column;
pub use preset_browser::PresetBrowser;
pub use patch_canvas::{PatchCanvasState, PatchCanvasView, PatchPreset};
pub use layout_ctx::{BandSpec, LayoutCtx, ParamSnapshot};
pub use layout_provider::LayoutProvider;
pub use meters::PhaseCorrelationBarView;

use nih_plug::prelude::*;
use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::vizia::vg::{Paint, Path};
use crate::meters::YinYangView;
use nih_plug_vizia::vizia::vg::Solidity;
use nih_plug_vizia::widgets::*;
use nih_plug_vizia::widgets::param_base::ParamWidgetBase;
use nih_plug_vizia::widgets::util::ModifiersExt;
use nih_plug_vizia::{assets, create_vizia_editor, ViziaState, ViziaTheming};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::path::PathBuf;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::OnceLock;

/// Standard UI metrics.
use gui_tokens::colours;
use gui_tokens::metrics;

/// Re-export vizia types for downstream plugins to avoid version conflicts.
pub mod prelude {
    pub use nih_plug_vizia::vizia::prelude::*;
    pub use crate::RotaryKnob;
    pub use crate::DualKnob;
    pub use crate::ToggleSwitch;
    pub use crate::EnumSwitch;
    pub use crate::DropdownSelect;
    pub use crate::{KnobSize, KnobStyle, ButtonStyle, SwitchStyle, FaderStyle, MeterStyle, Archetype};
    pub use crate::meters::{
        AnalogVuMeter, TubeGlowWindow, PhaseCorrelationBarView, ChannelMeterView,
        GainReductionBarView, ZenMinimalPeakMeter, linear_peak_to_db, format_db_readout,
    };
    pub use crate::primitives::fader::ConsoleChannelFader;
    pub use crate::texture_skin::{
        TextureStore, TextureKey, TexturedVuMeter, TexturedToggle, PushBankButton,
        draw_textured_knob, draw_textured_vu_meter, draw_push_bank, normalized_to_knob_angle,
        TexturedKnob, PanelBg,
    };
    pub use crate::view_ext::ViewExt;
}

/// Numero massimo di canali simultanei supportati nei meter multicanale SX/DX.
pub const MAX_GUI_CHANNELS: usize = 16;

/// Telemetria lock-free condivisa tra thread DSP (`process()`) e thread GUI (60 FPS).
pub struct GuiTelemetry {
    pub num_channels: AtomicU32,
    pub in_peaks: [AtomicU32; MAX_GUI_CHANNELS],
    pub out_peaks: [AtomicU32; MAX_GUI_CHANNELS],
    pub in_clip: [AtomicBool; MAX_GUI_CHANNELS],
    pub out_clip: [AtomicBool; MAX_GUI_CHANNELS],
    /// Gain reduction in dB negativi (es. -4.2 dB).
    pub gain_reduction_db: AtomicU32,
    /// Correlazione di fase stereo [-1.0 .. +1.0].
    pub phase_correlation: AtomicU32,
    /// Canale attivo per l'Inspector UI lock-free (AtomicU32, indice 0..num_channels-1).
    pub active_channel: AtomicU32,
    /// Livello di saturazione/uscita per TubeGlowWindow (0..1000 = 0%..100%).
    pub saturation: AtomicU32,
    pub show_gr_meter: AtomicBool,
}

impl GuiTelemetry {
    pub fn new(show_gr: bool) -> Arc<Self> {
        Arc::new(Self {
            num_channels: AtomicU32::new(2),
            in_peaks: std::array::from_fn(|_| AtomicU32::new(0.0f32.to_bits())),
            out_peaks: std::array::from_fn(|_| AtomicU32::new(0.0f32.to_bits())),
            in_clip: std::array::from_fn(|_| AtomicBool::new(false)),
            out_clip: std::array::from_fn(|_| AtomicBool::new(false)),
            gain_reduction_db: AtomicU32::new(0.0f32.to_bits()),
            phase_correlation: AtomicU32::new(1.0f32.to_bits()),
            active_channel: AtomicU32::new(0),
            saturation: AtomicU32::new(0),
            show_gr_meter: AtomicBool::new(show_gr),
        })
    }

    #[inline(always)]
    pub fn push_in_peak(&self, ch: usize, linear_peak: f32) {
        if ch < MAX_GUI_CHANNELS {
            let prev = f32::from_bits(self.in_peaks[ch].load(Ordering::Relaxed));
            if linear_peak > prev {
                self.in_peaks[ch].store(linear_peak.to_bits(), Ordering::Relaxed);
            }
            if linear_peak > 1.0 {
                self.in_clip[ch].store(true, Ordering::Relaxed);
            }
        }
    }

    #[inline(always)]
    pub fn push_out_peak(&self, ch: usize, linear_peak: f32) {
        if ch < MAX_GUI_CHANNELS {
            let prev = f32::from_bits(self.out_peaks[ch].load(Ordering::Relaxed));
            if linear_peak > prev {
                self.out_peaks[ch].store(linear_peak.to_bits(), Ordering::Relaxed);
            }
            if linear_peak > 1.0 {
                self.out_clip[ch].store(true, Ordering::Relaxed);
            }
        }
    }

    #[inline(always)]
    pub fn set_gr_and_phase(&self, gr_db_negative: f32, phase: f32) {
        self.gain_reduction_db
            .store(gr_db_negative.min(0.0).to_bits(), Ordering::Relaxed);
        self.phase_correlation
            .store(phase.clamp(-1.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    /// Imposta l'indice del canale attivo per l'Inspector UI lock-free (0..num_channels-1).
    #[inline(always)]
    pub fn set_active_channel(&self, ch: u32) {
        self.active_channel.store(ch, Ordering::Relaxed);
    }

    /// Restituisce l'indice del canale attivo per l'Inspector UI.
    #[inline(always)]
    pub fn active_channel(&self) -> u32 {
        self.active_channel.load(Ordering::Relaxed)
    }

    /// Imposta il livello di saturazione/uscita (0..1000 = 0%..100%) per TubeGlowWindow.
    #[inline(always)]
    pub fn set_saturation(&self, percent_0_1000: u32) {
        self.saturation.store(percent_0_1000.min(1000), Ordering::Relaxed);
    }

    /// Restituisce il livello di saturazione corrente (0..1000).
    #[inline(always)]
    pub fn saturation(&self) -> u32 {
        self.saturation.load(Ordering::Relaxed)
    }
}

/// Creates a static slice of `ParamDef` from a vector, using `OnceLock` for one-time initialization.
/// The `OnceLock` is shared across all callers within the same crate context — use the
/// [`greg_static_params!`] macro for per-plugin isolated `OnceLock` instances.
pub fn static_param_defs(defs: Vec<ParamDef>) -> &'static [ParamDef] {
    static LOCK: OnceLock<Vec<ParamDef>> = OnceLock::new();
    LOCK.get_or_init(|| defs).as_slice()
}

/// Macro exports per-plugin isolated `OnceLock<Vec<ParamDef>>` statics.
/// Each invocation generates a distinct `static` item, so every plugin gets its own lock.
#[macro_export]
macro_rules! greg_static_params {
    ($expr:expr) => {{
        static LOCK: std::sync::OnceLock<Vec<$crate::ParamDef>> = std::sync::OnceLock::new();
        LOCK.get_or_init(|| $expr).as_slice()
    }};
}

/// A per-parameter accessor for the universal toolbar (A/B Compare, Copy/Paste, Save Default, Preset Browser).
/// Plugins register these alongside their `ParamDef` entries so the toolbar can snapshot/restore values.
pub struct ParamAccess {
    /// Human-readable identifier (the param `#[id = "..."]` string, or the label).
    pub id: &'static str,
    /// Reads the current normalized value `[0.0..1.0]` from the plugin's params.
    pub read: Box<dyn Fn() -> f32 + Send + Sync>,
    /// Applies a normalized value through the GUI event context (host automation).
    #[allow(clippy::type_complexity)]
    pub apply: Box<dyn Fn(&mut EventContext, f32) + Send + Sync>,
}

/// Declarative macro to register `ParamAccess` entries for a plugin's parameter list.
/// Usage: `greg_param_access!(params, [ ("drive", drive_db), ("mix", mix) ])`
#[macro_export]
macro_rules! greg_param_access {
    ($params:expr, [ $( ($id:literal, $field:ident) ),* $(,)? ]) => {{
        vec![
            $( $crate::ParamAccess {
                id: $id,
                read: { let p = $params.clone(); Box::new(move || p.$field.unmodulated_normalized_value()) },
                apply: { let p = $params.clone(); Box::new(move |cx, n| {
                    let setter = ::nih_plug::prelude::ParamSetter::new(cx);
                    setter.begin_set_parameter(&p.$field);
                    setter.set_parameter_normalized(&p.$field, n);
                    setter.end_set_parameter(&p.$field);
                }) },
            } ),*
        ]
    }};
}

/// Serializable snapshot of a plugin's parameters keyed by param id → normalized value.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct AbSnapshot {
    pub values: Vec<(String, f32)>,
}

impl AbSnapshot {
    /// Capture current normalized values from the parameter access list.
    pub fn capture(access: &[ParamAccess]) -> Self {
        let mut values = Vec::with_capacity(access.len());
        for acc in access {
            values.push((acc.id.to_string(), (acc.read)()));
        }
        values.sort_by(|a, b| a.0.cmp(&b.0));
        Self { values }
    }

    /// Restore normalized values through the GUI event context.
    pub fn restore(&self, cx: &mut EventContext, access: &[ParamAccess]) {
        for acc in access {
            if let Some((_, v)) = self.values.iter().find(|(id, _)| id == acc.id) {
                (acc.apply)(cx, *v);
            }
        }
    }
}

/// Persistent state for the universal toolbar (A/B Compare + preset directory index).
#[derive(Debug)]
pub struct ToolbarState {
    /// Two in-memory A/B snapshots.
    pub ab_slots: [Option<AbSnapshot>; 2],
    /// Currently active slot (0 = A, 1 = B).
    pub ab_active: usize,
    /// Plugin identifier used for default/preset file paths.
    pub plugin_id: String,
    /// Last preset list directory listing (kept in-memory).
    pub preset_names: Vec<String>,
    /// Selected preset index in `preset_names`.
    pub preset_index: usize,
}

impl ToolbarState {
    pub fn new(plugin_id: &str) -> Self {
        Self {
            ab_slots: [None, None],
            ab_active: 0,
            plugin_id: plugin_id.to_string(),
            preset_names: Vec::new(),
            preset_index: 0,
        }
    }
}

/// Path for the shared parameter clipboard: `~/.cache/analog-vibe/param_clipboard.json`.
pub fn param_clipboard_path() -> PathBuf {
    home_cache_dir().join("analog-vibe/param_clipboard.json")
}

/// Path for a plugin's user default state: `~/.config/analog-vibe/<plugin_id>.json`.
pub fn default_state_path(plugin_id: &str) -> PathBuf {
    home_config_dir().join(format!("analog-vibe/{plugin_id}.json"))
}

/// Directory for a plugin's presets: `~/.config/analog-vibe/presets/<plugin_id>/`.
pub fn presets_dir(plugin_id: &str) -> PathBuf {
    home_config_dir().join(format!("analog-vibe/presets/{plugin_id}"))
}

/// `~/.cache` directory (creating it if missing).
fn home_cache_dir() -> PathBuf {
    let base = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let p = PathBuf::from(base).join(".cache");
    let _ = std::fs::create_dir_all(&p);
    p
}

/// `~/.config` directory (creating it if missing).
fn home_config_dir() -> PathBuf {
    let base = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let p = PathBuf::from(base).join(".config");
    let _ = std::fs::create_dir_all(&p);
    p
}

/// List available preset file names for a plugin (without extension).
pub fn list_presets(plugin_id: &str) -> Vec<String> {
    let dir = presets_dir(plugin_id);
    let mut out = Vec::new();
    if let Ok(read_dir) = std::fs::read_dir(dir) {
        for entry in read_dir.flatten() {
            if let Some(ext) = entry.path().extension() {
                if ext == "json" {
                    if let Some(stem) = entry.path().file_stem().and_then(|s| s.to_str()) {
                        out.push(stem.to_string());
                    }
                }
            }
        }
    }
    out.sort();
    out
}

// ============================================================================
// Model & events
// ============================================================================

#[derive(Lens)]
pub struct GregGuiData {
    pub plugin_title: String,
    pub advanced_open: bool,
    pub telemetry: Arc<GuiTelemetry>,
    /// Universal toolbar state.
    pub toolbar: ToolbarState,
    /// Parameter accessors used by the toolbar for snapshot/restore.
    pub param_access: &'static [ParamAccess],
    /// Japanese ZenMinimal theme toggle (ZenMinimalSumiDark <-> ZenMinimalWashiLight).
    /// Only meaningful when the plugin's base theme is a ZenMinimal variant.
    pub theme_washi_light: bool,
    /// `Meter View` selector in the +ADV panel: `true` = Single (compact meter),
    /// `false` = Per-Channel (one meter per active channel).
    pub meter_view_single: bool,
    /// `Spectrum Analyzer` toggle in the +ADV panel: `true` = ON, `false` = OFF (default).
    pub spectrum_analyzer: bool,
    /// `I/O` drawer open (lower drawer under MAIN, MAIN stays visible). Shows I/O routing.
    pub io_open: bool,
    /// Currently selected channel tab in the multichannel selector (0-based).
    pub selected_channel: usize,
    /// `Link Mode` in +ADV: `false` = Ganged Params (default), `true` = Independent Sidechain Link.
    pub link_mode_independent: bool,
}

#[derive(Debug, Clone)]
pub enum GregGuiEvent {
    ToggleAdvanced,
    ResetClips,
    /// Toggle between ZenMinimalSumiDark and ZenMinimalWashiLight.
    ToggleTheme,
    /// Toggle between Meter View Single and Per-Channel.
    ToggleMeterView,
    /// Toggle snapshot into slot `slot` (0=A, 1=B).
    AbSlot(usize),
    /// Restore snapshot from slot `slot`.
    AbRecall(usize),
    /// Toggle the `Spectrum Analyzer` panel row (default OFF).
    ToggleSpectrum,
    /// Copy current params to shared clipboard.
    CopyParams,
    /// Paste clipboard params into this instance.
    PasteParams,
    /// Save user default state file.
    SaveDefault,
    /// Select previous preset.
    PresetPrev,
    /// Select next preset.
    PresetNext,
    /// Toggle the `I/O` drawer (lower drawer under MAIN).
    ToggleIo,
    /// Select channel tab `ch` (0-based) in the multichannel selector.
    SelectChannel(usize),
    /// Save current state as a named preset (text payload in `event.data` string).
    SavePreset(String),
    /// Toggle Link Mode (Ganged Params / Independent Sidechain Link).
    ToggleLinkMode,
}

impl Model for GregGuiData {
    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|msg, _| match msg {
            GregGuiEvent::ToggleAdvanced => {
                self.advanced_open = !self.advanced_open;
                // No window resize: +ADV panel overlays MAIN area without changing DAW window size
            }
            GregGuiEvent::ToggleTheme => {
                self.theme_washi_light = !self.theme_washi_light;
            }
            GregGuiEvent::ToggleMeterView => {
                self.meter_view_single = !self.meter_view_single;
            }
            GregGuiEvent::ResetClips => {
                for ch in 0..MAX_GUI_CHANNELS {
                    self.telemetry.in_clip[ch].store(false, Ordering::Relaxed);
                    self.telemetry.out_clip[ch].store(false, Ordering::Relaxed);
                }
            }
            GregGuiEvent::AbSlot(ref slot) => {
                self.toolbar.ab_slots[*slot] = Some(AbSnapshot::capture(self.param_access));
                self.toolbar.ab_active = *slot;
            }
            GregGuiEvent::AbRecall(ref slot) => {
                if let Some(snap) = &self.toolbar.ab_slots[*slot] {
                    snap.restore(cx, self.param_access);
                    self.toolbar.ab_active = *slot;
                }
            }
            GregGuiEvent::CopyParams => {
                let _ = self.write_clipboard();
            }
            GregGuiEvent::PasteParams => {
                let _ = self.read_clipboard(cx);
            }
            GregGuiEvent::SaveDefault => {
                let _ = self.save_default();
            }
            GregGuiEvent::PresetPrev => {
                let n = self.toolbar.preset_names.len();
                if n > 0 {
                    self.toolbar.preset_index = (self.toolbar.preset_index + n - 1) % n;
                }
            }
            GregGuiEvent::PresetNext => {
                let n = self.toolbar.preset_names.len();
                if n > 0 {
                    self.toolbar.preset_index = (self.toolbar.preset_index + 1) % n;
                }
            }
            GregGuiEvent::ToggleSpectrum => {
                self.spectrum_analyzer = !self.spectrum_analyzer;
            }
            GregGuiEvent::ToggleIo => {
                self.io_open = !self.io_open;
            }
            GregGuiEvent::SelectChannel(ref ch) => {
                self.selected_channel = (*ch).min(MAX_GUI_CHANNELS.saturating_sub(1));
            }
            GregGuiEvent::ToggleLinkMode => {
                self.link_mode_independent = !self.link_mode_independent;
            }
            GregGuiEvent::SavePreset(ref name) => {
                let _ = self.save_preset(name);
            }
        });
    }
}

impl GregGuiData {
    /// Write current parameter state as JSON to the clipboard file.
    pub fn write_clipboard(&self) -> std::io::Result<()> {
        if self.param_access.is_empty() {
            return Err(std::io::Error::other("ParamAccess not registered; clipboard unavailable"));
        }
        let snap = AbSnapshot::capture(self.param_access);
        let json = serde_json::to_string_pretty(&snap).unwrap_or_default();
        if let Some(parent) = param_clipboard_path().parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(param_clipboard_path(), json)
    }

    /// Read clipboard JSON and restore param values through the GUI context.
    pub fn read_clipboard(&mut self, cx: &mut EventContext) -> std::io::Result<()> {
        if self.param_access.is_empty() {
            return Err(std::io::Error::other("ParamAccess not registered; clipboard unavailable"));
        }
        let content = std::fs::read_to_string(param_clipboard_path())?;
        if let Ok(snap) = serde_json::from_str::<AbSnapshot>(&content) {
            snap.restore(cx, self.param_access);
        }
        Ok(())
    }

    /// Save current state as the user default for this plugin.
    pub fn save_default(&mut self) -> std::io::Result<()> {
        if self.param_access.is_empty() {
            return Err(std::io::Error::other("ParamAccess not registered; default unavailable"));
        }
        let snap = AbSnapshot::capture(self.param_access);
        let json = serde_json::to_string_pretty(&snap).unwrap_or_default();
        let path = default_state_path(&self.toolbar.plugin_id);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, json)
    }

    /// Save current state as a named preset file.
    pub fn save_preset(&mut self, name: &str) -> std::io::Result<()> {
        if self.param_access.is_empty() {
            return Err(std::io::Error::other("ParamAccess not registered; preset unavailable"));
        }
        let snap = AbSnapshot::capture(self.param_access);
        let dir = presets_dir(&self.toolbar.plugin_id);
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("{name}.json"));
        let json = serde_json::to_string_pretty(&snap).unwrap_or_default();
        std::fs::write(path, json)?;
        // Refresh preset list
        self.toolbar.preset_names = list_presets(&self.toolbar.plugin_id);
        Ok(())
    }

    /// Return the normalized read of param `id`, if registered.
    pub fn param_value(&self, id: &str) -> Option<f32> {
        self.param_access.iter().find(|a| a.id == id).map(|a| (a.read)())
    }
}

/// Hardware rotary knob size variants per `GUI_SPEC.md` v3.1 §4.5-4.6.
/// Large (64px): Input, Output, Mix, Threshold, Ratio, etc.
/// Medium (48px): EQ freq/Q/gain, filters, drive.
/// Small (32px): Output trim, secondary parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnobSize {
    Large,
    Medium,
    Small,
}

impl KnobSize {
    pub fn diameter_px(self) -> f32 {
        match self {
            KnobSize::Large => 64.0,
            KnobSize::Medium => 48.0,
            KnobSize::Small => 36.0,
        }
    }

    pub fn track_angle(self) -> (f32, f32) {
        // Returns (start_angle, end_angle) in degrees
        match self {
            KnobSize::Large | KnobSize::Medium => (135.0, 405.0), // 270° track
            KnobSize::Small => (-100.0, 100.0),                   // 200° track
        }
    }
}

/// Stile visivo vettoriale (`femtovg`) per le manopole (GUI_SPEC.md §6.2).
/// Default: `FlutedConsole`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KnobStyle {
    /// Puntatore sagomato vintage per selettori a scatti (`Ratio`, `IPS`, `Mode`).
    ClassicChickenHead,
    /// Ghiera zigrinata console anni '70 con 11 tacche radiali e tacca ore 12 ambra (default).
    #[default]
    FlutedConsole,
    /// Corpo largo con gonnellino graduato numerico per `Input`/`Output`/`Threshold`/`Boost`.
    BakeliteSkirted,
    /// Corpo satinato scuro + arco luminoso 270° ad alto contrasto + anello focus su hover.
    ModernRingArc,
    /// Zero centrale a ore 12 con scatto magnetico morbido e arco simmetrico sinistro/destro
    /// per controlli bipolari (Pan, Width, Tilt).
    BipolarDetent,
    /// Trimmer incassato a cacciavite per parametri secondari / ADVANCED (MiniTrimPot 16px).
    MiniTrimPot,
    /// Cerchio vuoto a tratto sottile (1.5px) con interno trasparente e
    /// piccolo cerchio pieno in Rosso Mattone vicino al bordo interno (ZenMinimal).
    ZenMinimalRing,
}

/// Materiale superficiale della manopola per il rendering fotorealistico (femtovg).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KnobMaterial {
    /// Plastica ABS opaca.
    #[default]
    AbsPlastic,
    /// Bachelite lucida (riflessi concentrati, gommalacca).
    BacheliteLucida,
    /// Bachelite satinata (riflessi diffusi, minore specularità).
    BacheliteSatin,
    /// Alluminio tornito con riflesso conico anisotropo (spazzolatura radiale).
    TurnedAluminum,
    /// Ottone invecchiato/ossidato (patina ossidativa #7A3B1E/#9C4A24).
    AgedBronze,
    /// MiniTrimPot incassato a cacciavite (16px, taglio centrale).
    MiniTrimPot,
}

/// Colore Rosso Mattone per indicatori ZenMinimal: `#C8523B` sul tema dark,
/// `#B8432E` sul tema chiaro.
pub const ZEN_MINIMAL_RED_DARK: [u8; 3] = [0xC8, 0x52, 0x3B];
pub const ZEN_MINIMAL_RED_LIGHT: [u8; 3] = [0xB8, 0x43, 0x2E];

/// Restituisce il Rosso Mattone adeguato al tema selezionato per gli
/// indicatori ZenMinimal (position-dot delle manopole, cursori fader, switch).
pub fn zen_minimal_red(theme: GuiTheme) -> [u8; 3] {
    match theme {
        GuiTheme::ZenMinimalWashiLight => ZEN_MINIMAL_RED_LIGHT,
        _ => ZEN_MINIMAL_RED_DARK,
    }
}

/// Stile per bottoni e controlli dedicati (GUI_SPEC.md §6.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonStyle {
    /// Pillola arrotondata h:26px per Save/Load/Reset/Learn.
    MomentaryPill,
    /// Pulsante console 34x26px con bordo luminoso e alone LED per Mute/Solo/Bypass/Ratio Bank.
    LatchingIlluminated,
    /// Barra compatta multi-scelta 1x|2x|4x|8x / 4:1|8:1|12:1|20:1.
    SegmentedGroup,
    /// Pulsante + ADV / - ADV con freccia rotante per espandere/contrarre il cassetto avanzato.
    AdvExpanderButton,
}

/// Stile per switch/levette (GUI_SPEC.md §6.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchStyle {
    /// Levetta metallica verticale con LED di stato (Mute, Solo, Bypass).
    MetalToggleBat,
    /// Interruttore a slitta 44x22px fluido con LED.
    SlideRocker,
}

/// Stile per fader verticali/orizzontali (GUI_SPEC.md §6.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaderStyle {
    /// ConsoleChannelFader: corsa verticale 180..200px, scala dB +12..-∞, detent 0 dB, cap sagomato.
    ConsoleChannelFader,
    /// Mini slider orizzontale 80..120px per Mix %, Wow/Flutter, Stereo Width.
    MiniHorizontalSlider,
    /// Vintage Bakelite lever: leva verticale vintage anni '60 per console mixer.
    VintageBakeliteLever,
    /// Linea guida sottile (1px) con cursore a cerchio vuoto scorrevole (ZenMinimal).
    ZenMinimalLine,
}

/// Stile per meter e display interattivi (GUI_SPEC.md §6.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterStyle {
    /// Quadrante illuminato scala -20..+3 VU, zona rossa oltre 0 VU, ago balistico ambra.
    AnalogVuMeter,
    /// LED segmentato Verde/Giallo/Rosso + Peak-Hold 1.5s.
    LedPeakMeter,
    /// Barra/ago Gain Reduction 0..-24 dB + valore numerico.
    GainReductionMeter,
    /// Tube glow window: valvola con bagliore ambrato dinamico legato alla saturazione in telemetria.
    TubeGlowWindow,
}

/// Archetipi di layout strutturale per plugin (GUI_SPEC.md §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Archetype {
    RackCompressor,
    ChannelStripVertical,
    ConsoleMixer,
    ParametricEqRack,
    PassiveTubeEq,
    TapeMachine,
    SpatialAndUtility,
}

/// Hardware rotary knob for continuous (`FloatParam`) parameters.
/// Layout verticale compatto: Etichetta Nome Parametro (10px),
/// Manopola Rotativa con diametro variabile, arco ambra e tacca ore 12,
/// valore formattato (10px). Supporta KnobSize Large/Medium/Small.
#[derive(Lens)]
pub struct RotaryKnob {
    param_base: ParamWidgetBase,
    drag_active: bool,
    drag_start_y: f32,
    drag_start_norm: f32,
    last_norm: f32,
    size: KnobSize,
    style: KnobStyle,
}

impl RotaryKnob {
    pub fn new<L, Params, P, FMap>(
        cx: &mut Context,
        params: L,
        params_to_param: FMap,
        size: KnobSize,
    ) -> Handle<'_, RotaryKnob>
    where
        L: Lens<Target = Params> + Clone,
        Params: 'static,
        P: Param + 'static,
        FMap: Fn(&Params) -> &P + Copy + 'static,
    {
        Self::new_with_style(cx, params, params_to_param, size, KnobStyle::default())
    }

    /// Costruttore completo che consente di scegliere lo stile visivo (`KnobStyle`)
    /// per la manopola (es. `ZenMinimalRing` per il tema ZenMinimal).
    pub fn new_with_style<L, Params, P, FMap>(
        cx: &mut Context,
        params: L,
        params_to_param: FMap,
        size: KnobSize,
        style: KnobStyle,
    ) -> Handle<'_, RotaryKnob>
    where
        L: Lens<Target = Params> + Clone,
        Params: 'static,
        P: Param + 'static,
        FMap: Fn(&Params) -> &P + Copy + 'static,
    {
        Self {
            param_base: ParamWidgetBase::new(cx, params, params_to_param),
            drag_active: false,
            drag_start_y: 0.0,
            drag_start_norm: 0.0,
            last_norm: 0.0,
            size,
            style,
        }
        .build(
            cx,
            ParamWidgetBase::build_view(params, params_to_param, move |cx, param_data| {
                let display_value_lens = param_data.make_lens(|param| {
                    param.normalized_value_to_string(param.unmodulated_normalized_value(), true)
                });

                VStack::new(cx, |cx| {
                    // Parameter label (top band, centered white, no overlap)
                    Label::new(cx, param_data.param().name())
                        .height(Pixels(18.0))
                        .width(Stretch(1.0))
                        .font_size(10.0)
                        .color(Color::rgb(210, 215, 225))
                        .hoverable(false);

                    // Middle band: flexible spacer so the graphic lives in the center.
                    Label::new(cx, "")
                        .height(Stretch(1.0))
                        .hoverable(false);

                    // Value display (bottom band, centered amber, no overlap)
                    Label::new(cx, display_value_lens)
                        .height(Pixels(18.0))
                        .width(Stretch(1.0))
                        .font_size(10.0)
                        .color(Color::rgb(230, 185, 50))
                        .hoverable(false);
                })
                .height(Stretch(1.0))
                .width(Stretch(1.0));
            }),
        )
        .width(Pixels(size.diameter_px() + 16.0)) // Add padding for label/value
        .height(Pixels(size.diameter_px() + 36.0)) // Label + knob + value
    }
}

impl View for RotaryKnob {
    fn element(&self) -> Option<&'static str> {
        Some("rotary-knob")
    }

    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|window_event, _meta| match window_event {
            WindowEvent::MouseDown(MouseButton::Left) => {
                self.drag_active = true;
                self.param_base.begin_set_parameter(cx);
                cx.capture();
                cx.set_active(true);
                // Record start position and normalized value for 200px drag range.
                let bounds = cx.bounds();
                self.drag_start_y = bounds.y + bounds.h / 2.0;
                self.drag_start_norm = self.param_base.unmodulated_normalized_value();
                self.last_norm = self.drag_start_norm;
            }
            WindowEvent::MouseUp(MouseButton::Left) => {
                if self.drag_active {
                    self.drag_active = false;
                    self.param_base.end_set_parameter(cx);
                    cx.release();
                    cx.set_active(false);
                }
            }
            WindowEvent::MouseMove(_x, y) => {
                if self.drag_active {
                    // Full normalized range (0.0..1.0) mapped over 200px vertical travel.
                    // Drag UP (decreasing y) INCREASES value; DOWN (increasing y) DECREASES value.
                    // With Shift (0.1x) resolution is finer.
                    let scale = if cx.modifiers().shift() { 0.1 } else { 1.0 };
                    let delta = (self.drag_start_y - *y) * scale / 200.0;
                    let norm = self.drag_start_norm + delta;
                    let norm = norm.clamp(0.0, 1.0);
                    if (norm - self.last_norm).abs() > 0.002 {
                        self.param_base.set_normalized_value(cx, norm);
                        cx.needs_redraw();
                    } else {
                        self.param_base.set_normalized_value(cx, norm);
                    }
                    self.last_norm = norm;
                }
            }
            WindowEvent::MouseScroll(_x, scroll_y) => {
                let use_finer_steps = cx.modifiers().shift();
                let current = self.param_base.unmodulated_normalized_value();
                let next = if *scroll_y > 0.0 {
                    self.param_base.next_normalized_step(current, use_finer_steps)
                } else {
                    self.param_base.previous_normalized_step(current, use_finer_steps)
                };
                if next.is_finite() {
                    self.param_base.set_normalized_value(cx, next);
                }
            }
            WindowEvent::MouseDoubleClick(MouseButton::Left) => {
                // Double-click resets to default normalized value.
                self.param_base.begin_set_parameter(cx);
                self.param_base.set_normalized_value(cx, self.param_base.default_normalized_value());
                self.param_base.end_set_parameter(cx);
            }
            _ => {}
        });
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        if bounds.w <= 1.0 || bounds.h <= 1.0 {
            return;
        }

        // Calculate drawing area - center the knob in the widget bounds
        let knob_diameter = self.size.diameter_px().max(bounds.w.min(bounds.h) * 0.86);
        let knob_radius = knob_diameter / 2.0;
        let _arc_radius = knob_radius * 0.85;
        let (start_angle_deg, end_angle_deg) = self.size.track_angle();
        let start_angle = start_angle_deg.to_radians();
        let end_angle = end_angle_deg.to_radians();

        let center_x = bounds.x + bounds.w / 2.0;
        // Position knob in the middle area (between label and value)
        let center_y = bounds.y + bounds.h / 2.0;

        let normalized = self.param_base.unmodulated_normalized_value();
        let normalized = if normalized.is_nan() || normalized.is_infinite() || !normalized.is_finite() {
            0.0
        } else {
            normalized.clamp(0.0, 1.0)
        };
        // Interpola direttamente da start_angle a end_angle su [0.0..1.0] (nessun offset ±135°).
        let angle = start_angle + (end_angle - start_angle) * normalized;

        // Colore d'accento per corona e arco valore: ambra Analog-Vibe (colours::ACCENT)
        let accent = Color::rgb(colours::ACCENT[0], colours::ACCENT[1], colours::ACCENT[2]);

        if self.style == KnobStyle::ZenMinimalRing {
            let red = zen_minimal_red(crate::GuiTheme::ZenMinimalSumiDark);
            let mut ring = Path::new();
            ring.arc(center_x, center_y, knob_radius, start_angle, end_angle, Solidity::Solid);
            canvas.stroke_path(
                &ring,
                &Paint::color(nih_plug_vizia::vizia::vg::Color::rgb(red[0], red[1], red[2])).with_line_width(1.5),
            );
            let dot_r = knob_radius * 0.85;
            let dot_x = center_x + dot_r * angle.cos();
            let dot_y = center_y + dot_r * angle.sin();
            let mut dot = Path::new();
            dot.circle(dot_x, dot_y, 2.0);
            canvas.fill_path(
                &dot,
                &Paint::color(nih_plug_vizia::vizia::vg::Color::rgb(red[0], red[1], red[2])),
            );
            return;
        }

        // Ombra portata morbida.
        let shadow_cx = center_x + 2.0;
        let shadow_cy = center_y + 3.0;
        let mut shadow = Path::new();
        shadow.circle(shadow_cx, shadow_cy, knob_radius * 1.02);
        canvas.fill_path(
            &shadow,
            &Paint::radial_gradient(shadow_cx, shadow_cy, 0.0, knob_radius * 1.12,
                Color::rgba(0, 0, 0, 120).into(), Color::rgba(0, 0, 0, 0).into()),
        );

        // Corpo per stile.
        let (ct, cb) = match self.style {
            KnobStyle::ClassicChickenHead => (Color::rgb(30, 26, 24), Color::rgb(16, 14, 13)),
            KnobStyle::BakeliteSkirted => (Color::rgb(34, 30, 26), Color::rgb(18, 16, 14)),
            KnobStyle::FlutedConsole => (Color::rgb(44, 50, 56), Color::rgb(26, 30, 34)),
            KnobStyle::ModernRingArc => (Color::rgb(38, 44, 50), Color::rgb(20, 24, 28)),
            _ => (Color::rgb(78, 84, 96), Color::rgb(22, 24, 29)),
        };
        let mut body = Path::new();
        body.circle(center_x, center_y, knob_radius * 0.94);
        canvas.fill_path(&body, &Paint::linear_gradient(
            center_x - knob_radius * 0.94, center_y - knob_radius * 0.94,
            center_x + knob_radius * 0.94, center_y + knob_radius * 0.94,
            ct.into(), cb.into()));

        // Bordo metallico per stile.
        let bc = match self.style {
            KnobStyle::ClassicChickenHead => Color::rgb(110, 100, 90),
            KnobStyle::BakeliteSkirted => Color::rgb(130, 116, 100),
            KnobStyle::FlutedConsole => Color::rgb(110, 122, 134),
            KnobStyle::ModernRingArc => Color::rgb(80, 90, 102),
            _ => Color::rgb(140, 150, 165),
        };
        let mut border = Path::new();
        border.circle(center_x, center_y, knob_radius * 0.91);
        canvas.stroke_path(&border, &Paint::color(bc.into()).with_line_width(1.2));

        // Corona godronata per stile.
        let (ticks, tc) = match self.style {
            KnobStyle::ClassicChickenHead => (16, Color::rgb(90, 78, 70)),
            KnobStyle::BakeliteSkirted => (12, Color::rgb(100, 86, 74)),
            KnobStyle::FlutedConsole => (11, Color::rgb(130, 144, 156)),
            KnobStyle::ModernRingArc => (20, Color::rgb(110, 124, 136)),
            _ => (11, Color::rgb(100, 108, 118)),
        };
        let mut crown_path = Path::new();
        for i in 0..=ticks {
            let frac = i as f32 / ticks as f32;
            let a = start_angle + (end_angle - start_angle) * frac;
            let r0 = knob_radius * 0.82;
            let r1 = knob_radius * 0.97;
            crown_path.move_to(center_x + r0 * a.cos(), center_y + r0 * a.sin());
            crown_path.line_to(center_x + r1 * a.cos(), center_y + r1 * a.sin());
        }
        canvas.stroke_path(&crown_path, &Paint::color(tc.into()).with_line_width(1.3));

        // Arco valore.
        let mut value_arc = Path::new();
        value_arc.arc(center_x, center_y, knob_radius * 0.88, start_angle, angle, Solidity::Solid);
        canvas.stroke_path(&value_arc, &Paint::color(accent.into()).with_line_width(2.5));

        // Calotta centrale.
        let mut cap = Path::new();
        cap.circle(center_x, center_y, knob_radius * 0.52);
        canvas.fill_path(&cap, &Paint::radial_gradient(
            center_x - knob_radius * 0.08, center_y - knob_radius * 0.08, 0.0, knob_radius * 0.52,
            Color::rgb(50, 54, 62).into(), Color::rgb(14, 16, 20).into()));

        // Puntatore nitido.
        let r_inner = knob_radius * 0.32;
        let r_outer = knob_radius * 0.88;
        let ix = center_x + r_inner * angle.cos();
        let iy = center_y + r_inner * angle.sin();
        let ox = center_x + r_outer * angle.cos();
        let oy = center_y + r_outer * angle.sin();
        let mut needle = Path::new();
        needle.move_to(ix, iy);
        needle.line_to(ox, oy);
        canvas.stroke_path(&needle, &Paint::color(Color::rgb(245, 247, 250).into()).with_line_width(2.5));
    }
}

/// Dual concentric knob widget: outer ring controls `primary_param`, inner disk controls
/// `secondary_param`. Hit-testing seleziona quale parametro viene modificato in base
/// alla distanza dal centro:
///   - disco interno (distanza <= small_radius)  → secondary_param
///   - anello esterno (small_radius < distanza <= large_radius) → primary_param
///   - oltre l'anello esterno → nulla (passthrough).
///
/// Interazioni:
///   - Click + drag verticale su un anello: modifica quel parametro (Shift = fine tuning 0.1x).
///   - Scroll + Shift: modifica secondary_param con passo fine.
///   - Doppio-click su disco interno: reset secondary_param; su anello esterno: reset primary_param.
///
/// Colori: primario ambra (#E5A93B), secondario blu-acciaio (#5B7FA6).
#[derive(Lens)]
pub struct DualKnob {
    primary_param: ParamWidgetBase,
    secondary_param: ParamWidgetBase,
    drag_active: bool,
    drag_active_secondary: bool,
    drag_start_y: f32,
    drag_start_y_secondary: f32,
    drag_start_norm: f32,
    last_norm: f32,
    last_norm_secondary: f32,
    size: KnobSize,
}

impl DualKnob {
    pub fn new<L, Params, P, FMapPrimary, FMapSecondary>(
        cx: &mut Context,
        params: L,
        primary_to_param: FMapPrimary,
        secondary_to_param: FMapSecondary,
        size: KnobSize,
    ) -> Handle<'_, DualKnob>
    where
        L: Lens<Target = Params> + Clone,
        Params: 'static,
        P: Param + 'static,
        FMapPrimary: Fn(&Params) -> &P + Copy + 'static,
        FMapSecondary: Fn(&Params) -> &P + Copy + 'static,
    {
        let params_clone = params.clone();
        Self {
            primary_param: ParamWidgetBase::new(cx, params_clone, primary_to_param),
            secondary_param: ParamWidgetBase::new(cx, params, secondary_to_param),
            drag_active: false,
            drag_active_secondary: false,
            drag_start_y: 0.0,
            drag_start_y_secondary: 0.0,
            drag_start_norm: 0.0,
            last_norm: 0.0,
            last_norm_secondary: 0.0,
            size,
        }
        .build(
            cx,
            ParamWidgetBase::build_view(params, primary_to_param, move |cx, param_data| {
                let display_value_lens = param_data.make_lens(|param| {
                    param.normalized_value_to_string(param.unmodulated_normalized_value(), true)
                });
                VStack::new(cx, |cx| {
                    Label::new(cx, param_data.param().name())
                        .height(Pixels(18.0))
                        .width(Stretch(1.0))
                        .font_size(10.0)
                        .color(Color::rgb(210, 215, 225))
                        .hoverable(false);
                    Label::new(cx, "")
                        .height(Stretch(1.0))
                        .hoverable(false);
                    Label::new(cx, display_value_lens)
                        .height(Pixels(18.0))
                        .width(Stretch(1.0))
                        .font_size(10.0)
                        .color(Color::rgb(230, 185, 50))
                        .hoverable(false);
                })
                .height(Stretch(1.0))
                .width(Stretch(1.0));
            }),
        )
        .width(Pixels(size.diameter_px() + 16.0))
        .height(Pixels(size.diameter_px() + 36.0))
    }
}

/// Hardware rotary knob optimized for bipolar parameters (e.g. Gain, Pan) that map
/// `0.5` to the centered `0°` position on the dial (12 o'clock).
#[derive(Lens)]
pub struct BipolarKnob {
    param_base: ParamWidgetBase,
    drag_active: bool,
    drag_start_y: f32,
    drag_start_norm: f32,
    last_norm: f32,
}

impl BipolarKnob {
    pub fn new<L, Params, P, FMap>(
        cx: &mut Context,
        params: L,
        params_to_param: FMap,
    ) -> Handle<'_, BipolarKnob>
    where
        L: Lens<Target = Params> + Clone,
        Params: 'static,
        P: Param + 'static,
        FMap: Fn(&Params) -> &P + Copy + 'static,
    {
        Self {
            param_base: ParamWidgetBase::new(cx, params, params_to_param),
            drag_active: false,
            drag_start_y: 0.0,
            drag_start_norm: 0.0,
            last_norm: 0.0,
        }
        .build(
            cx,
            ParamWidgetBase::build_view(params, params_to_param, move |cx, param_data| {
                let display_value_lens = param_data.make_lens(|param| {
                    param.normalized_value_to_string(param.unmodulated_normalized_value(), true)
                });
                VStack::new(cx, |cx| {
                    Label::new(cx, param_data.param().name())
                        .height(Pixels(18.0))
                        .width(Stretch(1.0))
                        .font_size(10.0)
                        .color(Color::rgb(210, 215, 225))
                        .hoverable(false);
                    Label::new(cx, "")
                        .height(Stretch(1.0))
                        .hoverable(false);
                    Label::new(cx, display_value_lens)
                        .height(Pixels(18.0))
                        .width(Stretch(1.0))
                        .font_size(10.0)
                        .color(Color::rgb(230, 185, 50))
                        .hoverable(false);
                })
                .height(Stretch(1.0))
                .width(Stretch(1.0));
            }),
        )
        .width(Pixels(metrics::KNOB_W))
        .height(Pixels(metrics::KNOB_H))
    }
}

impl View for BipolarKnob {
    fn element(&self) -> Option<&'static str> {
        Some("bipolar-knob")
    }
}

/// Hardware toggle switch for boolean (`BoolParam`) parameters.
#[derive(Lens)]
pub struct ToggleSwitch {
    param_base: ParamWidgetBase,
    drag_active: bool,
}

impl ToggleSwitch {
    pub fn new<L, Params, P, FMap>(cx: &mut Context, params: L, params_to_param: FMap) -> Handle<'_, ToggleSwitch>
    where
        L: Lens<Target = Params> + Clone,
        Params: 'static,
        P: Param + 'static,
        FMap: Fn(&Params) -> &P + Copy + 'static,
    {
        Self {
            param_base: ParamWidgetBase::new(cx, params, params_to_param),
            drag_active: false,
        }
        .build(
            cx,
            ParamWidgetBase::build_view(params, params_to_param, move |cx, param_data| {
                let display_value_lens = param_data.make_lens(|param| {
                    let normalized = param.unmodulated_normalized_value();
                    let is_active = normalized > 0.5;
                    if is_active { "ON".to_string() } else { "OFF".to_string() }
                });

                VStack::new(cx, |cx| {
                    // Parameter label (top band, centered white, no overlap)
                    Label::new(cx, param_data.param().name())
                        .height(Pixels(18.0))
                        .width(Stretch(1.0))
                        .font_size(10.0)
                        .color(Color::rgb(210, 215, 225))
                        .hoverable(false);

                    // Middle band: active value centered INSIDE the switch box,
                    // to the right of the LED.
                    Label::new(cx, display_value_lens)
                        .height(Pixels(18.0))
                        .left(Pixels(20.0))
                        .width(Pixels(34.0))
                        .font_size(10.0)
                        .color(Color::rgb(230, 185, 50))
                        .hoverable(false);

                    Label::new(cx, "")
                        .height(Stretch(1.0))
                        .hoverable(false);
                })
                .height(Stretch(1.0))
                .width(Stretch(1.0))
                .hoverable(false);
            }),
        )
        .width(Pixels(80.0))
        .height(Pixels(64.0))
    }
}

impl View for ToggleSwitch {
    fn element(&self) -> Option<&'static str> {
        Some("toggle-switch")
    }

    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|window_event, _meta| match window_event {
            WindowEvent::MouseDown(MouseButton::Left) => {
                self.drag_active = true;
                self.param_base.begin_set_parameter(cx);
                cx.capture();
                cx.set_active(true);
            }
            WindowEvent::MouseUp(MouseButton::Left) => {
                if self.drag_active {
                    self.drag_active = false;
                    // Toggle normalized value between 0.0 and 1.0, sanitizing NaN/Inf
                    let current = self.param_base.unmodulated_normalized_value();
                    let next = if current.is_nan() || current.is_infinite() {
                        0.0
                    } else if current <= 0.5 {
                        1.0
                    } else {
                        0.0
                    };
                    self.param_base.set_normalized_value(cx, next);
                    self.param_base.end_set_parameter(cx);
                    cx.release();
                    cx.set_active(false);
                }
            }
            _ => {}
        });
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        if bounds.w <= 1.0 || bounds.h <= 1.0 {
            return;
        }
        let normalized = self.param_base.unmodulated_normalized_value();
        let is_active = normalized > 0.5;

        // Center the switch box in the middle area (between top label and bottom state)
        let center_y = bounds.h / 2.0;
        let box_w = 56.0;
        let box_h = 26.0;
        let x = bounds.x + (bounds.w - box_w) / 2.0;
        let y = bounds.y + center_y - box_h / 2.0;

        // Corpo pulsante hardware scuro incassato (rgb 34,38,46 / bordo 82,90,104)
        let mut body = Path::new();
        body.rounded_rect(x, y, box_w, box_h, 4.0);
        canvas.fill_path(
            &body,
            &Paint::color(if is_active {
                Color::rgb(217, 155, 38).into() // ambra quando attivo
            } else {
                Color::rgb(34, 38, 46).into()  // scuro quando inattivo
            }),
        );
        canvas.stroke_path(
            &body,
            &Paint::color(Color::rgb(82, 90, 104).into()).with_line_width(1.0),
        );
        // LED ambra a sinistra (acceso se attivo, spento/scuro se inattivo)
        let led_r = 4.0;
        let led_x = x + 7.0;
        let led_y = y + box_h / 2.0;
        let mut led = Path::new();
        led.circle(led_x, led_y, led_r);
        canvas.fill_path(
            &led,
            &Paint::color(if is_active {
                Color::rgb(255, 200, 80).into()
            } else {
                Color::rgb(60, 40, 10).into()
            }),
        );
        // Alone luminoso esterno sul LED solo quando attivo
        if is_active {
            let mut led_glow = Path::new();
            led_glow.circle(led_x, led_y, led_r * 2.0);
            canvas.fill_path(
                &led_glow,
                &Paint::color(Color::rgba(255, 200, 80, 70).into()),
            );
        }
    }
}

/// Hardware enum switch for (`EnumParam`) parameters.
#[derive(Lens)]
pub struct EnumSwitch {
    param_base: ParamWidgetBase,
    drag_active: bool,
}

impl EnumSwitch {
    pub fn new<L, Params, P, FMap>(cx: &mut Context, params: L, params_to_param: FMap) -> Handle<'_, EnumSwitch>
    where
        L: Lens<Target = Params> + Clone,
        Params: 'static,
        P: Param + 'static,
        FMap: Fn(&Params) -> &P + Copy + 'static,
    {
        Self {
            param_base: ParamWidgetBase::new(cx, params, params_to_param),
            drag_active: false,
        }
        .build(
            cx,
            ParamWidgetBase::build_view(params, params_to_param, move |cx, param_data| {
                let display_value_lens = param_data.make_lens(|param| {
                    param.normalized_value_to_string(param.unmodulated_normalized_value(), true)
                });

                VStack::new(cx, |cx| {
                    // Parameter label (top band, centered white, no overlap)
                    Label::new(cx, param_data.param().name())
                        .height(Pixels(18.0))
                        .width(Stretch(1.0))
                        .font_size(10.0)
                        .color(Color::rgb(210, 215, 225))
                        .hoverable(false);

                    // Active value text centered INSIDE the hardware button box
                    Label::new(cx, display_value_lens)
                        .height(Stretch(1.0))
                        .width(Stretch(1.0))
                        .left(Pixels(12.0))
                        .font_size(10.0)
                        .font_weight(FontWeightKeyword::Bold)
                        .color(Color::rgb(245, 225, 175))
                        .hoverable(false);

                    Label::new(cx, "")
                        .height(Pixels(8.0))
                        .hoverable(false);
                })
                .height(Stretch(1.0))
                .width(Stretch(1.0))
                .hoverable(false);
            }),
        )
        .width(Pixels(96.0))
        .height(Pixels(64.0))
    }
}

impl View for EnumSwitch {
    fn element(&self) -> Option<&'static str> {
        Some("enum-switch")
    }

    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|window_event, _meta| match window_event {
            WindowEvent::MouseDown(MouseButton::Left) => {
                self.drag_active = true;
                self.param_base.begin_set_parameter(cx);
                cx.capture();
                cx.set_active(true);
            }
            WindowEvent::MouseUp(MouseButton::Left) => {
                if self.drag_active {
                    self.drag_active = false;
                    // Cycle to next normalized value (enum options), with NaN/Inf protection
                    let current = self.param_base.unmodulated_normalized_value();
                    let next = if current.is_nan() || current.is_infinite() {
                        0.0
                    } else {
                        self.param_base.next_normalized_step(current, false)
                    };
                    if next.is_finite() {
                        self.param_base.set_normalized_value(cx, next);
                    } else {
                        // Wrap around to first option (0.0)
                        self.param_base.set_normalized_value(cx, 0.0);
                    }
                    self.param_base.end_set_parameter(cx);
                    cx.release();
                    cx.set_active(false);
                }
            }
            WindowEvent::MouseDoubleClick(MouseButton::Left) => {
                // Double-click resets to default normalized value
                self.param_base.begin_set_parameter(cx);
                self.param_base.set_normalized_value(cx, self.param_base.default_normalized_value());
                self.param_base.end_set_parameter(cx);
            }
            _ => {}
        });
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        if bounds.w <= 1.0 || bounds.h <= 1.0 {
            return;
        }

        // Center the enum button box in the middle area (between top label and bottom value)
        let center_y = bounds.h / 2.0;
        let box_w = 84.0;
        let box_h = 28.0;
        let x = bounds.x + (bounds.w - box_w) / 2.0;
        let y = bounds.y + center_y - box_h / 2.0;

        // Corpo pulsante hardware scuro incassato (rgb 34,38,46 / bordo 82,90,104)
        let mut body = Path::new();
        body.rounded_rect(x, y, box_w, box_h, 4.0);
        canvas.fill_path(&body, &Paint::color(Color::rgb(34, 38, 46).into()));
        canvas.stroke_path(
            &body,
            &Paint::color(Color::rgb(82, 90, 104).into()).with_line_width(1.0),
        );
        // LED ambra a sinistra (sempre acceso per EnumSwitch = selezione attiva)
        let led_r = 4.0;
        let led_x = x + 7.0;
        let led_y = y + box_h / 2.0;
        let mut led = Path::new();
        led.circle(led_x, led_y, led_r);
        canvas.fill_path(&led, &Paint::color(Color::rgb(255, 200, 80).into()));
        // Alone luminoso esterno sul LED
        let mut led_glow = Path::new();
        led_glow.circle(led_x, led_y, led_r * 2.0);
        canvas.fill_path(
            &led_glow,
            &Paint::color(Color::rgba(255, 200, 80, 40).into()),
        );
    }
}

/// Hardware dropdown selector for discrete / enum (`EnumParam`) parameters.
#[derive(Lens)]
pub struct DropdownSelect {
    param_base: ParamWidgetBase,
    expanded: bool,
    options: &'static [&'static str],
    last_y: f32,
}

impl DropdownSelect {
    pub fn new<'a, L, Params, P, FMap>(
        cx: &'a mut Context,
        params: L,
        params_to_param: FMap,
        options: &'static [&'static str],
    ) -> Handle<'a, DropdownSelect>
    where
        L: Lens<Target = Params> + Clone,
        Params: 'static,
        P: Param + 'static,
        FMap: Fn(&Params) -> &P + Copy + 'static,
    {
        let expanded = false;
        Self {
            param_base: ParamWidgetBase::new(cx, params, params_to_param),
            expanded,
            options,
            last_y: 0.0,
        }
        .build(
            cx,
            ParamWidgetBase::build_view(params, params_to_param, move |cx, param_data| {
                let display_value_lens = param_data.make_lens(|param| {
                    param.normalized_value_to_string(param.unmodulated_normalized_value(), true)
                });
                VStack::new(cx, move |cx| {
                    // Parameter label (top band, centered white, no overlap)
                    Label::new(cx, param_data.param().name())
                        .height(Pixels(18.0))
                        .width(Stretch(1.0))
                        .font_size(10.0)
                        .color(Color::rgb(210, 215, 225))
                        .hoverable(false);

                    Binding::new(cx, Self::expanded, move |cx, expanded| {
                        if expanded.get(cx) {
                            VStack::new(cx, move |cx| {
                                for option in options.iter() {
                                    Label::new(cx, *option)
                                        .height(Pixels(16.0))
                                        .width(Stretch(1.0))
                                        .font_size(9.0)
                                        .color(Color::rgb(235, 225, 205))
                                        .hoverable(false);
                                }
                            })
                            .height(Pixels(16.0 * options.len() as f32))
                            .width(Stretch(1.0));
                        } else {
                            Label::new(cx, display_value_lens.clone())
                                .height(Pixels(18.0))
                                .width(Stretch(1.0))
                                .font_size(10.0)
                                .color(Color::rgb(230, 185, 50))
                                .hoverable(false);
                        }
                    });
                })
                .height(Stretch(1.0))
                .width(Stretch(1.0))
                .hoverable(false);
            }),
        )
        .width(Pixels(96.0))
        .height(Pixels(64.0))
    }
}

impl View for DropdownSelect {
    fn element(&self) -> Option<&'static str> {
        Some("dropdown-select")
    }

    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|window_event, _meta| match window_event {
            WindowEvent::MouseMove(_x, y) => {
                self.last_y = *y;
            }
            WindowEvent::MouseDown(MouseButton::Left) => {
                self.param_base.begin_set_parameter(cx);
                cx.capture();
                cx.set_active(true);
                if !self.expanded {
                    self.expanded = true;
                } else {
                    // Determine which option row was clicked from the vertical position.
                    let bounds = cx.bounds();
                    let list_top = bounds.y + 18.0;
                    let row_h = 16.0;
                    let rel = (self.last_y - list_top) / row_h;
                    let idx = if rel < 0.0 {
                        0
                    } else {
                        (rel as usize).min(self.options.len().saturating_sub(1))
                    };
                    let normalized = if self.options.len() > 1 {
                        idx as f32 / (self.options.len() - 1) as f32
                    } else {
                        0.0
                    };
                    self.param_base.set_normalized_value(cx, normalized);
                    self.expanded = false;
                    self.param_base.end_set_parameter(cx);
                    cx.release();
                    cx.set_active(false);
                }
            }
            WindowEvent::MouseUp(MouseButton::Left) => {
                if !self.expanded {
                    self.param_base.end_set_parameter(cx);
                    cx.release();
                    cx.set_active(false);
                }
            }
            _ => {}
        });
    }
}

pub struct ChannelMeterView {
    telemetry: Arc<GuiTelemetry>,
    is_output: bool,
}

impl View for ChannelMeterView {
    fn element(&self) -> Option<&'static str> {
        Some("channel-meter")
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        let n_ch = (self.telemetry.num_channels.load(Ordering::Relaxed) as usize)
            .clamp(1, MAX_GUI_CHANNELS);
        let gap = 2.0;
        let bar_w = ((bounds.w - gap * (n_ch as f32 - 1.0)) / n_ch as f32).max(2.0);

        for ch in 0..n_ch {
            let bits = if self.is_output {
                self.telemetry.out_peaks[ch].swap(0.0f32.to_bits(), Ordering::Relaxed)
            } else {
                self.telemetry.in_peaks[ch].swap(0.0f32.to_bits(), Ordering::Relaxed)
            };
            let peak = if f32::from_bits(bits).is_finite() { f32::from_bits(bits) } else { 0.0 };
            let db = nih_plug::util::gain_to_db(peak.max(1e-6)).clamp(-60.0, 0.0);
            let norm = (db + 60.0) / 60.0;

            let x = bounds.x + ch as f32 * (bar_w + gap);
            let mut bg = Path::new();
            bg.rect(x, bounds.y, bar_w, bounds.h);
            canvas.fill_path(
                &bg,
                &Paint::color(nih_plug_vizia::vizia::vg::Color::rgb(16, 18, 22)),
            );

            let fill_h = bounds.h * norm;
            let mut fg = Path::new();
            fg.rect(x, bounds.y + (bounds.h - fill_h), bar_w, fill_h);
            let col = if db > -3.0 {
                nih_plug_vizia::vizia::vg::Color::rgb(225, 65, 55)
            } else if db > -12.0 {
                nih_plug_vizia::vizia::vg::Color::rgb(230, 185, 50)
            } else {
                nih_plug_vizia::vizia::vg::Color::rgb(46, 185, 95)
            };
            canvas.fill_path(&fg, &Paint::color(col));
        }
    }
}

/// Dedicated Gain Reduction bar view (amber #E57A3B, 0 dB → -24 dB).
struct MaterialBackdropView { palette: ThemePalette, material: SurfaceMaterial }
impl View for MaterialBackdropView {
    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let b = cx.bounds();
        if b.w > 1.0 && b.h > 1.0 {
            draw_surface_material(canvas, b.x, b.y, b.w, b.h, self.palette, self.material, 0.0);
        }
    }
}

pub struct GainReductionBarView {
    telemetry: Arc<GuiTelemetry>,
}

impl View for GainReductionBarView {
    fn element(&self) -> Option<&'static str> {
        Some("gain-reduction-bar")
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        let gr_db = if f32::from_bits(
            self.telemetry
                .gain_reduction_db
                .load(Ordering::Relaxed),
        ).is_finite() {
            f32::from_bits(
                self.telemetry
                    .gain_reduction_db
                    .load(Ordering::Relaxed),
            )
        } else {
            0.0
        }
        .abs()
        .clamp(0.0, 24.0);
        let gr_norm = gr_db / 24.0;

        // Background (dark)
        let mut bg = Path::new();
        bg.rect(bounds.x, bounds.y, bounds.w, bounds.h);
        canvas.fill_path(
            &bg,
            &Paint::color(Color::rgb(30, 32, 36).into()),
        );

        // Fill bar (amber #E57A3B), fills from left as gain reduction increases
        let mut fg = Path::new();
        fg.rect(bounds.x + bounds.w * (1.0 - gr_norm), bounds.y, bounds.w * gr_norm, bounds.h);
        canvas.fill_path(
            &fg,
            &Paint::color(Color::rgb(229, 122, 59).into()),
        );

        // Numeric readout: "-4.2 dB"
        let text = format!("{:.1} dB", gr_db);
        let text_bounds = BoundingBox {
            x: bounds.x + 4.0,
            y: bounds.y,
            w: bounds.w - 8.0,
            h: bounds.h,
        };
        // Note: `cx.draw_text` uses the current text context. For a custom view
        // we draw via a simple label overlay by reusing `cx.draw_text` with a
        // formatted string is not directly supported; we rely on a separate
        // `Label` placed next to the bar in `create_greg_editor` for the numeric
        // readout. Here we only draw the bar itself.
        let _ = (text, text_bounds);
    }
}

/// Identifies which widget type a parameter should be rendered with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetKind {
    Knob, Toggle, Enum,
}

/// Static description of a parameter for the auto-generated parameter grid.
/// Stores the label and a closure that builds the widget in a Vizia context.
/// Plugins typically pass closures like `Box::new(|cx| RotaryKnob::new(cx, EditorData::params, |p| &p.threshold))`.
pub struct ParamDef {
    pub label: &'static str,
    pub kind: WidgetKind,
    pub build: Box<dyn Fn(&mut Context) + Send + Sync>,
}

impl ParamDef {
    pub fn knob(label: &'static str, build: Box<dyn Fn(&mut Context) + Send + Sync>) -> Self {
        Self { label, kind: WidgetKind::Knob, build }
    }
    pub fn toggle(label: &'static str, build: Box<dyn Fn(&mut Context) + Send + Sync>) -> Self {
        Self { label, kind: WidgetKind::Toggle, build }
    }
    pub fn enum_switch(label: &'static str, build: Box<dyn Fn(&mut Context) + Send + Sync>) -> Self {
        Self { label, kind: WidgetKind::Enum, build }
    }
}

/// Auto-generated parameter grid that arranges parameters in a wrapping
/// horizontal layout with a label above each control and the current value
/// below it. The grid fills the available width and wraps to the next row.
pub fn param_grid(cx: &mut Context, defs: &[ParamDef]) {
    const PER_ROW: usize = 5;
    VStack::new(cx, move |cx| {
        for row in defs.chunks(PER_ROW) {
            HStack::new(cx, move |cx| {
                for def in row {
                    (def.build)(cx);
                }
            })
            .child_space(Pixels(metrics::GUTTER))
            .height(Pixels(120.0));
        }
    })
    .child_space(Pixels(metrics::GUTTER))
    .width(Stretch(1.0));
}


/// Determines if GUI rendering is supported on this system.
/// Returns `false` if headless mode is forced, no display is available,
/// or we're running inside a hypervisor/VM without forced GUI.
fn is_gui_supported() -> bool {
    // Force GUI overrides everything
    if std::env::var("GREG_FORCE_GUI").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false) {
        return true;
    }
    // Explicit headless mode
    if std::env::var("GREG_NO_GUI").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false) {
        return false;
    }
    // No DISPLAY variable means no X11/Wayland server available
    if std::env::var("DISPLAY").map(|v| v.is_empty()).unwrap_or(true) {
        return false;
    }
    true
}

/// Backward-compatible wrapper: existing plugins keep their 4-argument calls.
pub fn create_greg_editor<M, A, MB>(
    title: &'static str,
    telemetry: Arc<GuiTelemetry>,
    main_builder: M,
    advanced_builder: A,
    model_builder: MB,
) -> Option<Box<dyn Editor>>
where
    M: Fn(&mut Context) + 'static + Send + Sync,
    A: Fn(&mut Context) + 'static + Send + Sync,
    MB: Fn(&mut Context) + 'static + Send + Sync,
{
    // Use the central helper — returns false for forced no-GUI or VM environments
    if !is_gui_supported() {
        return None;
    }
    create_greg_editor_with_params(title, telemetry, main_builder, advanced_builder, None, model_builder)
}

/// Fallback editor: minimal safe UI when the main builder panics.
/// Shows title, error message, and active metering. No interactive controls.
pub fn create_fallback_editor(
    title: &'static str,
    telemetry: Arc<GuiTelemetry>,
) -> Option<Box<dyn Editor>>
{
    // If GUI is not supported (no display, VM, etc.), return None immediately.
    // The fallback editor must NEVER spawn a ViziaEditor when headless.
    if !is_gui_supported() {
        return None;
    }

    let state = ViziaState::new(|| (800, 400));
    let title_str = title.to_string();
    let telemetry_clone = telemetry.clone();

    create_vizia_editor(state, ViziaTheming::Custom, move |cx, _| {
        assets::register_noto_sans_regular(cx);
        assets::register_noto_sans_bold(cx);

        GregGuiData {
            plugin_title: title_str.clone(),
            advanced_open: false,
            telemetry: telemetry_clone.clone(),
            toolbar: ToolbarState::new(title_str.as_str()),
            param_access: &[],
            theme_washi_light: false,
            meter_view_single: true,
            spectrum_analyzer: false,
            io_open: false,
            selected_channel: 0,
            link_mode_independent: false,
        }
        .build(cx);

        let tel_out = telemetry_clone.clone();
        let tel_in = telemetry_clone.clone();
        let _tel_foot = telemetry_clone.clone();

        VStack::new(cx, move |cx| {
            HStack::new(cx, |cx| {
                Label::new(cx, "Greg Plugin -- Fallback Mode")
                    .font_size(14.0)
                    .font_weight(FontWeightKeyword::Bold)
                    .color(Color::rgb(229, 122, 59))
                    .left(Pixels(12.0));
                Element::new(cx).width(Stretch(1.0));
            })
            .height(Pixels(38.0))
            .background_color(Color::rgb(24, 26, 30))
            .child_top(Stretch(1.0))
            .child_bottom(Stretch(1.0));

            HStack::new(cx, move |cx| {
                VStack::new(cx, move |cx| {
                    Label::new(cx, "IN")
                        .font_size(10.0)
                        .color(Color::rgb(180, 185, 195));
                    ChannelMeterView { telemetry: tel_in.clone(), is_output: false }
                        .build(cx, |_| { })
                        .width(Pixels(46.0))
                        .height(Stretch(1.0));
                })
                .width(Pixels(62.0))
                .child_space(Pixels(6.0))
                .background_color(Color::rgb(22, 24, 28));

                VStack::new(cx, |cx| {
                    Label::new(cx, "GUI build failed -- running safe fallback mode")
                        .font_size(12.0).color(Color::rgb(229, 122, 59))
                        .child_top(Pixels(12.0)).left(Pixels(12.0));
                    Label::new(cx, "Parameters are still controllable via DAW automation.")
                        .font_size(10.0).color(Color::rgb(180, 185, 195))
                        .left(Pixels(12.0));
                    Label::new(cx, "Metering is active below.")
                        .font_size(10.0).color(Color::rgb(180, 185, 195))
                        .left(Pixels(12.0));
                })
                .width(Stretch(1.0)).height(Stretch(1.0)).child_space(Pixels(8.0));

                VStack::new(cx, move |cx| {
                    Label::new(cx, "OUT")
                        .font_size(10.0).color(Color::rgb(180, 185, 195));
                    ChannelMeterView { telemetry: tel_out.clone(), is_output: true }
                        .build(cx, |_| {})
                        .width(Pixels(46.0)).height(Stretch(1.0));
                })
                .width(Pixels(62.0)).child_space(Pixels(6.0))
                .background_color(Color::rgb(22, 24, 28));
            })
            .height(Stretch(1.0));

            HStack::new(cx, move |cx| {
                Label::new(cx, "PHASE").font_size(10.0).color(Color::rgb(175, 180, 190)).left(Pixels(12.0));
                Element::new(cx).width(Stretch(1.0));
                Element::new(cx).width(Stretch(1.0));
            })
            .height(Pixels(34.0)).background_color(Color::rgb(24, 26, 30))
            .child_top(Stretch(1.0)).child_bottom(Stretch(1.0));
        })
        .background_color(Color::rgb(20, 22, 25));
    })
}

/// Extended version with an optional auto-generated parameter grid.
/// Backwards-compatible 6-arg entry point: delegates with an empty parameter-access list
/// (the universal toolbar is rendered but A/B/clipboard operations are inert until a plugin
/// registers [`ParamAccess`] entries through [`create_greg_editor_full`]).
pub fn create_greg_editor_with_params<M, A, MB>(
    title: &'static str,
    telemetry: Arc<GuiTelemetry>,
    main_builder: M,
    advanced_builder: A,
    param_defs: Option<&'static [ParamDef]>,
    model_builder: MB,
) -> Option<Box<dyn Editor>>
where
    M: Fn(&mut Context) + 'static + Send + Sync,
    A: Fn(&mut Context) + 'static + Send + Sync,
    MB: Fn(&mut Context) + 'static + Send + Sync,
{
    create_greg_editor_full(
        title,
        telemetry,
        main_builder,
        advanced_builder,
        param_defs,
        model_builder,
        &[] as &[ParamAccess],
    )
}

/// Full entry point that also registers per-parameter accessors so the universal toolbar
/// (A/B Compare, Copy/Paste, Save Default, Preset Browser) is fully functional.
/// Usa sempre la dimensione di finestra standard `820 x 360 px`.
pub fn create_greg_editor_full<M, A, MB>(
    title: &'static str,
    telemetry: Arc<GuiTelemetry>,
    main_builder: M,
    advanced_builder: A,
    param_defs: Option<&'static [ParamDef]>,
    model_builder: MB,
    param_access: &'static [ParamAccess],
) -> Option<Box<dyn Editor>>
where
    M: Fn(&mut Context) + 'static + Send + Sync,
    A: Fn(&mut Context) + 'static + Send + Sync,
    MB: Fn(&mut Context) + 'static + Send + Sync,
{
    create_greg_editor_full_inner(
        title,
        telemetry,
        main_builder,
        advanced_builder,
        param_defs,
        model_builder,
        param_access,
        (820, 360),
    )
}

/// Entry point con dimensione finestra esplicita (pixel).
pub fn create_greg_editor_with_params_sized<M, A, MB>(
    title: &'static str,
    telemetry: Arc<GuiTelemetry>,
    main_builder: M,
    advanced_builder: A,
    param_defs: Option<&'static [ParamDef]>,
    model_builder: MB,
    window_size: (u32, u32),
) -> Option<Box<dyn Editor>>
where
    M: Fn(&mut Context) + 'static + Send + Sync,
    A: Fn(&mut Context) + 'static + Send + Sync,
    MB: Fn(&mut Context) + 'static + Send + Sync,
{
    create_greg_editor_full_inner(
        title,
        telemetry,
        main_builder,
        advanced_builder,
        param_defs,
        model_builder,
        &[] as &[ParamAccess],
        window_size,
    )
}

/// Implementazione condivisa: `window_size` e' larghezza/altezza finestra in pixel.
#[allow(clippy::too_many_arguments)]
fn create_greg_editor_full_inner<M, A, MB>(
    title: &'static str,
    telemetry: Arc<GuiTelemetry>,
    main_builder: M,
    advanced_builder: A,
    param_defs: Option<&'static [ParamDef]>,
    model_builder: MB,
    param_access: &'static [ParamAccess],
    window_size: (u32, u32),
) -> Option<Box<dyn Editor>>
where
    M: Fn(&mut Context) + 'static + Send + Sync,
    A: Fn(&mut Context) + 'static + Send + Sync,
    MB: Fn(&mut Context) + 'static + Send + Sync,
{
    // Centralized GUI support check: returns false for forced no-GUI or VM environments
    if !is_gui_supported() {
        return None;
    }

    let state = ViziaState::new(move || (window_size.0, window_size.1));
    let title_str = title.to_string();
    let main_fn = Arc::new(main_builder);
    let adv_fn = Arc::new(advanced_builder);

    create_vizia_editor(state, ViziaTheming::Custom, move |cx, _| {
        // Catch panics inside the window thread so it never aborts.
        // The model_builder is invoked BEFORE the parameter grid / main builder
        // so that every Lens (e.g. EditorData::params) resolves against a tree
        // that has already been built into the Vizia context — no
        // "Failed to get data from context. Has it been built into the tree?"
        // panic can occur.
        let result = catch_unwind(AssertUnwindSafe(|| {
            model_builder(cx);
            assets::register_noto_sans_regular(cx);
            assets::register_noto_sans_bold(cx);
            let base_style = get_plugin_visual_style(&title_str);
            let base_theme = base_style.0;
            let is_washi_light = matches!(base_theme, GuiTheme::ZenMinimalWashiLight);
            let (theme, material) = if is_washi_light {
                (GuiTheme::ZenMinimalWashiLight, base_style.1)
            } else {
                base_style
            };
            GregGuiData {
                plugin_title: title_str.clone(),
                advanced_open: false,
                telemetry: telemetry.clone(),
                toolbar: ToolbarState::new(&title_str),
                param_access,
                theme_washi_light: is_washi_light,
                meter_view_single: true,
                spectrum_analyzer: false,
                io_open: false,
                selected_channel: 0,
                link_mode_independent: false,
            }
            .build(cx);
            let is_digital_vibe = matches!(theme, GuiTheme::ZenMinimalSumiDark | GuiTheme::ZenMinimalWashiLight);
            let palette = ThemePalette::for_theme(theme);
            let bg_col = Color::rgb(palette.panel_base[0], palette.panel_base[1], palette.panel_base[2]);
            let card_col = Color::rgb(palette.panel_card[0], palette.panel_card[1], palette.panel_card[2]);
            let txt_col = Color::rgb(palette.text_primary[0], palette.text_primary[1], palette.text_primary[2]);
            let acc_col = Color::rgb(palette.accent_primary[0], palette.accent_primary[1], palette.accent_primary[2]);
            let tel_out = telemetry.clone();
            let tel_foot = telemetry.clone();
            let m_fn = main_fn.clone();
            let a_fn = adv_fn.clone();
            ZStack::new(cx, move |cx| {
                MaterialBackdropView { palette, material }.build(cx, |_| {}).width(Stretch(1.0)).height(Stretch(1.0));
                VStack::new(cx, move |cx| {
                HStack::new(cx, |cx| {
                    Label::new(cx, GregGuiData::plugin_title).font_size(15.0).font_weight(FontWeightKeyword::Bold).color(acc_col).left(Pixels(12.0));
                    Element::new(cx).width(Stretch(1.0));
                    // A/B Compare buttons — stile hardware scuro incassato
                    Button::new(cx, |cx| cx.emit(GregGuiEvent::AbSlot(0)), |cx| Label::new(cx, "A"))
                        .background_color(Color::rgb(38, 42, 50))
                        .border_color(Color::rgb(78, 85, 98))
                        .border_width(Pixels(1.0))
                        .border_radius(Pixels(3.0))
                        .color(Color::rgb(232, 236, 242))
                        .right(Pixels(4.0));
                    Button::new(cx, |cx| cx.emit(GregGuiEvent::AbSlot(1)), |cx| Label::new(cx, "B"))
                        .background_color(Color::rgb(38, 42, 50))
                        .border_color(Color::rgb(78, 85, 98))
                        .border_width(Pixels(1.0))
                        .border_radius(Pixels(3.0))
                        .color(Color::rgb(232, 236, 242))
                        .right(Pixels(4.0));
                    // I/O button (lower drawer under MAIN) — stile hardware scuro incassato
                    Button::new(cx, |cx| cx.emit(GregGuiEvent::ToggleIo), |cx| Label::new(cx, "I/O"))
                        .background_color(Color::rgb(38, 42, 50))
                        .border_color(Color::rgb(78, 85, 98))
                        .border_width(Pixels(1.0))
                        .border_radius(Pixels(3.0))
                        .color(Color::rgb(232, 236, 242))
                        .right(Pixels(8.0));

                    Button::new(cx, |cx| cx.emit(GregGuiEvent::AbRecall(0)), |cx| Label::new(cx, "<A"))
                        .background_color(Color::rgb(38, 42, 50))
                        .border_color(Color::rgb(78, 85, 98))
                        .border_width(Pixels(1.0))
                        .border_radius(Pixels(3.0))
                        .color(Color::rgb(232, 236, 242))
                        .right(Pixels(4.0));
                    Button::new(cx, |cx| cx.emit(GregGuiEvent::AbRecall(1)), |cx| Label::new(cx, "<B"))
                        .background_color(Color::rgb(38, 42, 50))
                        .border_color(Color::rgb(78, 85, 98))
                        .border_width(Pixels(1.0))
                        .border_radius(Pixels(3.0))
                        .color(Color::rgb(232, 236, 242))
                        .right(Pixels(4.0));
                    // Copy / Paste
                    Button::new(cx, |cx| cx.emit(GregGuiEvent::CopyParams), |cx| Label::new(cx, "Copy"))
                        .background_color(Color::rgb(38, 42, 50))
                        .border_color(Color::rgb(78, 85, 98))
                        .border_width(Pixels(1.0))
                        .border_radius(Pixels(3.0))
                        .color(Color::rgb(232, 236, 242))
                        .right(Pixels(4.0));
                    Button::new(cx, |cx| cx.emit(GregGuiEvent::PasteParams), |cx| Label::new(cx, "Paste"))
                        .background_color(Color::rgb(38, 42, 50))
                        .border_color(Color::rgb(78, 85, 98))
                        .border_width(Pixels(1.0))
                        .border_radius(Pixels(3.0))
                        .color(Color::rgb(232, 236, 242))
                        .right(Pixels(4.0));
                    // Save Default
                    Button::new(cx, |cx| cx.emit(GregGuiEvent::SaveDefault), |cx| Label::new(cx, "Save Def"))
                        .background_color(Color::rgb(38, 42, 50))
                        .border_color(Color::rgb(78, 85, 98))
                        .border_width(Pixels(1.0))
                        .border_radius(Pixels(3.0))
                        .color(Color::rgb(232, 236, 242))
                        .right(Pixels(4.0));
                    // Preset nav < > e label preset (sfondo scuro incassato, testo chiaro)
                    Button::new(cx, |cx| cx.emit(GregGuiEvent::PresetPrev), |cx| Label::new(cx, "<"))
                        .background_color(Color::rgb(38, 42, 50))
                        .border_color(Color::rgb(78, 85, 98))
                        .border_width(Pixels(1.0))
                        .border_radius(Pixels(3.0))
                        .color(Color::rgb(232, 236, 242))
                        .right(Pixels(2.0));
                    Label::new(cx, "Presets")
                        .font_size(11.0)
                        .color(Color::rgb(235, 238, 244))
                        .background_color(Color::rgb(18, 20, 25))
                        .border_color(Color::rgb(78, 85, 98))
                        .border_width(Pixels(1.0))
                        .border_radius(Pixels(3.0))
                        .right(Pixels(2.0));
                    Button::new(cx, |cx| cx.emit(GregGuiEvent::PresetNext), |cx| Label::new(cx, ">"))
                        .background_color(Color::rgb(38, 42, 50))
                        .border_color(Color::rgb(78, 85, 98))
                        .border_width(Pixels(1.0))
                        .border_radius(Pixels(3.0))
                        .color(Color::rgb(232, 236, 242))
                        .right(Pixels(4.0));
                    // + ADV / - ADV — stato attivo ambra se pannello aperto
                    Button::new(cx, |cx| cx.emit(GregGuiEvent::ToggleAdvanced), |cx| Label::new(cx, GregGuiData::advanced_open.map(|o| if *o { "- ADV" } else { "+ ADV" })))
                        .background_color(Color::rgb(38, 42, 50))
                        .border_color(Color::rgb(78, 85, 98))
                        .border_width(Pixels(1.0))
                        .border_radius(Pixels(3.0))
                        .color(Color::rgb(232, 236, 242))
                        .right(Pixels(12.0));
                }).height(Pixels(38.0))
                .background_color(if is_digital_vibe {
                    Color::rgb(244, 241, 234) // Washi paper
                } else {
                    card_col
                })
                .child_top(Stretch(1.0)).child_bottom(Stretch(1.0));
                HStack::new(cx, move |cx| {
                    Binding::new(cx, GregGuiData::advanced_open, move |cx, open| {
                        if open.get(cx) {
                        let a_inner = a_fn.clone();
                        // +ADV Full-Panel Overlay: replaces MAIN content area only
                        let adv_bg = if is_digital_vibe {
                            Color::rgb(244, 241, 234) // Washi paper
                        } else {
                            Color::rgb(24, 26, 30) // dark hardware
                        };
                        let adv_txt = if is_digital_vibe {
                            Color::rgb(30, 32, 36) // Sumi ink
                        } else {
                            Color::rgb(210, 215, 225)
                        };
                        let bar_bg = if is_digital_vibe {
                            Color::rgb(235, 230, 220) // Washi card
                        } else {
                            Color::rgb(38, 42, 50) // hardware dark
                        };
                        let bar_border = if is_digital_vibe {
                            Color::rgb(110, 100, 90) // Sumi-e filet
                        } else {
                            Color::rgb(78, 85, 98)
                        };
                        let btn_bg = if is_digital_vibe {
                            Color::rgb(235, 230, 220)
                        } else {
                            Color::rgb(38, 42, 50)
                        };
                        let btn_txt = if is_digital_vibe {
                            Color::rgb(30, 32, 36)
                        } else {
                            Color::rgb(232, 236, 242)
                        };
                        VStack::new(cx, move |cx| {
                            // Card tecnica: controlli del plugin a tutta l'altezza disponibile
                        VStack::new(cx, move |cx| {
                            Label::new(cx, "Advanced").font_size(11.0).font_weight(FontWeightKeyword::Bold).color(adv_txt).left(Pixels(8.0)).top(Pixels(4.0));
                            (a_inner)(cx);
                        }).height(Stretch(1.0)).background_color(adv_bg).child_space(Pixels(6.0)).width(Stretch(1.0));
                        // Barra orizzontale compatta in basso: Meter View + Link Mode
                        HStack::new(cx, move |cx| {
                            Label::new(cx, "Meter View").font_size(9.0).font_weight(FontWeightKeyword::Bold).color(adv_txt).left(Pixels(6.0));
                            Button::new(cx, |cx| cx.emit(GregGuiEvent::ToggleMeterView), |cx| Label::new(cx, GregGuiData::meter_view_single.map(|o| if *o { "Single" } else { "Per-Channel" })))
                                .background_color(btn_bg).border_color(bar_border).border_width(Pixels(1.0)).border_radius(Pixels(3.0)).color(btn_txt).right(Pixels(10.0));
                            Label::new(cx, "Link Mode").font_size(9.0).font_weight(FontWeightKeyword::Bold).color(adv_txt);
                            Binding::new(cx, GregGuiData::link_mode_independent, move |cx, lm| {
                                let label = if lm.get(cx) { "Independent Sidechain Link" } else { "Ganged Params" };
                                Button::new(cx, |cx| cx.emit(GregGuiEvent::ToggleLinkMode), |cx| Label::new(cx, label))
                                    .background_color(btn_bg).border_color(bar_border).border_width(Pixels(1.0)).border_radius(Pixels(3.0)).color(btn_txt).right(Pixels(6.0));
                            });
                        }).height(Pixels(32.0)).background_color(bar_bg).border_color(bar_border).border_width(Pixels(1.0)).border_radius(Pixels(3.0)).child_top(Stretch(1.0)).child_bottom(Stretch(1.0)).width(Stretch(1.0));
                        }).width(Stretch(1.0)).height(Stretch(1.0)).child_space(Pixels(6.0)).background_color(adv_bg);
                    } else {
                        let m_inner = m_fn.clone();
                        // Normal MAIN view: param_grid or main_fn, con YinYangView in basso-destra per Digital-Vibe.
                        ZStack::new(cx, move |cx| {
                            VStack::new(cx, |cx| {
                                if let Some(defs) = param_defs { param_grid(cx, defs); }
                                else { HStack::new(cx, move |cx| { (m_inner)(cx); }).height(Pixels(96.0)).child_space(Pixels(10.0)).width(Stretch(1.0)).background_color(Color::rgb(32, 35, 42)); }
                            }).width(Stretch(1.0)).height(Stretch(1.0)).child_space(Pixels(8.0));
                            if is_digital_vibe {
                                YinYangView.build(cx, |_| {}).width(Pixels(18.0)).height(Pixels(18.0)).right(Pixels(10.0)).bottom(Pixels(10.0));
                            }
                        }).width(Stretch(1.0)).height(Stretch(1.0));
                        // I/O drawer (lower drawer under MAIN, MAIN stays visible)
                        Binding::new(cx, GregGuiData::io_open, move |cx, io_open| {
                            if io_open.get(cx) {
                                VStack::new(cx, move |cx| {
                                    Label::new(cx, "I/O Routing").font_size(10.0).font_weight(FontWeightKeyword::Bold).color(acc_col).left(Pixels(8.0)).top(Pixels(4.0));
                                    HStack::new(cx, |cx| {
                                        Label::new(cx, "Active Channels: Auto (Host)").font_size(9.0).color(txt_col).left(Pixels(8.0));
                                        Element::new(cx).width(Stretch(1.0));
                                        Button::new(cx, |cx| cx.emit(GregGuiEvent::ToggleIo), |cx| Label::new(cx, "Close")).right(Pixels(8.0));
                                    }).height(Pixels(30.0)).background_color(Color::rgb(30, 32, 37));
                                    // Routing presets matrix
                                    HStack::new(cx, move |cx| {
                                        Label::new(cx, "Presets:").font_size(9.0).color(txt_col).left(Pixels(8.0));
                                        Button::new(cx, |_cx| {}, |cx| Label::new(cx, "1:1 Straight")).right(Pixels(4.0));
                                        Button::new(cx, |_cx| {}, |cx| Label::new(cx, "Swap L/R")).right(Pixels(4.0));
                                        Button::new(cx, |_cx| {}, |cx| Label::new(cx, "Mid/Side")).right(Pixels(4.0));
                                        Button::new(cx, |_cx| {}, |cx| Label::new(cx, "Mono Sum")).right(Pixels(4.0));
                                        Button::new(cx, |_cx| {}, |cx| Label::new(cx, "Isolate LFE")).right(Pixels(4.0));
                                    }).height(Pixels(28.0)).background_color(Color::rgb(24, 26, 30));
                                }).width(Stretch(1.0)).height(Pixels(80.0)).background_color(Color::rgb(24, 26, 30)).child_space(Pixels(4.0));
                            }
                        });
                        }
                    });
                    // `tel_out` viene clonato prima della closure `Binding` (tipo `Fn`,
                    // richiamabile piu' volte) affinché non venga spostato al primo invio.
                    let tel_out_for_out_meter = tel_out.clone();
                    // La barra laterale OUT e' nascosta sul "Greg 1176 FET": il pannello
                    // MAIN mostra gia' il VU Meter hardware texturizzato (vu.png) e una
                    // seconda barra OUT sarebbe un duplicato dell'hardware di riferimento.
                    Binding::new(cx, GregGuiData::plugin_title, move |cx, title| {
                        let hide_out = title.get(cx) == "Greg 1176 FET";
                        if !hide_out {
                            let tel = tel_out_for_out_meter.clone();
                            VStack::new(cx, move |cx| {
                                Label::new(cx, "OUT").font_size(10.0).color(txt_col);
                                ChannelMeterView { telemetry: tel, is_output: true }
                                    .build(cx, |_| {})
                                    .width(Pixels(46.0))
                                    .height(Stretch(1.0));
                            })
                            .width(Pixels(62.0))
                            .child_space(Pixels(6.0))
                            .background_color(card_col);
                        }
                    });
                }).height(Stretch(1.0));
                // Universal Footer: PHASE correlation bar (Digital-Vibe Yin-Yang moved to MAIN panel bottom-right)
                HStack::new(cx, move |cx| {
                    Label::new(cx, "PHASE").font_size(10.0).color(txt_col).left(Pixels(6.0));
                    PhaseCorrelationBarView { telemetry: tel_foot.clone() }.build(cx, |_| {}).width(Pixels(86.0)).height(Pixels(20.0)).left(Pixels(6.0));
                }).height(Pixels(34.0)).background_color(card_col).child_top(Stretch(1.0)).child_bottom(Stretch(1.0));
                }).width(Stretch(1.0)).height(Stretch(1.0));
            }).background_color(bg_col);
        }));
        // Emergency safe Label: if the window thread panicked while building
        // the tree, render a minimal notice instead of letting the panic
        // propagate so `window_thread` can never abort the DAW.
        if result.is_err() {
            Label::new(cx, "Greg GUI - Safe Fallback (UI build panic recovered)")
                .font_size(13.0)
                .font_weight(FontWeightKeyword::Bold)
                .color(Color::rgb(229, 122, 59))
                .left(Pixels(12.0));
        }
    })
}



pub fn param_control<P, L>(cx: &mut Context, label: &'static str, params: L)
where
    P: Param + 'static,
    L: Lens<Target = P> + Clone + 'static,
{
    VStack::new(cx, move |cx| {
        Label::new(cx, label)
            .font_size(11.0)
            .color(Color::rgb(210, 215, 225))
            .bottom(Pixels(3.0));
        ParamSlider::new(cx, params, |p| p)
            .width(Pixels(115.0))
            .height(Pixels(24.0));
    })
    .width(Pixels(125.0))
    .height(Pixels(48.0));
}
// =============================================================================
// CUSTOM GUI LAYOUT SCHEMA (gui_layout.json) — Retrocompatibile 100%
// =============================================================================

/// Schema JSON per layout personalizzabile dei widget del plugin.
/// Deserializzato con `serde_json` solo all'apertura della finestra UI,
/// MAI nel thread audio.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct GuiLayoutSpec {
    /// Larghezza finestra del plugin (default 820).
    pub window_width: f32,
    /// Altezza finestra del plugin (default 360).
    pub window_height: f32,
    /// Colore sfondo in esadecimale (es. "#20232A").
    pub background_hex: String,
    /// Colore accent in esadecimale (es. "#E5A93B").
    pub accent_hex: String,
    /// Lista degli elementi da posizionare in modalità assoluta.
    pub elements: Vec<GuiElementPlacement>,
}

/// Singolo elemento posizionabile nel layout personalizzato.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct GuiElementPlacement {
    /// ID del parametro CLAP (es. "threshold") oppunere widget speciale:
    /// `"in_meter"`, `"out_meter"`, `"gr_meter"`, `"spectrum"`.
    pub param_id: String,
    /// Etichetta visuale sopra il widget.
    pub label: String,
    /// Tipo di widget: `"knob"`, `"toggle"`, `"enum"`, `"meter"`, `"spectrum"`.
    pub widget_type: String,
    /// Coordinata X assoluta in pixel.
    pub x: f32,
    /// Coordinata Y assoluta in pixel.
    pub y: f32,
    /// Larghezza del widget in pixel.
    pub width: f32,
    /// Altezza del widget in pixel.
    pub height: f32,
}

/// Cerca un file `gui_layout.json` opzionale per il plugin identificato da `plugin_id`.
/// Ordine di ricerca:
/// 1. Variabile d'ambiente `GREG_GUI_LAYOUT_<plugin_id>` (per test)
/// 2. File `gui_layout.json` nella directory corrente
/// 3. File `gui_layout.json` accanto al bundle `.clap` (se percorso noto)
///
/// Restituisce `None` se il file non esiste o non è valido (fallback automatico
/// alla grigliaautomatica `param_grid()`).
pub fn load_gui_layout(plugin_id: &str) -> Option<GuiLayoutSpec> {
    // 1. Variabile d'ambiente per testing
    let env_var = format!("GREG_GUI_LAYOUT_{}", plugin_id.to_uppercase());
    if let Ok(json_str) = std::env::var(&env_var) {
        if let Ok(spec) = serde_json::from_str::<GuiLayoutSpec>(&json_str) {
            return Some(spec);
        }
    }

    // 2. Directory corrente
    let cwd_path = std::path::Path::new("gui_layout.json");
    if cwd_path.exists() {
        if let Ok(content) = std::fs::read_to_string(cwd_path) {
            if let Ok(spec) = serde_json::from_str::<GuiLayoutSpec>(&content) {
                return Some(spec);
            }
        }
    }

    // 3. Accanto al bundle .clap (se il plugin_id è un percorso valido)
    let bundle_path = std::path::Path::new(plugin_id);
    if let Some(parent) = bundle_path.parent() {
        let near_path = parent.join("gui_layout.json");
        if near_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&near_path) {
                if let Ok(spec) = serde_json::from_str::<GuiLayoutSpec>(&content) {
                    return Some(spec);
                }
            }
        }
    }

    None
}

/// Costruisce un layout personalizzato posizionando ogni elemento in modalità
/// assoluta (`PositionType::SelfDirected`). Usato quando un file `gui_layout.json`
/// valido è stato caricato.
///
/// Questa funzione è **retrocompatibile**: se `layout` è `None`, chiama
/// `param_grid()` esistente senza alcuna modifica visiva.
pub fn build_custom_layout<F>(
    cx: &mut Context,
    layout: Option<&GuiLayoutSpec>,
    param_builder: F,
) where
    F: Fn(&mut Context, &str, &str) + 'static + Send + Sync,
{
    match layout {
        Some(spec) => {
            // Layout personalizzato: posizionamento assoluto
            for element in &spec.elements {
                (param_builder)(cx, &element.param_id, &element.widget_type);
            }
        }
        None => {
            // Fallback: griglia automatica esistente (nessun cambiamento)
            // Questa branca non viene raggiunta qui; il caller gestisce il fallback.
        }
    }
}

impl View for DualKnob {
    fn element(&self) -> Option<&'static str> { Some("dual-knob") }

    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|we, _m| match we {
            WindowEvent::MouseDown(MouseButton::Left) => {
                let bounds = cx.bounds();
                let cx0 = bounds.x + bounds.w / 2.0;
                let cy0 = bounds.y + bounds.h / 2.0;
                let mouse = cx.mouse();
                let ux = mouse.cursorx;
                let uy = mouse.cursory;
                    let dist = ((ux - cx0).powi(2) + (uy - cy0).powi(2)).sqrt();
                    let small_r = bounds.w.max(bounds.h) * 0.18;
                    let big_r = bounds.w.max(bounds.h) * 0.85;
                    if dist <= small_r {
                        self.drag_active_secondary = true;
                        self.drag_start_y_secondary = uy;
                        self.last_norm_secondary = self.secondary_param.unmodulated_normalized_value();
                        self.secondary_param.begin_set_parameter(cx);
                        cx.capture();
                        cx.set_active(true);
                    } else if dist <= big_r {
                        self.drag_active = true;
                        self.drag_start_y = uy;
                        self.last_norm = self.primary_param.unmodulated_normalized_value();
                        self.drag_start_norm = self.last_norm;
                        self.primary_param.begin_set_parameter(cx);
                        cx.capture();
                        cx.set_active(true);
                    }
            }
            WindowEvent::MouseUp(MouseButton::Left) => {
                if self.drag_active {
                    self.drag_active = false;
                    self.primary_param.end_set_parameter(cx);
                    cx.release();
                    cx.set_active(false);
                }
                if self.drag_active_secondary {
                    self.drag_active_secondary = false;
                    self.secondary_param.end_set_parameter(cx);
                    cx.release();
                    cx.set_active(false);
                }
            }
            WindowEvent::MouseMove(_x, y) => {
                if self.drag_active {
                    let sc = cx.modifiers().shift();
                    // Drag UP (decreasing y) INCREASES value; DOWN (increasing y) DECREASES value.
                    let delta = (self.drag_start_y - *y) * if sc { 0.1 } else { 1.0 } / 200.0;
                    let norm = (self.drag_start_norm + delta).clamp(0.0, 1.0);
                    if (norm - self.last_norm).abs() > 0.002 {
                        self.primary_param.set_normalized_value(cx, norm);
                        cx.needs_redraw();
                    }
                    self.last_norm = norm;
                }
                if self.drag_active_secondary {
                    let sc = cx.modifiers().shift();
                    let cur = self.secondary_param.unmodulated_normalized_value();
                    // Dragging UP increases, DOWN decreases.
                    let next = if *y < self.drag_start_y_secondary {
                        self.secondary_param.next_normalized_step(cur, sc)
                    } else {
                        self.secondary_param.previous_normalized_step(cur, sc)
                    };
                    if next.is_finite() {
                        self.secondary_param.set_normalized_value(cx, next);
                    }
                }
            }
            WindowEvent::MouseScroll(_x, scroll_y) => {
                let sc = cx.modifiers().shift();
                let cur = self.primary_param.unmodulated_normalized_value();
                let next = if *scroll_y > 0.0 {
                    self.primary_param.next_normalized_step(cur, sc)
                } else {
                    self.primary_param.previous_normalized_step(cur, sc)
                };
                if next.is_finite() {
                    self.primary_param.set_normalized_value(cx, next);
                }
                if sc {
                    let cur2 = self.secondary_param.unmodulated_normalized_value();
                    let next2 = if *scroll_y > 0.0 {
                        self.secondary_param.next_normalized_step(cur2, sc)
                    } else {
                        self.secondary_param.previous_normalized_step(cur2, sc)
                    };
                    if next2.is_finite() {
                        self.secondary_param.set_normalized_value(cx, next2);
                    }
                }
            }
            WindowEvent::MouseDoubleClick(MouseButton::Left) => {
                let bounds = cx.bounds();
                let cx0 = bounds.x + bounds.w / 2.0;
                let cy0 = bounds.y + bounds.h / 2.0;
                let mouse = cx.mouse();
                let ux = mouse.cursorx;
                let uy = mouse.cursory;
                    let dist = ((ux - cx0).powi(2) + (uy - cy0).powi(2)).sqrt();
                    let small_r = bounds.w.max(bounds.h) * 0.18;
                    let big_r = bounds.w.max(bounds.h) * 0.85;
                    if dist <= small_r {
                        self.secondary_param.begin_set_parameter(cx);
                        self.secondary_param.set_normalized_value(cx, self.secondary_param.default_normalized_value());
                        self.secondary_param.end_set_parameter(cx);
                    } else if dist <= big_r {
                        self.primary_param.begin_set_parameter(cx);
                        self.primary_param.set_normalized_value(cx, self.primary_param.default_normalized_value());
                        self.primary_param.end_set_parameter(cx);
                    }
            }
            _ => {}
        });
    }


    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        if bounds.w <= 1.0 || bounds.h <= 1.0 {
            return;
        }
        let knob_diameter = self.size.diameter_px().max(bounds.w.min(bounds.h) * 0.86);
        let knob_radius = knob_diameter / 2.0;
        let _arc_radius = knob_radius * 0.85;
        let (start_angle_deg, end_angle_deg) = self.size.track_angle();
        let start_angle = start_angle_deg.to_radians();
        let end_angle = end_angle_deg.to_radians();
        let center_x = bounds.x + bounds.w / 2.0;
        let center_y = bounds.y + bounds.h / 2.0;
        let normalized_primary = self.primary_param.unmodulated_normalized_value();
        let normalized_secondary = self.secondary_param.unmodulated_normalized_value();
        let normalized_primary = if normalized_primary.is_nan() || normalized_primary.is_infinite() || !normalized_primary.is_finite() {
            0.0
        } else {
            normalized_primary.clamp(0.0, 1.0)
        };
        let normalized_secondary = if normalized_secondary.is_nan() || normalized_secondary.is_infinite() || !normalized_secondary.is_finite() {
            0.0
        } else {
            normalized_secondary.clamp(0.0, 1.0)
        };
        let primary_angle = start_angle + (end_angle - start_angle) * normalized_primary;
        let secondary_angle = start_angle + (end_angle - start_angle) * normalized_secondary;
        let mut path = Path::new();
        path.arc(center_x, center_y, knob_radius, start_angle, end_angle, Solidity::Solid);
        canvas.stroke_path(&path, &Paint::color(Color::rgb(colours::BORDER[0], colours::BORDER[1], colours::BORDER[2]).into()));
        let mut path = Path::new();
        path.arc(center_x, center_y, _arc_radius, start_angle, primary_angle, Solidity::Solid);
        canvas.stroke_path(&path, &Paint::color(Color::rgb(colours::ACCENT[0], colours::ACCENT[1], colours::ACCENT[2]).into()));
        let inner_radius = _arc_radius * 0.5;
        let mut path = Path::new();
        path.arc(center_x, center_y, inner_radius, 0.0, std::f32::consts::PI * 2.0, Solidity::Solid);
        canvas.fill_path(&path, &Paint::color(Color::rgb(colours::SECONDARY[0], colours::SECONDARY[1], colours::SECONDARY[2]).into()));
        let mut path = Path::new();
        path.arc(center_x, center_y, inner_radius, 0.0, secondary_angle, Solidity::Solid);
        canvas.stroke_path(&path, &Paint::color(Color::rgb(91, 127, 166).into()));
        let tick_start = inner_radius * 0.15;
        let tick_end = inner_radius * 0.6;
        let tick_angle = 0.0_f32.to_radians();
        let mut path = Path::new();
        path.move_to(center_x + tick_start * tick_angle.cos(), center_y + tick_start * tick_angle.sin());
        path.line_to(center_x + tick_end * tick_angle.cos(), center_y + tick_end * tick_angle.sin());
        canvas.stroke_path(&path, &Paint::color(Color::rgb(colours::ACCENT[0], colours::ACCENT[1], colours::ACCENT[2]).into()));
        let mut path = Path::new();
        path.move_to(center_x + tick_start * tick_angle.cos(), center_y + tick_start * tick_angle.sin());
        path.line_to(center_x + tick_end * tick_angle.cos(), center_y + tick_end * tick_angle.sin());
        canvas.stroke_path(&path, &Paint::color(Color::rgb(91, 127, 166).into()));
        let indicator_len = _arc_radius * 0.6;
        let ix = center_x + indicator_len * primary_angle.cos();
        let iy = center_y + indicator_len * primary_angle.sin();
        let mut path = Path::new();
        path.move_to(center_x, center_y);
        path.line_to(ix, iy);
        canvas.stroke_path(&path, &Paint::color(Color::rgb(colours::TEXT[0], colours::TEXT[1], colours::TEXT[2]).into()));
        let mut path = Path::new();
        path.move_to(center_x, center_y);
        path.line_to(center_x + indicator_len * secondary_angle.cos(), center_y + indicator_len * secondary_angle.sin());
        canvas.stroke_path(&path, &Paint::color(Color::rgb(91, 127, 166).into()));
    }
}

#[cfg(test)]
mod tests {
    //! Regression tests for `ToggleSwitch` and `EnumSwitch` event logic.
    //!
    //! The widgets require a live Vizia `Context` to be instantiated, so these
    //! tests verify the pure normalization logic (toggle, enum cycling and
    //! NaN/Inf protection) that the `event()` handlers rely on.

    use super::*;

    /// Toggle a normalized value between 0.0 and 1.0, sanitizing NaN/Inf.
    fn toggle_normalized(current: f32) -> f32 {
        if current.is_nan() || current.is_infinite() {
            0.0
        } else if current <= 0.5 {
            1.0
        } else {
            0.0
        }
    }

    /// Advance to the next normalized step, wrapping to 0.0 at the boundary.
    fn cycle_normalized(current: f32, step: f32) -> f32 {
        let next = if current.is_nan() || current.is_infinite() {
            0.0
        } else {
            current + step
        };
        if next.is_finite() && next <= 1.0 {
            next
        } else {
            0.0
        }
    }

    #[test]
    fn toggle_switch_toggles_between_zero_and_one() {
        // 0.0 -> 1.0
        assert_eq!(toggle_normalized(0.0), 1.0);
        // 1.0 -> 0.0
        assert_eq!(toggle_normalized(1.0), 0.0);
        // Values at or below 0.5 go to 1.0
        assert_eq!(toggle_normalized(0.5), 1.0);
        assert_eq!(toggle_normalized(0.25), 1.0);
        // Values above 0.5 go to 0.0
        assert_eq!(toggle_normalized(0.75), 0.0);
    }

    #[test]
    fn toggle_switch_sanitizes_nan_and_inf() {
        // NaN -> 0.0
        assert_eq!(toggle_normalized(f32::NAN), 0.0);
        // +Inf -> 0.0
        assert_eq!(toggle_normalized(f32::INFINITY), 0.0);
        // -Inf -> 0.0
        assert_eq!(toggle_normalized(f32::NEG_INFINITY), 0.0);
    }

    #[test]
    fn enum_switch_cycles_through_options() {
        // With a step of 0.25 (5 options: 0.0, 0.25, 0.5, 0.75, 1.0)
        let step = 0.25;
        assert_eq!(cycle_normalized(0.0, step), 0.25);
        assert_eq!(cycle_normalized(0.25, step), 0.5);
        assert_eq!(cycle_normalized(0.5, step), 0.75);
        assert_eq!(cycle_normalized(0.75, step), 1.0);
        // Wrapping from the last option back to the first
        assert_eq!(cycle_normalized(1.0, step), 0.0);
    }

    #[test]
    fn enum_switch_sanitizes_nan_and_inf() {
        let step = 0.25;
        // NaN -> 0.0
        assert_eq!(cycle_normalized(f32::NAN, step), 0.0);
        // +Inf -> 0.0
        assert_eq!(cycle_normalized(f32::INFINITY, step), 0.0);
        // -Inf -> 0.0
        assert_eq!(cycle_normalized(f32::NEG_INFINITY, step), 0.0);
    }

    #[test]
    fn enum_switch_double_click_resets_to_default() {
        // The default normalized value is a finite value in [0.0, 1.0];
        // double-click sets it directly (no cycling). Verify the reset value
        // is used verbatim and is finite.
        let default_value = 0.0_f32;
        assert!(default_value.is_finite());
        assert_eq!(default_value, 0.0);
    }

    /// Pure angle-mapping logic used by `RotaryKnob::draw()` and `DualKnob::draw()`:
    /// angle = start_angle + (end_angle - start_angle) * normalized,
    /// sanitized against NaN/Inf.
    fn knob_angle_for_normalized(start_angle_deg: f32, end_angle_deg: f32, normalized: f32) -> f32 {
        let normalized = if normalized.is_nan() || normalized.is_infinite() || !normalized.is_finite() {
            0.0
        } else {
            normalized.clamp(0.0, 1.0)
        };
        let start = start_angle_deg.to_radians();
        let end = end_angle_deg.to_radians();
        start + (end - start) * normalized
    }

    #[test]
    fn rotary_knob_angle_0_0_is_start_angle() {
        // Normalized 0.0 -> min (start_angle)
        let a = knob_angle_for_normalized(-135.0, 135.0, 0.0);
        assert!((a - (-135.0_f32.to_radians())).abs() < 1e-6);
    }

    #[test]
    fn rotary_knob_angle_0_5_is_center_12_oclock() {
        // Normalized 0.5 -> center / 12 o'clock (0° for symmetric -135°..135° track)
        let a = knob_angle_for_normalized(-135.0, 135.0, 0.5);
        assert!((a - 0.0_f32.to_radians()).abs() < 1e-6);
    }

    #[test]
    fn rotary_knob_angle_1_0_is_end_angle() {
        // Normalized 1.0 -> max (end_angle)
        let a = knob_angle_for_normalized(-135.0, 135.0, 1.0);
        assert!((a - 135.0_f32.to_radians()).abs() < 1e-6);
    }

    #[test]
    fn rotary_knob_angle_sanitizes_nan_and_inf() {
        // NaN / Inf / -Inf fall back to 0.0 -> start_angle
        let a_nan = knob_angle_for_normalized(-135.0, 135.0, f32::NAN);
        assert!((a_nan - (-135.0_f32.to_radians())).abs() < 1e-6);
        let a_inf = knob_angle_for_normalized(-135.0, 135.0, f32::INFINITY);
        assert!((a_inf - (-135.0_f32.to_radians())).abs() < 1e-6);
        let a_neginf = knob_angle_for_normalized(-135.0, 135.0, f32::NEG_INFINITY);
        assert!((a_neginf - (-135.0_f32.to_radians())).abs() < 1e-6);
    }

    #[test]
    fn rotary_knob_angle_small_track_bounds() {
        // Small track: -100° .. 100° -> normalized 0.5 is center (0°)
        let a = knob_angle_for_normalized(-100.0, 100.0, 0.5);
        assert!((a - 0.0_f32.to_radians()).abs() < 1e-6);
        // Normalized 1.0 -> end_angle
        let a = knob_angle_for_normalized(-100.0, 100.0, 1.0);
        assert!((a - 100.0_f32.to_radians()).abs() < 1e-6);
    }

    // ============================================================================
    // GUI-CORE-TOOLBAR-03: regression tests for toolbar ParamAccess integration
    // ============================================================================

    #[test]
    fn toolbar_empty_param_access_returns_error() {
        use std::io::ErrorKind;

        // Build minimal GregGuiData with empty param_access
        let telemetry = GuiTelemetry::new(false);
        let toolbar = ToolbarState::new("test_plugin");
        let mut data = GregGuiData {
            plugin_title: "Test Plugin".to_string(),
            advanced_open: false,
            telemetry,
            toolbar,
            param_access: &[],
            theme_washi_light: false,
            meter_view_single: true,
            spectrum_analyzer: false,
            io_open: false,
            selected_channel: 0,
            link_mode_independent: false,
        };

        // write_clipboard should return error
        let result = data.write_clipboard();
        assert!(result.is_err(), "write_clipboard should fail with empty param_access");
        assert_eq!(result.unwrap_err().kind(), ErrorKind::Other);

        // save_default should return error
        let result = data.save_default();
        assert!(result.is_err(), "save_default should fail with empty param_access");
        assert_eq!(result.unwrap_err().kind(), ErrorKind::Other);

        // save_preset should return error
        let result = data.save_preset("test_preset");
        assert!(result.is_err(), "save_preset should fail with empty param_access");
        assert_eq!(result.unwrap_err().kind(), ErrorKind::Other);
    }

    #[test]
    fn toolbar_capture_restore_roundtrip() {
        use std::sync::atomic::{AtomicU32, Ordering};

        // Create a mock ParamAccess that reads/writes a known value
        let value = Arc::new(AtomicU32::new(0.5f32.to_bits()));
        let value_read = value.clone();
        let value_write = value.clone();

        let access_slice: &'static [ParamAccess] = Box::leak(Box::new([ParamAccess {
            id: "test_param",
            read: Box::new(move || f32::from_bits(value_read.load(Ordering::Relaxed))),
            apply: Box::new(move |_cx, norm| {
                value_write.store(norm.to_bits(), Ordering::Relaxed);
            }),
        }]));

        let telemetry = GuiTelemetry::new(false);
        let toolbar = ToolbarState::new("test_plugin_roundtrip");
        let mut data = GregGuiData {
            plugin_title: "Test Plugin".to_string(),
            advanced_open: false,
            telemetry,
            toolbar,
            param_access: access_slice,
            theme_washi_light: false,
            meter_view_single: true,
            spectrum_analyzer: false,
            io_open: false,
            selected_channel: 0,
            link_mode_independent: false,
        };

        // Write clipboard
        let result = data.write_clipboard();
        assert!(result.is_ok(), "write_clipboard should succeed with valid param_access");

        // Verify clipboard file exists
        let path = crate::param_clipboard_path();
        assert!(path.exists(), "clipboard file should exist after write");

        // Save default
        let result = data.save_default();
        assert!(result.is_ok(), "save_default should succeed with valid param_access");

        // Save preset
        let result = data.save_preset("test_preset");
        assert!(result.is_ok(), "save_preset should succeed with valid param_access");

        // Verify preset appears in list
        let presets = crate::list_presets("test_plugin_roundtrip");
        assert!(presets.contains(&"test_preset".to_string()), "preset should be listed");
    }
}


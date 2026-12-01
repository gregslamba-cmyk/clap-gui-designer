//! Telemetria lock‑free condivisa tra thread DSP (`process()`) e thread GUI (60 FPS).
//! Definizioni migrata da `crates/greg_gui_core/src/lib.rs` per modularizzazione.

#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

/// Numero massimo di canali simultanei supportati nei meter multicanale SX/DX.
pub const MAX_GUI_CHANNELS: usize = 16;

/// Telemetria lock‑free condivisa tra thread DSP (`process()`) e thread GUI (60 FPS).
#[derive(Clone)]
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
}

/// Stato della barra universale A/B Compare + preset directory index.
#[derive(Debug, Clone)]
pub struct ToolbarState {
    /// Due snapshot A/B in memoria.
    pub ab_slots: [Option<AbSnapshot>; 2],
    /// Slot attivo corrente (0 = A, 1 = B).
    pub ab_active: usize,
    /// Identificativo plugin usato per path file default/preset.
    pub plugin_id: String,
    /// Elenco nomi preset tenuti in memoria.
    pub preset_names: Vec<String>,
    /// Indice preset selezionato in `preset_names`.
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

/// Snapshot serializzabile dei parametri di un plugin, keyed da param id → valore normalizzato.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct AbSnapshot {
    pub values: Vec<(String, f32)>,
}

impl AbSnapshot {
    /// Cattura i valori normalizzati correnti dalla lista di accesso parametri.
    pub fn capture(access: &[ParamAccess]) -> Self {
        let mut values = Vec::with_capacity(access.len());
        for acc in access {
            values.push((acc.id.to_string(), (acc.read)()));
        }
        values.sort_by(|a, b| a.0.cmp(&b.0));
        Self { values }
    }

    /// Restituisce i valori normalizzati attraverso il contesto GUI event.
    pub fn restore(&self, cx: &mut EventContext, access: &[ParamAccess]) {
        for acc in access {
            if let Some((_, v)) = self.values.iter().find(|(id, _)| id == acc.id) {
                (acc.apply)(cx, *v);
            }
        }
    }
}

//! Path per la clipboard parametri condivisa: `~/.cache/analog-vibe/param_clipboard.json`.
pub fn param_clipboard_path() -> std::path::PathBuf {
    let base = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let p = std::path::PathBuf::from(base).join(".cache").join("analog-vibe/param_clipboard.json");
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    p
}

//! Path per stato di default utente di un plugin: `~/.config/analog-vibe/<plugin_id>.json`.
pub fn default_state_path(plugin_id: &str) -> std::path::PathBuf {
    let base = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    std::path::PathBuf::from(base).join(format!("analog-vibe/{plugin_id}.json"))
}

//! Directory per i preset di un plugin: `~/.config/analog-vibe/presets/<plugin_id>/`.
pub fn presets_dir(plugin_id: &str) -> std::path::PathBuf {
    let base = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    std::path::PathBuf::from(base).join(format!("analog-vibe/presets/{plugin_id}"))
}
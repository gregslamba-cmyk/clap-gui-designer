//! Layout helpers: parametri, griglia, canale, preset browser.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParamDef;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetKind {
    Knob,
    Switch,
    Dropdown,
    Meter,
    Fader,
}

pub fn param_grid() {}

// Re-export from sibling modules
pub use crate::channel_column::channel_column;
pub use crate::preset_browser::PresetBrowser;
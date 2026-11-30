//! Example: Preview dei widget GUI e dei 5 temi GuiTheme.
//!
//! Eseguire con:
//! `cargo run --release -p greg_gui_core --example preview`

use greg_gui_core::{GuiTheme, ThemePalette};

/// Elenco dei 5 temi disponibili.
const THEMES: [GuiTheme; 5] = [
    GuiTheme::VintageCream,
    GuiTheme::ConsoleSage,
    GuiTheme::TapePeach,
    GuiTheme::SpatialLavender,
    GuiTheme::ModernSurgical,
];

fn main() {
    println!("=== Greg GUI Core — Preview Temi ===");
    println!();

    // Selettore tema simulato: scegli un tema tra i 5 disponibili.
    // In una GUI reale, `PresetBrowser` gestisce la selezione interattiva.
    for (i, theme) in THEMES.iter().enumerate() {
        let palette = ThemePalette::for_theme(*theme);
        println!(
            "  {}. {:18}  panel=#{:02X}{:02X}{:02X}  accent=#{:02X}{:02X}{:02X}",
            i + 1,
            format!("{:?}", theme),
            palette.panel_base[0], palette.panel_base[1], palette.panel_base[2],
            palette.accent_primary[0], palette.accent_primary[1], palette.accent_primary[2],
        );
    }

    println!();
    println!("Widget disponibili in greg_gui_core:");
    println!("  - RotaryKnob / DualKnob / BipolarKnob");
    println!("  - ToggleSwitch / EnumSwitch / DropdownSelect");
    println!("  - ChannelMeterView / GainReductionBarView");
    println!("  - ChannelColumn (fader + pan + mute/solo + meter)");
    println!("  - PresetBrowser (selettore dei 5 GuiTheme)");
    println!();
    println!(
        "Tema di default: {:?}",
        THEMES[0]
    );
}
//! Design tokens for the Greg Audio GUI – flat, minimal, readable.
//!
//! All colours, sizes, radii and gutters used across every widget live here
//! so that the visual language stays consistent across the whole suite.

/// Background / surface colours (Ableton‑Live / Valhalla inspired).
pub mod colours {
    pub const SURFACE:    [u8; 3] = [32, 35, 42];      // #20232A
    pub const BORDER:     [u8; 3] = [46, 51, 61];      // #2E333D
    pub const ACCENT:     [u8; 3] = [229, 169, 59];    // #E5A93B
    pub const TEXT:       [u8; 3] = [241, 245, 249];   // #F1F5F9
    pub const SECONDARY:  [u8; 3] = [91, 127, 166];   // #5B7FA6 (blu-acciaio DualKnob)
}

/// Standard UI metrics.
pub mod metrics {
    pub const KNOB_W:        f32 = 80.0;
    pub const KNOB_H:        f32 = 88.0;
    #[allow(dead_code)]
    pub const KNOB_RADIUS:   f32 = 24.0;
    pub const GUTTER:        f32 = 10.0;

    /// Knob visual diameters (px) per `KnobSize`.
    #[allow(dead_code)]
    pub const KNOB_SIZE_LARGE: f32 = 64.0;
    #[allow(dead_code)]
    pub const KNOB_SIZE_MEDIUM: f32 = 48.0;
    #[allow(dead_code)]
    pub const KNOB_SIZE_SMALL: f32 = 36.0;
}
/// 9 Temi Cromatici per Archetipo (GUI_SPEC.md §6.1 + §11 Estetica Giapponese).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiTheme {
    VintageCream,   // Valvolare / Opto / Passive EQ
    ConsoleSage,    // Channel Strip & Console EQ
    TapePeach,      // Nastro & FET/Saturatori
    SpatialLavender,// Riverberi 3D, Phase/Mod
    ModernSurgical, // Mastering, Surgical EQ, Limiter
    /// Blu cobalto anodizzato – tema opto valvolare
    CobaltBlue,
    /// Viola ametista profondo – tema EQ boutique
    RoyalViolet,
    /// Oro obsidiano – tema mastering vintage
    ObsidianGold,
    /// Cremisi Tolex – tema amplificatori
    TolexCrimson,
    /// Ambra Tweed – tema vintage
    TweedAmber,
    // Minimalismo giapponese – variante Sumi Dark (inchiostro) — DEFAULT
    ZenMinimalSumiDark,
    /// Minimalismo giapponese – variante Washi Light (carta avorio)
    ZenMinimalWashiLight,
}

/// Palette completa per un tema.
#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub panel_base: [u8; 3],
    pub panel_card: [u8; 3],
    pub border: [u8; 3],
    pub text_primary: [u8; 3],
    pub accent_primary: [u8; 3],
    pub accent_secondary: [u8; 3],
    pub accent_warm: [u8; 3],
    pub led_green: [u8; 3],
    pub led_red: [u8; 3],
    pub led_yellow: [u8; 3],
    pub knob_indicator: [u8; 3],
    pub meter_scale_bg: [u8; 3],
    pub meter_scale_line: [u8; 3],
    pub meter_needle: [u8; 3],
}

impl ThemePalette {
    /// Restituisce la palette per il tema specificato.
    pub fn for_theme(theme: GuiTheme) -> Self {
        match theme {
            GuiTheme::VintageCream => Self {
                panel_base: [232, 220, 200],   // #E8DCC8 crema
                panel_card: [223, 209, 186],   // #DFD1BA
                border: [184, 168, 142],       // #B8A88E
                text_primary: [30, 28, 26],    // #1E1C1A
                accent_primary: [217, 108, 74], // #D96C4A rame
                accent_secondary: [47, 111, 109], // #2F6F6D ottanio
                accent_warm: [212, 163, 115],  // #D4A373 pesca
                led_green: [107, 207, 127],    // #6BCF7F
                led_red: [229, 83, 83],        // #E55353
                led_yellow: [240, 199, 94],    // #F0C75E
                knob_indicator: [229, 169, 59], // #E5A93B ambra
                meter_scale_bg: [20, 22, 25],  // #141619
                meter_scale_line: [90, 94, 101], // #5A5E65
                meter_needle: [229, 169, 59],   // #E5A93B
            },
            GuiTheme::ConsoleSage => Self {
                panel_base: [35, 41, 38],      // #232926
                panel_card: [43, 51, 47],      // #2B332F
                border: [74, 87, 80],          // #4A5750
                text_primary: [236, 235, 230], // #ECEBE6
                accent_primary: [168, 181, 160], // #A8B5A0 salvia
                accent_secondary: [229, 169, 59], // #E5A93B ambra
                accent_warm: [212, 163, 115],  // #D4A373 pesca
                led_green: [107, 207, 127],    // #6BCF7F
                led_red: [229, 83, 83],        // #E55353
                led_yellow: [240, 199, 94],    // #F0C75E
                knob_indicator: [229, 169, 59], // #E5A93B
                meter_scale_bg: [20, 22, 25],
                meter_scale_line: [90, 94, 101],
                meter_needle: [229, 169, 59],
            },
            GuiTheme::TapePeach => Self {
                panel_base: [30, 27, 26],      // #1E1B1A
                panel_card: [40, 35, 33],      // #282321
                border: [70, 60, 56],          // #463C38
                text_primary: [242, 236, 230], // #F2ECE6
                accent_primary: [212, 163, 115], // #D4A373 pesca
                accent_secondary: [229, 169, 59], // #E5A93B ambra VU
                accent_warm: [217, 108, 74],   // #D96C4A rame
                led_green: [107, 207, 127],
                led_red: [229, 83, 83],
                led_yellow: [240, 199, 94],
                knob_indicator: [229, 169, 59],
                meter_scale_bg: [20, 22, 25],
                meter_scale_line: [90, 94, 101],
                meter_needle: [229, 169, 59],
            },
            GuiTheme::SpatialLavender => Self {
                panel_base: [25, 24, 34],      // #191822
                panel_card: [34, 32, 46],      // #22202E
                border: [58, 54, 77],          // #3A364D
                text_primary: [236, 234, 242], // #ECEAF2
                accent_primary: [184, 176, 200], // #B8B0C8 lavanda
                accent_secondary: [126, 200, 227], // #7EC8E3 cielo
                accent_warm: [212, 163, 115],
                led_green: [107, 207, 127],
                led_red: [229, 83, 83],
                led_yellow: [240, 199, 94],
                knob_indicator: [126, 200, 227], // cielo
                meter_scale_bg: [20, 22, 25],
                meter_scale_line: [90, 94, 101],
                meter_needle: [126, 200, 227],
            },
            GuiTheme::ModernSurgical => Self {
                panel_base: [18, 20, 24],      // #121418
                panel_card: [24, 27, 33],      // #181B21
                border: [42, 47, 58],          // #2A2F3A
                text_primary: [241, 245, 249], // #F1F5F9
                accent_primary: [59, 199, 229], // #3BC7E5 ciano
                accent_secondary: [229, 169, 59], // #E5A93B ambra
                accent_warm: [217, 108, 74],
                led_green: [107, 207, 127],
                led_red: [229, 83, 83],
                led_yellow: [240, 199, 94],
                knob_indicator: [59, 199, 229], // ciano
                meter_scale_bg: [20, 22, 25],
                meter_scale_line: [90, 94, 101],
                meter_needle: [59, 199, 229],
            },
            // Minimalismo giapponese – variante Sumi Dark (inchiostro) — DEFAULT
            GuiTheme::ZenMinimalSumiDark => Self {
                panel_base: [1, 11, 17],   // #1A1B1D sumi charcoal
                panel_card: [45, 41, 36],   // #4A4D52 secondary grid
                border: [64, 69, 80],      // #4A4D52
                text_primary: [241, 245, 249], // #E5E2DA washi white
                accent_primary: [229, 169, 59], // #E5A93B amber tick
                accent_secondary: [47, 111, 109], // #2F6F6D ottanio
                accent_warm: [212, 163, 115],  // #D4A373 pesca
                led_green: [107, 207, 127],    // #6BCF7F
                led_red: [229, 83, 83],        // #E55353
                led_yellow: [240, 199, 94],    // #F0C75E
                knob_indicator: [229, 169, 59], // #E5A93B
                meter_scale_bg: [20, 22, 25],  // #141619
                meter_scale_line: [90, 94, 101], // #5A5E65
                meter_needle: [229, 169, 59],   // #E5A93B
            },
            // Minimalismo giapponese – variante Washi Light (carta avorio) — LIGHT
            GuiTheme::ZenMinimalWashiLight => Self {
                panel_base: [244, 242, 198], // #F4F2EC card
                panel_card: [226, 210, 194],   // #F2ECE6
                border: [250, 246, 208],       // #F4F2EC
                text_primary: [30, 28, 26],    // #E5E2DA washi text
                accent_primary: [229, 169, 59], // #E5A93B amber tick
                accent_secondary: [47, 111, 109], // #2F6F6D ottanio
                accent_warm: [212, 163, 115],  // #D4A373 pesca
                led_green: [107, 207, 127],    // #6BCF7F
                led_red: [229, 83, 83],        // #E55353
                led_yellow: [240, 199, 94],    // #F0C75E
                knob_indicator: [229, 169, 59], // #E5A93B
                meter_scale_bg: [20, 22, 25],  // #141619
                meter_scale_line: [90, 94, 101], // #5A5E65
                meter_needle: [229, 169, 59],   // #E5A93B
            },
            _ => Self::for_theme(GuiTheme::ModernSurgical),
        }
    }
}
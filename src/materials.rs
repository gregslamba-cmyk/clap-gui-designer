//! Procedural material rendering helpers (`femtovg`) for surface materials.
//!
//! Each variant maps to a light/alpha overlay on card/knob backgrounds.
//! All values are f64 alpha channels; no bitmap assets required.

use crate::prelude::*;
use crate::gui_tokens::ThemePalette;
use nih_plug_vizia::vizia::vg::{Paint, Path, Solidity};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceMaterial {
    WalnutWood,
    OakAshWood,
    BrushedMetal,
    EnamelCrepe,
    AnodizedBeadBlast,
    TolexLeather,
    MatteCarbon,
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
    /// Minimalismo giapponese – variante Sumi Dark (inchiostro)
    ZenMinimalSumiDark,
    /// Minimalismo giapponese – variante Washi Light (carta avorio)
    ZenMinimalWashiLight,
}

impl SurfaceMaterial {
    /// Returns the base color palette for this material (lightness/alpha).
    pub fn base_color(&self) -> [u8; 3] {
        match self {
            SurfaceMaterial::WalnutWood => [217, 72, 35],
            SurfaceMaterial::OakAshWood => [200, 169, 70],
            SurfaceMaterial::BrushedMetal => [128, 128, 128],
            SurfaceMaterial::EnamelCrepe => [255, 255, 240],
            SurfaceMaterial::AnodizedBeadBlast => [180, 140, 80],
            SurfaceMaterial::TolexLeather => [150, 120, 60],
            SurfaceMaterial::MatteCarbon => [40, 30, 20],
            SurfaceMaterial::CobaltBlue => [24, 42, 66],
            SurfaceMaterial::RoyalViolet => [34, 33, 59],
            SurfaceMaterial::ObsidianGold => [24, 24, 28],
            SurfaceMaterial::TolexCrimson => [64, 24, 20],
            SurfaceMaterial::TweedAmber => [24, 24, 28],
            SurfaceMaterial::ZenMinimalSumiDark => [20, 21, 24],
            SurfaceMaterial::ZenMinimalWashiLight => [237, 234, 226],
        }
    }

    /// Returns the alpha channel intensity for the wood grain effect.
    pub fn grain_alpha(&self) -> f32 {
        match self {
            SurfaceMaterial::WalnutWood => 0.11,
            SurfaceMaterial::OakAshWood => 0.375,
            SurfaceMaterial::BrushedMetal => 0.04,
            SurfaceMaterial::EnamelCrepe => 0.025,
            SurfaceMaterial::AnodizedBeadBlast => 0.1,
            SurfaceMaterial::TolexLeather => 0.6,
            SurfaceMaterial::MatteCarbon => 0.9,
            // I temi nuovi hanno nessuna grain: alpha 0.0 (solo patina aging).
            SurfaceMaterial::CobaltBlue => 0.0,
            SurfaceMaterial::RoyalViolet => 0.0,
            SurfaceMaterial::ObsidianGold => 0.0,
            SurfaceMaterial::TolexCrimson => 0.0,
            SurfaceMaterial::TweedAmber => 0.0,
            SurfaceMaterial::ZenMinimalSumiDark => 0.0,
            SurfaceMaterial::ZenMinimalWashiLight => 0.0,
        }
    }
}

/// Draw the procedural surface material on the given canvas region.
///
/// Fills the rectangle `x, y, w, h` with the theme's `panel_base` color, then
/// applies a micro-finish overlay according to `material`:
/// - `BrushedMetal`: horizontal micro-striates + 4 corner rack screws.
/// - `EnamelCrepe`: fine vertical dash grain.
/// - `WalnutWood` / `OakAshWood`: diagonal wood-grain strokes.
/// - `AnodizedBeadBlast`: uniform satin (no extra overlay).
/// - `TolexLeather`: hammered texture (small dots).
/// - `MatteCarbon`: pure matte (base only).
pub fn draw_surface_material(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    palette: ThemePalette,
    material: SurfaceMaterial,
) {
    let base = palette.panel_base;
    let mut path = Path::new();
    path.rect(x, y, w, h);
    canvas.fill_path(&path, &Paint::color(Color::rgb(base[0], base[1], base[2]).into()));

    // Micro-finish overlay based on material grain alpha
    let grain = material.grain_alpha();
    let overlay_alpha = (grain * 255.0) as u8;
    let overlay = Color::rgba(0, 0, 0, overlay_alpha);

    match material {
        SurfaceMaterial::BrushedMetal => {
            // 3 horizontal micro-striates
            let mut strip = Path::new();
            let h_step = (h / 4.0).max(1.0);
            for i in 0..3i32 {
                let sy = y + (i as f32 * h_step);
                strip.rect(x, sy, w, 1.0);
                canvas.stroke_path(&strip, &Paint::color(overlay.into()));
            }
            // 4 corner rack screws
            let r = 2.0f32;
            let corners = [
                (x + r, y + r),
                (x + w - r, y + r),
                (x + r, y + h - r),
                (x + w - r, y + h - r),
            ];
            for (sx, sy) in corners {
                let mut screw = Path::new();
                screw.arc(sx, sy, r, 0.0, 2.0 * std::f32::consts::PI, Solidity::Solid);
                canvas.fill_path(&screw, &Paint::color(overlay.into()));
            }
        }
        SurfaceMaterial::EnamelCrepe => {
            // Fine vertical dash grain
            let mut dash = Path::new();
            for ix in (x as i32..(x as i32 + w as i32)).step_by(4) {
                dash.rect(ix as f32, y, 1.0, 4.0);
                canvas.stroke_path(&dash, &Paint::color(overlay.into()));
            }
        }
        SurfaceMaterial::WalnutWood => {
            // Diagonal wood grain: two strokes
            let mut stroke = Path::new();
            stroke.move_to(x, y);
            stroke.line_to(x + w * 0.3, y + h);
            canvas.stroke_path(&stroke, &Paint::color(overlay.into()));
            let mut stroke2 = Path::new();
            stroke2.move_to(x + 5.0, y + 5.0);
            stroke2.line_to(x + w * 0.4, y + h - 5.0);
            canvas.stroke_path(&stroke2, &Paint::color(overlay.into()));
        }
        SurfaceMaterial::OakAshWood => {
            // Warm wood grain: two concentric arcs
            let cx = x + w / 2.0;
            let cy = y + h / 2.0;
            let radius = (w * 0.2).min(h * 0.2);
            let mut arc = Path::new();
            arc.arc(cx, cy, radius, 0.0, std::f32::consts::PI, Solidity::Solid);
            canvas.stroke_path(&arc, &Paint::color(overlay.into()));
            let mut arc2 = Path::new();
            arc2.arc(cx, cy, radius * 0.6, std::f32::consts::PI, 2.0 * std::f32::consts::PI, Solidity::Solid);
            canvas.stroke_path(&arc2, &Paint::color(overlay.into()));
        }
        SurfaceMaterial::TolexLeather => {
            // Hammered texture: scattered small circles
            let mut dot = Path::new();
            for ix in (x as i32..(x as i32 + w as i32)).step_by(8) {
                for iy in (y as i32..(y as i32 + h as i32)).step_by(8) {
                    dot.arc(ix as f32, iy as f32, 1.5, 0.0, 2.0 * std::f32::consts::PI, Solidity::Solid);
                }
            }
            canvas.fill_path(&dot, &Paint::color(overlay.into()));
        }
        SurfaceMaterial::AnodizedBeadBlast | SurfaceMaterial::MatteCarbon => {
            // Uniform satin / pure matte: no extra overlay
        }
        // Nuovi temi: solo patina aging (grain_alpha = 0.0) — nessun overlay extra
        SurfaceMaterial::CobaltBlue
        | SurfaceMaterial::RoyalViolet
        | SurfaceMaterial::ObsidianGold
        | SurfaceMaterial::TolexCrimson
        | SurfaceMaterial::TweedAmber
        | SurfaceMaterial::ZenMinimalSumiDark
        | SurfaceMaterial::ZenMinimalWashiLight => {}
    }
}
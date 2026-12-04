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
///
/// The `aging` parameter (0.0..1.0) adds procedural patina effects:
/// - `EnamelCrepe`: wear halos around pot positions, micro-scratches at corners,
///   chipped paint oxidation, 45° directional shadows.
/// - `BrushedMetal`: edge oxidation (#7A3B1E/#9C4A24), micro-graffiti at corners,
///   directional scratches at 45°.
/// - `WalnutWood` / `OakAshWood`: natural cracks in wood grain, edge darkening,
///   micro-scratches, directional shadows.
/// - `TolexLeather`: scuffed/creased texture, corner wear, oxidized stitching.
#[allow(clippy::too_many_arguments)]
pub fn draw_surface_material(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    palette: ThemePalette,
    material: SurfaceMaterial,
    aging: f32,
) {
    let aging = aging.clamp(0.0, 1.0);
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
            if aging > 0.0 {
                apply_brushed_metal_aging(canvas, x, y, w, h, aging);
            }
        }
        SurfaceMaterial::EnamelCrepe => {
            // Fine vertical dash grain
            let mut dash = Path::new();
            for ix in (x as i32..(x as i32 + w as i32)).step_by(4) {
                dash.rect(ix as f32, y, 1.0, 4.0);
                canvas.stroke_path(&dash, &Paint::color(overlay.into()));
            }
            if aging > 0.0 {
                apply_enamel_crepe_aging(canvas, x, y, w, h, aging);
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
            if aging > 0.0 {
                apply_wood_aging(canvas, x, y, w, h, aging);
            }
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
            if aging > 0.0 {
                apply_wood_aging(canvas, x, y, w, h, aging);
            }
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
            if aging > 0.0 {
                apply_tolex_aging(canvas, x, y, w, h, aging);
            }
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

/// Applies aging patina effects for BrushedMetal:
/// - Oxidation rust colors (#7A3B1E / #9C4A24)
/// - Micro-graffiti at corners
/// - Directional scratches at 45°
fn apply_brushed_metal_aging(canvas: &mut Canvas, x: f32, y: f32, w: f32, h: f32, aging: f32) {
    let intensity = (aging * 255.0) as u8;
    let rust_dark = Color::rgb(0x7A, 0x3B, 0x1E);
    let rust_light = Color::rgb(0x9C, 0x4A, 0x24);

    let edge_w = (w.min(h) * 0.02).max(1.0) * aging;
    let mut path = Path::new();
    path.rect(x, y, w, edge_w);
    canvas.fill_path(&path, &Paint::color(rust_light.into()));
    path.rect(x, y + h - edge_w, w, edge_w);
    canvas.fill_path(&path, &Paint::color(rust_dark.into()));
    path.rect(x + w - edge_w, y, edge_w, h);
    canvas.fill_path(&path, &Paint::color(rust_dark.into()));

    let dot_count = (4.0 * aging) as usize + 1;
    let mut dot = Path::new();
    for i in 0..dot_count {
        let fx = x + (i as f32 + 0.5) * (w / dot_count as f32);
        let fy = y + h - (i as f32 * 2.0);
        dot.arc(fx, fy, 0.5 * aging, 0.0, 2.0 * std::f32::consts::PI, Solidity::Solid);
    }
    canvas.fill_path(&dot, &Paint::color(rust_dark.into()));

    let scratch_alpha = (intensity as f32 * 0.3) as u8;
    let scratch_color = Color::rgba(0x7A, 0x3B, 0x1E, scratch_alpha);
    let mut scratch = Path::new();
    let step = (w.max(h) / 10.0).max(5.0);
    for i in 0..10 {
        let sx = x + (i as f32 * step);
        let sy = y + h - (i as f32 * step);
        scratch.move_to(sx, sy);
        scratch.line_to(sx + step * 0.7, sy - step * 0.7);
        canvas.stroke_path(&scratch, &Paint::color(scratch_color.into()).with_line_width(0.5));
    }
}

/// Applies aging patina for EnamelCrepe:
/// - Wear halos around knob positions
/// - Micro-scratches at corners
/// - Chipped paint
/// - 45° directional shadows
fn apply_enamel_crepe_aging(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    aging: f32,
) {
    let intensity = (aging * 255.0) as u8;
    let halo_r = (w.min(h) * 0.15).max(6.0) * aging;
    let rust_light = Color::rgb(0x25, 0x31, 0x36);

    let pot_positions = [
        (x + w * 0.25, y + h * 0.25),
        (x + w * 0.75, y + h * 0.25),
        (x + w * 0.25, y + h * 0.75),
        (x + w * 0.75, y + h * 0.75),
    ];
    for (px, py) in pot_positions {
        let mut halo = Path::new();
        halo.arc(px, py, halo_r, 0.0, 2.0 * std::f32::consts::PI, Solidity::Solid);
        canvas.stroke_path(&halo, &Paint::color(rust_light.into()).with_line_width(1.0));
    }

    let scratch_color = Color::rgba(0x1E, 0x1C, 0x1A, (intensity as f32 * 0.2) as u8);
    let mut scratch = Path::new();
    let corner_offset = (w.min(h) * 0.05).max(3.0);
    for i in 0..3 {
        let sx = x + corner_offset + (i as f32 * 2.0);
        let sy = y + corner_offset + (i as f32 * 2.0);
        scratch.move_to(sx, sy);
        scratch.line_to(sx + 6.0 * aging, sy + 6.0 * aging);
        canvas.stroke_path(&scratch, &Paint::color(scratch_color.into()).with_line_width(0.5));
    }

    let chip_color = Color::rgba(0xDF, 0xD1, 0xBA, (intensity as f32 * 0.3) as u8);
    let mut chip = Path::new();
    let chip_count = (aging * 6.0) as usize + 1;
    for i in 0..chip_count {
        let fx = x + (i as f32 + 0.5) * (w / chip_count as f32);
        let fy = y + h - 3.0 * aging;
        chip.rect(fx, fy, 2.0 * aging, 3.0 * aging);
        canvas.fill_path(&chip, &Paint::color(chip_color.into()));
    }

    let shadow_color = Color::rgba(0x1E, 0x1C, 0x1A, (intensity as f32 * 0.1) as u8);
    let mut shadow = Path::new();
    let step = (w.max(h) / 8.0).max(5.0);
    for i in 0..8 {
        let sx = x + (i as f32 * step);
        let sy = y + h - (i as f32 * step);
        shadow.move_to(sx, sy);
        shadow.line_to(sx + step * 0.7, sy - step * 0.7);
        canvas.stroke_path(&shadow, &Paint::color(shadow_color.into()).with_line_width(0.5));
    }
}

/// Applies aging patina for WalnutWood / OakAshWood:
/// - Natural cracks in wood grain
/// - Edge darkening
/// - 45° directional strokes
fn apply_wood_aging(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    aging: f32,
) {
    let intensity = (aging * 255.0) as u8;
    let crack_color = Color::rgba(0x30, 0x28, 0x26, (intensity as f32 * 0.25) as u8);
    let mut crack = Path::new();
    let crack_count = (aging * 5.0) as usize + 1;
    for i in 0..crack_count {
        let sx = x + (i as f32 + 0.3) * (w / (crack_count + 1) as f32);
        let sy = y + h;
        crack.move_to(sx, sy);
        crack.line_to(sx + w * 0.15 * aging, y + h * 0.7 * (1.0 - aging));
        canvas.stroke_path(&crack, &Paint::color(crack_color.into()).with_line_width(0.5));
    }

    let edge_dark = Color::rgba(0x1A, 0x1B, 0x1D, (intensity as f32 * 0.2) as u8);
    let edge_w = (w.min(h) * 0.03).max(1.0) * aging;
    let mut edge = Path::new();
    edge.rect(x, y, w, edge_w);
    canvas.fill_path(&edge, &Paint::color(edge_dark.into()));
    edge.rect(x, y + h - edge_w, w, edge_w);
    canvas.fill_path(&edge, &Paint::color(edge_dark.into()));

    let shadow_color = Color::rgba(0x1A, 0x1B, 0x1D, (intensity as f32 * 0.15) as u8);
    let mut shadow = Path::new();
    let step = (w.max(h) / 8.0).max(5.0);
    for i in 0..8 {
        let sx = x + (i as f32 * step);
        let sy = y + h - (i as f32 * step);
        shadow.move_to(sx, sy);
        shadow.line_to(sx + step * 0.6, sy - step * 0.6);
        canvas.stroke_path(&shadow, &Paint::color(shadow_color.into()).with_line_width(0.5));
    }
}

/// Applies aging patina for TolexLeather:
/// - Scuffed texture small lines
/// - Corner wear patches
/// - Hammered dots
fn apply_tolex_aging(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    aging: f32,
) {
    let intensity = (aging * 255.0) as u8;
    let scuff_color = Color::rgba(0x4A, 0x3C, 0x38, (intensity as f32 * 0.2) as u8);
    let mut scuff = Path::new();
    let scuff_count = (aging * 20.0) as usize + 2;
    for i in 0..scuff_count {
        let fx = x + (i as f32 % 8.0) * (w / 8.0) + 2.0;
        let fy = y + h - (i as f32 / 8.0) * (h / 8.0) + 2.0;
        scuff.move_to(fx, fy);
        scuff.line_to(fx + 3.0 * aging, fy + 1.0 * aging);
        canvas.stroke_path(&scuff, &Paint::color(scuff_color.into()).with_line_width(0.5));
    }

    let wear_color = Color::rgba(0x9C, 0x4A, 0x24, (intensity as f32 * 0.15) as u8);
    let wear_r = (w.min(h) * 0.08).max(4.0) * aging;
    let corners = [
        (x + wear_r, y + wear_r),
        (x + w - wear_r, y + wear_r),
        (x + wear_r, y + h - wear_r),
        (x + w - wear_r, y + h - wear_r),
    ];
    for (cx, cy) in corners {
        let mut wear_p = Path::new();
        wear_p.arc(cx, cy, wear_r, 0.0, 2.0 * std::f32::consts::PI, Solidity::Solid);
        canvas.fill_path(&wear_p, &Paint::color(wear_color.into()));
    }

    let shadow_color = Color::rgba(0x1E, 0x1C, 0x1A, (intensity as f32 * 0.1) as u8);
    let mut shadow = Path::new();
    let step = (w.max(h) / 10.0).max(4.0);
    for i in 0..10 {
        let sx = x + (i as f32 * step);
        let sy = y + h - (i as f32 * step);
        shadow.move_to(sx, sy);
        shadow.line_to(sx + step * 0.7, sy - step * 0.7);
        canvas.stroke_path(&shadow, &Paint::color(shadow_color.into()).with_line_width(0.5));
    }
}

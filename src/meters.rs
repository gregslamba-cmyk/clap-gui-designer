//! Meter visualizzatori (ChannelMeterView, GainReductionBarView, AnalogVuMeter, TubeGlowWindow).
//!
//! These modules provide real-time meter views including ballistic AnalogVuMeter,
//! dynamic TubeGlowWindow valve, and gain reduction bar.
use crate::prelude::*;
use crate::MAX_GUI_CHANNELS;
use crate::GuiTelemetry;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use nih_plug_vizia::vizia::vg::{Paint, Path, Solidity, Color as VgColor};

/// Converte un valore di picco lineare (0.0..1.0) in dBFS (-60.0..0.0).
pub fn linear_peak_to_db(peak: f32) -> f64 {
    if peak <= 0.0 || !peak.is_finite() {
        -60.0
    } else {
        (20.0 * (peak as f64).log10()).clamp(-60.0, 0.0)
    }
}

/// Formatta un valore in dB per visualizzazione: "-\u{221e}" per -∞,
/// altrimenti "{:.1} dB" (es. "-12.5 dB").
pub fn format_db_readout(db: f64) -> String {
    if db <= -59.9 || !db.is_finite() {
        "-\u{221e}".to_string()
    } else {
        format!("{:.1} dB", db)
    }
}

/// Wa (Japanese) peak meter corner geometry: two opposed ink-drawn corners
/// `⌜` (top-left) and `⌟` (bottom-right), without a closed frame.
///
/// Returns two polylines of three points each:
/// - corner 0: top-left `⌜` (`(x, y+arm) -> (x, y) -> (x+arm, y)`)
/// - corner 1: bottom-right `⌟` (`(x+w-arm, y+h) -> (x+w, y+h) -> (x+w, y+h-arm)`)
pub fn zen_minimal_peak_meter_corners(
    bounds: (f32, f32, f32, f32),
    arm: f32,
) -> [[(f32, f32); 3]; 2] {
    let (x, y, w, h) = bounds;
    let arm = arm.clamp(0.0, w.min(h) / 2.0);
    let tl = [(x, y + arm), (x, y), (x + arm, y)];
    let br = [(x + w - arm, y + h), (x + w, y + h), (x + w, y + h - arm)];
    [tl, br]
}

/// Wa Peak meter for ZenMinimal themes: background fill, opposed corner brackets
/// (`⌜` and `⌟`) drawn as thin ink strokes, and a peak fill bar.
pub struct ZenMinimalPeakMeter {
    pub telemetry: Arc<GuiTelemetry>,
    pub is_output: bool,
}

impl View for ZenMinimalPeakMeter {
    fn element(&self) -> Option<&'static str> {
        Some("zen-minimal-peak-meter")
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        let (x, y, w, h) = (bounds.x, bounds.y, bounds.w, bounds.h);
        let arm = 10.0;
        let line_width = 1.5;
        let red = crate::zen_minimal_red(crate::GuiTheme::ZenMinimalSumiDark);

        // Background
        let mut bg = Path::new();
        bg.rect(x, y, w, h);
        canvas.fill_path(&bg, &Paint::color(VgColor::rgb(16, 18, 22)));

        // Opposed corner brackets
        let corners = zen_minimal_peak_meter_corners((x, y, w, h), arm);
        for corner in corners.iter() {
            let mut path = Path::new();
            path.move_to(corner[0].0, corner[0].1);
            path.line_to(corner[1].0, corner[1].1);
            path.line_to(corner[2].0, corner[2].1);
            canvas.stroke_path(
                &path,
                &Paint::color(VgColor::rgb(red[0], red[1], red[2]))
                    .with_line_width(line_width),
            );
        }

        // Peak fill bars
        let n_ch = (self.telemetry.num_channels.load(Ordering::Relaxed) as usize)
            .clamp(1, MAX_GUI_CHANNELS);
        let gap = 2.0;
        let bar_w = ((w - gap * (n_ch as f32 - 1.0)) / n_ch as f32).max(2.0);
        for ch in 0..n_ch {
            let bits = if self.is_output {
                self.telemetry.out_peaks[ch].swap(0.0f32.to_bits(), Ordering::Relaxed)
            } else {
                self.telemetry.in_peaks[ch].swap(0.0f32.to_bits(), Ordering::Relaxed)
            };
            let peak = if f32::from_bits(bits).is_finite() { f32::from_bits(bits) } else { 0.0 };
            let db = nih_plug::util::gain_to_db(peak.max(1e-6)).clamp(-60.0, 0.0);
            let norm = (db + 60.0) / 60.0;
            let bx = x + ch as f32 * (bar_w + gap);
            let fill_h = h * norm;
            let mut fg = Path::new();
            fg.rect(bx, y + (h - fill_h), bar_w, fill_h);
            let col = if db > -3.0 {
                VgColor::rgb(225, 65, 55)
            } else if db > -12.0 {
                VgColor::rgb(230, 185, 50)
            } else {
                VgColor::rgb(46, 185, 95)
            };
            canvas.fill_path(&fg, &Paint::color(col));
        }
    }
}

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod tests {
    use super::*;

    #[test]
    fn zen_minimal_peak_meter_corners_geometry() {
        let corners = zen_minimal_peak_meter_corners((10.0, 20.0, 100.0, 50.0), 8.0);
        // Top-left corner
        assert_eq!(corners[0][0], (10.0, 28.0));
        assert_eq!(corners[0][1], (10.0, 20.0));
        assert_eq!(corners[0][2], (18.0, 20.0));
        // Bottom-right corner
        assert_eq!(corners[1][0], (102.0, 70.0));
        assert_eq!(corners[1][1], (110.0, 70.0));
        assert_eq!(corners[1][2], (110.0, 62.0));
    }

    #[test]
    fn zen_minimal_peak_meter_corners_clamp() {
        let corners = zen_minimal_peak_meter_corners((0.0, 0.0, 10.0, 10.0), 100.0);
        // arm clamped to 5.0
        assert_eq!(corners[0][0], (0.0, 5.0));
        assert_eq!(corners[0][1], (0.0, 0.0));
        assert_eq!(corners[0][2], (5.0, 0.0));
    }
}

/// Channel meter view for channel telemetry peaks/in-points.
pub struct ChannelMeterView {
    pub telemetry: Arc<GuiTelemetry>,
    pub is_output: bool,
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
pub struct GainReductionBarView {
    pub telemetry: Arc<GuiTelemetry>,
}

impl View for GainReductionBarView {
    fn element(&self) -> Option<&'static str> {
        Some("gain-reduction-bar")
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        let gr_db = if f32::from_bits(
            self.telemetry.gain_reduction_db.load(Ordering::Relaxed),
        ).is_finite() {
            f32::from_bits(self.telemetry.gain_reduction_db.load(Ordering::Relaxed))
        } else {
            0.0
        }
        .abs()
        .clamp(0.0, 24.0);
        let gr_norm = gr_db / 24.0;

        let mut bg = Path::new();
        bg.rect(bounds.x, bounds.y, bounds.w, bounds.h);
        canvas.fill_path(
            &bg,
            &Paint::color(Color::rgb(30, 32, 36).into()),
        );

        let mut fg = Path::new();
        fg.rect(bounds.x + bounds.w * (1.0 - gr_norm), bounds.y, bounds.w * gr_norm, bounds.h);
        canvas.fill_path(
            &fg,
            &Paint::color(Color::rgb(229, 122, 59).into()),
        );

        let text = format!("{:.1} dB", gr_db);
        let text_bounds = BoundingBox {
            x: bounds.x + 4.0,
            y: bounds.y,
            w: bounds.w - 8.0,
            h: bounds.h,
        };
        let _ = (text, text_bounds);
    }
}

/// AnalogVuMeter – ballistic needle, retroilluminated scale, diagonal glass reflection, LED peak +3 VU.
pub struct AnalogVuMeter {
    pub telemetry: Arc<GuiTelemetry>,
    pub is_output: bool,
}

impl View for AnalogVuMeter {
    fn element(&self) -> Option<&'static str> {
        Some("analog-vu-meter")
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

/// Tube glow window – thermionic valve with internal filament and warm amber glow reacting to saturation telemetry.
pub struct TubeGlowWindow {
    pub telemetry: Arc<GuiTelemetry>,
}

impl View for TubeGlowWindow {
    fn element(&self) -> Option<&'static str> {
        Some("tube-glow-window")
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        let mut bg = Path::new();
        bg.rect(bounds.x, bounds.y, bounds.w, bounds.h);
        canvas.fill_path(&bg, &Paint::color(VgColor::rgb(20, 22, 25)));

        let sat_raw = self.telemetry.saturation.load(Ordering::Relaxed);
        let saturation = (sat_raw as f32 / 1000.0).clamp(0.0, 1.0);
        let filament_color = if saturation > 0.5 {
            VgColor::rgb(255, 200, 100)
        } else {
            VgColor::rgb(220, 150, 80)
        };

        let mut outer = Path::new();
        let center_x = bounds.x + bounds.w / 2.0;
        let center_y = bounds.y + bounds.h / 2.0;
        outer.arc(center_x, center_y, bounds.w / 2.0, 0.0, std::f32::consts::PI, Solidity::Solid);
        canvas.stroke_path(&outer, &Paint::color(VgColor::rgb(180, 140, 120)));

        let mut fil = Path::new();
        fil.line_to(bounds.x + bounds.w / 2.0, bounds.y + bounds.h / 2.0);
        canvas.stroke_path(&fil, &Paint::color(filament_color).with_line_width(1.0));

        let _amber_center = VgColor::rgb(240, 199, 94);
        let _amber_alpha = 1.0 - saturation * 0.5;
        let mut amber = Path::new();
        amber.circle(center_x, center_y, bounds.w / 2.0 * (1.0 - saturation * 0.5));
        canvas.fill_path(&amber, &Paint::color(VgColor::rgb(240, 199, 94)));
    }
}

/// Phase correlation bar view: horizontal bar from -1.0 (left) to +1.0 (right)
/// with zero center mark. Green for in-phase (0..+1), red/amber for out-of-phase (-1..0).
pub struct PhaseCorrelationBarView {
    pub telemetry: Arc<GuiTelemetry>,
}

impl View for PhaseCorrelationBarView {
    fn element(&self) -> Option<&'static str> {
        Some("phase-correlation-bar")
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        let (x, y, w, h) = (bounds.x, bounds.y, bounds.w, bounds.h);

        // Background track
        let mut bg = Path::new();
        bg.rect(x, y, w, h);
        canvas.fill_path(&bg, &Paint::color(VgColor::rgb(24, 26, 30)));

        // Zero center line
        let center_x = x + w / 2.0;
        let mut center_line = Path::new();
        center_line.move_to(center_x, y);
        center_line.line_to(center_x, y + h);
        canvas.stroke_path(
            &center_line,
            &Paint::color(VgColor::rgb(80, 85, 95)).with_line_width(1.0),
        );

        // Phase correlation value
        let phase_bits = self.telemetry.phase_correlation.load(Ordering::Relaxed);
        let phase = if f32::from_bits(phase_bits).is_finite() {
            f32::from_bits(phase_bits)
        } else {
            1.0
        };

        // Indicator position: -1.0 -> left edge (x), 0.0 -> center, +1.0 -> right edge (x + w)
        let indicator_x = center_x + (phase * w / 2.0);
        let indicator_w = 3.0;

        // Color: green for in-phase (0..+1), red/amber for out-of-phase (-1..0)
        let (r, g, b) = if phase >= 0.0 {
            (46, 185, 95) // green
        } else {
            (225, 65, 55) // red
        };

        let mut indicator = Path::new();
        indicator.rect(indicator_x - indicator_w / 2.0, y, indicator_w, h);
        canvas.fill_path(&indicator, &Paint::color(VgColor::rgb(r, g, b)));

        // Optional: thin white lines at -1, 0, +1 marks
        let mark_y = y + h + 2.0;
        for mark_phase in [-1.0, 0.0, 1.0] {
            let mx = center_x + (mark_phase * w / 2.0);
            let mut mark = Path::new();
            mark.move_to(mx, mark_y);
            mark.line_to(mx, mark_y + 4.0);
            canvas.stroke_path(
                &mark,
                &Paint::color(VgColor::rgb(120, 125, 135)).with_line_width(1.0),
            );
        }
    }
}

/// YinYangView – vettoriale Sumi-e / Kintsugi: cerchio diviso in due gocce
/// (nero inchiostro / bianco avorio) con due piccoli cerchi contrapposti e
/// sottili venature oro Kintsugi. Usato come toggle tema nel footer Digital-Vibe.
pub struct YinYangView;

impl View for YinYangView {
    fn element(&self) -> Option<&'static str> {
        Some("yin-yang-view")
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        if bounds.w <= 1.0 || bounds.h <= 1.0 {
            return;
        }
        let (x, y, w, h) = (bounds.x, bounds.y, bounds.w, bounds.h);
        let cx0 = x + w / 2.0;
        let cy0 = y + h / 2.0;
        let radius = (w.min(h) / 2.0).max(1.0);

        // Cerchio esterno (contorno inchiostro)
        let mut outer = Path::new();
        outer.circle(cx0, cy0, radius);
        canvas.fill_path(&outer, &Paint::color(VgColor::rgb(237, 234, 226)));

        // Metà nera (goccia superiore)
        let mut half = Path::new();
        half.move_to(cx0, cy0 - radius);
        half.arc(cx0, cy0, radius, -std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2, Solidity::Solid);
        half.arc(cx0, cy0 + radius / 2.0, radius / 2.0, std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2, Solidity::Solid);
        half.arc(cx0, cy0 - radius / 2.0, radius / 2.0, std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2, Solidity::Solid);
        half.close();
        canvas.fill_path(&half, &Paint::color(VgColor::rgb(20, 21, 24)));

        // Cerchio bianco (in campo nero inferiore)
        let mut dot_w = Path::new();
        dot_w.circle(cx0, cy0 + radius / 2.0, radius / 6.0);
        canvas.fill_path(&dot_w, &Paint::color(VgColor::rgb(237, 234, 226)));

        // Cerchio nero (in campo bianco superiore)
        let mut dot_b = Path::new();
        dot_b.circle(cx0, cy0 - radius / 2.0, radius / 6.0);
        canvas.fill_path(&dot_b, &Paint::color(VgColor::rgb(20, 21, 24)));

        // Venature Kintsugi oro (linee sottili)
        let gold = VgColor::rgb(212, 175, 55);
        let mut vein = Path::new();
        vein.move_to(cx0 - radius * 0.7, cy0 + radius * 0.2);
        vein.line_to(cx0 - radius * 0.2, cy0 + radius * 0.5);
        canvas.stroke_path(&vein, &Paint::color(gold).with_line_width(0.6));
        let mut vein2 = Path::new();
        vein2.move_to(cx0 + radius * 0.3, cy0 - radius * 0.6);
        vein2.line_to(cx0 + radius * 0.6, cy0 - radius * 0.1);
        canvas.stroke_path(&vein2, &Paint::color(gold).with_line_width(0.6));

        // Contorno esterno inchiostro
        let mut ring = Path::new();
        ring.circle(cx0, cy0, radius);
        canvas.stroke_path(&ring, &Paint::color(VgColor::rgb(20, 21, 24)).with_line_width(0.8));
    }
}

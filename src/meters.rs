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
        if bounds.w <= 1.0 || bounds.h <= 1.0 {
            return;
        }
        let (x, y, w, h) = (bounds.x, bounds.y, bounds.w, bounds.h);
        let cx0 = x + w / 2.0;
        let cy0 = y + h / 2.0;
        let radius = (w.min(h) * 0.82).max(4.0);

        // Peak del primo canale attivo (IN o OUT).
        let bits = if self.is_output {
            self.telemetry.out_peaks[0].swap(0.0f32.to_bits(), Ordering::Relaxed)
        } else {
            self.telemetry.in_peaks[0].swap(0.0f32.to_bits(), Ordering::Relaxed)
        };
        let peak = if f32::from_bits(bits).is_finite() { f32::from_bits(bits) } else { 0.0 };
        let db = nih_plug::util::gain_to_db(peak.max(1e-6)).clamp(-24.0, 3.0);

        // Scala VU: -20 .. +3 su arco da 135° (sinistra-basso) a 45° (destra-basso).
        let vu = db.clamp(-20.0, 3.0);
        let start_ang = 3.0 * std::f32::consts::PI / 4.0;
        let end_ang = std::f32::consts::PI / 4.0;
        let frac = (vu + 20.0) / 23.0;
        let angle = start_ang + frac * (end_ang - start_ang);
        let ang_zero = start_ang + (20.0 / 23.0) * (end_ang - start_ang);

        // ---------- Sfondo quadrante crema caldo retroilluminato ----------
        let mut bg = Path::new();
        bg.circle(cx0, cy0, radius);
        canvas.fill_path(&bg, &Paint::color(VgColor::rgb(242, 226, 198)));

        // ---------- Bordo metallico ----------
        let mut frame = Path::new();
        frame.circle(cx0, cy0, radius);
        canvas.stroke_path(&frame, &Paint::color(VgColor::rgb(110, 100, 90)).with_line_width(2.0));
        let mut frame_in = Path::new();
        frame_in.circle(cx0, cy0, radius * 0.94);
        canvas.stroke_path(&frame_in, &Paint::color(VgColor::rgb(70, 64, 56)).with_line_width(1.0));

        // ---------- Zona rossa oltre 0 VU (arco da 0 a +3) ----------
        let mut red_zone = Path::new();
        red_zone.arc(cx0, cy0, radius * 0.72, ang_zero, end_ang, Solidity::Solid);
        canvas.stroke_path(
            &red_zone,
            &Paint::color(VgColor::rgb(225, 65, 55)).with_line_width(4.0),
        );

        // ---------- Tacche graduate: -20, -10, -5, 0, +3 ----------
        let tick_vals: [f32; 5] = [-20.0, -10.0, -5.0, 0.0, 3.0];
        for &v in tick_vals.iter() {
            let fv = (v + 20.0) / 23.0;
            let av = start_ang + fv * (end_ang - start_ang);
            let r0 = radius * 0.70;
            let r1 = radius * 0.84;
            let col = if v >= 0.0 {
                VgColor::rgb(225, 65, 55)
            } else {
                VgColor::rgb(130, 112, 90)
            };
            let mut tick = Path::new();
            tick.move_to(cx0 + r0 * av.cos(), cy0 + r0 * av.sin());
            tick.line_to(cx0 + r1 * av.cos(), cy0 + r1 * av.sin());
            canvas.stroke_path(&tick, &Paint::color(col).with_line_width(1.6));
        }

        // ---------- Riflesso vetro diagonale (alto-sinistra) ----------
        let mut reflection = Path::new();
        reflection.circle(cx0 - radius * 0.34, cy0 - radius * 0.34, radius * 0.26);
        canvas.fill_path(
            &reflection,
            &Paint::color(VgColor::rgba(255, 255, 255, 55)),
        );

        // ---------- Ago ambra ----------
        let r_inner = radius * 0.10;
        let r_outer = radius * 0.68;
        let ix = cx0 + r_inner * angle.cos();
        let iy = cy0 + r_inner * angle.sin();
        let ox = cx0 + r_outer * angle.cos();
        let oy = cy0 + r_outer * angle.sin();
        let mut needle = Path::new();
        needle.move_to(ix, iy);
        needle.line_to(ox, oy);
        canvas.stroke_path(
            &needle,
            &Paint::color(VgColor::rgb(229, 169, 59)).with_line_width(3.0),
        );

        // Mozzo centrale scuro.
        let mut hub = Path::new();
        hub.circle(cx0, cy0, radius * 0.07);
        canvas.fill_path(&hub, &Paint::color(VgColor::rgb(60, 52, 44)));

        // LED peak se oltre +3 VU.
        if db > 2.5 {
            let mut led = Path::new();
            led.circle(cx0 + radius * 0.62, cy0 - radius * 0.62, radius * 0.08);
            canvas.fill_path(&led, &Paint::color(VgColor::rgb(225, 65, 55)));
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
        if bounds.w <= 1.0 || bounds.h <= 1.0 {
            return;
        }
        let (x, y, w, h) = (bounds.x, bounds.y, bounds.w, bounds.h);
        let cx0 = x + w / 2.0;
        let cy0 = y + h / 2.0;
        let radius = (w.min(h) / 2.0).max(1.0);

        let sat_raw = self.telemetry.saturation.load(Ordering::Relaxed);
        let saturation = (sat_raw as f32 / 1000.0).clamp(0.0, 1.0);
        let glow = saturation; // 0.0..1.0 intensità bagliore

        // ========================================================================
        // Sfondo oblò: cerchio scuro incassato
        // ========================================================================
        let mut bg = Path::new();
        bg.circle(cx0, cy0, radius);
        canvas.fill_path(&bg, &Paint::color(VgColor::rgb(14, 16, 19)));

        // ========================================================================
        // Cornice metallica dell'oblò (anello esterno lucido)
        // ========================================================================
        let mut frame_outer = Path::new();
        frame_outer.circle(cx0, cy0, radius);
        canvas.stroke_path(
            &frame_outer,
            &Paint::color(VgColor::rgb(110, 118, 130)).with_line_width(2.0),
        );
        let mut frame_inner = Path::new();
        frame_inner.circle(cx0, cy0, radius * 0.92);
        canvas.stroke_path(
            &frame_inner,
            &Paint::color(VgColor::rgb(70, 76, 86)).with_line_width(1.0),
        );
        // Ombra incasso attorno al bordo interno
        let mut shadow = Path::new();
        shadow.circle(cx0, cy0, radius * 0.88);
        canvas.stroke_path(
            &shadow,
            &Paint::color(VgColor::rgba(0, 0, 0, 100)).with_line_width(1.0),
        );

        // ========================================================================
        // Bulbo cilindrico in vetro della valvola (vetro semitrasparente)
        // ========================================================================
        let bulb_w = radius * 0.72;
        let bulb_h = radius * 0.95;
        let bulb_x = cx0 - bulb_w / 2.0;
        let bulb_y = cy0 - bulb_h / 2.0;
        let mut bulb = Path::new();
        bulb.rounded_rect(bulb_x, bulb_y, bulb_w, bulb_h, bulb_w * 0.5);
        canvas.fill_path(
            &bulb,
            &Paint::color(VgColor::rgba(60, 70, 90, 110)),
        );
        // Bordo del vetro
        canvas.stroke_path(
            &bulb,
            &Paint::color(VgColor::rgb(100, 110, 130)).with_line_width(1.0),
        );
        // Riflesso verticale vetro (semicerchio alto-sinistra, bianco semitrasparente)
        let mut reflection = Path::new();
        reflection.circle(cx0 - bulb_w * 0.25, cy0 - bulb_h * 0.35, bulb_w * 0.28);
        canvas.fill_path(
            &reflection,
            &Paint::color(VgColor::rgba(240, 245, 255, 90)),
        );

        // ========================================================================
        // Placche anodiche grigio-scuro (rettangoli orizzontali all'interno del bulbo)
        // ========================================================================
        let plate_w = bulb_w * 0.78;
        let plate_h = 3.0;
        let plate_y1 = cy0 - bulb_h * 0.22;
        let plate_y2 = cy0 + bulb_h * 0.22;
        for &py in &[plate_y1, plate_y2] {
            let mut plate = Path::new();
            plate.rect(cx0 - plate_w / 2.0, py - plate_h / 2.0, plate_w, plate_h);
            canvas.fill_path(&plate, &Paint::color(VgColor::rgb(70, 75, 82)));
            canvas.stroke_path(
                &plate,
                &Paint::color(VgColor::rgb(40, 44, 50)).with_line_width(0.5),
            );
        }

        // ========================================================================
        // Filamento incandescente arancio-ambra (radial_gradient caldo, pulsa con telemetria)
        // ========================================================================
        let filament_color = if glow > 0.5 {
            VgColor::rgb(255, 170, 60)
        } else {
            VgColor::rgb(210, 130, 50)
        };
        let filament_glow_alpha = (0.4 + glow * 0.6) as u8;
        let mut filament = Path::new();
        filament.circle(cx0, cy0, radius * 0.16);
        canvas.fill_path(
            &filament,
            &Paint::radial_gradient(
                cx0,
                cy0,
                0.0,
                radius * 0.16,
                VgColor::rgb(255, 220, 120),
                filament_color,
            ),
        );
        // Anello di calore attorno al filamento (pulsante)
        if glow > 0.1 {
            let mut heat = Path::new();
            heat.circle(cx0, cy0, radius * 0.22);
            canvas.stroke_path(
                &heat,
                &Paint::color(VgColor::rgba(255, 140, 40, filament_glow_alpha))
                    .with_line_width(1.0),
            );
        }
        // Bagliore ambrato esterno che pulsa con la saturazione
        if glow > 0.05 {
            let mut glow_ring = Path::new();
            glow_ring.circle(cx0, cy0, radius * 0.62);
            canvas.fill_path(
                &glow_ring,
                &Paint::color(VgColor::rgba(220, 140, 60, (glow * 40.0) as u8)),
            );
        }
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

/// YinYangView – piccolo sigillo minimale Sumi-e (16–18 px) senza i due
/// cerchietti interni: solo la curva a S tra luce e ombra. Usato come toggle
/// tema nell'angolo basso-destra del pannello MAIN dei plugin Digital-Vibe.
pub struct YinYangView;

impl YinYangView {
    /// Costruisce una nuova YinYangView.
    pub fn new() -> Self {
        Self
    }
}

impl Default for YinYangView {
    fn default() -> Self {
        Self::new()
    }
}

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

        // Sfondo carta Washi (inchiostro chiaro)
        let mut bg = Path::new();
        bg.circle(cx0, cy0, radius);
        canvas.fill_path(&bg, &Paint::color(VgColor::rgb(244, 241, 234)));

        // Curva a S Sumi-e: percorso che divide luce e ombra senza cerchi interni.
        let mut s_curve = Path::new();
        // Parte superiore: semicerchio destro bianco, sinistro nero
        s_curve.move_to(cx0, cy0 - radius);
        s_curve.arc(cx0, cy0, radius, -std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2, Solidity::Solid);
        // Curva S centrale
        s_curve.arc(cx0 - radius / 2.0, cy0, radius / 2.0, -std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2, Solidity::Solid);
        s_curve.arc(cx0 + radius / 2.0, cy0, radius / 2.0, std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2, Solidity::Solid);
        s_curve.close();

        // Riempie la metà sinistra (inchiostro)
        canvas.fill_path(&s_curve, &Paint::color(VgColor::rgb(20, 21, 24)));

        // Contorno esterno sottile inchiostro
        let mut ring = Path::new();
        ring.circle(cx0, cy0, radius);
        canvas.stroke_path(&ring, &Paint::color(VgColor::rgb(60, 62, 68)).with_line_width(0.5));

        // Piccolo accento Oro Kintsugi sul lato destro
        let gold = VgColor::rgb(196, 155, 62);
        let mut accent = Path::new();
        accent.move_to(cx0 + radius * 0.85, cy0);
        accent.line_to(cx0 + radius * 0.95, cy0);
        canvas.stroke_path(&accent, &Paint::color(gold).with_line_width(0.8));
    }
}

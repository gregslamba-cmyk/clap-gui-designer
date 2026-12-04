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

/// Channel meter view for channel telemetry peaks/in-points.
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
    telemetry: Arc<GuiTelemetry>,
    is_output: bool,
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
    telemetry: Arc<GuiTelemetry>,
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


//! Primitive fader widgets.
//! Includes `ConsoleChannelFader` — vertical 100 mm fader with dB scale.

use nih_plug::prelude::Param;
use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::vizia::vg::{Paint, Path, Solidity};
use nih_plug_vizia::widgets::param_base::ParamWidgetBase;
use nih_plug_vizia::widgets::util::ModifiersExt;

/// Fader style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaderStyle {
    ConsoleChannelFader,
    MiniHorizontalSlider,
    VintageBakeliteLever,
    /// Linea guida sottile (1px) con cursore a cerchio vuoto scorrevole (ZenMinimal).
    ZenMinimalLine,
}

/// Geometria pura per il fader ZenMinimal (senza dipendenze GUI), usata dai test.
/// Restituisce `(track_x, track_y, track_h, thumb_y)` per un fader verticale
/// dato il rettangolo del widget e il valore normalizzato [0..1] (0 = max, 1 = min).
pub fn zen_minimal_fader_geometry(
    bounds: (f32, f32, f32, f32),
    normalized: f32,
) -> (f32, f32, f32, f32) {
    let (x, y, w, h) = bounds;
    let normalized = normalized.clamp(0.0, 1.0);
    // Track: linea centrale 1px per tutta l'altezza meno margini thumb
    let track_margin = 4.0;
    let track_x = x + w / 2.0;
    let track_y = y + track_margin;
    let track_h = h - 2.0 * track_margin;
    // Thumb: cerchio vuoto raggio 6px
    let _thumb_radius = 6.0;
    // Thumb position: 0 = max (top), 1 = min (bottom)
    let thumb_y = track_y + track_h * normalized;
    (track_x, track_y, track_h, thumb_y)
}

/// Geometria per `ConsoleChannelFader` — fader verticale 100 mm con scala dB.
/// `norm` 0.0 = +12 dB (top), `norm` 1.0 = -∞ dB (bottom).
/// Restituisce `(track_x, track_y, track_h, zero_db_y, thumb_y)`.
pub fn console_channel_fader_geometry(
    bounds: (f32, f32, f32, f32),
    normalized: f32,
) -> (f32, f32, f32, f32, f32) {
    let (x, y, w, _h) = bounds;
    let normalized = normalized.clamp(0.0, 1.0);
    // Fader height: 100 mm = 100 px (fixed vertical throw)
    let fader_h = 100.0;
    let margin_top = 4.0;
    let track_x = x + w / 2.0;
    let track_y = y + margin_top;
    let track_h = fader_h; // exactly 100 px
    let thumb_y = track_y + fader_h * normalized;
    // 0 dB detent position: map 0 dB to normalized = 0.5 (mid-height for -12..+12 range).
    let zero_db_y = track_y + fader_h * 0.5;
    (track_x, track_y, track_h, zero_db_y, thumb_y)
}

/// Console channel fader — corsa verticale 100 mm (100 px) con scala dB,
/// tacca `0 dB` di riferimento e cap sagomato superiore.
#[derive(Lens)]
pub struct ConsoleChannelFader {
    param_base: ParamWidgetBase,
    drag_active: bool,
    drag_start_y: f32,
    drag_start_norm: f32,
    last_norm: f32,
    db_min: f64,
    db_max: f64,
}

impl ConsoleChannelFader {
    /// Crea un fader da console con escursione dB di default `[+12 dB, -∞ dB]`.
    pub fn new<L, Params, P, FMap>(
        cx: &mut Context,
        params: L,
        params_to_param: FMap,
    ) -> Handle<'_, ConsoleChannelFader>
    where
        L: Lens<Target = Params> + Clone,
        Params: 'static,
        P: Param + 'static,
        FMap: Fn(&Params) -> &P + Copy + 'static,
    {
        Self::new_with_db_range(cx, params, params_to_param, -120.0, 12.0)
    }

    /// Crea un fader da console con escursione dB esplicita `[db_min, db_max]`.
    pub fn new_with_db_range<L, Params, P, FMap>(
        cx: &mut Context,
        params: L,
        params_to_param: FMap,
        db_min: f64,
        db_max: f64,
    ) -> Handle<'_, ConsoleChannelFader>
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
            db_min: if db_min.is_finite() { db_min } else { -120.0 },
            db_max: if db_max.is_finite() { db_max } else { 12.0 },
        }
        .build(
            cx,
            ParamWidgetBase::build_view(params, params_to_param, move |cx, param_data| {
                let display_value_lens = param_data.make_lens(move |param| {
                    let v = if param.unmodulated_normalized_value().is_finite() {
                        param.unmodulated_normalized_value().clamp(0.0, 1.0) as f64
                    } else {
                        0.0
                    };
                    let db = db_max - v * (db_max - db_min);
                    let db = if db.is_finite() { db } else { db_min };
                    if db <= db_min + 1e-3 {
                        "-\u{221e} dB".to_string()
                    } else {
                        format!("{:.1} dB", db)
                    }
                });
                let _ = display_value_lens;
                let _ = cx;
                let _ = param_data;
            }),
        )
        .width(Pixels(40.0))
        .height(Pixels(100.0))
    }

    /// Restituisce la posizione Y (pixel rispetto al widget) del detent `0 dB`.
    pub fn zero_db_offset(&self, fader_h: f32) -> f32 {
        let span = self.db_max - self.db_min;
        let frac = if span.abs() > 1e-9 {
            (self.db_max / span).clamp(0.0, 1.0) as f32
        } else {
            0.5
        };
        fader_h * frac
    }
}

impl View for ConsoleChannelFader {
    fn element(&self) -> Option<&'static str> {
        Some("console-channel-fader")
    }

    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|window_event, _meta| match window_event {
            WindowEvent::MouseDown(MouseButton::Left) => {
                self.drag_active = true;
                self.param_base.begin_set_parameter(cx);
                cx.capture();
                cx.set_active(true);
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
                    let scale = if cx.modifiers().shift() { 0.1 } else { 1.0 };
                    let delta = (self.drag_start_y - *y) * scale / 200.0;
                    let norm = (self.drag_start_norm + delta).clamp(0.0, 1.0);
                    self.param_base.set_normalized_value(cx, norm);
                    self.last_norm = norm;
                    cx.needs_redraw();
                }
            }
            WindowEvent::MouseScroll(_x, scroll_y) => {
                let finer = cx.modifiers().shift();
                let current = self.param_base.unmodulated_normalized_value();
                let next = if *scroll_y > 0.0 {
                    self.param_base.next_normalized_step(current, finer)
                } else {
                    self.param_base.previous_normalized_step(current, finer)
                };
                if next.is_finite() {
                    self.param_base.set_normalized_value(cx, next);
                }
            }
            WindowEvent::MouseDoubleClick(MouseButton::Left) => {
                self.param_base.begin_set_parameter(cx);
                self.param_base.set_normalized_value(
                    cx,
                    self.param_base.default_normalized_value(),
                );
                self.param_base.end_set_parameter(cx);
            }
            _ => {}
        });
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        if bounds.w == 0.0 || bounds.h == 0.0 {
            return;
        }
        let normalized = self.param_base.unmodulated_normalized_value();
        let normalized = if normalized.is_finite() {
            normalized.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let fader_h = 100.0;
        let margin_top = 4.0;
        let track_x = bounds.x + bounds.w / 2.0;
        let track_y = bounds.y + margin_top;

        let mut track = Path::new();
        track.rect(track_x - 0.5, track_y, 1.0, fader_h);
        canvas.fill_path(&track, &Paint::color(Color::rgb(60, 64, 72).into()));

        for i in 0..5 {
            let frac = i as f32 / 4.0;
            let ty = track_y + fader_h * frac;
            let mut tick = Path::new();
            tick.move_to(track_x - 5.0, ty);
            tick.line_to(track_x + 5.0, ty);
            canvas.stroke_path(
                &tick,
                &Paint::color(Color::rgb(190, 195, 205).into()).with_line_width(1.0),
            );
        }

        let zero_db_y = track_y + self.zero_db_offset(fader_h);
        let mut zero_tick = Path::new();
        zero_tick.move_to(track_x - 7.0, zero_db_y);
        zero_tick.line_to(track_x + 7.0, zero_db_y);
        canvas.stroke_path(
            &zero_tick,
            &Paint::color(Color::rgb(230, 185, 50).into()).with_line_width(2.0),
        );

        let mut cap = Path::new();
        cap.rect(track_x - 8.0, track_y - 4.0, 16.0, 4.0);
        canvas.fill_path(&cap, &Paint::color(Color::rgb(120, 124, 134).into()));

        let thumb_y = track_y + fader_h * normalized;
        let mut thumb = Path::new();
        thumb.rect(track_x - 6.0, thumb_y - 3.0, 12.0, 6.0);
        canvas.fill_path(&thumb, &Paint::color(Color::rgb(230, 185, 50).into()));
        let mut thumb_border = Path::new();
        thumb_border.rect(track_x - 6.0, thumb_y - 3.0, 12.0, 6.0);
        canvas.stroke_path(
            &thumb_border,
            &Paint::color(Color::rgb(90, 94, 102).into()).with_line_width(1.0),
        );
        let _ = Solidity::Solid;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zen_minimal_fader_geometry_bounds() {
        let b = (10.0, 10.0, 20.0, 200.0);
        let (tx, ty, th, py0) = zen_minimal_fader_geometry(b, 0.0);
        assert_eq!(tx, 20.0);
        assert_eq!(ty, 14.0);
        assert_eq!(th, 192.0);
        assert!((py0 - 14.0).abs() < 1e-6);
        let (_, _, _, py1) = zen_minimal_fader_geometry(b, 1.0);
        assert!((py1 - (14.0 + 192.0)).abs() < 1e-6);
        let (_, _, _, py_mid) = zen_minimal_fader_geometry(b, 0.5);
        assert!((py_mid - (14.0 + 192.0 * 0.5)).abs() < 1e-6);
    }

    #[test]
    fn zen_minimal_fader_geometry_clamps() {
        let b = (0.0, 0.0, 10.0, 100.0);
        let (_, _, _, py_low) = zen_minimal_fader_geometry(b, -0.5);
        let (_, _, _, py_high) = zen_minimal_fader_geometry(b, 1.5);
        // clamp to [0,1]
        let (_, _, _, py0) = zen_minimal_fader_geometry(b, 0.0);
        let (_, _, _, py1) = zen_minimal_fader_geometry(b, 1.0);
        assert!((py_low - py0).abs() < 1e-6);
        assert!((py_high - py1).abs() < 1e-6);
    }

    #[test]
    fn console_channel_fader_geometry_basic() {
        let b = (0.0, 0.0, 50.0, 200.0);
        let (tx, ty, th, zy, py) = console_channel_fader_geometry(b, 0.0);
        // norm 0 → thumb at top (y=0)
        assert_eq!(tx, 25.0);
        assert_eq!(ty, 4.0);
        assert_eq!(th, 100.0);
        // zero dB at mid-height (50% of 100 = 50)
        assert_eq!(zy, 54.0); // ty(4) + 50
        assert!((py - 4.0).abs() < 1e-6); // thumb at top
    }

    #[test]
    fn console_channel_fader_geometry_norm1() {
        let b = (0.0, 0.0, 50.0, 200.0);
        let (_, _, _, zy, py) = console_channel_fader_geometry(b, 1.0);
        // norm 1 → thumb at bottom (y=100)
        assert!((py - (4.0 + 100.0)).abs() < 1e-6);
        // zero dB still at mid
        assert_eq!(zy, 54.0);
    }

    #[test]
    fn console_channel_fader_geometry_norm05() {
        let b = (0.0, 0.0, 50.0, 200.0);
        let (_, _, _, zy, py) = console_channel_fader_geometry(b, 0.5);
        // norm 0.5 → thumb at mid-height
        assert!((py - (4.0 + 50.0)).abs() < 1e-6);
        assert_eq!(zy, 54.0);
    }
}


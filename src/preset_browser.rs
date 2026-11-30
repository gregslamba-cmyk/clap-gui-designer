#![forbid(unsafe_code)]
//! PresetBrowser – selettore visivo dei 5 GuiTheme con anteprima colori.

use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::vizia::vg::{Paint, Path};
use std::sync::Arc;
use crate::{GuiTelemetry, ThemePalette, GuiTheme, colours};

/// Widget per selezionare uno dei 5 GuiTheme disponibili.
#[derive(Lens)]
pub struct PresetBrowser {
    pub selected_theme: GuiTheme,
    pub telemetry: Arc<GuiTelemetry>,
}

impl PresetBrowser {
    pub fn new(cx: &mut Context, telemetry: Arc<GuiTelemetry>) -> Handle<'_, Self> {
        Self { selected_theme: GuiTheme::VintageCream, telemetry }
            .build(cx, |cx| {
                VStack::new(cx, |cx| {
                    Label::new(cx, "Theme Presets")
                        .font_size(10.0)
                        .color(Color::rgb(colours::TEXT[0], colours::TEXT[1], colours::TEXT[2]))
                        .width(Stretch(1.0)).hoverable(false);
                }).height(Stretch(1.0)).width(Stretch(1.0));
            })
    }

    pub fn theme(&self) -> GuiTheme { self.selected_theme }
}

impl View for PresetBrowser {
    fn element(&self) -> Option<&'static str> { Some("preset-browser") }

    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|window_event, _meta| match window_event {
            WindowEvent::MouseDown(MouseButton::Left) => { cx.capture(); cx.set_active(true); }
            WindowEvent::MouseUp(MouseButton::Left) => {
                if cx.is_active() { cx.release(); cx.set_active(false); }
            }
            _ => {}
        });
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        if bounds.w == 0.0 || bounds.h == 0.0 { return; }
        let palette = ThemePalette::for_theme(self.selected_theme);
        let mut path = Path::new();
        path.rect(bounds.x, bounds.y, bounds.w as f32, bounds.h as f32);
        canvas.fill_path(&path, &Paint::color(Color::rgb(palette.panel_base[0], palette.panel_base[1], palette.panel_base[2]).into()));
        let mut path = Path::new();
        path.rect(bounds.x, bounds.y, bounds.w as f32, bounds.h as f32);
        canvas.stroke_path(&path, &Paint::color(Color::rgb(palette.border[0], palette.border[1], palette.border[2]).into()));
    }
}
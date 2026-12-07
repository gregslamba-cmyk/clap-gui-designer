//! Layout context with constrained primitives.
//! Fornisce accesso a primitive vincolate (knob, fader, meter, toolbar, ecc.)
//! senza accesso diretto a Vizia raw dai plugin.
//! Il LayoutCtx è costruito con telemetria lock-free da GuiTelemetry.

use crate::prelude::*;
// use crate::materials::SurfaceMaterial;
use crate::channel_column;
use crate::GregGuiEvent;
use crate::GuiTelemetry;
use std::sync::Arc;
use nih_plug::prelude::{BoolParam, FloatParam, Param};

/// Snapshot dei valori dei parametri, keyed da id (String) -> valore normalizzato f32 [0.0..1.0].
#[derive(Debug, Clone)]
pub struct ParamSnapshot {
    pub values: Vec<(String, f32)>,
}

impl ParamSnapshot {
    pub fn empty() -> Self {
        Self { values: Vec::new() }
    }

    pub fn with(id: &'static str, value: f32) -> Self {
        Self { values: vec![(id.to_string(), value)] }
    }

    pub fn get(&self, id: &str) -> f32 {
        self.values.iter().find(|(k, _)| k == id).map(|(_, v)| *v).unwrap_or(0.0)
    }
}

/// Specifiche bande EQ dinamiche. Vettore senza array fissi: ogni banda definisce i suoi parametri principali (freq, gain, q, type).
#[derive(Debug, Clone)]
pub struct BandSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub freq_id: &'static str,
    pub gain_id: &'static str,
    pub q_id: &'static str,
    pub type_id: &'static str,
}

/// Stile "pulsante hardware scuro incassato" applicato a ogni pulsante della topbar.
/// Colori base: sfondo #262A32, bordo #4E5562 (1px), raggio 3px, testo #E8ECF2.
/// Stato attivo: sfondo ambra #D99B26, testo scuro #121418.
fn hardware_button(
    cx: &mut Context,
    callback: impl Fn(&mut EventContext) + 'static,
    label: &'static str,
    active: bool,
    right: f32,
) {
    let mut btn = Button::new(cx, callback, move |cx| Label::new(cx, label))
        .background_color(Color::rgb(38, 42, 50))
        .border_color(Color::rgb(78, 85, 98))
        .border_width(Pixels(1.0))
        .border_radius(Pixels(3.0))
        .color(Color::rgb(232, 236, 242));
    if active {
        btn = btn.background_color(Color::rgb(217, 155, 38)).color(Color::rgb(18, 20, 24));
    }
    let _ = btn.right(Pixels(right));
}

/// LayoutCtx espone primitive vincolate per la costruzione di UI.
/// È costruito con telemetria condivisa; il `Context` Vizia viene passato
/// esplicitamente a ogni metodo (nessun accesso a Vizia raw dai plugin).
pub struct LayoutCtx {
    telemetry: Arc<GuiTelemetry>,
}

impl LayoutCtx {
    /// Crea un nuovo LayoutCtx dalla telemetria condivisa.
    pub fn new(telemetry: Arc<GuiTelemetry>) -> Self {
        Self { telemetry }
    }

    /// Restituisce la telemetria lock-free per l'Inspector UI.
    pub fn telemetry(&self) -> &Arc<GuiTelemetry> {
        &self.telemetry
    }

    /// Imposta l'indice del canale attivo per l'Inspector UI lock-free (AtomicU32 da GuiTelemetry).
    pub fn set_active_channel(&self, ch: u32) {
        self.telemetry.active_channel.store(ch, std::sync::atomic::Ordering::Relaxed);
    }

    /// Restituisce l'indice del canale attivo.
    pub fn active_channel(&self) -> u32 {
        self.telemetry.active_channel.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Imposta il livello di saturazione/uscita per TubeGlowWindow (0..1000 = 0%..100%).
    pub fn set_saturation(&self, percent_0_1000: u32) {
        self.telemetry.saturation.store(percent_0_1000.min(1000), std::sync::atomic::Ordering::Relaxed);
    }

    /// Restituisce il livello di saturazione corrente.
    pub fn saturation(&self) -> u32 {
        self.telemetry.saturation.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Builds the universal toolbar (A/B Compare, Copy/Paste, Save Default, Preset Browser).
    /// Tutti i pulsanti sono stilizzati come hardware scuro incassato (zero stile bianco Vizia).
    pub fn toolbar<'a>(
        &self,
        cx: &'a mut Context,
        advanced_open: bool,
        io_open: bool,
    ) -> Handle<'a, VStack> {
        VStack::new(cx, |cx| {
            // Riga 1: A, B, <A, <B, I/O
            HStack::new(cx, |cx| {
                hardware_button(cx, |cx| cx.emit(GregGuiEvent::AbSlot(0)), "A", false, 4.0);
                hardware_button(cx, |cx| cx.emit(GregGuiEvent::AbSlot(1)), "B", false, 4.0);
                hardware_button(cx, |cx| cx.emit(GregGuiEvent::AbRecall(0)), "<A", false, 4.0);
                hardware_button(cx, |cx| cx.emit(GregGuiEvent::AbRecall(1)), "<B", false, 4.0);
                hardware_button(cx, |cx| cx.emit(GregGuiEvent::ToggleIo), "I/O", io_open, 4.0);
            })
            .height(Pixels(38.0))
            .background_color(Color::rgb(32, 35, 42))
            .child_top(Stretch(1.0)).child_bottom(Stretch(1.0));

            // Riga 2: Copy, Paste, Save Def
            HStack::new(cx, |cx| {
                hardware_button(cx, |cx| cx.emit(GregGuiEvent::CopyParams), "Copy", false, 4.0);
                hardware_button(cx, |cx| cx.emit(GregGuiEvent::PasteParams), "Paste", false, 4.0);
                hardware_button(cx, |cx| cx.emit(GregGuiEvent::SaveDefault), "Save Def", false, 4.0);
            })
            .height(Pixels(38.0))
            .background_color(Color::rgb(32, 35, 42))
            .child_top(Stretch(1.0)).child_bottom(Stretch(1.0));

            // Riga 3: < [preset label] > + ADV
            HStack::new(cx, |cx| {
                hardware_button(cx, |cx| cx.emit(GregGuiEvent::PresetPrev), "<", false, 2.0);
                // Label del preset tra < e >: sfondo scuro incassato, testo chiaro ben leggibile.
                Label::new(cx, "Presets")
                    .font_size(11.0)
                    .color(Color::rgb(235, 238, 244))
                    .background_color(Color::rgb(18, 20, 25))
                    .border_color(Color::rgb(78, 85, 98))
                    .border_width(Pixels(1.0))
                    .border_radius(Pixels(3.0))
                    .right(Pixels(2.0));
                hardware_button(cx, |cx| cx.emit(GregGuiEvent::PresetNext), ">", false, 4.0);
                let adv_label = if advanced_open { "- ADV" } else { "+ ADV" };
                hardware_button(cx, |cx| cx.emit(GregGuiEvent::ToggleAdvanced), adv_label, advanced_open, 12.0);
            })
            .height(Pixels(38.0))
            .background_color(Color::rgb(32, 35, 42))
            .child_top(Stretch(1.0)).child_bottom(Stretch(1.0));

            // ---- Channel tabs `[ 1 | 2 ... | 8 ]` (topbar) ----
            // Visible only when num_channels >= 2; hidden on mono (0 px). Synced with Link Mode in +ADV.
            {
                let num_channels = self.telemetry.num_channels.load(std::sync::atomic::Ordering::Relaxed) as usize;
                if num_channels >= 2 {
                    const CH_LABELS: [&str; 8] = ["1 L", "2 R", "3 C", "4 LFE", "5 Ls", "6 Rs", "7 Lrs", "8 Rrs"];
                    let sel = self.telemetry.active_channel.load(std::sync::atomic::Ordering::Relaxed) as usize;
                    HStack::new(cx, |cx| {
                        for (ch_idx, lbl) in CH_LABELS.iter().enumerate() {
                            let lbl: &str = lbl;
                            let _visible = ch_idx < num_channels;
                            let is_selected = ch_idx == sel;
                            hardware_button(
                                cx,
                                move |cx| cx.emit(GregGuiEvent::SelectChannel(ch_idx)),
                                lbl,
                                is_selected,
                                2.0,
                            );
                        }
                        Label::new(cx, "").width(Stretch(1.0));
                    })
                    .height(Pixels(38.0))
                    .background_color(Color::rgb(32, 35, 42))
                    .child_top(Stretch(1.0)).child_bottom(Stretch(1.0));
                } else {
                    Label::new(cx, "").height(Pixels(0.0)).width(Stretch(1.0));
                }
            }
        })
        .height(Pixels(38.0)).width(Stretch(1.0)).background_color(Color::rgb(32, 35, 42)).child_top(Stretch(1.0)).child_bottom(Stretch(1.0))
    }

    /// Builds a channel column vertical: label, meter left, knobs right.
    #[allow(clippy::too_many_arguments)]
    pub fn channel_column<'a, L, Params, MF, MP, MM, MS>(
        cx: &'a mut Context,
        params: L,
        channel_index: usize,
        telemetry: &Arc<GuiTelemetry>,
        fader_map: MF,
        pan_map: MP,
        mute_map: MM,
        solo_map: MS,
    ) -> Handle<'a, VStack>
    where
        L: Lens<Target = Params> + Clone + 'static,
        Params: 'static,
        MF: Fn(&Params) -> &FloatParam + Copy + 'static,
        MP: Fn(&Params) -> &FloatParam + Copy + 'static,
        MM: Fn(&Params) -> &BoolParam + Copy + 'static,
        MS: Fn(&Params) -> &BoolParam + Copy + 'static,
    {
        channel_column(cx, params, channel_index, telemetry.clone(), fader_map, pan_map, mute_map, solo_map)
    }

    /// Builds the advanced panel (+ ADV) con Inspector UI lock-free per canale attivo.
    pub fn adv_panel<'a>(&self, cx: &'a mut Context) -> Handle<'a, VStack> {
        VStack::new(cx, |cx| {
            Label::new(cx, "Inspector").font_size(12.0).color(Color::rgb(229, 185, 50));
            HStack::new(cx, |cx| {
                let gr_db = self.telemetry.gain_reduction_db.load(std::sync::atomic::Ordering::Relaxed) as f32;
                let gr_norm = gr_db.abs().clamp(0.0, 24.0) / 24.0;
                let _ = gr_norm;
                Label::new(cx, "GR -- dB").font_size(10.0).color(Color::rgb(229, 122, 59));
                Label::new(cx, "Phase: --").font_size(10.0);
            })
            .height(Pixels(48.0)).background_color(Color::rgb(28, 30, 35)).child_top(Stretch(1.0)).child_bottom(Stretch(1.0));

            HStack::new(cx, |cx| {
                Label::new(cx, "Ch: --").font_size(10.0);
            }).height(Pixels(24.0)).background_color(Color::rgb(28, 30, 35)).child_top(Stretch(1.0)).child_bottom(Stretch(1.0));
        })
        .height(Stretch(1.0)).width(Stretch(1.0)).background_color(Color::rgb(28, 30, 35)).child_top(Stretch(1.0)).child_bottom(Stretch(1.0))
    }

    /// Builds a knob widget using existing KnobStyle.
    pub fn knob<'a, L, Params, P, FMap>(
        cx: &'a mut Context,
        params: L,
        params_to_param: FMap,
        size: KnobSize,
        _style: KnobStyle,
    ) -> Handle<'a, RotaryKnob>
    where
        L: Lens<Target = Params> + Clone + 'static,
        Params: 'static,
        P: Param + 'static,
        FMap: Fn(&Params) -> &P + Copy + 'static,
    {
        RotaryKnob::new(cx, params, params_to_param, size)
    }

    /// Builds EQ bands dynamically from a slice of BandSpec.
    pub fn eq_bands<'a>(&self, cx: &'a mut Context, band_specs: &[BandSpec]) -> Handle<'a, VStack> {
        VStack::new(cx, |cx| {
            for spec in band_specs {
                HStack::new(cx, |cx| {
                    Label::new(cx, spec.label).font_size(10.0).color(Color::rgb(210, 215, 225));
                    Label::new(cx, "---").font_size(10.0);
                })
                .height(Pixels(24.0)).child_space(Pixels(8.0));
            }
        })
        .height(Stretch(1.0)).width(Stretch(1.0)).background_color(Color::rgb(28, 30, 35)).child_top(Stretch(1.0)).child_bottom(Stretch(1.0))
    }
}

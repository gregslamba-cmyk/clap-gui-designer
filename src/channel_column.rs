#![forbid(unsafe_code)]
//! ChannelColumn – striscia verticale di canale: fader, pan, mute/solo, meter.

use nih_plug::prelude::*;
use nih_plug_vizia::vizia::prelude::*;
use std::sync::Arc;
use crate::{GuiTelemetry, RotaryKnob, EnumSwitch, KnobSize, ChannelMeterView, colours};

/// Costruisce una colonna di canale verticale: etichetta in alto, meter a sinistra,
/// e sulla destra Pan (Medium), interruttori Mute/Solo, e Fader (Large).
///
/// Restituisce una `VStack` pronta per l'inserimento in un `HStack` di console.
#[allow(clippy::too_many_arguments)]
pub fn channel_column<L, Params, MF, MP, MM, MS>(
    cx: &mut Context,
    params: L,
    _channel_index: usize,
    telemetry: Arc<GuiTelemetry>,
    fader_map: MF,
    pan_map: MP,
    mute_map: MM,
    solo_map: MS,
) -> Handle<'_, VStack>
where
    L: Lens<Target = Params> + Clone + 'static,
    Params: 'static,
    MF: Fn(&Params) -> &FloatParam + Copy + 'static,
    MP: Fn(&Params) -> &FloatParam + Copy + 'static,
    MM: Fn(&Params) -> &BoolParam + Copy + 'static,
    MS: Fn(&Params) -> &BoolParam + Copy + 'static,
{
    VStack::new(cx, move |cx| {
        Label::new(cx, "CH")
            .font_size(10.0)
            .color(Color::rgb(colours::TEXT[0], colours::TEXT[1], colours::TEXT[2]))
            .width(Stretch(1.0))
            .hoverable(false);

        HStack::new(cx, move |cx| {
            // Meter a sinistra
            ChannelMeterView {
                telemetry: telemetry.clone(),
                is_output: false,
            }
            .build(cx, |_| {})
            .width(Pixels(46.0))
            .height(Stretch(1.0));

            // Controlli a destra
            VStack::new(cx, move |cx| {
                RotaryKnob::new(cx, params.clone(), pan_map, KnobSize::Medium)
                    .height(Stretch(1.0))
                    .width(Pixels(48.0));

                HStack::new(cx, move |cx| {
                    EnumSwitch::new(cx, params.clone(), mute_map)
                        .height(Stretch(1.0))
                        .width(Pixels(80.0));
                    EnumSwitch::new(cx, params.clone(), solo_map)
                        .height(Stretch(1.0))
                        .width(Pixels(80.0));
                });

                RotaryKnob::new(cx, params.clone(), fader_map, KnobSize::Large)
                    .height(Stretch(1.0))
                    .width(Pixels(64.0));
            })
            .height(Stretch(1.0))
            .width(Stretch(1.0))
            .child_space(Pixels(8.0));
        })
        .height(Stretch(1.0))
        .width(Stretch(1.0));
    })
    .height(Stretch(1.0))
    .width(Pixels(150.0))
    .background_color(Color::rgb(22, 24, 28))
}
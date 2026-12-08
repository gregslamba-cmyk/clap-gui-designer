//! Texture skin per il plugin pilota `Greg 1176 FET`.
//!
//! Carica gli asset PNG embeddati a compile time tramite `include_bytes!` e li decodifica
//! con `image::load_from_memory`, caricandoli una sola volta per contesto `femtovg::Canvas`
//! (gli `ImageId` sono memorizzati in `OnceLock` e NON ricaricati ad ogni frame).
//!
//! Zero asset esterni a runtime, `#![forbid(unsafe_code)]`, zero `.unwrap()`/`.expect()`
//! e `GUI-ANTICRASH-SHIELD` (ogni `draw` guarda le dimensioni del viewport e sanitizza i valori).

#![forbid(unsafe_code)]

use std::io::Cursor;
use std::sync::OnceLock;

use bytemuck::cast_slice;
use generational_arena::Arena;
use imgref::ImgRef;
use nih_plug::prelude::*;
use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::vizia::vg::{
    Color as VgColor, ImageFlags, ImageId, Paint, Path, PixelFormat,
};
use nih_plug_vizia::widgets::param_base::ParamWidgetBase;
use nih_plug_vizia::widgets::util::ModifiersExt;
use rgb::RGBA8;

use crate::GuiTelemetry;

// -----------------------------------------------------------------------------
// Percorsi degli asset embeddati (relativi a questo file, radice del workspace).
// -----------------------------------------------------------------------------

const PANEL_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/panel.png");
const KNOB_INPUT_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/knob_input.png");
const KNOB_OUTPUT_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/knob_output.png");
const KNOB_ATTACK_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/knob_attack.png");
const KNOB_RELEASE_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/knob_release.png");
const VU_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/vu.png");
const BTN_ON_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/btn_on.png");
const BTN_OFF_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/btn_off.png");
const TOGGLE_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/toggle.png");
const JEWEL_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/jewel.png");

// Colore magenta evidenziato per le texture di fallback (asset mancante/corrotto).
const FALLBACK_MAGENTA: [u8; 3] = [255, 0, 255];

/// Store globale delle texture (inizializzato una volta per sessione GUI).
static GLOBAL_STORE: OnceLock<TextureStore> = OnceLock::new();

/// Restituisce un riferimento allo `TextureStore` globale.
pub fn global_store() -> &'static TextureStore {
    GLOBAL_STORE.get_or_init(TextureStore::new)
}

// -----------------------------------------------------------------------------
// TextureStore: carica ogni immagine una sola volta per contesto Canvas.
// -----------------------------------------------------------------------------

/// Chiave che identifica una texture del pannello 1176 FET.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureKey {
    Panel,
    KnobInput,
    KnobOutput,
    KnobAttack,
    KnobRelease,
    VuMeter,
    BtnOn,
    BtnOff,
    Toggle,
    Jewel,
}

impl TextureKey {
    /// Restituisce i byte PNG embeddati per questa chiave.
    pub fn bytes(self) -> &'static [u8] {
        match self {
            TextureKey::Panel => PANEL_PNG,
            TextureKey::KnobInput => KNOB_INPUT_PNG,
            TextureKey::KnobOutput => KNOB_OUTPUT_PNG,
            TextureKey::KnobAttack => KNOB_ATTACK_PNG,
            TextureKey::KnobRelease => KNOB_RELEASE_PNG,
            TextureKey::VuMeter => VU_PNG,
            TextureKey::BtnOn => BTN_ON_PNG,
            TextureKey::BtnOff => BTN_OFF_PNG,
            TextureKey::Toggle => TOGGLE_PNG,
            TextureKey::Jewel => JEWEL_PNG,
        }
    }

    /// Dimensioni hint dell'asset (usate solo per il fallback).
    pub fn hint_size(self) -> (usize, usize) {
        match self {
            TextureKey::Panel => (720, 340),
            TextureKey::KnobInput | TextureKey::KnobOutput | TextureKey::KnobAttack | TextureKey::KnobRelease => (128, 128),
            TextureKey::VuMeter => (160, 220),
            TextureKey::BtnOn | TextureKey::BtnOff => (90, 34),
            TextureKey::Toggle => (70, 30),
            TextureKey::Jewel => (24, 24),
        }
    }
}

/// Store centrale delle texture. Gli `ImageId` sono memorizzati in `OnceLock` e caricati
/// al primo `draw`; i frame successivi riutilizzano l'id senza ricaricare l'asset.
pub struct TextureStore {
    panel: OnceLock<ImageId>,
    knob_input: OnceLock<ImageId>,
    knob_output: OnceLock<ImageId>,
    knob_attack: OnceLock<ImageId>,
    knob_release: OnceLock<ImageId>,
    vu_meter: OnceLock<ImageId>,
    btn_on: OnceLock<ImageId>,
    btn_off: OnceLock<ImageId>,
    toggle: OnceLock<ImageId>,
    jewel: OnceLock<ImageId>,
}

impl Default for TextureStore {
    fn default() -> Self {
        Self::new()
    }
}

impl TextureStore {
    pub fn new() -> Self {
        Self {
            panel: OnceLock::new(),
            knob_input: OnceLock::new(),
            knob_output: OnceLock::new(),
            knob_attack: OnceLock::new(),
            knob_release: OnceLock::new(),
            vu_meter: OnceLock::new(),
            btn_on: OnceLock::new(),
            btn_off: OnceLock::new(),
            toggle: OnceLock::new(),
            jewel: OnceLock::new(),
        }
    }

    /// Carica (una sola volta) la texture del pannello rack.
    pub fn panel(&self, canvas: &mut Canvas) -> ImageId {
        self.panel.get_or_init(|| load_texture(canvas, TextureKey::Panel)).clone()
    }

    /// Carica (una sola volta) la texture di una manopola.
    pub fn knob(&self, key: TextureKey, canvas: &mut Canvas) -> ImageId {
        match key {
            TextureKey::KnobInput => self.knob_input.get_or_init(|| load_texture(canvas, key)).clone(),
            TextureKey::KnobOutput => self.knob_output.get_or_init(|| load_texture(canvas, key)).clone(),
            TextureKey::KnobAttack => self.knob_attack.get_or_init(|| load_texture(canvas, key)).clone(),
            TextureKey::KnobRelease => self.knob_release.get_or_init(|| load_texture(canvas, key)).clone(),
            _ => self.knob_input.get_or_init(|| load_texture(canvas, key)).clone(),
        }
    }

    /// Carica (una sola volta) la texture del quadrante VU meter.
    pub fn vu_meter(&self, canvas: &mut Canvas) -> ImageId {
        self.vu_meter.get_or_init(|| load_texture(canvas, TextureKey::VuMeter)).clone()
    }

    /// Carica (una sola volta) la texture del tasto illuminato/spento.
    pub fn btn(&self, on: bool, canvas: &mut Canvas) -> ImageId {
        if on {
            self.btn_on.get_or_init(|| load_texture(canvas, TextureKey::BtnOn)).clone()
        } else {
            self.btn_off.get_or_init(|| load_texture(canvas, TextureKey::BtnOff)).clone()
        }
    }

    /// Carica (una sola volta) la texture della levetta cromata.
    pub fn toggle(&self, canvas: &mut Canvas) -> ImageId {
        self.toggle.get_or_init(|| load_texture(canvas, TextureKey::Toggle)).clone()
    }

    /// Carica (una sola volta) la texture della spia gioiello.
    pub fn jewel(&self, canvas: &mut Canvas) -> ImageId {
        self.jewel.get_or_init(|| load_texture(canvas, TextureKey::Jewel)).clone()
    }
}

/// Decodifica un asset PNG embeddato e lo carica nel canvas come `ImageId`.
///
/// Fallback sicuro: se l'asset manca o è corrotto, restituisce una texture vuota
/// (magenta 16x16 generata in memoria) invece di panicare.
fn load_texture(canvas: &mut Canvas, key: TextureKey) -> ImageId {
    let bytes = key.bytes();
    let (fw, fh) = key.hint_size();

    let id = image::load_from_memory(bytes)
        .ok()
        .and_then(|dyn_img| {
            let rgba = dyn_img.into_rgba8();
            let w = rgba.width() as usize;
            let h = rgba.height() as usize;
            let raw = rgba.into_raw();
            let slice: &[RGBA8] = cast_slice(&raw);
            let src = ImgRef::new(slice, w, h);
            canvas.create_image(src, ImageFlags::empty()).ok()
        });
    match id {
        Some(image_id) => image_id,
        None => fallback_texture(canvas, fw, fh),
    }
}

/// Crea una texture di fallback monocolore (magenta) quando un asset non è decodabile.
fn fallback_texture(canvas: &mut Canvas, _w: usize, _h: usize) -> ImageId {
    let mut img = image::RgbaImage::new(16, 16);
    for p in img.pixels_mut() {
        *p = image::Rgba([FALLBACK_MAGENTA[0], FALLBACK_MAGENTA[1], FALLBACK_MAGENTA[2], 255]);
    }
    let mut buf = Cursor::new(Vec::new());
    let _ = img.write_to(&mut buf, image::ImageOutputFormat::Png);
    if let Ok(dyn_img) = image::load_from_memory(buf.get_ref()) {
        let rgba = dyn_img.into_rgba8();
        let w = rgba.width() as usize;
        let h = rgba.height() as usize;
        let raw = rgba.into_raw();
        let slice: &[RGBA8] = cast_slice(&raw);
        let src = ImgRef::new(slice, w, h);
        if let Ok(id) = canvas.create_image(src, ImageFlags::empty()) {
            return id;
        }
    }
    // Ultima spiaggia: texture vuota 1x1 (non dovrebbe mai fallire in un `draw` valido).
    canvas
        .create_image_empty(1, 1, PixelFormat::Rgba8, ImageFlags::empty())
        .unwrap_or_else(|_| {
            // Il renderer è gravemente degradato: costruiamo un ImageId placeholder
            // tramite un'Arena temporanea (rispetta l'API pubblica di femtovg).
            let mut arena = Arena::new();
            let idx = arena.insert(());
            ImageId(idx)
        })
}

// -----------------------------------------------------------------------------
// Helper di disegno immagini su femtovg.
// -----------------------------------------------------------------------------

/// Disegna un'immagine centrata in `(cx, cy)` con dimensione `w` x `h`.
pub fn draw_image(canvas: &mut Canvas, id: ImageId, cx: f32, cy: f32, w: f32, h: f32) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let mut rect = Path::new();
    rect.rect(cx - w * 0.5, cy - h * 0.5, w, h);
    let paint = Paint::image(id, cx - w * 0.5, cy - h * 0.5, w, h, 0.0, 1.0);
    canvas.fill_path(&rect, &paint);
}

/// Disegna un'immagine ruotata di `angle` (radiani) attorno al suo centro.
pub fn draw_image_rotated(
    canvas: &mut Canvas,
    id: ImageId,
    cx: f32,
    cy: f32,
    w: f32,
    h: f32,
    angle: f32,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    canvas.save();
    canvas.translate(cx, cy);
    canvas.rotate(angle);
    let mut rect = Path::new();
    rect.rect(-w * 0.5, -h * 0.5, w, h);
    let paint = Paint::image(id, -w * 0.5, -h * 0.5, w, h, 0.0, 1.0);
    canvas.fill_path(&rect, &paint);
    canvas.restore();
}

/// Angolo di traccia delle manopole 1176: 135° .. 405° (270°), default a Ore 12 (270°).
pub const KNOB_START_DEG: f32 = 135.0;
pub const KNOB_END_DEG: f32 = 405.0;

/// Converte un valore normalizzato `[0.0..1.0]` nell'angolo della traccia (radiani).
pub fn normalized_to_knob_angle(norm: f32) -> f32 {
    let norm = if norm.is_finite() { norm.clamp(0.0, 1.0) } else { 0.5 };
    let deg = KNOB_START_DEG + (KNOB_END_DEG - KNOB_START_DEG) * norm;
    deg.to_radians()
}

// -----------------------------------------------------------------------------
// TexturedKnob: manopola ruotata da texture con etichetta e readout numerico.
// -----------------------------------------------------------------------------

/// Manopola fotorealistica ruotata in base al valore del parametro.
/// La texture ha già l'indice bianco a Ore 12; il widget ruota l'immagine
/// esattamente dell'angolo del parametro (135° .. 405°).
#[derive(Lens)]
#[allow(dead_code)]
pub struct TexturedKnob {
    param_base: ParamWidgetBase,
    drag_active: bool,
    drag_start_y: f32,
    drag_start_norm: f32,
    last_norm: f32,
    key: TextureKey,
    texture_id: OnceLock<ImageId>,
    label: &'static str,
    texture_w: f32,
    texture_h: f32,
    /// Offset angolare (radiani) somnato all'angolo di traccia. Serve per le
    /// texture `knob_bakelite_skirted` dell'1176 FET che hanno l'indice bianco
    /// in basso a 6 o'clock: -90° riporta l'indice a Ore 12 sul valore 0.5.
    angle_offset: f32,
}

impl TexturedKnob {
    pub fn new<'a, L, Params, P, FMap>(
        cx: &'a mut Context,
        params: L,
        params_to_param: FMap,
        key: TextureKey,
        label: &'static str,
        angle_offset: f32,
    ) -> Handle<'a, Self>
    where
        L: Lens<Target = Params> + Clone,
        Params: 'static,
        P: Param + 'static,
        FMap: Fn(&Params) -> &P + Copy + 'static,
    {
        let (tw, th) = match key {
            TextureKey::KnobInput | TextureKey::KnobOutput => (96.0, 96.0),
            TextureKey::KnobAttack | TextureKey::KnobRelease => (80.0, 80.0),
            _ => (72.0, 72.0),
        };

        Self {
            param_base: ParamWidgetBase::new(cx, params, params_to_param),
            drag_active: false,
            drag_start_y: 0.0,
            drag_start_norm: 0.0,
            last_norm: 0.0,
            key,
            texture_id: OnceLock::new(),
            label,
            texture_w: tw,
            texture_h: th,
            angle_offset,
        }
        .build(
            cx,
            ParamWidgetBase::build_view(params, params_to_param, move |cx, param_data| {
                let label_fmt = label;
                let display_value_lens = param_data.make_lens(move |param| {
                    // Attack e Release: readout a 2 decimali (es. "0.10 ms")
                    // invece del float grezzo ("0.099999994 ms").
                    // I range sono quelli definiti in `GregFet76Params`:
                    // Attack 0.02..0.8 ms, Release 50.0..1100.0 ms.
                    if label_fmt == "ATTACK" || label_fmt == "RELEASE" {
                        let norm = param.unmodulated_normalized_value().clamp(0.0, 1.0);
                        let v = if label_fmt == "ATTACK" {
                            0.02 + norm * (0.8 - 0.02)
                        } else {
                            50.0 + norm * (1100.0 - 50.0)
                        };
                        if v.is_finite() {
                            format!("{v:.2} ms")
                        } else {
                            "0.00 ms".to_string()
                        }
                    } else {
                        param.normalized_value_to_string(param.unmodulated_normalized_value(), true)
                    }
                });
                VStack::new(cx, |cx| {
                    Label::new(cx, param_data.param().name())
                        .height(Pixels(16.0))
                        .width(Stretch(1.0))
                        .font_size(10.0)
                        .color(Color::rgb(210, 215, 225))
                        .hoverable(false);
                    Label::new(cx, "").height(Stretch(1.0)).hoverable(false);
                    Label::new(cx, display_value_lens)
                        .height(Pixels(16.0))
                        .width(Stretch(1.0))
                        .font_size(10.0)
                        .color(Color::rgb(230, 185, 50))
                        .hoverable(false);
                })
                .height(Stretch(1.0))
                .width(Stretch(1.0));
            }),
        )
        .width(Pixels(tw + 16.0))
        .height(Pixels(th + 32.0))
    }
}

impl View for TexturedKnob {
    fn element(&self) -> Option<&'static str> {
        Some("textured-knob")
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
                let cur = self.param_base.unmodulated_normalized_value();
                let next = if *scroll_y > 0.0 {
                    self.param_base.next_normalized_step(cur, finer)
                } else {
                    self.param_base.previous_normalized_step(cur, finer)
                };
                if next.is_finite() {
                    self.param_base.set_normalized_value(cx, next);
                }
            }
            WindowEvent::MouseDoubleClick(MouseButton::Left) => {
                self.param_base.begin_set_parameter(cx);
                self.param_base.set_normalized_value(cx, self.param_base.default_normalized_value());
                self.param_base.end_set_parameter(cx);
            }
            _ => {}
        });
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        if bounds.w <= 1.0 || bounds.h <= 1.0 {
            return;
        }
        let cx0 = bounds.x + bounds.w / 2.0;
        let cy0 = bounds.y + bounds.h / 2.0;
        let store = crate::global_store();
        let id = store.knob(self.key, canvas);
        // L'offset angolare riporta l'indice della texture bakelite (6 o'clock)
        // a Ore 12 quando il valore e' 0.5.
        let angle =
            normalized_to_knob_angle(self.param_base.unmodulated_normalized_value()) + self.angle_offset;
        let w = bounds.w * 0.55;
        let h = bounds.w * 0.55;
        draw_image_rotated(canvas, id, cx0, cy0 - bounds.h * 0.06, w, h, angle);
    }
}

// -----------------------------------------------------------------------------
// draw_textured_knob: disegna una manopola completa (texture ruotata al centro,
// etichetta sopra, valore sotto) usando una TextureStore condivisa.
// -----------------------------------------------------------------------------

/// Disegna una manopola texturizzata completa: etichetta tecnica sopra, texture
/// ruotata dell'angolo del parametro al centro, valore numerico sotto.
pub fn draw_textured_knob(
    cx: &mut DrawContext,
    canvas: &mut Canvas,
    store: &mut TextureStore,
    normalized: f32,
    key: TextureKey,
    _label: &'static str,
    _value_text: &'static str,
) {
    let bounds = cx.bounds();
    if bounds.w <= 1.0 || bounds.h <= 1.0 {
        return;
    }
    let cx0 = bounds.x + bounds.w / 2.0;
    let cy0 = bounds.y + bounds.h / 2.0;

    // Disegna la texture ruotata dell'angolo del parametro.
    let id = store.knob(key, canvas);
    let angle = normalized_to_knob_angle(normalized);
    let w = bounds.w * 0.55;
    let h = bounds.w * 0.55;
    draw_image_rotated(canvas, id, cx0, cy0 - bounds.h * 0.06, w, h, angle);
}

// -----------------------------------------------------------------------------
// TexturedVuMeter: quadrante VU con ago balistico animato.
// -----------------------------------------------------------------------------

#[allow(dead_code)]
pub struct TexturedVuMeter {
    telemetry: std::sync::Arc<GuiTelemetry>,
    is_output: bool,
    texture_id: OnceLock<ImageId>,
}

impl TexturedVuMeter {
    pub fn new(telemetry: std::sync::Arc<GuiTelemetry>, is_output: bool) -> Self {
        Self {
            telemetry,
            is_output,
            texture_id: OnceLock::new(),
        }
    }
}

impl View for TexturedVuMeter {
    fn element(&self) -> Option<&'static str> {
        Some("textured-vu-meter")
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        if bounds.w <= 1.0 || bounds.h <= 1.0 {
            return;
        }
        let (x, y, w, h) = (bounds.x, bounds.y, bounds.w, bounds.h);
        let cx0 = x + w / 2.0;
        let cy0 = y + h / 2.0;
        let radius = (w.min(h) * 0.72).max(4.0);
        let store = crate::global_store();

        // Sfondo quadrante (texture vu.png).
        let id = store.vu_meter(canvas);
        draw_image(canvas, id, cx0, cy0, radius * 2.0, radius * 2.0);

        // Livello: peak del primo canale attivo.
        let bits = if self.is_output {
            self.telemetry.out_peaks[0].load(std::sync::atomic::Ordering::Relaxed)
        } else {
            self.telemetry.in_peaks[0].load(std::sync::atomic::Ordering::Relaxed)
        };
        let peak = f32::from_bits(bits);
        let peak = if peak.is_finite() { peak } else { 0.0 };
        let db = crate::meters::linear_peak_to_db(peak.max(1e-6)).clamp(-24.0, 3.0) as f32;

        // Scala VU: -20 (sinistra-basso) .. +3 (destra-basso), arco 135°.
        let vu = db.clamp(-20.0, 3.0);
        let start_ang = 225.0f32.to_radians();
        let end_ang = 315.0f32.to_radians();
        let frac = (vu + 20.0) / 23.0;
        let angle = start_ang + frac * (end_ang - start_ang);

        // Riflesso vetro alto-sinistra.
        let mut reflection = Path::new();
        reflection.circle(cx0 - radius * 0.34, cy0 - radius * 0.34, radius * 0.26);
        canvas.fill_path(
            &reflection,
            &Paint::color(VgColor::rgba(255, 255, 255, 45)),
        );

        // Ago balistico scuro/ambra.
        let r_inner = radius * 0.12;
        let r_outer = radius * 0.66;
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

        // Mozzo centrale.
        let mut hub = Path::new();
        hub.circle(cx0, cy0, radius * 0.08);
        canvas.fill_path(&hub, &Paint::color(VgColor::rgb(60, 52, 44)));

        // LED peak oltre +3 VU.
        if db > 2.5 {
            let mut led = Path::new();
            led.circle(cx0 + radius * 0.62, cy0 - radius * 0.62, radius * 0.09);
            canvas.fill_path(&led, &Paint::color(VgColor::rgb(229, 83, 83)));
        }
    }
}

/// Disegna un VU meter texturizzato con ago balistico animato da `telemetry`.
pub fn draw_textured_vu_meter(
    cx: &mut DrawContext,
    canvas: &mut Canvas,
    store: &mut TextureStore,
    telemetry: &std::sync::Arc<GuiTelemetry>,
    is_output: bool,
) {
    let bounds = cx.bounds();
    if bounds.w <= 1.0 || bounds.h <= 1.0 {
        return;
    }
    let (x, y, w, h) = (bounds.x, bounds.y, bounds.w, bounds.h);
    let cx0 = x + w / 2.0;
    let cy0 = y + h / 2.0;
    let radius = (w.min(h) * 0.72).max(4.0);

    // Sfondo quadrante (texture).
    let id = store.vu_meter(canvas);
    draw_image(canvas, id, cx0, cy0, radius * 2.0, radius * 2.0);

    // Livello: peak del primo canale attivo.
    let bits = if is_output {
        telemetry.out_peaks[0].load(std::sync::atomic::Ordering::Relaxed)
    } else {
        telemetry.in_peaks[0].load(std::sync::atomic::Ordering::Relaxed)
    };
    let peak = f32::from_bits(bits);
    let peak = if peak.is_finite() { peak } else { 0.0 };
    let db = crate::meters::linear_peak_to_db(peak.max(1e-6)).clamp(-24.0, 3.0) as f32;

    // Scala VU: -20 (sinistra-basso) .. +3 (destra-basso), arco 135°.
    let vu = db.clamp(-20.0, 3.0);
    let start_ang = 225.0f32.to_radians();
    let end_ang = 315.0f32.to_radians();
    let frac = (vu + 20.0) / 23.0;
    let angle = start_ang + frac * (end_ang - start_ang);

    // Riflesso vetro alto-sinistra.
    let mut reflection = Path::new();
    reflection.circle(cx0 - radius * 0.34, cy0 - radius * 0.34, radius * 0.26);
    canvas.fill_path(
        &reflection,
        &Paint::color(VgColor::rgba(255, 255, 255, 45)),
    );

    // Ago balistico scuro/ambra.
    let r_inner = radius * 0.12;
    let r_outer = radius * 0.66;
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

    // Mozzo centrale.
    let mut hub = Path::new();
    hub.circle(cx0, cy0, radius * 0.08);
    canvas.fill_path(&hub, &Paint::color(VgColor::rgb(60, 52, 44)));

    // LED peak oltre +3 VU.
    if db > 2.5 {
        let mut led = Path::new();
        led.circle(cx0 + radius * 0.62, cy0 - radius * 0.62, radius * 0.09);
        canvas.fill_path(&led, &Paint::color(VgColor::rgb(229, 83, 83)));
    }
}

// -----------------------------------------------------------------------------
// TexturedPushBank: bancate di pulsanti (Ratio / Meter) con illuminazione.
// -----------------------------------------------------------------------------

/// Un singolo pulsante di una bancata: mostra `btn_on` se selezionato, `btn_off` altrimenti.
#[allow(dead_code)]
pub struct PushBankButton {
    value: f32,
    target: f32,
    label: &'static str,
    texture_id: OnceLock<ImageId>,
}

impl PushBankButton {
    pub fn new(value: f32, target: f32, label: &'static str) -> Self {
        Self { value, target, label, texture_id: OnceLock::new() }
    }
}

impl View for PushBankButton {
    fn element(&self) -> Option<&'static str> {
        Some("push-bank-button")
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        if bounds.w <= 1.0 || bounds.h <= 1.0 {
            return;
        }
        let (x, y, w, h) = (bounds.x, bounds.y, bounds.w, bounds.h);
        let cx0 = x + w / 2.0;
        let cy0 = y + h / 2.0;
        let on = (self.value - self.target).abs() < 0.02;
        let store = crate::global_store();
        let id = store.btn(on, canvas);

        // Sfondo tasto.
        let mut body = Path::new();
        body.rounded_rect(x + 2.0, y + 2.0, w - 4.0, h - 4.0, 6.0);
        canvas.fill_path(
            &body,
            &Paint::color(if on { VgColor::rgb(60, 90, 60) } else { VgColor::rgb(50, 52, 58) }),
        );
        canvas.stroke_path(&body, &Paint::color(VgColor::rgb(110, 122, 134)).with_line_width(1.0));

        // Texture del tasto illuminato / spento.
        draw_image(canvas, id, cx0, cy0, w * 0.78, h * 0.72);
        let _ = &self.label;
    }
}

/// Disegna una bancata di pulsanti (es. Ratio 4:1/8:1/12:1/20:1/ALL).
pub fn draw_push_bank(
    cx: &mut DrawContext,
    canvas: &mut Canvas,
    store: &mut TextureStore,
    value: f32,
    targets: &[(f32, &'static str)],
) {
    let bounds = cx.bounds();
    if bounds.w <= 1.0 || bounds.h <= 1.0 || targets.is_empty() {
        return;
    }
    let (x, y, w, h) = (bounds.x, bounds.y, bounds.w, bounds.h);
    let n = targets.len();
    let gap = 4.0;
    let bw = (w - gap * (n as f32 - 1.0)) / n as f32;

    for (i, (target, _label)) in targets.iter().enumerate() {
        let bx = x + i as f32 * (bw + gap);
        let on = (value - target).abs() < 0.02;
        let id = store.btn(on, canvas);
        draw_image(canvas, id, bx + bw / 2.0, y + h / 2.0, bw * 0.82, h * 0.72);
        let _ = (target, _label);
    }
}

// -----------------------------------------------------------------------------
// TexturedToggle: levetta cromata + spia gioiello.
// -----------------------------------------------------------------------------

#[allow(dead_code)]
pub struct TexturedToggle {
    value: f32,
    toggle_id: OnceLock<ImageId>,
    jewel_id: OnceLock<ImageId>,
}

impl TexturedToggle {
    pub fn new(value: f32) -> Self {
        Self { value, toggle_id: OnceLock::new(), jewel_id: OnceLock::new() }
    }
}

impl View for TexturedToggle {
    fn element(&self) -> Option<&'static str> {
        Some("textured-toggle")
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        if bounds.w <= 1.0 || bounds.h <= 1.0 {
            return;
        }
        let (x, y, w, h) = (bounds.x, bounds.y, bounds.w, bounds.h);
        let cx0 = x + w / 2.0;
        let cy0 = y + h / 2.0;
        let on = self.value > 0.5;
        let store = crate::global_store();

        // Base incassata.
        let mut body = Path::new();
        body.rounded_rect(x + 2.0, y + 4.0, w - 4.0, h - 8.0, 8.0);
        canvas.fill_path(&body, &Paint::color(VgColor::rgb(34, 38, 46)));
        canvas.stroke_path(&body, &Paint::color(VgColor::rgb(82, 90, 104)).with_line_width(1.0));

        // Levetta cromata (texture toggle.png).
        let lever_r = (h * 0.5).min(16.0);
        let lever_x = if on { cx0 + w * 0.20 } else { cx0 - w * 0.20 };
        let toggle_id = store.toggle(canvas);
        draw_image(canvas, toggle_id, lever_x, cy0, lever_r * 2.4, lever_r * 2.4);

        // Spia gioiello (texture jewel.png).
        let jewel_x = cx0 + w * 0.34;
        let jewel_r = (h * 0.35).min(10.0);
        let jewel_id = store.jewel(canvas);
        draw_image(canvas, jewel_id, jewel_x, cy0, jewel_r * 2.0, jewel_r * 2.0);
    }
}

/// Sfondo pannello rack (`panel.png`) che copre l'intera finestra.
pub struct PanelBg { store: &'static TextureStore }

impl PanelBg {
    pub fn new() -> Self {
        Self { store: global_store() }
    }
}

impl Default for PanelBg {
    fn default() -> Self {
        Self::new()
    }
}

impl View for PanelBg {
    fn element(&self) -> Option<&'static str> { Some("panel-bg") }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let bounds = cx.bounds();
        if bounds.w <= 1.0 || bounds.h <= 1.0 {
            return;
        }
        let id = self.store.panel(canvas);
        draw_image(
            canvas,
            id,
            bounds.x + bounds.w / 2.0,
            bounds.y + bounds.h / 2.0,
            bounds.w,
            bounds.h,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knob_angle_bounds() {
        assert!((normalized_to_knob_angle(0.0) - 135.0f32.to_radians()).abs() < 1e-4);
        assert!((normalized_to_knob_angle(0.5) - 270.0f32.to_radians()).abs() < 1e-4);
        assert!((normalized_to_knob_angle(1.0) - 405.0f32.to_radians()).abs() < 1e-4);
        assert!((normalized_to_knob_angle(f32::NAN) - 270.0f32.to_radians()).abs() < 1e-4);
    }

    #[test]
    fn texture_key_bytes_non_empty() {
        for key in [
            TextureKey::Panel, TextureKey::KnobInput, TextureKey::KnobOutput,
            TextureKey::KnobAttack, TextureKey::KnobRelease, TextureKey::VuMeter,
            TextureKey::BtnOn, TextureKey::BtnOff, TextureKey::Toggle, TextureKey::Jewel,
        ] {
            assert!(!key.bytes().is_empty(), "asset vuoto per {:?}", key);
        }
    }
}

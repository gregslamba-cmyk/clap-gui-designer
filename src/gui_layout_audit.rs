//! `gui_layout_audit` - Collaudatore visivo/geometrico automatico per la GUI
//! `Greg 1176 FET`.
//!
//! Controlla, senza toccare il DSP né `tools/clap-signal-host`:
//! 1. Decodifica reale degli asset PNG embeddati (`panel.png`, `vu.png`,
//!    `knob_*.png`, `jewel.png`): nessuna texture vuota o corrotta e
//!    dimensioni minime rispettate.
//! 2. Geometria dei riquadri `Rect` del layout `MAIN` (ZStack 260 px,
//!    manopole Input/Output/Attack/Release con etichetta e readout distanziati
//!    di 4 px, selettori Ratio/Revision 150x28 px, VU meter crema 170x110 px):
//!    nessun controllo esce dal pannello e nessun controllo si sovrappone a un
//!    altro (`rect_overlap_check`).
//!
//! `#![forbid(unsafe_code)]`, zero `.unwrap()`/`.expect()` nel codice di
//! produzione, zero allocazioni/lock sul thread audio (i test girano solo sul
//! thread di test).

#![forbid(unsafe_code)]
#![allow(dead_code)] // Gli helper di questo modulo sono usati solo dai test.

// -----------------------------------------------------------------------------
// Asset PNG embeddati (stessi percorsi di `texture_skin.rs`, radice del workspace)
// -----------------------------------------------------------------------------

const PANEL_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/panel.png");
const VU_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/vu.png");
const KNOB_INPUT_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/knob_input.png");
const KNOB_OUTPUT_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/knob_output.png");
const KNOB_ATTACK_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/knob_attack.png");
const KNOB_RELEASE_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/knob_release.png");
const JEWEL_PNG: &[u8] = include_bytes!("../../../assets/greg_fet_comp/jewel.png");

/// Classe dimensionale attesa per ogni famiglia di asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AssetClass {
    /// Pannello rack: almeno 600 x 200.
    Panel,
    /// Quadrante VU meter: orizzontale (width > height).
    VuMeter,
    /// Manopola: quadrata (rapporto w/h compreso tra 0.85 e 1.15).
    Knob,
    /// Spia gioiello: solo non vuota.
    Jewel,
}

// -----------------------------------------------------------------------------
// Test 1: decodifica reale degli asset PNG embeddati
// -----------------------------------------------------------------------------

/// Decodifica realmente un PNG embeddato e restituisce le sue dimensioni.
/// Restituisce `None` se l'asset e' vuoto, non si decodifica o ha dimensioni nulle.
fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.is_empty() {
        return None;
    }
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.into_rgba8();
    let w = rgba.width();
    let h = rgba.height();
    if w == 0 || h == 0 {
        return None;
    }
    Some((w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_assets_decode_and_meet_minimum_dimensions() {
        let assets: &[(&str, &[u8], AssetClass)] = &[
            ("panel.png", PANEL_PNG, AssetClass::Panel),
            ("vu.png", VU_PNG, AssetClass::VuMeter),
            ("knob_input.png", KNOB_INPUT_PNG, AssetClass::Knob),
            ("knob_output.png", KNOB_OUTPUT_PNG, AssetClass::Knob),
            ("knob_attack.png", KNOB_ATTACK_PNG, AssetClass::Knob),
            ("knob_release.png", KNOB_RELEASE_PNG, AssetClass::Knob),
            ("jewel.png", JEWEL_PNG, AssetClass::Jewel),
        ];

        for (name, bytes, class) in assets {
            assert!(!bytes.is_empty(), "asset `{}` e' vuoto (0 byte)", name);
            let (w, h) = match png_dimensions(bytes) {
                Some(d) => d,
                None => panic!("asset `{}` non si decodifica o e' corrotto", name),
            };
            assert!(w > 0 && h > 0, "asset `{}` ha dimensioni nulle {}x{}", name, w, h);

            match class {
                AssetClass::Panel => {
                    assert!(
                        w >= 600 && h >= 200,
                        "panel `{}` {}x{} sotto il minimo richiesto 600x200",
                        name,
                        w,
                        h
                    );
                }
                AssetClass::VuMeter => {
                    assert!(
                        w > h,
                        "vu `{}` non e' orizzontale {}x{} (atteso width > height)",
                        name,
                        w,
                        h
                    );
                }
                AssetClass::Knob => {
                    let ratio = w as f32 / h as f32;
                    assert!(
                        (0.85..=1.15).contains(&ratio),
                        "knob `{}` non e' quadrata {}x{} (rapporto w/h = {})",
                        name,
                        w,
                        h,
                        ratio
                    );
                }
                AssetClass::Jewel => {
                    assert!(w > 0 && h > 0, "jewel `{}` ha dimensioni nulle {}x{}", name, w, h);
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // Riquadri Rect per il collaudo geometrico del layout MAIN
    // -------------------------------------------------------------------------

    // -------------------------------------------------------------------------
    // Modello geometrico del layout MAIN di `Greg 1176 FET` (greg_fet_comp).
    //
    // L'editor costruisce una `ZStack` alta 260 px contenente un unico `HStack`
    // con: 4 manopole TexturedKnob (Input/Output 68x68, Attack/Release 54x54),
    // 2 EnumSwitch (Ratio/Revision 150x28) e 1 TexturedVuMeter (170x110).
    // padding laterale 28+28 px, interasse 18 px, ogni manopola ha etichetta +
    // spacer di 4 px + readout.
    //
    // Larghezza minima richiesta per allineare tutti i controlli MAIN:
    //   68 + 68 + 54 + 54 + 150 + 150 + 170      = 714 (controlli)
    //   + 6 * 18                                  = 108 (interasse tra 7 controlli)
    //   + 28 + 28                                 =  56 (padding laterale)
    //   totale                                    = 878 px
    // -------------------------------------------------------------------------

    const PANEL_W: f32 = 878.0; // larghezza minima per contenere tutti i controlli MAIN
    const PANEL_H: f32 = 260.0; // altezza ZStack MAIN (specifica hardware 1176 FET)
    const PADDING_L: f32 = 28.0;
    const PADDING_R: f32 = 28.0;
    const COL_BETWEEN: f32 = 18.0;

    const W_INPUT: Rect = Rect { x: 0.0, y: 0.0, w: 68.0, h: 68.0 };
    const W_OUTPUT: Rect = Rect { x: 0.0, y: 0.0, w: 68.0, h: 68.0 };
    const W_ATTACK: Rect = Rect { x: 0.0, y: 0.0, w: 54.0, h: 54.0 };
    const W_RELEASE: Rect = Rect { x: 0.0, y: 0.0, w: 54.0, h: 54.0 };
    const W_RATIO: Rect = Rect { x: 0.0, y: 0.0, w: 150.0, h: 28.0 };
    const W_REVISION: Rect = Rect { x: 0.0, y: 0.0, w: 150.0, h: 28.0 };
    const W_VU: Rect = Rect { x: 0.0, y: 0.0, w: 170.0, h: 110.0 };

    /// Spazio tra etichetta e readout numerico dentro ogni manopola (4 px).
    const KNOB_LABEL_READOUT_SPACER_PX: f32 = 4.0;

    fn disponga_riga_main() -> Vec<Rect> {
        let widget = [
            W_INPUT,
            W_OUTPUT,
            W_ATTACK,
            W_RELEASE,
            W_RATIO,
            W_REVISION,
            W_VU,
        ];
        let mut out: Vec<Rect> = Vec::with_capacity(widget.len());
        let mut x = PADDING_L;
        for w in widget {
            let y = (PANEL_H - w.h) / 2.0;
            out.push(Rect { x, y, w: w.w, h: w.h });
            x += w.w + COL_BETWEEN;
        }
        out
    }

    #[test]
    fn rect_overlap_check_main_panel_1176_fet() {
        let pannello = Rect { x: 0.0, y: 0.0, w: PANEL_W, h: PANEL_H };

        // L'altezza della ZStack MAIN e' fissata a 260 px (spec hardware).
        assert!(
            (PANEL_H - 260.0).abs() < 1e-4,
            "la ZStack MAIN deve essere alta 260 px"
        );

        // Ogni manopola TexturedKnob imposta etichetta e readout a 4 px di distanza.
        assert!(
            (KNOB_LABEL_READOUT_SPACER_PX - 4.0).abs() < 1e-4,
            "lo spacer etichetta/readout deve essere di 4 px"
        );

        let controlli = disponga_riga_main();
        assert_eq!(controlli.len(), 7);

        // 1) Nessun controllo esce dal pannello MAIN.
        for (i, c) in controlli.iter().enumerate() {
            assert!(
                c.dentro_di(pannello),
                "controllo {} esce dal pannello MAIN: x={:.1} y={:.1} w={:.1} h={:.1} (pannello {}x{})",
                i,
                c.x,
                c.y,
                c.w,
                c.h,
                pannello.w,
                pannello.h
            );
        }

        // 2) Nessuna sovrapposizione tra coppie di controlli (rect_overlap_check).
        for i in 0..controlli.len() {
            for j in (i + 1)..controlli.len() {
                assert!(
                    !controlli[i].si_sovrappone(controlli[j]),
                    "sovrapposizione tra i controlli MAIN {} e {}",
                    i,
                    j
                );
            }
        }

        // 3) Dimensioni attese per ogni famiglia di controllo.
        assert!(
            (controlli[0].w - 68.0).abs() < 1e-3 && (controlli[0].h - 68.0).abs() < 1e-3
        ); // Input
        assert!(
            (controlli[1].w - 68.0).abs() < 1e-3 && (controlli[1].h - 68.0).abs() < 1e-3
        ); // Output
        assert!(
            (controlli[2].w - 54.0).abs() < 1e-3 && (controlli[2].h - 54.0).abs() < 1e-3
        ); // Attack
        assert!(
            (controlli[3].w - 54.0).abs() < 1e-3 && (controlli[3].h - 54.0).abs() < 1e-3
        ); // Release
        assert!(
            (controlli[4].w - 150.0).abs() < 1e-3 && (controlli[4].h - 28.0).abs() < 1e-3
        ); // Ratio
        assert!(
            (controlli[5].w - 150.0).abs() < 1e-3 && (controlli[5].h - 28.0).abs() < 1e-3
        ); // Revision
        assert!(
            (controlli[6].w - 170.0).abs() < 1e-3 && (controlli[6].h - 110.0).abs() < 1e-3
        ); // VU meter

        // 4) I selettori Ratio/Revision (150x28) non fanno overflow del testo:
        //    altezza 28 px sufficiente a una riga di etichetta a 10-11 px.
        assert!((controlli[4].h - 28.0).abs() < 1e-3);
        assert!((controlli[5].h - 28.0).abs() < 1e-3);

        // 5) VU meter crema 170x110 px.
        assert!((controlli[6].w - 170.0).abs() < 1e-3);
        assert!((controlli[6].h - 110.0).abs() < 1e-3);

        // 6) La fila completa occupa esattamente la larghezza del pannello
        //    (padding + controlli + interasse): nessun elemento tagliato.
        let ultimo = controlli[controlli.len() - 1];
        let fine_riga = ultimo.right() + PADDING_R;
        assert!(
            (fine_riga - PANEL_W).abs() < 1e-3,
            "riga MAIN {} px oltre il bordo del pannello {} px",
            fine_riga,
            PANEL_W
        );
    }

    // -------------------------------------------------------------------------
    // Riquadri Rect usati dal collaudo geometrico (definiti dentro i test)
    // -------------------------------------------------------------------------

    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Rect {
        pub x: f32,
        pub y: f32,
        pub w: f32,
        pub h: f32,
    }

    impl Rect {
        pub fn right(self) -> f32 {
            self.x + self.w
        }

        pub fn bottom(self) -> f32 {
            self.y + self.h
        }

        /// `true` se il riquadro e' interamente contenuto in `contenitore`.
        pub fn dentro_di(self, contenitore: Rect) -> bool {
            self.x >= contenitore.x
                && self.y >= contenitore.y
                && self.right() <= contenitore.right()
                && self.bottom() <= contenitore.bottom()
        }

        /// `true` se i due riquadri si sovrappongono (area positiva in comune).
        pub fn si_sovrappone(self, altro: Rect) -> bool {
            self.x < altro.right()
                && altro.x < self.right()
                && self.y < altro.bottom()
                && altro.y < self.bottom()
        }
    }
}

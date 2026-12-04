
//! Primitive fader widgets.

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
}


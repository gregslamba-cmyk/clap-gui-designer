#![forbid(unsafe_code)]

//! Estensioni di layout per i container Vizia usate negli editor `MAIN`.
//! `padding_left` / `padding_right` creano i margini laterali interni del pannello
//! (delegati a `left` / `right` di vizia, già pubblici e sicuri in real-time,
//! zero allocazioni sul thread GUI).

use nih_plug_vizia::vizia::prelude::*;

/// Estensioni di layout per i `Handle` Vizia.
pub trait ViewExt {
    /// Spazio laterale sinistro del container (padding interno).
    fn padding_left(self, px: impl Into<Units>) -> Self;
    /// Spazio laterale destro del container (padding interno).
    fn padding_right(self, px: impl Into<Units>) -> Self;
}

impl<'a, V: View> ViewExt for Handle<'a, V> {
    fn padding_left(self, px: impl Into<Units>) -> Self {
        self.left(px.into())
    }

    fn padding_right(self, px: impl Into<Units>) -> Self {
        self.right(px.into())
    }
}

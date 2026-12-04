//! Decentralized LayoutProvider trait.
//!
//! Implementazioni: ogni plugin deve fornire `param_snapshot()` e `band_specs()`
use crate::ParamSnapshot;
use crate::BandSpec;
use crate::GuiTheme;
use crate::SurfaceMaterial;

pub trait LayoutProvider {
    /// Restituisce uno snapshot dei parametri corrente.
    fn param_snapshot(&self) -> ParamSnapshot;

    /// Restituisce le specifiche delle bande EQ dinamiche (può essere vuoto per plugin non EQ).
    fn band_specs(&self) -> &[BandSpec] {
        &[]
    }

    /// Restituisce il tema visivo per questo plugin (usato da LayoutCtx per colori/materiali).
    fn theme(&self) -> GuiTheme {
        GuiTheme::ConsoleSage
    }

    /// Restituisce la materia superficiale per questo plugin.
    fn surface_material(&self) -> SurfaceMaterial {
        SurfaceMaterial::BrushedMetal
    }
}

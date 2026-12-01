//! Procedural material rendering helpers (`femtovg`) for surface materials.
//!
//! Each variant maps to a light/alpha overlay on card/knob backgrounds.
//! All values are f64 alpha channels; no bitmap assets required.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceMaterial {
    WalnutWood,
    OakAshWood,
    BrushedMetal,
    EnamelCrepe,
    AnodizedBeadBlast,
    TolexLeather,
    MatteCarbon,
}

impl SurfaceMaterial {
    /// Returns the base color palette for this material (lightness/alpha).
    pub fn base_color(&self) -> [u8; 3] {
        match self {
            SurfaceMaterial::WalnutWood => [217, 72, 35],
            SurfaceMaterial::OakAshWood => [200, 169, 70],
            SurfaceMaterial::BrushedMetal => [128, 128, 128],
            SurfaceMaterial::EnamelCrepe => [255, 255, 240],
            SurfaceMaterial::AnodizedBeadBlast => [180, 140, 80],
            SurfaceMaterial::TolexLeather => [150, 120, 60],
            SurfaceMaterial::MatteCarbon => [40, 30, 20],
        }
    }

    /// Returns the alpha channel intensity for the wood grain effect.
    pub fn grain_alpha(&self) -> f32 {
        match self {
            SurfaceMaterial::WalnutWood => 0.11,
            SurfaceMaterial::OakAshWood => 0.375,
            SurfaceMaterial::BrushedMetal => 0.04,
            SurfaceMaterial::EnamelCrepe => 0.025,
            SurfaceMaterial::AnodizedBeadBlast => 0.1,
            SurfaceMaterial::TolexLeather => 0.6,
            SurfaceMaterial::MatteCarbon => 0.9,
        }
    }
}
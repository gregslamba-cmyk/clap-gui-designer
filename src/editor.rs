//! Helper per editor GUI.
//!
//! Contiene il selettore automatico del tema grafico (`GuiTheme`) e della
//! finitura superficiale (`SurfaceMaterial`) per ogni plugin della suite.
//! I tipi sono definiti rispettivamente in `gui_tokens.rs` e `materials.rs`.

use crate::{GuiTheme, SurfaceMaterial};

/// Seleziona automaticamente il tema cromatico e la finitura superficiale in base
/// al titolo del plugin.
///
/// La corrispondenza è case-insensitive e si basa sulla presenza delle sigle
/// storiche del catalogo (es. `"A2A"`, `"NL Ch"`, `"FET 76"`). Il fallback è
/// `ConsoleSage` con `BrushedMetal`, coerente con la maggior parte dei banchi
/// console e degli outboard digitali.
pub fn get_plugin_visual_style(title: &str) -> (GuiTheme, SurfaceMaterial) {
    let t = title.trim().to_uppercase();

    // ZenMinimal Sumi Dark — tema per i plugin moderni della suite:
    // Surgical EQ, Limiter, Space, M/S, Phase, Bay.
    if t.contains("SURGICAL")
        || t.contains("LIMITER")
        || t.contains("M/S")
        || t.contains("SPACE")
        || t.contains("PHASE")
        || t.contains("BAY")
    {
        return (GuiTheme::ZenMinimalSumiDark, SurfaceMaterial::ZenMinimalSumiDark);
    }

    // Valvolari / Opto / Passive EQ — crema vintage e smalto opaco.
    if t.contains("A2A") || t.contains("A3A") || t.contains("CHILD") || t.contains("PLUGTEC") {
        return (GuiTheme::VintageCream, SurfaceMaterial::EnamelCrepe);
    }

    // Channel strip & console — salvia scura e alluminio spazzolato.
    if t.contains("NL CH")
        || t.contains("NL MIXER")
        || t.contains("BUS COMP")
        || t.contains("VCA BUS")
        || t.contains("73")
    {
        return (GuiTheme::ConsoleSage, SurfaceMaterial::BrushedMetal);
    }

    // FET / nastro / VCA vintage — pesca scuro e alluminio anodizzato sabbiato.
    if t.contains("FET")
        || t.contains("76")
        || t.contains("TAPE")
        || t.contains("160")
        || t.contains("165")
    {
        return (GuiTheme::TapePeach, SurfaceMaterial::AnodizedBeadBlast);
    }

    // Riverberi 3D, Phase/Mod — lavanda spaziale e carbonio opaco.
    if t.contains("SPACE") || t.contains("PHASE") {
        return (GuiTheme::SpatialLavender, SurfaceMaterial::MatteCarbon);
    }

    // Mastering, Surgical EQ, Limiter, Gate, M/S, Bay — grigio chirurgico e metal.
    if t.contains("SURGICAL")
        || t.contains("LIMITER")
        || t.contains("GATE")
        || t.contains("M/S")
        || t.contains("BAY")
    {
        return (GuiTheme::ModernSurgical, SurfaceMaterial::BrushedMetal);
    }

    // Fallback neutro per i plugin non mappati.
    (GuiTheme::ConsoleSage, SurfaceMaterial::BrushedMetal)
}
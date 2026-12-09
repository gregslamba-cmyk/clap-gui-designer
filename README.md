# crates/greg_gui_core

## Descrizione
`crates/greg_gui_core` è la libreria GUI comune leggera e multipiattaforma per l'ecosistema Greg Audio, implementando il layout standardizzato di `GUI_SPEC.md` con zero allocazioni sul thread DSP. Utilizza `nih_plug_vizia` + FemtoVG per il rendering vettoriale fotorealistico.

## Caratteristiche
- `#![forbid(unsafe_code)]` su tutti i crate
- Elaborazione interna in `f64` con zero allocazioni/lock sul thread audio
- Politica silenzio: `0.0 in → 0.0 out`
- Temi grafici fotorealistici procedurali (patina, aging, valvole)
- `LayoutProvider` decentralizzato + `LayoutCtx` a primitive vincolate
- `PanicProtection::run` per thread GUI ( `std::panic::catch_unwind` )
- Zero `.unwrap()`/`.expect()` nel codice GUI (usare `.unwrap_or()` / `if let Some(...)`)
- `YinYangView` (simbolo ☯ nel footer per Digital-Vibe)
- `TubeGlowWindow` (valvole con bagliore ambrato dinamico)
- `AnalogVuMeter` balistico (ago con inerzia, scala crema, vetro riflesso diagonale)
- `ZenMinimalSumiDark` / `ZenMinimalWashiLight` temi ZenMinimal
- `TexturedKnob` e `TexturedVuMeter` con asset PNG embeddati
- `FaderStyle` (ConsoleChannelFader, VintageBakeliteLever, MiniHorizontalSlider)
- `KnobSize::Large` (64px), `Medium` (48px), `Small` (36px)
- `KnobStyle` enum con varianti vintage e moderne
- `MeterStyle` enum con AnalogVuMeter, LedPeakMeter, GainReductionMeter, TubeGlowWindow
- `ButtonStyle` e `SwitchStyle` per controlli hardware-specific
- `YinYangView` nel footer (solo Digital-Vibe)
- `LayoutBlueprint` come unica fonte di verità geometrica
- `DesignCritiqueAuditor` con 5 regole bloccanti

## Installazione
```bash
# Build the crate
cargo build --release -p greg_gui_core

# Run tests
cargo test --offline -p greg_gui_core

# Clippy check (0 warning required)
cargo clippy --offline -p greg_gui_core --all-targets -- -D warnings

# Preview rendering (tutti i plugin senza panic)
preview --all
```

## Vincoli di Sicurezza
- `#![forbid(unsafe_code)]` obbligatorio
- Zero allocazioni/lock sul thread audio in `process()`
- Ogni callback FFI/draw/event Vizia avvolto in `std::panic::catch_unwind`
- Guardare sempre le dimensioni viewport (`if bounds.w <= 1.0 || bounds.h <= 1.0 { return; }`) prima di disegnare
- Zero `.unwrap()` o `.expect()` anche nel codice GUI (usare `.unwrap_or(...)` / `if let Some(...)`)

## Licenza
Duale: GNU GPLv3 o successiva + Licenza Commerciale Proprietaria (Alberto Gregorio Ferraris).
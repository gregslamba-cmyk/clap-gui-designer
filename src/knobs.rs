//! Manopole rotative (RotaryKnob, DualKnob, BipolarKnob) e stili.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnobSize {
    Large,
    Medium,
    Small,
}

impl KnobSize {
    pub fn diameter_px(self) -> f32 {
        match self {
            KnobSize::Large => 64.0,
            KnobSize::Medium => 48.0,
            KnobSize::Small => 36.0,
        }
    }
    pub fn track_angle(self) -> (f32, f32) {
        match self {
            KnobSize::Large | KnobSize::Medium => (-135.0, 135.0),
            KnobSize::Small => (-100.0, 100.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KnobStyle {
    /// Puntatore sagomato vintage per selettori a scatti (`Ratio`, `IPS`, `Mode`).
    ClassicChickenHead,
    /// Ghiera zigrinata console anni '70 con 11 tacche radiali attorno all'arco `270°`
    /// e tacca ore 12 ambra (default).
    #[default]
    FlutedConsole,
    /// Corpo largo con gonnellino graduato numerico per `Input`/`Output`/`Threshold`/`Boost`.
    BakeliteSkirted,
    /// Corpo satinato scuro + arco luminoso `270°` ad alto contrasto + anello focus su hover.
    ModernRingArc,
    /// Zero centrale a ore 12 con scatto magnetico morbido e arco simmetrico sinistro/destro
    /// per controlli bipolari (Pan, Width, Tilt).
    BipolarDetent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonStyle {
    MomentaryPill,
    LatchingIlluminated,
    SegmentedGroup,
    AdvExpanderButton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchStyle {
    MetalToggleBat,
    SlideRocker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaderStyle {
    ConsoleChannelFader,
    MiniHorizontalSlider,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterStyle {
    AnalogVuMeter,
    LedPeakMeter,
    GainReductionMeter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Archetype {
    RackCompressor,
    ChannelStripVertical,
    ConsoleMixer,
    ParametricEqRack,
    PassiveTubeEq,
    TapeMachine,
    SpatialAndUtility,
}

// Re-export from parent for now (actual implementations remain in lib.rs for compatibility)
// pub use crate::RotaryKnob;
// pub use crate::DualKnob;
// pub use crate::BipolarKnob;
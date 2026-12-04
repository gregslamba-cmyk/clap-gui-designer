//! Primitive knob widgets – re-export from `crate` per evitare duplicazioni di enum.
//! Tutti i tipi (`KnobSize`, `KnobStyle`, `MiniTrimPot`) sono definiti in `lib.rs`.

pub use crate::{KnobSize, KnobStyle, ButtonStyle, SwitchStyle, FaderStyle, MeterStyle, Archetype};
pub use crate::ParamDef;
pub use crate::WidgetKind;


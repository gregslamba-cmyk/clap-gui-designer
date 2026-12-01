//! Switches, bottoni e controlli discreti.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToggleSwitch;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnumSwitch;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropdownSelect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParamDef;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetKind {
    Knob,
    Switch,
    Dropdown,
    Meter,
    Fader,
}
//! Meter visualizzatori (ChannelMeterView, GainReductionBarView).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelMeterView;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GainReductionBarView;

impl ChannelMeterView {
    pub fn new() -> Self { Self }
}

impl GainReductionBarView {
    pub fn new() -> Self { Self }
}
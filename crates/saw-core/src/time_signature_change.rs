use std::sync::LazyLock;

use crate::commands::{Applied, CommandError, check_length};
use crate::{Command, MAX_BARS, Project, TimeSignature};

pub static OFFERED_TIME_SIGNATURES: LazyLock<Vec<String>> =
    LazyLock::new(|| serde_json::from_str(include_str!("time_signatures.json")).expect("the offered time signatures are plain data"));

pub(crate) fn bars_holding(length_ticks: u64, time_signature: TimeSignature) -> u64 {
    length_ticks.div_ceil(time_signature.ticks_per_bar())
}

impl Project {
    pub(crate) fn set_time_signature(&mut self, time_signature: TimeSignature) -> Result<Applied, CommandError> {
        let usable = TimeSignature::try_new(time_signature.numerator, time_signature.denominator).map_err(CommandError::BadTimeSignature)?;
        let bars = bars_holding(self.length_ticks(), usable);
        let bars = u32::try_from(bars).ok().filter(|bars| *bars <= MAX_BARS).ok_or(CommandError::TooManyBarsIn { time_signature: usable, bars })?;
        self.put_time_signature(usable, bars)
    }

    pub(crate) fn restore_time_signature(&mut self, time_signature: TimeSignature, bars: u32) -> Result<Applied, CommandError> {
        let usable = TimeSignature::try_new(time_signature.numerator, time_signature.denominator).map_err(CommandError::BadTimeSignature)?;
        check_length(bars)?;
        if self.loop_range.1 > u64::from(bars) * usable.ticks_per_bar() {
            return Err(CommandError::BadLength { bars });
        }
        self.put_time_signature(usable, bars)
    }

    fn put_time_signature(&mut self, time_signature: TimeSignature, bars: u32) -> Result<Applied, CommandError> {
        if !time_signature.holds_a_beat(self.loop_range) {
            return Err(CommandError::CycleShorterThanABeatOf { time_signature });
        }
        let inverse = Command::RestoreTimeSignature { time_signature: self.time_signature, bars: self.length_bars };
        self.time_signature = time_signature;
        self.length_bars = bars;
        Ok((Vec::new(), inverse))
    }
}

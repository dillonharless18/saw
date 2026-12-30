use std::sync::LazyLock;

use crate::commands::{Applied, CommandError, check_cycle, check_length};
use crate::{Command, MAX_BARS, Project, TimeSignature};

pub static OFFERED_TIME_SIGNATURES: LazyLock<Vec<String>> =
    LazyLock::new(|| serde_json::from_str(include_str!("time_signatures.json")).expect("the offered time signatures are plain data"));

pub(crate) fn bars_in(length_ticks: u64, time_signature: TimeSignature) -> Result<u32, CommandError> {
    let bars = time_signature.bars_holding(length_ticks);
    u32::try_from(bars).ok().filter(|bars| *bars <= MAX_BARS).ok_or(CommandError::TooManyBarsIn { time_signature, bars })
}

fn usable(time_signature: TimeSignature) -> Result<TimeSignature, CommandError> {
    TimeSignature::try_new(time_signature.numerator, time_signature.denominator).map_err(CommandError::BadTimeSignature)
}

impl Project {
    pub(crate) fn set_time_signature(&mut self, time_signature: TimeSignature) -> Result<Applied, CommandError> {
        let time_signature = usable(time_signature)?;
        let bars = bars_in(self.length_ticks(), time_signature)?;
        if !time_signature.holds_a_beat(self.loop_range) {
            return Err(CommandError::CycleShorterThanABeatOf { time_signature });
        }
        Ok(self.put_time_signature(time_signature, bars))
    }

    pub(crate) fn restore_time_signature(&mut self, time_signature: TimeSignature, bars: u32) -> Result<Applied, CommandError> {
        let time_signature = usable(time_signature)?;
        check_length(bars)?;
        check_cycle(time_signature, self.loop_range, u64::from(bars) * time_signature.ticks_per_bar())?;
        Ok(self.put_time_signature(time_signature, bars))
    }

    fn put_time_signature(&mut self, time_signature: TimeSignature, bars: u32) -> Applied {
        let inverse = Command::RestoreTimeSignature { time_signature: self.time_signature, bars: self.length_bars };
        self.time_signature = time_signature;
        self.length_bars = bars;
        (Vec::new(), inverse)
    }
}

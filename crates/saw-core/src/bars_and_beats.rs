use std::ops::Range;

use crate::{Position, PositionRefused, Project, TimeSignature};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarsAndBeats {
    pub start_bar: u32,
    pub start_beat: Option<u32>,
    pub end_bar: u32,
    pub end_beat: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeatRefused {
    PastTheMeter { beat: u32, time_signature: TimeSignature },
    StartsAfterItsEnd { bar: u32, start_beat: u32, end_beat: u32 },
    Uncounted(PositionRefused),
}

const FIRST_BEAT: u32 = 1;

impl BarsAndBeats {
    pub(crate) fn in_words(self, time_signature: TimeSignature) -> String {
        let Self { start_bar, start_beat, end_bar, end_beat } = self;
        let first = start_beat.unwrap_or(FIRST_BEAT);
        let last = end_beat.unwrap_or(time_signature.beats_per_bar());
        let whole_bars = first == FIRST_BEAT && last == time_signature.beats_per_bar();
        match (whole_bars, start_bar == end_bar, first == last) {
            (true, true, _) => format!("bar {start_bar}"),
            (true, false, _) => format!("bars {start_bar} to {end_bar}"),
            (false, true, true) => format!("beat {first} of bar {start_bar}"),
            (false, true, false) => format!("beats {first} to {last} of bar {start_bar}"),
            (false, false, _) => format!("beat {first} of bar {start_bar} to beat {last} of bar {end_bar}"),
        }
    }

    pub(crate) fn ticks_in(self, project: &Project) -> Result<Range<u64>, BeatRefused> {
        let Self { start_bar, start_beat, end_bar, end_beat } = self;
        let time_signature = project.time_signature();
        let first_beat = beat_or(start_beat, FIRST_BEAT, time_signature)?;
        let last_beat = beat_or(end_beat, time_signature.beats_per_bar(), time_signature)?;
        if start_bar == end_bar && first_beat > last_beat {
            return Err(BeatRefused::StartsAfterItsEnd { bar: start_bar, start_beat: first_beat, end_beat: last_beat });
        }
        let start_tick = project.tick_at(Position::new(start_bar, first_beat, 0)).map_err(BeatRefused::Uncounted)?;
        let after_the_last_beat = project.tick_at(Position::new(end_bar, last_beat, 0)).map_err(BeatRefused::Uncounted)? + time_signature.ticks_per_beat();
        Ok(start_tick..after_the_last_beat)
    }
}

fn beat_or(asked: Option<u32>, at_the_bar_line: u32, time_signature: TimeSignature) -> Result<u32, BeatRefused> {
    asked.map_or(Ok(at_the_bar_line), |beat| beat_within(beat, time_signature))
}

fn beat_within(beat: u32, time_signature: TimeSignature) -> Result<u32, BeatRefused> {
    if (1..=time_signature.beats_per_bar()).contains(&beat) {
        Ok(beat)
    } else {
        Err(BeatRefused::PastTheMeter { beat, time_signature })
    }
}

pub(crate) const AT_THE_BAR_LINE: u32 = 0;

pub(crate) const STRAIGHT_AFTER_BAR: u32 = 0;

pub(crate) fn ticks_into_the_bar(beat: u32, time_signature: TimeSignature) -> Option<u64> {
    if beat == AT_THE_BAR_LINE {
        return Some(0);
    }
    let beat = beat_within(beat, time_signature).ok()?;
    Some(u64::from(beat - FIRST_BEAT) * time_signature.ticks_per_beat())
}

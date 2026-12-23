use saw_core::TimeSignature;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Looped {
    pub start: u64,
    pub end: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transport {
    pub playing: bool,
    pub frame: u64,
    pub tempo_bpm: f64,
    pub meter: TimeSignature,
    pub looped: Option<Looped>,
}

impl Looped {
    fn wrapped(self, frame: u64) -> u64 {
        match self.end.checked_sub(self.start) {
            Some(length) if length > 0 && frame >= self.end => self.start + (frame - self.end) % length,
            _ => frame,
        }
    }
}

const SECONDS_A_MINUTE: f64 = 60.0;
const QUARTER_NOTES_A_WHOLE_NOTE: f64 = 4.0;

impl Transport {
    pub const STOPPED_AT_THE_START: Transport =
        Transport { playing: false, frame: 0, tempo_bpm: 0.0, meter: TimeSignature { numerator: 4, denominator: 4 }, looped: None };

    pub fn moved_by(self, frames: i64) -> Transport {
        if !self.playing {
            return self;
        }
        let moved = self.frame.saturating_add_signed(frames);
        let frame = if frames > 0 { self.looped.map_or(moved, |looped| looped.wrapped(moved)) } else { moved };
        Transport { frame, ..self }
    }

    pub fn quarter_notes(self, sample_rate: u32) -> Option<f64> {
        (self.playing && self.tempo_bpm > 0.0).then(|| self.frame as f64 * self.tempo_bpm / (SECONDS_A_MINUTE * f64::from(sample_rate)))
    }

    pub fn quarter_notes_into_the_bar(self, sample_rate: u32) -> Option<f64> {
        let a_bar = f64::from(self.meter.numerator.max(1)) * QUARTER_NOTES_A_WHOLE_NOTE / f64::from(self.meter.denominator.max(1));
        self.quarter_notes(sample_rate).map(|quarters| quarters.rem_euclid(a_bar))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOPED: Looped = Looped { start: 100, end: 1_000 };

    fn playing_at(frame: u64) -> Transport {
        Transport { playing: true, frame, tempo_bpm: 120.0, meter: TimeSignature::new(4, 4), looped: Some(LOOPED) }
    }

    #[test]
    fn playing_moves_ahead_and_wraps_into_the_loop_past_its_end() {
        assert_eq!(playing_at(500).moved_by(300).frame, 800);
        assert_eq!(playing_at(900).moved_by(300).frame, 300);
        assert_eq!(playing_at(900).moved_by(100).frame, 100);
        assert_eq!(playing_at(900).moved_by(2_000).frame, 200);
    }

    #[test]
    fn with_no_loop_it_runs_on() {
        assert_eq!(Transport { looped: None, ..playing_at(900) }.moved_by(300).frame, 1_200);
    }

    #[test]
    fn moving_behind_holds_at_the_start_and_does_not_wrap() {
        assert_eq!(playing_at(150).moved_by(-100).frame, 50);
        assert_eq!(playing_at(50).moved_by(-100).frame, 0);
    }

    #[test]
    fn stopped_stays_at_the_playhead() {
        let stopped = Transport { playing: false, ..playing_at(500) };
        assert_eq!(stopped.moved_by(300), stopped);
    }

    const RATE: u32 = 48_000;

    #[test]
    fn playing_its_place_in_quarter_notes_is_counted_from_the_songs_start_at_its_tempo() {
        assert_eq!(playing_at(0).quarter_notes(RATE), Some(0.0));
        assert_eq!(playing_at(36_000).quarter_notes(RATE), Some(1.5));
        assert_eq!(Transport { tempo_bpm: 140.0, ..playing_at(144_000) }.quarter_notes(RATE), Some(7.0));
    }

    #[test]
    fn stopped_or_with_no_tempo_it_has_no_place_in_quarter_notes() {
        assert_eq!(Transport { playing: false, ..playing_at(36_000) }.quarter_notes(RATE), None);
        assert_eq!(Transport { tempo_bpm: 0.0, ..playing_at(36_000) }.quarter_notes(RATE), None);
        assert_eq!(Transport::STOPPED_AT_THE_START.quarter_notes(RATE), None);
    }

    #[test]
    fn its_place_into_the_bar_starts_again_at_each_bar_line_by_the_meter() {
        assert_eq!(playing_at(4 * 24_000 + 12_000).quarter_notes_into_the_bar(RATE), Some(0.5));
        let six_eight = Transport { meter: TimeSignature::new(6, 8), ..playing_at(3 * 24_000 + 24_000) };
        assert_eq!(six_eight.quarter_notes_into_the_bar(RATE), Some(1.0));
        let three_four = Transport { meter: TimeSignature::new(3, 4), ..playing_at(7 * 24_000) };
        assert_eq!(three_four.quarter_notes_into_the_bar(RATE), Some(1.0));
    }

    #[test]
    fn a_frame_before_the_loop_is_not_wrapped() {
        assert_eq!(playing_at(10).moved_by(40).frame, 50);
    }
}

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

    #[test]
    fn a_frame_before_the_loop_is_not_wrapped() {
        assert_eq!(playing_at(10).moved_by(40).frame, 50);
    }
}

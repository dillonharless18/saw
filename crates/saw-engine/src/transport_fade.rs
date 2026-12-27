use crate::{FADE_SECONDS, FULL_LEVEL, SILENT, faded_towards};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TransportFade {
    gain: f32,
    step: f32,
    heading: f32,
    turn: Option<Turn>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Turn {
    after: u64,
    to: f32,
}

impl TransportFade {
    pub fn silent_at(sample_rate: u32) -> TransportFade {
        TransportFade { gain: SILENT, step: FULL_LEVEL / (FADE_SECONDS * sample_rate as f32), heading: SILENT, turn: None }
    }

    pub fn now(self) -> f32 {
        self.gain
    }

    pub fn is_silent(self) -> bool {
        self.gain == SILENT
    }

    #[cfg(test)]
    pub fn is_within_a_step_of_silence(self) -> bool {
        self.gain <= self.step
    }

    pub fn at_full_level(self) -> TransportFade {
        TransportFade { gain: FULL_LEVEL, heading: FULL_LEVEL, turn: None, ..self }
    }

    pub fn silenced(self) -> TransportFade {
        TransportFade { gain: SILENT, heading: SILENT, turn: None, ..self }
    }

    pub fn heading_for(self, target: f32, after: u64) -> TransportFade {
        match (target == self.heading, after) {
            (true, _) => TransportFade { turn: None, ..self },
            (false, 0) => TransportFade { heading: target, turn: None, ..self },
            (false, after) => TransportFade { turn: Some(Turn { after, to: target }), ..self },
        }
    }

    pub fn stepped(self) -> TransportFade {
        let (heading, turn) = match self.turn {
            Some(Turn { after: 0, to }) => (to, None),
            Some(Turn { after, to }) => (self.heading, Some(Turn { after: after - 1, to })),
            None => (self.heading, None),
        };
        TransportFade { gain: faded_towards(self.gain, heading, self.step), heading, turn, ..self }
    }

    pub fn heard_after_a_lead(self, lead: u64) -> f32 {
        self.heard_in(lead)
    }

    fn heard_in(self, frames: u64) -> f32 {
        let (before_the_turn, turn) = match self.turn {
            Some(turn) => (frames.min(turn.after), Some(turn)),
            None => (frames, None),
        };
        let reached = faded_towards(self.gain, self.heading, self.step * before_the_turn as f32);
        turn.map_or(reached, |turn| faded_towards(reached, turn.to, self.step * (frames - before_the_turn) as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 48_000;
    const FADE_FRAMES: u64 = 960;
    const LEAD: u64 = 300;
    const ROUNDED: f32 = 1e-5;

    fn stepped(fade: TransportFade, frames: u64) -> TransportFade {
        (0..frames).fold(fade, |fade, _| fade.stepped())
    }

    fn assert_heard_in_as_stepped(fade: TransportFade, up_to: u64) {
        for frames in 0..up_to {
            let (told, reached) = (fade.heard_in(frames), stepped(fade, frames).now());
            assert!((told - reached).abs() <= ROUNDED, "{frames} frames on: told {told}, reached {reached}");
        }
    }

    #[test]
    fn a_fade_rises_to_full_over_twenty_ms_and_falls_back_over_as_long() {
        let rising = TransportFade::silent_at(SAMPLE_RATE).heading_for(FULL_LEVEL, 0);

        assert!(stepped(rising, FADE_FRAMES - 1).now() < FULL_LEVEL);
        assert_eq!(stepped(rising, FADE_FRAMES + 1).now(), FULL_LEVEL);
        let falling = stepped(rising, FADE_FRAMES + 1).heading_for(SILENT, 0);
        assert!(!stepped(falling, FADE_FRAMES - 1).is_silent());
        assert!(stepped(falling, FADE_FRAMES + 1).is_silent());
    }

    #[test]
    fn a_turn_after_some_frames_holds_where_it_heads_until_then() {
        let full = TransportFade::silent_at(SAMPLE_RATE).at_full_level();

        let turning = full.heading_for(SILENT, LEAD);

        assert_eq!(stepped(turning, LEAD).now(), FULL_LEVEL);
        assert!(stepped(turning, LEAD + 1).now() < FULL_LEVEL);
        assert!(stepped(turning, LEAD + FADE_FRAMES + 1).is_silent());
    }

    #[test]
    fn heading_again_where_it_already_heads_calls_off_a_turn_still_to_come() {
        let turning = TransportFade::silent_at(SAMPLE_RATE).at_full_level().heading_for(SILENT, LEAD);

        let called_off = turning.heading_for(FULL_LEVEL, LEAD);

        assert_eq!(stepped(called_off, LEAD + FADE_FRAMES).now(), FULL_LEVEL);
    }

    #[test]
    fn the_gain_heard_some_frames_on_is_the_gain_the_fade_steps_to_by_then() {
        let silent = TransportFade::silent_at(SAMPLE_RATE);
        let full = silent.at_full_level();

        assert_heard_in_as_stepped(silent.heading_for(FULL_LEVEL, 0), 2 * FADE_FRAMES);
        assert_heard_in_as_stepped(full.heading_for(SILENT, LEAD), 2 * FADE_FRAMES);
        assert_heard_in_as_stepped(stepped(full.heading_for(SILENT, 0), FADE_FRAMES / 2).heading_for(FULL_LEVEL, LEAD), 2 * FADE_FRAMES);
        assert_eq!(full.heard_in(LEAD), FULL_LEVEL);
    }

    #[test]
    fn silenced_it_is_silent_at_once_and_stays() {
        let silenced = TransportFade::silent_at(SAMPLE_RATE).at_full_level().heading_for(FULL_LEVEL, 0).silenced();

        assert!(silenced.is_silent());
        assert!(stepped(silenced, FADE_FRAMES).is_silent());
    }
}

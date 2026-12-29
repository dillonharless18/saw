use crate::{FADE_SECONDS, FULL_LEVEL, SILENT, faded_towards};

const LONGEST_WAIT_SECONDS: f32 = 0.01;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TransportFade {
    gain: f32,
    step: f32,
    heading: f32,
    turn: Option<Turn>,
    longest_wait: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Turn {
    after: u64,
    to: f32,
}

impl TransportFade {
    pub fn silent_at(sample_rate: u32) -> TransportFade {
        TransportFade {
            gain: SILENT,
            step: FULL_LEVEL / (FADE_SECONDS * sample_rate as f32),
            heading: SILENT,
            turn: None,
            longest_wait: (LONGEST_WAIT_SECONDS * sample_rate as f32) as u64,
        }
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
        match (target == self.heading, after.min(self.longest_wait)) {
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
        self.heard_in(lead.min(self.longest_wait))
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
    const LONGEST_WAIT: u64 = 480;
    const LONGER_THAN_THE_WAIT: u64 = 8_192;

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
    fn the_gain_heard_after_no_lead_is_the_gain_now_to_the_bit() {
        let silent = TransportFade::silent_at(SAMPLE_RATE);
        let full = silent.at_full_level();
        let rising = stepped(silent.heading_for(FULL_LEVEL, 0), FADE_FRAMES / 3);
        let falling = stepped(full.heading_for(SILENT, 0), FADE_FRAMES / 3);
        let turning = stepped(rising.heading_for(SILENT, LEAD), LEAD / 2);

        for fade in [silent, full, rising, falling, turning, full.silenced()] {
            assert_eq!(fade.heard_after_a_lead(0).to_bits(), fade.now().to_bits(), "{fade:?}");
        }
    }

    #[test]
    fn silenced_it_is_silent_at_once_and_stays() {
        let silenced = TransportFade::silent_at(SAMPLE_RATE).at_full_level().heading_for(FULL_LEVEL, 0).silenced();

        assert!(silenced.is_silent());
        assert!(stepped(silenced, FADE_FRAMES).is_silent());
    }

    #[test]
    fn a_turn_asked_after_longer_than_the_longest_wait_comes_after_the_longest_wait() {
        let full = TransportFade::silent_at(SAMPLE_RATE).at_full_level();

        let turning = full.heading_for(SILENT, LONGER_THAN_THE_WAIT);

        assert_eq!(stepped(turning, LONGEST_WAIT).now(), FULL_LEVEL);
        assert!(stepped(turning, LONGEST_WAIT + 1).now() < FULL_LEVEL);
        assert!(stepped(turning, LONGEST_WAIT + FADE_FRAMES + 1).is_silent());
    }

    #[test]
    fn a_set_led_within_the_longest_wait_hears_the_fade_its_lead_on() {
        let turning = TransportFade::silent_at(SAMPLE_RATE).at_full_level().heading_for(SILENT, LEAD);

        for frames in 0..2 * FADE_FRAMES {
            let fade = stepped(turning, frames);
            assert_eq!(fade.heard_after_a_lead(LEAD), fade.heard_in(LEAD));
        }
    }

    #[test]
    fn a_set_led_by_longer_than_the_longest_wait_starts_at_full_when_stopped_and_falls_a_step_a_frame() {
        let turning = TransportFade::silent_at(SAMPLE_RATE).at_full_level().heading_for(SILENT, LONGER_THAN_THE_WAIT);
        let step = FULL_LEVEL / FADE_FRAMES as f32;

        let heard: Vec<f32> = (0..2 * FADE_FRAMES).map(|frames| stepped(turning, frames).heard_after_a_lead(LONGER_THAN_THE_WAIT)).collect();

        assert_eq!(heard[0], FULL_LEVEL);
        assert!(heard.windows(2).all(|pair| (pair[0] - pair[1] - step).abs() <= ROUNDED || pair[1] == SILENT), "{heard:?}");
        assert_eq!(heard[FADE_FRAMES as usize + 1], SILENT);
    }
}

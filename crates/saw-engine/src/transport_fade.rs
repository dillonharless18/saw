use crate::{FADE_SECONDS, FULL_LEVEL, SILENT, faded_towards};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TransportFade {
    gain: f32,
    step: f32,
    heading: f32,
}

impl TransportFade {
    pub fn silent_at(sample_rate: u32) -> TransportFade {
        TransportFade { gain: SILENT, step: FULL_LEVEL / (FADE_SECONDS * sample_rate as f32), heading: SILENT }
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
        TransportFade { gain: FULL_LEVEL, heading: FULL_LEVEL, ..self }
    }

    pub fn silenced(self) -> TransportFade {
        TransportFade { gain: SILENT, heading: SILENT, ..self }
    }

    pub fn heading_for(self, target: f32) -> TransportFade {
        TransportFade { heading: target, ..self }
    }

    pub fn stepped(self) -> TransportFade {
        TransportFade { gain: faded_towards(self.gain, self.heading, self.step), ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 48_000;
    const FADE_FRAMES: u64 = 960;

    fn stepped(fade: TransportFade, frames: u64) -> TransportFade {
        (0..frames).fold(fade, |fade, _| fade.stepped())
    }

    #[test]
    fn a_fade_rises_to_full_over_twenty_ms_and_falls_back_over_as_long() {
        let rising = TransportFade::silent_at(SAMPLE_RATE).heading_for(FULL_LEVEL);

        assert!(stepped(rising, FADE_FRAMES - 1).now() < FULL_LEVEL);
        assert_eq!(stepped(rising, FADE_FRAMES + 1).now(), FULL_LEVEL);
        let falling = stepped(rising, FADE_FRAMES + 1).heading_for(SILENT);
        assert!(!stepped(falling, FADE_FRAMES - 1).is_silent());
        assert!(stepped(falling, FADE_FRAMES + 1).is_silent());
    }

    #[test]
    fn silenced_it_is_silent_at_once_and_stays() {
        let silenced = TransportFade::silent_at(SAMPLE_RATE).at_full_level().heading_for(FULL_LEVEL).silenced();

        assert!(silenced.is_silent());
        assert!(stepped(silenced, FADE_FRAMES).is_silent());
    }
}

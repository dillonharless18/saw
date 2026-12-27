use crate::{FADE_SECONDS, FULL_LEVEL, SILENT, faded_towards};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TransportFade {
    gain: f32,
    step: f32,
}

impl TransportFade {
    pub fn silent_at(sample_rate: u32) -> TransportFade {
        TransportFade { gain: SILENT, step: FULL_LEVEL / (FADE_SECONDS * sample_rate as f32) }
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
        TransportFade { gain: FULL_LEVEL, ..self }
    }

    pub fn stepped_towards(self, target: f32) -> TransportFade {
        TransportFade { gain: faded_towards(self.gain, target, self.step), ..self }
    }
}

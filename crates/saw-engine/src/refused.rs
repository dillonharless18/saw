#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicState {
    StillListening,
    Refused,
    Hearing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RefusalCheck {
    zeros_needed: u64,
    zeros_heard: u64,
    state: MicState,
}

impl RefusalCheck {
    pub(crate) fn at(sample_rate: u32) -> Self {
        Self { zeros_needed: u64::from(sample_rate).div_ceil(2), zeros_heard: 0, state: MicState::StillListening }
    }

    pub(crate) fn after(self, samples: &[f32]) -> Self {
        if self.state != MicState::StillListening {
            return self;
        }
        let still_to_hear = usize::try_from(self.zeros_needed - self.zeros_heard).unwrap_or(usize::MAX);
        let looked_at = &samples[..samples.len().min(still_to_hear)];
        if looked_at.iter().any(|sample| *sample != 0.0) {
            return Self { state: MicState::Hearing, ..self };
        }
        let zeros_heard = self.zeros_heard + looked_at.len() as u64;
        let state = if zeros_heard == self.zeros_needed { MicState::Refused } else { MicState::StillListening };
        Self { zeros_heard, state, ..self }
    }

    pub(crate) fn state(&self) -> MicState {
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 16_000;
    const HALF_A_SECOND: usize = 8_000;
    const QUIETEST_NOISE: f32 = 1.0 / 32_768.0;

    fn heard(blocks: &[&[f32]]) -> MicState {
        blocks.iter().fold(RefusalCheck::at(RATE), |check, block| check.after(block)).state()
    }

    #[test]
    fn exact_zeros_for_the_first_half_second_are_a_refused_mic() {
        let zeros = vec![0.0; HALF_A_SECOND];

        assert_eq!(heard(&[&zeros]), MicState::Refused);
    }

    #[test]
    fn exact_zeros_over_many_blocks_are_refused_once_half_a_second_is_heard() {
        let block = vec![0.0; 512];
        let blocks: Vec<&[f32]> = std::iter::repeat_n(block.as_slice(), HALF_A_SECOND / 512 + 1).collect();
        let fifteen_blocks = heard(&blocks[..HALF_A_SECOND / 512]);
        let one_more = heard(&blocks);

        assert_eq!(fifteen_blocks, MicState::StillListening);
        assert_eq!(one_more, MicState::Refused);
    }

    #[test]
    fn negative_zero_is_digital_silence_too() {
        let zeros = vec![-0.0; HALF_A_SECOND];

        assert_eq!(heard(&[&zeros]), MicState::Refused);
    }

    #[test]
    fn less_than_half_a_second_of_zeros_is_still_listening() {
        let zeros = vec![0.0; HALF_A_SECOND - 1];

        assert_eq!(heard(&[&zeros]), MicState::StillListening);
    }

    #[test]
    fn the_quietest_noise_a_16_bit_mic_can_send_is_hearing() {
        let mut nearly_silent = vec![0.0; HALF_A_SECOND];
        nearly_silent[HALF_A_SECOND - 1] = QUIETEST_NOISE;

        assert_eq!(heard(&[&nearly_silent]), MicState::Hearing);
    }

    #[test]
    fn low_noise_is_hearing_as_soon_as_it_is_heard() {
        let noise: Vec<f32> = (0..64).map(|n| if n % 2 == 0 { 0.001 } else { -0.001 }).collect();

        assert_eq!(heard(&[&noise]), MicState::Hearing);
    }

    #[test]
    fn sound_after_the_first_half_second_of_zeros_leaves_it_refused() {
        let zeros = vec![0.0; HALF_A_SECOND];
        let late_sound = vec![0.5; 512];

        assert_eq!(heard(&[&zeros, &late_sound]), MicState::Refused);
    }

    #[test]
    fn silence_after_sound_in_the_first_half_second_leaves_it_hearing() {
        let sound = vec![0.5; 16];
        let zeros = vec![0.0; 2 * HALF_A_SECOND];

        assert_eq!(heard(&[&sound, &zeros]), MicState::Hearing);
    }

    #[test]
    fn sound_just_past_the_first_half_second_in_the_same_block_does_not_count() {
        let mut block = vec![0.0; HALF_A_SECOND + 16];
        block[HALF_A_SECOND] = 0.5;

        assert_eq!(heard(&[&block]), MicState::Refused);
    }
}

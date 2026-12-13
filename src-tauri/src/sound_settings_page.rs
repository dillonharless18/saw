use saw_core::{SINE_HARMONICS, SoundSettings, Wave};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(crate) enum WaveDto {
    Saw,
    TwoSaws { apart: f32 },
    Pulse { width: f32 },
    Fm { depth: f32, ratio: f32 },
    Sines { levels: [f32; SINE_HARMONICS.len()] },
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SoundSettingsDto {
    wave: WaveDto,
    gain: f32,
    attack_s: f32,
    decay_s: f32,
    sustain_level: f32,
    release_s: f32,
    settled_cutoff_hz: f32,
    opening_cutoff_hz: f32,
    opening_fades_s: f32,
    sine_under: f32,
    vibrato_depth: f32,
    breath: f32,
}

impl From<Wave> for WaveDto {
    fn from(wave: Wave) -> Self {
        match wave {
            Wave::Saw => WaveDto::Saw,
            Wave::TwoSaws { apart } => WaveDto::TwoSaws { apart },
            Wave::Pulse { width } => WaveDto::Pulse { width },
            Wave::Fm { depth, ratio } => WaveDto::Fm { depth, ratio },
            Wave::Sines { levels } => WaveDto::Sines { levels },
        }
    }
}

impl From<WaveDto> for Wave {
    fn from(wave: WaveDto) -> Self {
        match wave {
            WaveDto::Saw => Wave::Saw,
            WaveDto::TwoSaws { apart } => Wave::TwoSaws { apart },
            WaveDto::Pulse { width } => Wave::Pulse { width },
            WaveDto::Fm { depth, ratio } => Wave::Fm { depth, ratio },
            WaveDto::Sines { levels } => Wave::Sines { levels },
        }
    }
}

impl From<SoundSettings> for SoundSettingsDto {
    fn from(s: SoundSettings) -> Self {
        SoundSettingsDto {
            wave: s.wave.into(),
            gain: s.gain,
            attack_s: s.attack_s,
            decay_s: s.decay_s,
            sustain_level: s.sustain_level,
            release_s: s.release_s,
            settled_cutoff_hz: s.settled_cutoff_hz,
            opening_cutoff_hz: s.opening_cutoff_hz,
            opening_fades_s: s.opening_fades_s,
            sine_under: s.sine_under,
            vibrato_depth: s.vibrato_depth,
            breath: s.breath,
        }
    }
}

impl From<SoundSettingsDto> for SoundSettings {
    fn from(s: SoundSettingsDto) -> Self {
        SoundSettings {
            wave: s.wave.into(),
            gain: s.gain,
            attack_s: s.attack_s,
            decay_s: s.decay_s,
            sustain_level: s.sustain_level,
            release_s: s.release_s,
            settled_cutoff_hz: s.settled_cutoff_hz,
            opening_cutoff_hz: s.opening_cutoff_hz,
            opening_fades_s: s.opening_fades_s,
            sine_under: s.sine_under,
            vibrato_depth: s.vibrato_depth,
            breath: s.breath,
        }
    }
}

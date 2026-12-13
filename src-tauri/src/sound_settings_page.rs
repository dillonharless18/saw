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
    fn from(settings: SoundSettings) -> Self {
        SoundSettingsDto {
            wave: settings.wave.into(),
            gain: settings.gain,
            attack_s: settings.attack_s,
            decay_s: settings.decay_s,
            sustain_level: settings.sustain_level,
            release_s: settings.release_s,
            settled_cutoff_hz: settings.settled_cutoff_hz,
            opening_cutoff_hz: settings.opening_cutoff_hz,
            opening_fades_s: settings.opening_fades_s,
            sine_under: settings.sine_under,
            vibrato_depth: settings.vibrato_depth,
            breath: settings.breath,
        }
    }
}

impl From<SoundSettingsDto> for SoundSettings {
    fn from(dto: SoundSettingsDto) -> Self {
        SoundSettings {
            wave: dto.wave.into(),
            gain: dto.gain,
            attack_s: dto.attack_s,
            decay_s: dto.decay_s,
            sustain_level: dto.sustain_level,
            release_s: dto.release_s,
            settled_cutoff_hz: dto.settled_cutoff_hz,
            opening_cutoff_hz: dto.opening_cutoff_hz,
            opening_fades_s: dto.opening_fades_s,
            sine_under: dto.sine_under,
            vibrato_depth: dto.vibrato_depth,
            breath: dto.breath,
        }
    }
}

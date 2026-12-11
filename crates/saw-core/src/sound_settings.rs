use crate::Sound;

pub const SINE_HARMONICS: [f32; 5] = [1.0, 2.0, 3.0, 4.0, 6.0];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wave {
    Saw,
    TwoSaws { apart: f32 },
    Pulse { width: f32 },
    Fm { depth: f32, ratio: f32 },
    Sines { levels: [f32; SINE_HARMONICS.len()] },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundSettings {
    pub wave: Wave,
    pub gain: f32,
    pub attack_s: f32,
    pub decay_s: f32,
    pub sustain_level: f32,
    pub release_s: f32,
    pub settled_cutoff_hz: f32,
    pub opening_cutoff_hz: f32,
    pub opening_fades_s: f32,
    pub sine_under: f32,
    pub vibrato_depth: f32,
    pub breath: f32,
}

impl SoundSettings {
    const fn plain(
        wave: Wave,
        gain: f32,
        (attack_s, decay_s, sustain_level, release_s): (f32, f32, f32, f32),
        (settled_cutoff_hz, opening_cutoff_hz, opening_fades_s): (f32, f32, f32),
    ) -> SoundSettings {
        SoundSettings {
            wave,
            gain,
            attack_s,
            decay_s,
            sustain_level,
            release_s,
            settled_cutoff_hz,
            opening_cutoff_hz,
            opening_fades_s,
            sine_under: 0.0,
            vibrato_depth: 0.0,
            breath: 0.0,
        }
    }
}

const SYNTH: SoundSettings = SoundSettings::plain(Wave::Saw, 0.2, (0.005, 0.12, 0.7, 0.08), (2_500.0, 2_500.0, 1.0));

const BASS: SoundSettings = SoundSettings {
    sine_under: 0.9,
    ..SoundSettings::plain(Wave::Saw, 0.24, (0.004, 0.25, 0.8, 0.06), (220.0, 1_600.0, 0.09))
};

const SUB_BASS: SoundSettings = SoundSettings::plain(
    Wave::Fm { depth: 0.35, ratio: 1.0 },
    0.3,
    (0.004, 1.6, 0.0, 0.4),
    (1_200.0, 1_200.0, 0.3),
);

const ELECTRIC_PIANO: SoundSettings = SoundSettings::plain(
    Wave::Fm { depth: 2.4, ratio: 1.0 },
    0.26,
    (0.003, 1.6, 0.1, 0.15),
    (6_000.0, 6_000.0, 0.2),
);

const ORGAN: SoundSettings = SoundSettings::plain(
    Wave::Sines { levels: [1.0, 0.7, 0.45, 0.3, 0.15] },
    0.11,
    (0.004, 0.05, 1.0, 0.02),
    (8_000.0, 8_000.0, 1.0),
);

const BELL: SoundSettings = SoundSettings::plain(
    Wave::Fm { depth: 3.0, ratio: 4.0 },
    0.22,
    (0.001, 2.2, 0.0, 0.5),
    (9_000.0, 9_000.0, 0.6),
);

const WARM_PAD: SoundSettings = SoundSettings::plain(
    Wave::TwoSaws { apart: 0.004 },
    0.2,
    (0.35, 0.5, 0.85, 0.7),
    (1_400.0, 1_400.0, 1.0),
);

const STRINGS: SoundSettings = SoundSettings::plain(
    Wave::TwoSaws { apart: 0.006 },
    0.17,
    (0.09, 0.3, 0.9, 0.3),
    (4_800.0, 4_800.0, 1.0),
);

const PLUCK: SoundSettings = SoundSettings::plain(Wave::Saw, 0.3, (0.002, 0.5, 0.0, 0.08), (500.0, 6_000.0, 0.07));

const LEAD: SoundSettings = SoundSettings::plain(
    Wave::Pulse { width: 0.5 },
    0.16,
    (0.005, 0.1, 0.85, 0.1),
    (5_000.0, 5_000.0, 1.0),
);

const BRASS: SoundSettings = SoundSettings::plain(Wave::Saw, 0.21, (0.04, 0.2, 0.85, 0.1), (4_200.0, 250.0, 0.09));

const FLUTE: SoundSettings = SoundSettings {
    vibrato_depth: 0.004,
    breath: 0.05,
    ..SoundSettings::plain(Wave::Fm { depth: 0.5, ratio: 1.0 }, 0.24, (0.05, 0.2, 0.85, 0.1), (2_600.0, 2_600.0, 0.3))
};

const fn sax(settled_cutoff_hz: f32, gain: f32, breath: f32) -> SoundSettings {
    SoundSettings {
        vibrato_depth: 0.005,
        breath,
        ..SoundSettings::plain(Wave::Pulse { width: 0.28 }, gain, (0.025, 0.2, 0.85, 0.09), (settled_cutoff_hz, 350.0, 0.04))
    }
}

const ALTO_SAX: SoundSettings = sax(3_200.0, 0.15, 0.06);
const TENOR_SAX: SoundSettings = sax(1_800.0, 0.16, 0.08);
const BARITONE_SAX: SoundSettings = sax(950.0, 0.18, 0.12);

impl Sound {
    pub const fn default_settings(self) -> Option<SoundSettings> {
        Some(match self {
            Sound::DrumKit => return None,
            Sound::Synth => SYNTH,
            Sound::Bass => BASS,
            Sound::SubBass => SUB_BASS,
            Sound::ElectricPiano => ELECTRIC_PIANO,
            Sound::Organ => ORGAN,
            Sound::Bell => BELL,
            Sound::WarmPad => WARM_PAD,
            Sound::Strings => STRINGS,
            Sound::Pluck => PLUCK,
            Sound::Lead => LEAD,
            Sound::Brass => BRASS,
            Sound::Flute => FLUTE,
            Sound::AltoSax => ALTO_SAX,
            Sound::TenorSax => TENOR_SAX,
            Sound::BaritoneSax => BARITONE_SAX,
        })
    }
}

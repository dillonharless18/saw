use crate::sound_settings_asked::SoundSetting;
use crate::{CommandError, Sound};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveKind {
    Saw,
    TwoSaws,
    Pulse,
    Fm,
    Sines,
}

impl WaveKind {
    pub const ALL: [WaveKind; 5] = [WaveKind::Saw, WaveKind::TwoSaws, WaveKind::Pulse, WaveKind::Fm, WaveKind::Sines];

    pub const fn word(self) -> &'static str {
        match self {
            WaveKind::Saw => "saw",
            WaveKind::TwoSaws => "two_saws",
            WaveKind::Pulse => "pulse",
            WaveKind::Fm => "fm",
            WaveKind::Sines => "sines",
        }
    }

    pub const fn starting(self) -> Wave {
        match self {
            WaveKind::Saw => Wave::Saw,
            WaveKind::TwoSaws => Wave::TwoSaws { apart: 0.005 },
            WaveKind::Pulse => Wave::Pulse { width: 0.5 },
            WaveKind::Fm => Wave::Fm { depth: 1.0, ratio: 1.0 },
            WaveKind::Sines => Wave::Sines { levels: [1.0, 0.5, 0.3, 0.2, 0.1] },
        }
    }

    pub(crate) fn called(word: &str) -> Option<WaveKind> {
        WaveKind::ALL.into_iter().find(|kind| kind.word() == word)
    }

    pub(crate) fn picked_from(self, defaults: &SoundSettings) -> Wave {
        if defaults.wave.kind() == self { defaults.wave } else { self.starting() }
    }
}

impl Wave {
    pub const fn kind(self) -> WaveKind {
        match self {
            Wave::Saw => WaveKind::Saw,
            Wave::TwoSaws { .. } => WaveKind::TwoSaws,
            Wave::Pulse { .. } => WaveKind::Pulse,
            Wave::Fm { .. } => WaveKind::Fm,
            Wave::Sines { .. } => WaveKind::Sines,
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bounds {
    pub(crate) lowest: f32,
    pub(crate) highest: f32,
    pub(crate) whole: bool,
}

impl Bounds {
    const fn between(lowest: f32, highest: f32) -> Bounds {
        Bounds { lowest, highest, whole: false }
    }

    const fn whole(lowest: f32, highest: f32) -> Bounds {
        Bounds { lowest, highest, whole: true }
    }

    fn holds(self, value: f32) -> bool {
        (self.lowest..=self.highest).contains(&value) && (!self.whole || value == value.round())
    }
}

const SHORTEST_S: f32 = 0.001;
const LONGEST_S: f32 = 10.0;
const A_TIME: Bounds = Bounds::between(SHORTEST_S, LONGEST_S);
const A_SHARE: Bounds = Bounds::between(0.0, 1.0);
const HEARD_HZ: Bounds = Bounds::between(20.0, 20_000.0);
const MOST_APART: f32 = 0.05;
const MOST_VIBRATO: f32 = 0.05;
const NARROWEST_PULSE: f32 = 0.01;
const DEEPEST_FM: f32 = 10.0;
const HIGHEST_FM_RATIO: f32 = 8.0;
const HARMONIC_NAMES: [&str; SINE_HARMONICS.len()] =
    ["the first harmonic", "the second harmonic", "the third harmonic", "the fourth harmonic", "the sixth harmonic"];

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OutOfBounds {
    pub(crate) setting: &'static str,
    pub(crate) value: f32,
    pub(crate) bounds: Bounds,
}

impl SoundSetting {
    pub(crate) const fn bounds(self) -> Bounds {
        match self {
            SoundSetting::Apart => Bounds::between(0.0, MOST_APART),
            SoundSetting::Width => Bounds::between(NARROWEST_PULSE, 1.0 - NARROWEST_PULSE),
            SoundSetting::FmDepth => Bounds::between(0.0, DEEPEST_FM),
            SoundSetting::FmRatio => Bounds::whole(1.0, HIGHEST_FM_RATIO),
            SoundSetting::Sine(_) | SoundSetting::Loudness | SoundSetting::Sustain | SoundSetting::SineUnder | SoundSetting::Breath => A_SHARE,
            SoundSetting::Attack | SoundSetting::Decay | SoundSetting::Release | SoundSetting::StartFades => A_TIME,
            SoundSetting::Brightness | SoundSetting::StartBrightness => HEARD_HZ,
            SoundSetting::Vibrato => Bounds::between(0.0, MOST_VIBRATO),
        }
    }
}

impl Wave {
    fn settings_with_bounds(self) -> Vec<(&'static str, f32, Bounds)> {
        match self {
            Wave::Saw => Vec::new(),
            Wave::TwoSaws { apart } => vec![("how far apart the two saws are", apart, Bounds::between(0.0, MOST_APART))],
            Wave::Pulse { width } => vec![("the pulse width", width, Bounds::between(NARROWEST_PULSE, 1.0 - NARROWEST_PULSE))],
            Wave::Fm { depth, ratio } => vec![("the FM depth", depth, Bounds::between(0.0, DEEPEST_FM)), ("the FM ratio", ratio, Bounds::whole(1.0, HIGHEST_FM_RATIO))],
            Wave::Sines { levels } => HARMONIC_NAMES.into_iter().zip(levels).map(|(name, level)| (name, level, A_SHARE)).collect(),
        }
    }
}

impl SoundSettings {
    fn settings_with_bounds(&self) -> Vec<(&'static str, f32, Bounds)> {
        let mut each = vec![
            ("the loudness", self.gain, A_SHARE),
            ("the attack", self.attack_s, A_TIME),
            ("the decay", self.decay_s, A_TIME),
            ("the sustain", self.sustain_level, A_SHARE),
            ("the release", self.release_s, A_TIME),
            ("the brightness", self.settled_cutoff_hz, HEARD_HZ),
            ("the brightness at the start of a note", self.opening_cutoff_hz, HEARD_HZ),
            ("how long the start's brightness takes to fade", self.opening_fades_s, A_TIME),
            ("the sine underneath", self.sine_under, A_SHARE),
            ("the vibrato", self.vibrato_depth, Bounds::between(0.0, MOST_VIBRATO)),
            ("the breath", self.breath, A_SHARE),
        ];
        each.extend(self.wave.settings_with_bounds());
        each
    }

    pub(crate) fn first_out_of_bounds(&self) -> Option<OutOfBounds> {
        self.settings_with_bounds()
            .into_iter()
            .find(|(_, value, bounds)| !bounds.holds(*value))
            .map(|(setting, value, bounds)| OutOfBounds { setting, value, bounds })
    }
}

impl std::fmt::Display for OutOfBounds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let OutOfBounds { setting, value, bounds } = self;
        let kind = if bounds.whole { "a whole number" } else { "a number" };
        write!(f, "{setting} is {kind} from {} to {} (got {value})", bounds.lowest, bounds.highest)
    }
}

pub(crate) fn tweak_kept(name: &str, sound: Option<Sound>, settings: Option<SoundSettings>) -> Result<Option<SoundSettings>, CommandError> {
    let defaults = sound
        .and_then(Sound::default_settings)
        .ok_or_else(|| CommandError::NoSoundSettings { name: name.to_string(), plays: sound })?;
    if let Some(out) = settings.as_ref().and_then(SoundSettings::first_out_of_bounds) {
        return Err(CommandError::BadSoundSetting { said: out.to_string() });
    }
    Ok(settings.filter(|wanted| *wanted != defaults))
}

use std::fmt;

use crate::sound_settings::{SINE_HARMONICS, SoundSettings, Wave};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveKind {
    Saw,
    TwoSaws,
    Pulse,
    Fm,
    Sines,
}

const WAVE_KINDS: [WaveKind; 5] = [WaveKind::Saw, WaveKind::TwoSaws, WaveKind::Pulse, WaveKind::Fm, WaveKind::Sines];

impl WaveKind {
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

    pub fn all() -> [WaveKind; 5] {
        WAVE_KINDS
    }

    fn called(word: &str) -> Option<WaveKind> {
        WAVE_KINDS.into_iter().find(|kind| kind.word() == word)
    }

    fn picked_from(self, defaults: &SoundSettings) -> Wave {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundSetting {
    Apart,
    Width,
    FmDepth,
    FmRatio,
    Sine(usize),
    Loudness,
    Attack,
    Decay,
    Sustain,
    Release,
    Brightness,
    StartBrightness,
    StartFades,
    SineUnder,
    Vibrato,
    Breath,
}

const SINE_WORDS: [&str; SINE_HARMONICS.len()] = ["sine_1", "sine_2", "sine_3", "sine_4", "sine_6"];

impl SoundSetting {
    pub fn all() -> Vec<SoundSetting> {
        let wave = [SoundSetting::Apart, SoundSetting::Width, SoundSetting::FmDepth, SoundSetting::FmRatio];
        let sines = (0..SINE_HARMONICS.len()).map(SoundSetting::Sine);
        let rest = [
            SoundSetting::Loudness,
            SoundSetting::Attack,
            SoundSetting::Decay,
            SoundSetting::Sustain,
            SoundSetting::Release,
            SoundSetting::Brightness,
            SoundSetting::StartBrightness,
            SoundSetting::StartFades,
            SoundSetting::SineUnder,
            SoundSetting::Vibrato,
            SoundSetting::Breath,
        ];
        wave.into_iter().chain(sines).chain(rest).collect()
    }

    pub const fn word(self) -> &'static str {
        match self {
            SoundSetting::Apart => "apart",
            SoundSetting::Width => "width",
            SoundSetting::FmDepth => "fm_depth",
            SoundSetting::FmRatio => "fm_ratio",
            SoundSetting::Sine(place) => SINE_WORDS[place],
            SoundSetting::Loudness => "loudness",
            SoundSetting::Attack => "attack",
            SoundSetting::Decay => "decay",
            SoundSetting::Sustain => "sustain",
            SoundSetting::Release => "release",
            SoundSetting::Brightness => "brightness",
            SoundSetting::StartBrightness => "start_brightness",
            SoundSetting::StartFades => "start_fades",
            SoundSetting::SineUnder => "sine_under",
            SoundSetting::Vibrato => "vibrato",
            SoundSetting::Breath => "breath",
        }
    }

    fn called(word: &str) -> Option<SoundSetting> {
        SoundSetting::all().into_iter().find(|setting| setting.word() == word)
    }

    pub const fn of_wave(self) -> Option<WaveKind> {
        match self {
            SoundSetting::Apart => Some(WaveKind::TwoSaws),
            SoundSetting::Width => Some(WaveKind::Pulse),
            SoundSetting::FmDepth | SoundSetting::FmRatio => Some(WaveKind::Fm),
            SoundSetting::Sine(_) => Some(WaveKind::Sines),
            _ => None,
        }
    }

    pub fn read(self, settings: &SoundSettings) -> Option<f32> {
        Some(match (self, settings.wave) {
            (SoundSetting::Apart, Wave::TwoSaws { apart }) => apart,
            (SoundSetting::Width, Wave::Pulse { width }) => width,
            (SoundSetting::FmDepth, Wave::Fm { depth, .. }) => depth,
            (SoundSetting::FmRatio, Wave::Fm { ratio, .. }) => ratio,
            (SoundSetting::Sine(place), Wave::Sines { levels }) => levels[place],
            (SoundSetting::Loudness, _) => settings.gain,
            (SoundSetting::Attack, _) => settings.attack_s,
            (SoundSetting::Decay, _) => settings.decay_s,
            (SoundSetting::Sustain, _) => settings.sustain_level,
            (SoundSetting::Release, _) => settings.release_s,
            (SoundSetting::Brightness, _) => settings.settled_cutoff_hz,
            (SoundSetting::StartBrightness, _) => settings.opening_cutoff_hz,
            (SoundSetting::StartFades, _) => settings.opening_fades_s,
            (SoundSetting::SineUnder, _) => settings.sine_under,
            (SoundSetting::Vibrato, _) => settings.vibrato_depth,
            (SoundSetting::Breath, _) => settings.breath,
            _ => return None,
        })
    }

    pub fn written(self, settings: SoundSettings, value: f32) -> Option<SoundSettings> {
        let wave = match (self, settings.wave) {
            (SoundSetting::Apart, Wave::TwoSaws { .. }) => Wave::TwoSaws { apart: value },
            (SoundSetting::Width, Wave::Pulse { .. }) => Wave::Pulse { width: value },
            (SoundSetting::FmDepth, Wave::Fm { ratio, .. }) => Wave::Fm { depth: value, ratio },
            (SoundSetting::FmRatio, Wave::Fm { depth, .. }) => Wave::Fm { depth, ratio: value },
            (SoundSetting::Sine(place), Wave::Sines { mut levels }) => {
                levels[place] = value;
                Wave::Sines { levels }
            }
            (setting, _) if setting.of_wave().is_some() => return None,
            (_, wave) => wave,
        };
        let mut written = SoundSettings { wave, ..settings };
        match self {
            SoundSetting::Loudness => written.gain = value,
            SoundSetting::Attack => written.attack_s = value,
            SoundSetting::Decay => written.decay_s = value,
            SoundSetting::Sustain => written.sustain_level = value,
            SoundSetting::Release => written.release_s = value,
            SoundSetting::Brightness => written.settled_cutoff_hz = value,
            SoundSetting::StartBrightness => written.opening_cutoff_hz = value,
            SoundSetting::StartFades => written.opening_fades_s = value,
            SoundSetting::SineUnder => written.sine_under = value,
            SoundSetting::Vibrato => written.vibrato_depth = value,
            SoundSetting::Breath => written.breath = value,
            _ => {}
        }
        Some(written)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SoundSettingAsked {
    AllBack,
    WaveTo(WaveKind),
    WaveBack,
    Set(SoundSetting, f32),
    Back(SoundSetting),
}

#[derive(Debug, Clone, PartialEq)]
pub enum SoundSettingsRefusal {
    NothingAsked,
    UnknownSetting { word: String },
    NoValue { setting: String },
    NotANumber { setting: &'static str, said: String },
    UnknownWave { said: String },
    NotOfThisWave { setting: SoundSetting, wave: WaveKind },
}

const BACK: &str = "default";
const WAVE: &str = "wave";

fn words_in_order(words: impl IntoIterator<Item = &'static str>) -> String {
    words.into_iter().collect::<Vec<_>>().join(", ")
}

fn setting_words() -> String {
    words_in_order(std::iter::once(WAVE).chain(SoundSetting::all().into_iter().map(SoundSetting::word)))
}

fn wave_words() -> String {
    words_in_order(WaveKind::all().into_iter().map(WaveKind::word))
}

impl fmt::Display for SoundSettingsRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SoundSettingsRefusal::NothingAsked => write!(f, "sound_settings asks for no setting. Give settings and values, such as \"breath 0.3, vibrato 0.01\", or \"{BACK}\""),
            SoundSettingsRefusal::UnknownSetting { word } => write!(f, "there is no sound setting \"{word}\". The settings are {}", setting_words()),
            SoundSettingsRefusal::NoValue { setting } => write!(f, "{setting} has no value: give a number, or \"{BACK}\""),
            SoundSettingsRefusal::NotANumber { setting, said } => write!(f, "{setting} takes a number, or \"{BACK}\" (got \"{said}\")"),
            SoundSettingsRefusal::UnknownWave { said } => write!(f, "there is no wave \"{said}\". The waves are {}, or \"{BACK}\"", wave_words()),
            SoundSettingsRefusal::NotOfThisWave { setting, wave } => write!(
                f,
                "{} is a setting of the {} wave, and the sound's wave is {}: give \"wave {}\" before it",
                setting.word(),
                setting.of_wave().map_or("", WaveKind::word),
                wave.word(),
                setting.of_wave().map_or("", WaveKind::word),
            ),
        }
    }
}

fn one_asked(piece: &str) -> Result<SoundSettingAsked, SoundSettingsRefusal> {
    let (word, value) = piece.split_once(|c: char| c.is_whitespace() || c == '=' || c == ':').map_or((piece, ""), |(word, value)| (word, value.trim()));
    let word = word.trim().to_lowercase();
    if word == BACK && value.is_empty() {
        return Ok(SoundSettingAsked::AllBack);
    }
    if value.is_empty() {
        return Err(SoundSettingsRefusal::NoValue { setting: word });
    }
    let back = value.eq_ignore_ascii_case(BACK);
    if word == WAVE {
        return match WaveKind::called(&value.to_lowercase()) {
            _ if back => Ok(SoundSettingAsked::WaveBack),
            Some(kind) => Ok(SoundSettingAsked::WaveTo(kind)),
            None => Err(SoundSettingsRefusal::UnknownWave { said: value.to_string() }),
        };
    }
    let setting = SoundSetting::called(&word).ok_or(SoundSettingsRefusal::UnknownSetting { word })?;
    if back {
        return Ok(SoundSettingAsked::Back(setting));
    }
    value
        .parse::<f32>()
        .ok()
        .filter(|number| number.is_finite())
        .map(|number| SoundSettingAsked::Set(setting, number))
        .ok_or_else(|| SoundSettingsRefusal::NotANumber { setting: setting.word(), said: value.to_string() })
}

pub fn sound_settings_asked(said: &str) -> Result<Vec<SoundSettingAsked>, SoundSettingsRefusal> {
    let asked: Vec<SoundSettingAsked> = said
        .split([',', ';', '\n'])
        .map(str::trim)
        .filter(|piece| !piece.is_empty())
        .map(one_asked)
        .collect::<Result<_, _>>()?;
    if asked.is_empty() { Err(SoundSettingsRefusal::NothingAsked) } else { Ok(asked) }
}

fn defaults_alike(settings: &SoundSettings, defaults: &SoundSettings) -> SoundSettings {
    SoundSettings { wave: settings.wave.kind().picked_from(defaults), ..*defaults }
}

fn one_applied(settings: SoundSettings, asked: SoundSettingAsked, defaults: &SoundSettings) -> Result<SoundSettings, SoundSettingsRefusal> {
    let set = |setting: SoundSetting, value: f32| {
        setting.written(settings, value).ok_or(SoundSettingsRefusal::NotOfThisWave { setting, wave: settings.wave.kind() })
    };
    match asked {
        SoundSettingAsked::AllBack => Ok(*defaults),
        SoundSettingAsked::WaveTo(kind) if settings.wave.kind() == kind => Ok(settings),
        SoundSettingAsked::WaveTo(kind) => Ok(SoundSettings { wave: kind.picked_from(defaults), ..settings }),
        SoundSettingAsked::WaveBack => Ok(SoundSettings { wave: defaults.wave, ..settings }),
        SoundSettingAsked::Set(setting, value) => set(setting, value),
        SoundSettingAsked::Back(setting) => match setting.read(&defaults_alike(&settings, defaults)) {
            Some(value) => set(setting, value),
            None => Err(SoundSettingsRefusal::NotOfThisWave { setting, wave: settings.wave.kind() }),
        },
    }
}

pub fn sound_settings_applied(asked: &[SoundSettingAsked], now: SoundSettings, defaults: &SoundSettings) -> Result<SoundSettings, SoundSettingsRefusal> {
    asked.iter().try_fold(now, |settings, one| one_applied(settings, *one, defaults))
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoundSettingDiffers {
    pub word: &'static str,
    pub was: Option<String>,
    pub is: String,
}

fn number_in_words(value: f32) -> String {
    value.to_string()
}

pub fn sound_settings_differing(from: &SoundSettings, to: &SoundSettings) -> Vec<SoundSettingDiffers> {
    let wave = (from.wave.kind() != to.wave.kind()).then(|| SoundSettingDiffers {
        word: WAVE,
        was: Some(from.wave.kind().word().to_string()),
        is: to.wave.kind().word().to_string(),
    });
    let settings = SoundSetting::all().into_iter().filter_map(|setting| {
        let is = setting.read(to)?;
        let was = setting.read(from);
        (was != Some(is)).then(|| SoundSettingDiffers { word: setting.word(), was: was.map(number_in_words), is: number_in_words(is) })
    });
    wave.into_iter().chain(settings).collect()
}

impl SoundSettingDiffers {
    pub fn as_a_change(&self) -> String {
        match &self.was {
            Some(was) => format!("{} {was} → {}", self.word, self.is),
            None => format!("{} {}", self.word, self.is),
        }
    }

    pub fn beside(&self, whose: &str) -> String {
        match &self.was {
            Some(was) => format!("{} {} ({whose} {was})", self.word, self.is),
            None => format!("{} {}", self.word, self.is),
        }
    }
}

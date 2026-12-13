use std::fmt;

use crate::sound_settings::{Bounds, SINE_HARMONICS, SoundSettings, Wave, WaveKind};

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
    pub const ALL: [SoundSetting; 20] = [
        SoundSetting::Apart,
        SoundSetting::Width,
        SoundSetting::FmDepth,
        SoundSetting::FmRatio,
        SoundSetting::Sine(0),
        SoundSetting::Sine(1),
        SoundSetting::Sine(2),
        SoundSetting::Sine(3),
        SoundSetting::Sine(4),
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
        SoundSetting::ALL.into_iter().find(|setting| setting.word() == word)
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
    NotANumber { setting: String, said: String },
    UnknownWave { said: String },
    NotOfThisWave { setting: SoundSetting, wave: WaveKind },
}

const BACK: &str = "default";
const WAVE: &str = "wave";

fn words_in_order(words: impl IntoIterator<Item = &'static str>) -> String {
    words.into_iter().collect::<Vec<_>>().join(", ")
}

fn setting_words() -> String {
    words_in_order(std::iter::once(WAVE).chain(SoundSetting::ALL.into_iter().map(SoundSetting::word)))
}

fn wave_words() -> String {
    words_in_order(WaveKind::ALL.into_iter().map(WaveKind::word))
}

impl fmt::Display for SoundSettingsRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SoundSettingsRefusal::NothingAsked => write!(f, "sound_settings asks for no setting. Give settings and values, such as \"breath 0.3, vibrato 0.01\", or \"{BACK}\""),
            SoundSettingsRefusal::UnknownSetting { word } => write!(f, "there is no sound setting \"{word}\". The settings are {}", setting_words()),
            SoundSettingsRefusal::NoValue { setting } => write!(f, "{setting} has no value: give a number, or \"{BACK}\""),
            SoundSettingsRefusal::NotANumber { setting, said } => write!(f, "{setting} takes a number, or \"{BACK}\" (got \"{said}\")"),
            SoundSettingsRefusal::UnknownWave { said } => write!(f, "there is no wave \"{said}\". The waves are {}, or \"{BACK}\"", wave_words()),
            SoundSettingsRefusal::NotOfThisWave { setting, wave } => {
                let its_wave = setting.of_wave().map_or("", WaveKind::word);
                write!(f, "{} is a setting of the {its_wave} wave, and the sound's wave is {}: give \"wave {its_wave}\" before it", setting.word(), wave.word())
            }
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
        .ok_or_else(|| SoundSettingsRefusal::NotANumber { setting: setting.word().to_string(), said: value.to_string() })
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

pub fn sound_settings_differing(from: &SoundSettings, to: &SoundSettings) -> Vec<SoundSettingDiffers> {
    let wave = (from.wave.kind() != to.wave.kind()).then(|| SoundSettingDiffers {
        word: WAVE,
        was: Some(from.wave.kind().word().to_string()),
        is: to.wave.kind().word().to_string(),
    });
    let settings = SoundSetting::ALL.into_iter().filter_map(|setting| {
        let is = setting.read(to)?;
        let was = setting.read(from);
        (was != Some(is)).then(|| SoundSettingDiffers { word: setting.word(), was: was.map(|was| was.to_string()), is: is.to_string() })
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

const fn unit(setting: SoundSetting) -> &'static str {
    match setting {
        SoundSetting::Attack | SoundSetting::Decay | SoundSetting::Release | SoundSetting::StartFades => " seconds",
        SoundSetting::Brightness | SoundSetting::StartBrightness => " Hz",
        _ => "",
    }
}

fn range_in_words(setting: SoundSetting) -> String {
    let Bounds { lowest, highest, whole } = setting.bounds();
    let wave = setting.of_wave().map_or_else(String::new, |kind| format!(" ({})", kind.word()));
    let kind = if whole { "a whole number " } else { "" };
    format!("{}{wave} {kind}{lowest} to {highest}{}", setting.word(), unit(setting))
}

pub fn sound_setting_ranges_in_words() -> String {
    let (of_a_wave, of_every_sound): (Vec<SoundSetting>, Vec<SoundSetting>) = SoundSetting::ALL.into_iter().partition(|setting| setting.of_wave().is_some());
    let listed = |settings: Vec<SoundSetting>| settings.into_iter().map(range_in_words).collect::<Vec<_>>().join(", ");
    format!(
        "{}. {WAVE} is one of {}, given before its own settings: {}.",
        listed(of_every_sound),
        wave_words(),
        listed(of_a_wave)
    )
}

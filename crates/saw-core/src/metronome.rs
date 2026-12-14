use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::Project;
use crate::mix::{level_of_the_master, set_reporting_change};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metronome {
    On,
    Off,
}

impl Metronome {
    pub fn on_if(on: bool) -> Self {
        if on { Metronome::On } else { Metronome::Off }
    }

    pub fn is_on(self) -> bool {
        self == Metronome::On
    }
}

impl Project {
    pub fn metronome(&self) -> Metronome {
        self.metronome
    }

    pub fn set_metronome(&mut self, metronome: Metronome) -> bool {
        set_reporting_change(&mut self.metronome, metronome)
    }
}

pub const CLICK_VOLUMES: RangeInclusive<u8> = 0..=100;
pub const CLICK_SEMITONES: RangeInclusive<i8> = -12..=12;
pub const CLICK_LENGTHS_MS: RangeInclusive<u8> = 10..=100;
const SEMITONES_AN_OCTAVE: f32 = 12.0;
const MS_A_SECOND: f32 = 1_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", try_from = "ClickSoundAsked")]
pub struct ClickSound {
    volume: u8,
    semitones: i8,
    length_ms: u8,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClickSoundAsked {
    volume: u8,
    semitones: i8,
    length_ms: u8,
}

impl TryFrom<ClickSoundAsked> for ClickSound {
    type Error = String;

    fn try_from(asked: ClickSoundAsked) -> Result<Self, Self::Error> {
        ClickSound::new(asked.volume, asked.semitones, asked.length_ms).ok_or_else(|| ClickSound::needs().to_string())
    }
}

impl ClickSound {
    pub const AS_BUILT: ClickSound = ClickSound { volume: 100, semitones: 0, length_ms: 30 };

    pub fn new(volume: u8, semitones: i8, length_ms: u8) -> Option<ClickSound> {
        let within = CLICK_VOLUMES.contains(&volume) && CLICK_SEMITONES.contains(&semitones) && CLICK_LENGTHS_MS.contains(&length_ms);
        within.then_some(ClickSound { volume, semitones, length_ms })
    }

    pub fn needs() -> &'static str {
        "The click's volume is a whole number from 0 to 100, its pitch a whole number of semitones from -12 to 12, and its length a whole number of milliseconds from 10 to 100."
    }

    pub fn volume(self) -> u8 {
        self.volume
    }

    pub fn semitones(self) -> i8 {
        self.semitones
    }

    pub fn length_ms(self) -> u8 {
        self.length_ms
    }

    pub fn level(self) -> f32 {
        level_of_the_master(f32::from(self.volume))
    }

    pub fn pitch_ratio(self) -> f32 {
        2.0_f32.powf(f32::from(self.semitones) / SEMITONES_AN_OCTAVE)
    }

    pub fn seconds(self) -> f32 {
        f32::from(self.length_ms) / MS_A_SECOND
    }

    pub fn unless_as_built_in_words(self) -> String {
        if self == ClickSound::AS_BUILT {
            return String::new();
        }
        format!(
            "The metronome's click is set to volume {}%, pitch {} semitones, length {} ms (as built: 100%, 0 semitones, 30 ms).\n",
            self.volume,
            signed(self.semitones),
            self.length_ms
        )
    }
}

impl Default for ClickSound {
    fn default() -> Self {
        ClickSound::AS_BUILT
    }
}

fn signed(semitones: i8) -> String {
    if semitones > 0 { format!("+{semitones}") } else { semitones.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_built_is_full_volume_at_its_own_pitch_for_30_ms() {
        let sound = ClickSound::AS_BUILT;
        assert_eq!((sound.volume(), sound.semitones(), sound.length_ms()), (100, 0, 30));
        assert_eq!((sound.level(), sound.pitch_ratio(), sound.seconds()), (1.0, 1.0, 0.03));
        assert_eq!(ClickSound::default(), ClickSound::AS_BUILT);
    }

    #[test]
    fn a_sound_is_made_only_within_its_ranges() {
        assert!(ClickSound::new(0, -12, 10).is_some());
        assert!(ClickSound::new(100, 12, 100).is_some());
        assert_eq!(ClickSound::new(101, 0, 30), None);
        assert_eq!(ClickSound::new(100, -13, 30), None);
        assert_eq!(ClickSound::new(100, 13, 30), None);
        assert_eq!(ClickSound::new(100, 0, 9), None);
        assert_eq!(ClickSound::new(100, 0, 101), None);
    }

    #[test]
    fn an_octave_down_halves_the_pitch_and_up_doubles_it() {
        assert!((ClickSound::new(100, -12, 30).unwrap().pitch_ratio() - 0.5).abs() < 1e-6);
        assert!((ClickSound::new(100, 12, 30).unwrap().pitch_ratio() - 2.0).abs() < 1e-6);
    }

    #[test]
    fn the_volume_follows_the_master_faders_curve_down_to_silence() {
        assert_eq!(ClickSound::new(50, 0, 30).unwrap().level(), level_of_the_master(50.0));
        assert_eq!(ClickSound::new(0, 0, 30).unwrap().level(), 0.0);
    }

    #[test]
    fn it_is_kept_as_json_and_a_value_out_of_range_is_refused() {
        let sound = ClickSound::new(40, -3, 60).unwrap();
        let kept = serde_json::to_value(sound).unwrap();
        assert_eq!(kept, serde_json::json!({ "volume": 40, "semitones": -3, "lengthMs": 60 }));
        assert_eq!(serde_json::from_value::<ClickSound>(kept).unwrap(), sound);
        assert!(serde_json::from_value::<ClickSound>(serde_json::json!({ "volume": 40, "semitones": -3, "lengthMs": 5 })).is_err());
    }

    #[test]
    fn claude_is_told_the_click_only_once_it_is_changed() {
        assert_eq!(ClickSound::AS_BUILT.unless_as_built_in_words(), "");
        assert_eq!(
            ClickSound::new(40, 3, 60).unwrap().unless_as_built_in_words(),
            "The metronome's click is set to volume 40%, pitch +3 semitones, length 60 ms (as built: 100%, 0 semitones, 30 ms).\n"
        );
        assert!(ClickSound::new(100, -2, 30).unwrap().unless_as_built_in_words().contains("pitch -2 semitones"));
    }
}

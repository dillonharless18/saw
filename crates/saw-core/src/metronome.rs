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

const SEMITONES_AN_OCTAVE: f32 = 12.0;
const MS_A_SECOND: f32 = 1_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClickSound {
    volume: u8,
    semitones: i8,
    length_ms: u8,
}

impl ClickSound {
    pub const AS_BUILT: ClickSound = ClickSound { volume: 100, semitones: 0, length_ms: 30 };

    pub fn level(self) -> f32 {
        level_of_the_master(f32::from(self.volume))
    }

    pub fn pitch_ratio(self) -> f32 {
        2.0_f32.powf(f32::from(self.semitones) / SEMITONES_AN_OCTAVE)
    }

    pub fn seconds(self) -> f32 {
        f32::from(self.length_ms) / MS_A_SECOND
    }
}

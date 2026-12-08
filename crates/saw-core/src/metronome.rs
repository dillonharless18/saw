use crate::Project;
use crate::mix::set_reporting_change;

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

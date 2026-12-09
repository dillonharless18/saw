use crate::Project;
use crate::mix::set_reporting_change;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountIn {
    On,
    Off,
}

impl CountIn {
    pub fn on_if(on: bool) -> Self {
        if on { CountIn::On } else { CountIn::Off }
    }

    pub fn is_on(self) -> bool {
        self == CountIn::On
    }
}

impl Project {
    pub fn count_in(&self) -> CountIn {
        self.count_in
    }

    pub fn set_count_in(&mut self, count_in: CountIn) -> bool {
        set_reporting_change(&mut self.count_in, count_in)
    }
}

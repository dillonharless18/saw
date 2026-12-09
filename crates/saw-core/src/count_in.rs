use crate::Project;
use crate::mix::set_reporting_change;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountInSwitch {
    On,
    Off,
}

impl CountInSwitch {
    pub fn on_if(on: bool) -> Self {
        if on { CountInSwitch::On } else { CountInSwitch::Off }
    }

    pub fn is_on(self) -> bool {
        self == CountInSwitch::On
    }
}

impl Project {
    pub fn count_in(&self) -> CountInSwitch {
        self.count_in
    }

    pub fn set_count_in(&mut self, count_in: CountInSwitch) -> bool {
        set_reporting_change(&mut self.count_in, count_in)
    }
}

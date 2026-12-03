use crate::Project;
use crate::mix::set_reporting_change;

impl Project {
    pub fn key_snap(&self) -> bool {
        self.key_snap
    }

    pub fn set_key_snap(&mut self, on: bool) -> bool {
        set_reporting_change(&mut self.key_snap, on)
    }
}

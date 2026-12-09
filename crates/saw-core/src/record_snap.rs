use crate::Project;
use crate::mix::set_reporting_change;

impl Project {
    pub fn record_snap(&self) -> bool {
        self.record_snap
    }

    pub fn set_record_snap(&mut self, on: bool) -> bool {
        set_reporting_change(&mut self.record_snap, on)
    }

    pub(crate) fn snap_step(&self, step_sent: Option<u64>) -> Option<u64> {
        step_sent.filter(|step| self.record_snap && *step > 0)
    }
}

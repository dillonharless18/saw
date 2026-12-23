use std::time::{Duration, Instant};

pub const QUIET_CLOSES_A_STEP: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    Began,
    Grabbed(u32),
    Changed,
    Ended,
    Replaced,
    Relisted,
}

#[derive(Debug, Default)]
pub struct Steps {
    last_change: Option<Instant>,
}

impl Steps {
    pub fn heard(&mut self, edit: Edit, at: Instant) -> bool {
        match edit {
            Edit::Began | Edit::Changed => {
                self.last_change = Some(at);
                false
            }
            Edit::Ended => self.settled(),
            Edit::Replaced => {
                self.last_change = None;
                true
            }
            Edit::Relisted | Edit::Grabbed(_) => false,
        }
    }

    pub fn quiet_by(&mut self, now: Instant) -> bool {
        match self.last_change {
            Some(last) if now.saturating_duration_since(last) >= QUIET_CLOSES_A_STEP => self.settled(),
            _ => false,
        }
    }

    pub fn is_open(&self) -> bool {
        self.last_change.is_some()
    }

    pub fn settled(&mut self) -> bool {
        self.last_change.take().is_some()
    }
}

pub const MOST_SENT: u8 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReverbSend {
    percent: u8,
}

impl ReverbSend {
    pub const NONE: ReverbSend = ReverbSend { percent: 0 };

    pub fn of(percent: u8) -> Option<ReverbSend> {
        (percent <= MOST_SENT).then_some(ReverbSend { percent })
    }

    pub const fn percent(self) -> u8 {
        self.percent
    }
}

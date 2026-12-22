use std::time::{Duration, Instant};

pub const HOLDING_CHECKED_AFTER: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holding {
    Watching { given: Vec<u8>, due: Instant, given_again: bool },
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoldingAct {
    GiveAgain(Vec<u8>),
    TellUnheld,
}

fn holds(given: &[u8], now: &[u8]) -> bool {
    given.len() == now.len()
}

impl Holding {
    pub fn given(state: &[u8], at: Instant) -> Holding {
        match state.is_empty() {
            true => Holding::Done,
            false => Holding::Watching { given: state.to_vec(), due: at + HOLDING_CHECKED_AFTER, given_again: false },
        }
    }

    pub fn due(&self, now: Instant) -> bool {
        matches!(self, Holding::Watching { due, .. } if now >= *due)
    }

    pub fn checked(self, now_held: &[u8], now: Instant) -> (Holding, Option<HoldingAct>) {
        match self {
            Holding::Watching { given, .. } if holds(&given, now_held) => (Holding::Done, None),
            Holding::Watching { given, given_again: false, .. } => {
                let act = HoldingAct::GiveAgain(given.clone());
                (Holding::Watching { given, due: now + HOLDING_CHECKED_AFTER, given_again: true }, Some(act))
            }
            Holding::Watching { given_again: true, .. } => (Holding::Done, Some(HoldingAct::TellUnheld)),
            Holding::Done => (Holding::Done, None),
        }
    }
}

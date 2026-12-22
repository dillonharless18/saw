use std::time::{Duration, Instant};

pub const HOLDING_CHECKED_AFTER: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holding {
    Watching { given: Vec<u8>, read_back: usize, due: Instant, given_again: bool },
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoldingAct {
    GiveAgain(Vec<u8>),
    TellNotHeld,
}

fn held(given: &[u8], read_back: usize, now: &[u8]) -> bool {
    now.len() == given.len() || now.len() == read_back
}

impl Holding {
    pub fn given(state: &[u8], read_back: &[u8], at: Instant) -> Holding {
        if state.is_empty() {
            return Holding::Done;
        }
        Holding::Watching { given: state.to_vec(), read_back: read_back.len(), due: at + HOLDING_CHECKED_AFTER, given_again: false }
    }

    pub fn due(&self, now: Instant) -> bool {
        matches!(self, Holding::Watching { due, .. } if now >= *due)
    }

    pub fn checked(self, now_held: &[u8], now: Instant) -> (Holding, Option<HoldingAct>) {
        match self {
            Holding::Watching { given, read_back, .. } if held(&given, read_back, now_held) => (Holding::Done, None),
            Holding::Watching { given, read_back, given_again: false, .. } => {
                let act = HoldingAct::GiveAgain(given.clone());
                (Holding::Watching { given, read_back, due: now + HOLDING_CHECKED_AFTER, given_again: true }, Some(act))
            }
            Holding::Watching { given_again: true, .. } => (Holding::Done, Some(HoldingAct::TellNotHeld)),
            Holding::Done => (Holding::Done, None),
        }
    }
}

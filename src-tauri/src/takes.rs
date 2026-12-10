use saw_core::TrackId;
use saw_engine::PlayNumber;

use crate::humming::Hum;

#[derive(Default)]
pub(crate) struct Takes {
    current: Option<PlayNumber>,
    set_aside: Vec<SetAside>,
}

struct SetAside {
    take: PlayNumber,
    track: TrackId,
    hum: Option<Box<Hum>>,
}

pub(crate) enum TakeEnded {
    Current,
    SetAside { track: TrackId, hum: Option<Box<Hum>> },
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PassJoins {
    Current,
    Onto(TrackId),
    Nowhere,
}

impl Takes {
    pub(crate) fn current(&self) -> Option<PlayNumber> {
        self.current
    }

    pub(crate) fn began(&mut self, take: PlayNumber) {
        self.current = Some(take);
    }

    pub(crate) fn set_aside(&mut self, track: TrackId, hum: Option<Hum>) {
        if let Some(take) = self.current.take() {
            self.set_aside.push(SetAside { take, track, hum: hum.map(Box::new) });
        }
    }

    pub(crate) fn ended(&mut self, take: PlayNumber) -> TakeEnded {
        self.set_aside.retain(|older| older.take >= take);
        if self.current == Some(take) {
            self.current = None;
            return TakeEnded::Current;
        }
        match self.set_aside.iter().position(|aside| aside.take == take) {
            Some(index) => {
                let SetAside { track, hum, .. } = self.set_aside.remove(index);
                TakeEnded::SetAside { track, hum }
            }
            None => TakeEnded::Unknown,
        }
    }

    pub(crate) fn pass_joins(&self, take: PlayNumber) -> PassJoins {
        if self.current == Some(take) {
            return PassJoins::Current;
        }
        match self.set_aside.iter().find(|aside| aside.take == take) {
            Some(SetAside { track, hum: None, .. }) => PassJoins::Onto(*track),
            Some(SetAside { hum: Some(_), .. }) | None => PassJoins::Nowhere,
        }
    }
}

use crate::{CommandError, Project};

pub const REVERB_AT_REST: u8 = 50;
pub const MOST_REVERB: u8 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReverbPart {
    Size,
    Mix,
}

impl ReverbPart {
    pub(crate) fn in_words(self) -> &'static str {
        match self {
            ReverbPart::Size => "size",
            ReverbPart::Mix => "mix",
        }
    }

    pub(crate) fn its_range_in_words(self) -> &'static str {
        match self {
            ReverbPart::Size => "0 (a small room) to 100 (a large hall)",
            ReverbPart::Mix => "0 (none of it heard) to 100 (as loud as it goes)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReverbRoom {
    size: u8,
    mix: u8,
}

impl ReverbRoom {
    pub(crate) const AT_REST: ReverbRoom = ReverbRoom { size: REVERB_AT_REST, mix: REVERB_AT_REST };

    pub(crate) fn of(size: u8, mix: u8) -> Option<ReverbRoom> {
        (size <= MOST_REVERB && mix <= MOST_REVERB).then_some(ReverbRoom { size, mix })
    }

    pub(crate) fn part(self, part: ReverbPart) -> u8 {
        match part {
            ReverbPart::Size => self.size,
            ReverbPart::Mix => self.mix,
        }
    }

    pub(crate) fn with(self, part: ReverbPart, percent: u8) -> Option<ReverbRoom> {
        match part {
            ReverbPart::Size => ReverbRoom::of(percent, self.mix),
            ReverbPart::Mix => ReverbRoom::of(self.size, percent),
        }
    }
}

impl Project {
    pub fn reverb(&self, part: ReverbPart) -> u8 {
        self.reverb_room.part(part)
    }

    pub(crate) fn replace_reverb(&mut self, part: ReverbPart, percent: u8) -> Result<u8, CommandError> {
        let room = self.reverb_room.with(part, percent).ok_or(CommandError::BadReverb { part })?;
        let was = self.reverb(part);
        self.reverb_room = room;
        Ok(was)
    }
}

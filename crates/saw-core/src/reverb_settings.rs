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
pub(crate) struct ReverbSettings {
    size: u8,
    mix: u8,
}

impl ReverbSettings {
    pub(crate) const AT_REST: ReverbSettings = ReverbSettings { size: REVERB_AT_REST, mix: REVERB_AT_REST };

    pub(crate) fn of(size: u8, mix: u8) -> Option<ReverbSettings> {
        (size <= MOST_REVERB && mix <= MOST_REVERB).then_some(ReverbSettings { size, mix })
    }

    pub(crate) fn part(self, part: ReverbPart) -> u8 {
        match part {
            ReverbPart::Size => self.size,
            ReverbPart::Mix => self.mix,
        }
    }

    pub(crate) fn with(self, part: ReverbPart, percent: u8) -> Option<ReverbSettings> {
        match part {
            ReverbPart::Size => ReverbSettings::of(percent, self.mix),
            ReverbPart::Mix => ReverbSettings::of(self.size, percent),
        }
    }
}

impl Project {
    pub fn reverb(&self, part: ReverbPart) -> u8 {
        self.reverb_settings.part(part)
    }

    pub(crate) fn replace_reverb(&mut self, part: ReverbPart, percent: u8) -> Result<u8, CommandError> {
        let settings = self.reverb_settings.with(part, percent).ok_or(CommandError::BadReverb { part })?;
        let was = self.reverb(part);
        self.reverb_settings = settings;
        Ok(was)
    }
}

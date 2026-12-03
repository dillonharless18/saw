#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cycling {
    On,
    Off,
}

impl Cycling {
    pub fn on_if(on: bool) -> Self {
        if on { Cycling::On } else { Cycling::Off }
    }

    pub fn is_on(self) -> bool {
        self == Cycling::On
    }

    pub(crate) fn in_words(self) -> &'static str {
        match self {
            Cycling::On => "on",
            Cycling::Off => "off",
        }
    }
}

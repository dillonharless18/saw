use std::fmt;

pub const MAX_LYRIC_BYTES: usize = 31;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Lyric {
    len: u8,
    bytes: [u8; MAX_LYRIC_BYTES],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LyricRefused {
    TooLong { bytes: usize },
    ControlCharacter,
}

impl fmt::Display for LyricRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LyricRefused::TooLong { bytes } => {
                write!(f, "a lyric on one note is at most {MAX_LYRIC_BYTES} bytes of text, and this is {bytes}")
            }
            LyricRefused::ControlCharacter => write!(f, "a lyric is one line of text, with no tabs or line breaks"),
        }
    }
}

impl std::error::Error for LyricRefused {}

impl Lyric {
    pub const NONE: Lyric = Lyric { len: 0, bytes: [0; MAX_LYRIC_BYTES] };

    pub fn new(text: &str) -> Result<Lyric, LyricRefused> {
        let text = text.trim();
        if text.chars().any(char::is_control) {
            return Err(LyricRefused::ControlCharacter);
        }
        let len = text.len();
        if len > MAX_LYRIC_BYTES {
            return Err(LyricRefused::TooLong { bytes: len });
        }
        let mut bytes = [0; MAX_LYRIC_BYTES];
        bytes[..len].copy_from_slice(text.as_bytes());
        Ok(Lyric { len: len as u8, bytes })
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..usize::from(self.len)]).expect("made only from text")
    }

    pub fn is_none(&self) -> bool {
        self.len == 0
    }

    pub fn is_sung(&self) -> bool {
        !self.is_none()
    }
}

impl fmt::Debug for Lyric {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Lyric({:?})", self.as_str())
    }
}

impl fmt::Display for Lyric {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lyric_is_its_text_trimmed() {
        assert_eq!(Lyric::new("  twin- ").unwrap().as_str(), "twin-");
    }

    #[test]
    fn blank_text_is_no_lyric() {
        assert_eq!(Lyric::new(" ").unwrap(), Lyric::NONE);
        assert!(Lyric::NONE.is_none());
    }

    #[test]
    fn a_whole_word_or_several_syllables_fit_on_one_note() {
        assert_eq!(Lyric::new("twinkle little").unwrap().as_str(), "twinkle little");
        assert_eq!(Lyric::new("きらきら").unwrap().as_str(), "きらきら");
    }

    #[test]
    fn text_past_the_cap_is_refused_not_cut() {
        let at_the_cap = "a".repeat(MAX_LYRIC_BYTES);
        assert_eq!(Lyric::new(&at_the_cap).unwrap().as_str(), at_the_cap);
        assert_eq!(Lyric::new(&format!("{at_the_cap}a")), Err(LyricRefused::TooLong { bytes: MAX_LYRIC_BYTES + 1 }));
        assert_eq!(Lyric::new(&"き".repeat(11)), Err(LyricRefused::TooLong { bytes: 33 }));
    }

    #[test]
    fn a_line_break_or_tab_inside_is_refused() {
        assert_eq!(Lyric::new("a\nb"), Err(LyricRefused::ControlCharacter));
        assert_eq!(Lyric::new("a\tb"), Err(LyricRefused::ControlCharacter));
    }
}

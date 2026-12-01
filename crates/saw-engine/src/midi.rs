use saw_core::MIDI_MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEvent {
    Down { pitch: u8, velocity: u8 },
    Up { pitch: u8 },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MidiReader(Reading);

impl MidiReader {
    pub fn read(self, bytes: &[u8]) -> (MidiReader, Vec<KeyEvent>) {
        let mut keys = Vec::new();
        let reading = bytes.iter().fold(self.0, |reading, &byte| {
            let (next, key) = reading.after(byte);
            keys.extend(key);
            next
        });
        (MidiReader(reading), keys)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Reading {
    #[default]
    Skipping,
    Note { kind: NoteKind, pitch: Option<u8> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoteKind {
    Off,
    On,
}

const CHANNEL: u8 = 0x0F;
const NOTE_OFF: u8 = 0x80;
const NOTE_ON: u8 = 0x90;
const FIRST_REAL_TIME: u8 = 0xF8;

impl Reading {
    fn after(self, byte: u8) -> (Reading, Option<KeyEvent>) {
        match byte {
            FIRST_REAL_TIME.. => (self, None),
            data @ ..=MIDI_MAX => self.after_data(data),
            status => (Reading::after_status(status), None),
        }
    }

    fn after_status(status: u8) -> Reading {
        match status & !CHANNEL {
            NOTE_OFF => Reading::Note { kind: NoteKind::Off, pitch: None },
            NOTE_ON => Reading::Note { kind: NoteKind::On, pitch: None },
            _ => Reading::Skipping,
        }
    }

    fn after_data(self, data: u8) -> (Reading, Option<KeyEvent>) {
        match self {
            Reading::Skipping => (self, None),
            Reading::Note { kind, pitch: None } => (Reading::Note { kind, pitch: Some(data) }, None),
            Reading::Note { kind, pitch: Some(pitch) } => (Reading::Note { kind, pitch: None }, Some(kind.key(pitch, data))),
        }
    }
}

impl NoteKind {
    fn key(self, pitch: u8, velocity: u8) -> KeyEvent {
        match self {
            NoteKind::On if velocity > 0 => KeyEvent::Down { pitch, velocity },
            NoteKind::On | NoteKind::Off => KeyEvent::Up { pitch },
        }
    }
}

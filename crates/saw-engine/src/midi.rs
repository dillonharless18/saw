use saw_core::MIDI_MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEvent {
    Down { pitch: u8, velocity: u8 },
    Up { pitch: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiEvent {
    Key(KeyEvent),
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MidiReader(Reading);

impl MidiReader {
    pub fn read(self, bytes: &[u8]) -> (MidiReader, Vec<MidiEvent>) {
        let mut events = Vec::new();
        let reading = bytes.iter().fold(self.0, |reading, &byte| {
            let (next, event) = reading.after(byte);
            events.extend(event);
            next
        });
        (MidiReader(reading), events)
    }
}

#[derive(Debug, Clone, Copy, Default)]
enum Reading {
    #[default]
    Skipping,
    Note { kind: NoteKind, pitch: Option<u8> },
}

#[derive(Debug, Clone, Copy)]
enum NoteKind {
    Off,
    On,
}

const CHANNEL_BITS: u8 = 0x0F;
const NOTE_OFF: u8 = 0x80;
const NOTE_ON: u8 = 0x90;
const FIRST_REAL_TIME: u8 = 0xF8;
const SYSTEM_RESET: u8 = 0xFF;

impl Reading {
    fn after(self, byte: u8) -> (Reading, Option<MidiEvent>) {
        match byte {
            SYSTEM_RESET => (Reading::Skipping, None),
            FIRST_REAL_TIME.. => (self, None),
            data @ ..=MIDI_MAX => self.after_data(data),
            status => (Reading::after_status(status), None),
        }
    }

    fn after_status(status: u8) -> Reading {
        match status & !CHANNEL_BITS {
            NOTE_OFF => Reading::Note { kind: NoteKind::Off, pitch: None },
            NOTE_ON => Reading::Note { kind: NoteKind::On, pitch: None },
            _ => Reading::Skipping,
        }
    }

    fn after_data(self, data: u8) -> (Reading, Option<MidiEvent>) {
        match self {
            Reading::Skipping => (self, None),
            Reading::Note { kind, pitch: None } => (Reading::Note { kind, pitch: Some(data) }, None),
            Reading::Note { kind, pitch: Some(pitch) } => (Reading::Note { kind, pitch: None }, Some(MidiEvent::Key(kind.event(pitch, data)))),
        }
    }
}

impl NoteKind {
    fn event(self, pitch: u8, velocity: u8) -> KeyEvent {
        match self {
            NoteKind::On if velocity > 0 => KeyEvent::Down { pitch, velocity },
            NoteKind::On | NoteKind::Off => KeyEvent::Up { pitch },
        }
    }
}

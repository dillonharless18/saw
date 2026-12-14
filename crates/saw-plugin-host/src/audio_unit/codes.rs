use crate::plugin::{Frame, NoteEvent, Refused};

const PART_SEPARATOR: char = ':';
const NOTE_ON: u32 = 0x90;
const NOTE_OFF: u32 = 0x80;
const CONTROL_CHANGE: u32 = 0xb0;
const PROGRAM_CHANGE: u32 = 0xc0;
const NO_SECOND_DATA_BYTE: u32 = 0;
const RELEASE_VELOCITY: u32 = 0;
const HIGHEST_DATA_BYTE: u8 = 0x7f;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentCodes {
    pub kind: u32,
    pub subtype: u32,
    pub manufacturer: u32,
}

pub fn four_char_code(part: &str) -> Option<u32> {
    let bytes: [u8; 4] = part.as_bytes().try_into().ok()?;
    let printable = bytes.iter().all(|byte| *byte == b' ' || byte.is_ascii_graphic());
    printable.then(|| u32::from_be_bytes(bytes))
}

pub fn code_text(code: u32) -> Option<String> {
    let bytes = code.to_be_bytes();
    let printable = bytes.iter().all(|byte| *byte == b' ' || (byte.is_ascii_graphic() && *byte != PART_SEPARATOR as u8));
    printable.then(|| bytes.iter().copied().map(char::from).collect())
}

pub fn codes_of(name: &str) -> Result<ComponentCodes, Refused> {
    let mut parts = name.splitn(4, PART_SEPARATOR);
    let (Some(kind), Some(subtype), Some(manufacturer), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Err(Refused(format!(
            "an Audio Unit is named by its type, subtype and manufacturer, not {name:?}"
        )));
    };
    let code = |part: &str| {
        four_char_code(part).ok_or_else(|| Refused(format!("{part:?} is not four printable characters")))
    };
    Ok(ComponentCodes {
        kind: code(kind)?,
        subtype: code(subtype)?,
        manufacturer: code(manufacturer)?,
    })
}

pub fn midi_of(event: NoteEvent) -> (u32, u32, u32) {
    match event {
        NoteEvent::On { pitch, velocity } => (
            NOTE_ON,
            u32::from(pitch.min(HIGHEST_DATA_BYTE)),
            u32::from(velocity.min(HIGHEST_DATA_BYTE)),
        ),
        NoteEvent::Off { pitch } => (NOTE_OFF, u32::from(pitch.min(HIGHEST_DATA_BYTE)), RELEASE_VELOCITY),
        NoteEvent::Control { controller, value } => (
            CONTROL_CHANGE,
            u32::from(controller.min(HIGHEST_DATA_BYTE)),
            u32::from(value.min(HIGHEST_DATA_BYTE)),
        ),
    }
}

pub fn program_change_of(program: u8) -> (u32, u32, u32) {
    (PROGRAM_CHANGE, u32::from(program.min(HIGHEST_DATA_BYTE)), NO_SECOND_DATA_BYTE)
}

pub fn offset_within(frame: u32, frames: usize) -> u32 {
    let last = u32::try_from(frames.saturating_sub(1)).unwrap_or(u32::MAX);
    frame.min(last)
}

pub fn frames_of(seconds: f64, sample_rate: u32) -> u32 {
    let frames = (seconds * f64::from(sample_rate)).round();
    if frames.is_finite() && frames > 0.0 {
        frames.min(f64::from(u32::MAX)) as u32
    } else {
        0
    }
}

pub fn interleave(left: &[f32], right: &[f32], out: &mut [Frame]) {
    for ((frame, left), right) in out.iter_mut().zip(left).zip(right) {
        *frame = Frame {
            left: *left,
            right: *right,
        };
    }
}

pub fn deinterleave(audio: &[Frame], left: &mut [f32], right: &mut [f32]) {
    for ((frame, left), right) in audio.iter().zip(left.iter_mut()).zip(right.iter_mut()) {
        *left = frame.left;
        *right = frame.right;
    }
}

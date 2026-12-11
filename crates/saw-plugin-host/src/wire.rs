use std::fmt::Write;

use crate::host::{Edited, Reply, Request};
use crate::keys::Pressed;
use crate::plugin::{NoteAt, NoteEvent, Refused};

const OFF: u32 = 0;
const ON: u32 = 1;
const KIND_SHIFT: u32 = 16;
const PITCH_SHIFT: u32 = 8;
const BYTE: u32 = 0xff;

pub fn note_words(note: NoteAt) -> (u32, u32) {
    let (kind, pitch, velocity) = match note.event {
        NoteEvent::On { pitch, velocity } => (ON, pitch, velocity),
        NoteEvent::Off { pitch } => (OFF, pitch, 0),
    };
    (note.frame, kind << KIND_SHIFT | u32::from(pitch) << PITCH_SHIFT | u32::from(velocity))
}

pub fn note_from_words(frame: u32, word: u32) -> Option<NoteAt> {
    let byte = |shift: u32| ((word >> shift) & BYTE) as u8;
    let (pitch, velocity) = (byte(PITCH_SHIFT), byte(0));
    let event = match word >> KIND_SHIFT {
        ON => NoteEvent::On { pitch, velocity },
        OFF => NoteEvent::Off { pitch },
        _ => return None,
    };
    Some(NoteAt { frame, event })
}

const LOAD: &str = "load";
const GET_STATE: &str = "get-state";
const SET_STATE: &str = "set-state";
const RESET: &str = "reset";
const REPORT: &str = "report";
const OPEN_WINDOW: &str = "open-window";
const SETTLE: &str = "settle";
const WINDOW_OPENED: &str = "window-opened";
const SETTLED: &str = "settled";
const EDITED: &str = "edited";
const PRESSED: &str = "pressed";
const FLAGS: usize = 6;
const LOADED: &str = "loaded";
const STATE: &str = "state";
const STATE_SET: &str = "state-set";
const REFUSED: &str = "refused";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut text, byte| {
        let _writing_to_a_string_cannot_fail = write!(text, "{byte:02x}");
        text
    })
}

fn bytes_of(text: &str) -> Result<Vec<u8>, Refused> {
    let refused = || Refused(format!("{text:?} is not hex bytes"));
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return Err(refused());
    }
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).map_err(|_| refused())).collect()
}

fn word_and_rest(line: &str) -> (&str, &str) {
    line.split_once(' ').unwrap_or((line, ""))
}

fn on_one_line(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

pub fn request_line(request: &Request) -> String {
    match request {
        Request::Load { id } => format!("{LOAD} {}", on_one_line(id)),
        Request::GetState => GET_STATE.to_string(),
        Request::SetState { state } => format!("{SET_STATE} {}", hex(state)),
        Request::Reset => RESET.to_string(),
        Request::Report => REPORT.to_string(),
        Request::OpenWindow { title } => format!("{OPEN_WINDOW} {}", on_one_line(title)),
        Request::Settle => SETTLE.to_string(),
    }
}

pub fn request_from_line(line: &str) -> Result<Request, Refused> {
    match word_and_rest(line) {
        (LOAD, "") => Err(Refused("a load names no plugin".to_string())),
        (LOAD, id) => Ok(Request::Load { id: id.to_string() }),
        (GET_STATE, "") => Ok(Request::GetState),
        (SET_STATE, state) => Ok(Request::SetState { state: bytes_of(state)? }),
        (RESET, "") => Ok(Request::Reset),
        (REPORT, "") => Ok(Request::Report),
        (OPEN_WINDOW, title) => Ok(Request::OpenWindow { title: title.to_string() }),
        (SETTLE, "") => Ok(Request::Settle),
        _ => Err(Refused(format!("{line:?} is no request"))),
    }
}

pub fn reply_line(reply: &Reply) -> String {
    match reply {
        Reply::Loaded => LOADED.to_string(),
        Reply::State { state } => format!("{STATE} {}", hex(state)),
        Reply::StateSet => STATE_SET.to_string(),
        Reply::Reset => RESET.to_string(),
        Reply::Report { latency_frames, tail_frames } => format!("{REPORT} {latency_frames} {tail_frames}"),
        Reply::Refused { reason } => format!("{REFUSED} {}", on_one_line(reason)),
        Reply::WindowOpened => WINDOW_OPENED.to_string(),
        Reply::Settled => SETTLED.to_string(),
    }
}

fn latency_and_tail(text: &str) -> Result<Reply, Refused> {
    let refused = || Refused(format!("{text:?} is not a latency and a tail"));
    let (latency, tail) = text.split_once(' ').ok_or_else(refused)?;
    match (latency.parse(), tail.parse()) {
        (Ok(latency_frames), Ok(tail_frames)) => Ok(Reply::Report { latency_frames, tail_frames }),
        _ => Err(refused()),
    }
}

pub fn reply_from_line(line: &str) -> Result<Reply, Refused> {
    match word_and_rest(line) {
        (LOADED, "") => Ok(Reply::Loaded),
        (STATE, state) => Ok(Reply::State { state: bytes_of(state)? }),
        (STATE_SET, "") => Ok(Reply::StateSet),
        (RESET, "") => Ok(Reply::Reset),
        (REPORT, rest) => latency_and_tail(rest),
        (REFUSED, reason) => Ok(Reply::Refused { reason: reason.to_string() }),
        (WINDOW_OPENED, "") => Ok(Reply::WindowOpened),
        (SETTLED, "") => Ok(Reply::Settled),
        _ => Err(Refused(format!("{line:?} is no reply"))),
    }
}

pub fn edited_line(edited: &Edited) -> String {
    format!("{EDITED} {} {} {}", edited.latency_frames, edited.tail_frames, hex(&edited.state))
}

pub fn edited_from_line(line: &str) -> Option<Edited> {
    let (EDITED, rest) = word_and_rest(line) else { return None };
    let mut parts = rest.splitn(3, ' ');
    let (latency, tail, state) = (parts.next()?, parts.next()?, parts.next().unwrap_or(""));
    Some(Edited { state: bytes_of(state).ok()?, latency_frames: latency.parse().ok()?, tail_frames: tail.parse().ok()? })
}

fn flag(on: bool) -> char {
    if on { '1' } else { '0' }
}

fn flags_of(text: &str) -> Option<[bool; FLAGS]> {
    let flags: Vec<bool> = text.chars().map(|c| match c {
        '1' => Some(true),
        '0' => Some(false),
        _ => None,
    }).collect::<Option<_>>()?;
    flags.try_into().ok()
}

pub fn pressed_line(pressed: &Pressed) -> String {
    let flags: String = [pressed.meta, pressed.shift, pressed.alt, pressed.ctrl, pressed.repeat, pressed.typing].into_iter().map(flag).collect();
    format!("{PRESSED} {flags} {} {}", pressed.code, on_one_line(&pressed.key))
}

pub fn pressed_from_line(line: &str) -> Option<Pressed> {
    let (PRESSED, rest) = word_and_rest(line) else { return None };
    let (flags, rest) = rest.split_once(' ')?;
    let (code, key) = rest.split_once(' ')?;
    let [meta, shift, alt, ctrl, repeat, typing] = flags_of(flags)?;
    (!code.is_empty() && !key.is_empty()).then(|| Pressed { key: key.to_string(), code: code.to_string(), meta, shift, alt, ctrl, repeat, typing })
}

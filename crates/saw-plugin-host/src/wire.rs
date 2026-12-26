use std::fmt::Write;

use crate::host::{Edited, Reply, Request, Unasked};
use crate::keys::Pressed;
use crate::plugin::{NoteAt, NoteEvent, Parameter, Refused};
use crate::settings::Setting;

const OFF: u32 = 0;
const ON: u32 = 1;
const CONTROL: u32 = 2;
const KIND_SHIFT: u32 = 16;
const PITCH_SHIFT: u32 = 8;
const BYTE: u32 = 0xff;

pub fn note_words(note: NoteAt) -> (u32, u32) {
    let (kind, pitch, velocity) = match note.event {
        NoteEvent::On { pitch, velocity } => (ON, pitch, velocity),
        NoteEvent::Off { pitch } => (OFF, pitch, 0),
        NoteEvent::Control { controller, value } => (CONTROL, controller, value),
    };
    (note.frame, kind << KIND_SHIFT | u32::from(pitch) << PITCH_SHIFT | u32::from(velocity))
}

pub fn note_from_words(frame: u32, word: u32) -> Option<NoteAt> {
    let byte = |shift: u32| ((word >> shift) & BYTE) as u8;
    let (first, second) = (byte(PITCH_SHIFT), byte(0));
    let event = match word >> KIND_SHIFT {
        ON => NoteEvent::On { pitch: first, velocity: second },
        OFF => NoteEvent::Off { pitch: first },
        CONTROL => NoteEvent::Control { controller: first, value: second },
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
const CLOSE_WINDOW: &str = "close-window";
const SETTLE: &str = "settle";
const WINDOW_OPENED: &str = "window-opened";
const WINDOW_CLOSED: &str = "window-closed";
const SETTLED: &str = "settled";
const EDITED: &str = "edited";
const RELISTED: &str = "controls-changed";
const CONTENTS_NOT_HELD: &str = "contents-not-held";
const PRESSED: &str = "pressed";
const GRABBED: &str = "grabbed";
const FLAGS: usize = 6;
const LOADED: &str = "loaded";
const STATE: &str = "state";
const STATE_SET: &str = "state-set";
const REFUSED: &str = "refused";
const CONTROLS: &str = "controls";
const SET_CONTROLS: &str = "set-controls";
const CONTROLS_SET: &str = "controls-set";
const FIELD: char = ',';
const NAME_APART: char = '.';
const SET_TO: char = '=';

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
        Request::CloseWindow => CLOSE_WINDOW.to_string(),
        Request::Settle => SETTLE.to_string(),
        Request::Controls => CONTROLS.to_string(),
        Request::SetControls { settings } => settings.iter().fold(SET_CONTROLS.to_string(), |mut line, (id, value)| {
            let _writing_to_a_string_cannot_fail = write!(line, " {id}{SET_TO}{value}");
            line
        }),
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
        (CLOSE_WINDOW, "") => Ok(Request::CloseWindow),
        (SETTLE, "") => Ok(Request::Settle),
        (CONTROLS, "") => Ok(Request::Controls),
        (SET_CONTROLS, settings) => Ok(Request::SetControls { settings: settings_of(settings)? }),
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
        Reply::WindowClosed => WINDOW_CLOSED.to_string(),
        Reply::Settled => SETTLED.to_string(),
        Reply::Controls { controls } => controls.iter().fold(CONTROLS.to_string(), |mut line, control| {
            line.push(' ');
            line.push_str(&control_text(control));
            line
        }),
        Reply::ControlsSet { edited } => format!("{CONTROLS_SET} {}", edited_text(edited)),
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
        (WINDOW_CLOSED, "") => Ok(Reply::WindowClosed),
        (SETTLED, "") => Ok(Reply::Settled),
        (CONTROLS, controls) => Ok(Reply::Controls { controls: words(controls).map(control_of).collect::<Result<_, _>>()? }),
        (CONTROLS_SET, edited) => Ok(Reply::ControlsSet { edited: edited_of(edited).ok_or_else(|| Refused(format!("{edited:?} is no edited state")))? }),
        _ => Err(Refused(format!("{line:?} is no reply"))),
    }
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(' ').filter(|word| !word.is_empty())
}

fn setting_of(word: &str) -> Result<Setting, Refused> {
    let refused = || Refused(format!("{word:?} is not a control set to a value"));
    let (id, value) = word.split_once(SET_TO).ok_or_else(refused)?;
    Ok((id.parse().map_err(|_| refused())?, value.parse().map_err(|_| refused())?))
}

fn settings_of(text: &str) -> Result<Vec<Setting>, Refused> {
    words(text).map(setting_of).collect()
}

fn names_text(names: &[String]) -> String {
    names.iter().map(|name| format!("{NAME_APART}{}", hex(name.as_bytes()))).collect()
}

fn control_text(control: &Parameter) -> String {
    let Parameter { id, name, value, least, most, unit, writable, logarithmic, can_ramp, value_names } = control;
    let flags: String = [writable, logarithmic, can_ramp].into_iter().map(|on| flag(*on)).collect();
    let fields = [id.to_string(), value.to_string(), least.to_string(), most.to_string(), flags, hex(name.as_bytes()), hex(unit.as_bytes()), names_text(value_names)];
    fields.join(&FIELD.to_string())
}

fn text_of(field: &str) -> Result<String, Refused> {
    String::from_utf8(bytes_of(field)?).map_err(|_| Refused(format!("{field:?} is not text")))
}

fn names_of(field: &str) -> Result<Vec<String>, Refused> {
    match field.strip_prefix(NAME_APART) {
        Some(names) => names.split(NAME_APART).map(text_of).collect(),
        None if field.is_empty() => Ok(Vec::new()),
        None => Err(Refused(format!("{field:?} is not value names"))),
    }
}

fn number_of<T: std::str::FromStr>(field: &str) -> Result<T, Refused> {
    field.parse().map_err(|_| Refused(format!("{field:?} is not a number")))
}

fn control_of(word: &str) -> Result<Parameter, Refused> {
    let fields: Vec<&str> = word.split(FIELD).collect();
    let [id, value, least, most, flags, name, unit, value_names] = fields[..] else {
        return Err(Refused(format!("{word:?} is not a control's fields")));
    };
    let [writable, logarithmic, can_ramp] = flags_of(flags).ok_or_else(|| Refused(format!("{flags:?} is not a control's three flags")))?;
    Ok(Parameter {
        id: number_of(id)?,
        value: number_of(value)?,
        least: number_of(least)?,
        most: number_of(most)?,
        writable,
        logarithmic,
        can_ramp,
        name: text_of(name)?,
        unit: text_of(unit)?,
        value_names: names_of(value_names)?,
    })
}

fn edited_text(edited: &Edited) -> String {
    format!("{} {} {}", edited.latency_frames, edited.tail_frames, hex(&edited.state))
}

fn edited_of(text: &str) -> Option<Edited> {
    let mut parts = text.splitn(3, ' ');
    let (latency, tail, state) = (parts.next()?, parts.next()?, parts.next().unwrap_or(""));
    Some(Edited { state: bytes_of(state).ok()?, latency_frames: latency.parse().ok()?, tail_frames: tail.parse().ok()? })
}

fn flag(on: bool) -> char {
    if on { '1' } else { '0' }
}

fn flags_of<const N: usize>(text: &str) -> Option<[bool; N]> {
    let flags: Vec<bool> = text.chars().map(|c| match c {
        '1' => Some(true),
        '0' => Some(false),
        _ => None,
    }).collect::<Option<_>>()?;
    flags.try_into().ok()
}

fn pressed_text(pressed: &Pressed) -> String {
    let flags: String = [pressed.meta, pressed.shift, pressed.alt, pressed.ctrl, pressed.repeat, pressed.typing].into_iter().map(flag).collect();
    format!("{flags} {} {}", pressed.code, on_one_line(&pressed.key))
}

fn pressed_of(text: &str) -> Option<Pressed> {
    let (flags, rest) = text.split_once(' ')?;
    let (code, key) = rest.split_once(' ')?;
    let [meta, shift, alt, ctrl, repeat, typing] = flags_of::<FLAGS>(flags)?;
    (!code.is_empty() && !key.is_empty()).then(|| Pressed { key: key.to_string(), code: code.to_string(), meta, shift, alt, ctrl, repeat, typing })
}

pub fn unasked_line(unasked: &Unasked) -> String {
    match unasked {
        Unasked::Edited(edited) => format!("{EDITED} {}", edited_text(edited)),
        Unasked::Pressed(pressed) => format!("{PRESSED} {}", pressed_text(pressed)),
        Unasked::Grabbed { control } => format!("{GRABBED} {control}"),
        Unasked::Relisted => RELISTED.to_string(),
        Unasked::ContentsNotHeld => CONTENTS_NOT_HELD.to_string(),
    }
}

pub fn unasked_from_line(line: &str) -> Option<Unasked> {
    match word_and_rest(line) {
        (EDITED, rest) => edited_of(rest).map(Unasked::Edited),
        (PRESSED, rest) => pressed_of(rest).map(Unasked::Pressed),
        (GRABBED, control) => control.parse().ok().map(|control| Unasked::Grabbed { control }),
        _ if line == RELISTED => Some(Unasked::Relisted),
        _ if line == CONTENTS_NOT_HELD => Some(Unasked::ContentsNotHeld),
        _ => None,
    }
}

use crate::plugin::{Frame, MOST_TURNS, NoteAt, Parameter, Plugin, Refused, TurnAt};
use crate::steps::Edit;

const LEVEL: u32 = 0;
const CUTOFF: u32 = 1;
const LEVEL_AT_FIRST: f32 = 1.0;
const CUTOFF_AT_FIRST: f32 = 1_000.0;
const LEAST_CUTOFF: f32 = 10.0;
const MOST_CUTOFF: f32 = 20_000.0;
const NO_TURN: TurnAt = TurnAt { frame: 0, control: LEVEL, value: 0.0 };
const KNOB_BYTES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Knobs {
    level: f32,
    cutoff: f32,
}

impl Knobs {
    fn turned(self, turn: &TurnAt) -> Knobs {
        match turn.control {
            LEVEL => Knobs { level: turn.value, ..self },
            CUTOFF => Knobs { cutoff: turn.value, ..self },
            _ => self,
        }
    }

    fn state(self) -> Vec<u8> {
        [self.level.to_le_bytes(), self.cutoff.to_le_bytes()].concat()
    }

    fn from_state(state: &[u8]) -> Result<Knobs, Refused> {
        let knobs: [u8; 2 * KNOB_BYTES] = state.try_into().map_err(|_| Refused(format!("a swept fake's state is 8 bytes, not {}", state.len())))?;
        let (level, cutoff) = knobs.split_at(KNOB_BYTES);
        let number = |bytes: &[u8]| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        Ok(Knobs { level: number(level), cutoff: number(cutoff) })
    }

    fn as_heard(self) -> Frame {
        Frame { left: self.level, right: self.cutoff }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hand {
    Away,
    TurnsLevelUntold,
    TurnsLevelTold,
}

const LEVEL_BY_HAND: f32 = 0.25;

pub(crate) struct Swept {
    hand: Hand,
    windows_opened: usize,
    knobs: Knobs,
    scheduled: Box<[TurnAt; MOST_TURNS]>,
    scheduled_count: usize,
    edits: Vec<Edit>,
}

impl Swept {
    pub(crate) fn new(hand: Hand) -> Swept {
        Swept { hand, windows_opened: 0, knobs: Knobs { level: LEVEL_AT_FIRST, cutoff: CUTOFF_AT_FIRST }, scheduled: Box::new([NO_TURN; MOST_TURNS]), scheduled_count: 0, edits: Vec::new() }
    }

    fn knob(id: u32, name: &str, value: f32, (least, most): (f32, f32), (logarithmic, can_ramp): (bool, bool)) -> Parameter {
        Parameter { id, name: name.to_string(), value, least, most, unit: String::new(), writable: true, logarithmic, can_ramp, value_names: Vec::new() }
    }
}

impl Plugin for Swept {
    fn schedule(&mut self, turns: &[TurnAt]) {
        let count = turns.len().min(MOST_TURNS);
        self.scheduled[..count].copy_from_slice(&turns[..count]);
        self.scheduled_count = count;
    }

    fn render(&mut self, _notes: &[NoteAt], audio: &mut [Frame]) {
        let scheduled = &self.scheduled[..self.scheduled_count];
        for (index, frame) in audio.iter_mut().enumerate() {
            let landing_here = scheduled.iter().filter(|turn| turn.frame as usize == index);
            self.knobs = landing_here.fold(self.knobs, Knobs::turned);
            *frame = self.knobs.as_heard();
        }
        let past_the_run = scheduled.iter().filter(|turn| turn.frame as usize >= audio.len());
        self.knobs = past_the_run.fold(self.knobs, Knobs::turned);
        self.scheduled_count = 0;
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        Ok(self.knobs.state())
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.knobs = Knobs::from_state(state)?;
        Ok(())
    }

    fn latency_frames(&self) -> u32 {
        0
    }

    fn tail_frames(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.scheduled_count = 0;
    }

    fn open_window(&mut self, _title: &str) -> Result<(), Refused> {
        self.windows_opened += 1;
        if self.windows_opened > 1 && self.hand != Hand::Away {
            self.knobs = Knobs { level: LEVEL_BY_HAND, ..self.knobs };
        }
        if self.windows_opened > 1 && self.hand == Hand::TurnsLevelTold {
            self.edits.extend([Edit::Grabbed(LEVEL), Edit::Began, Edit::Changed, Edit::Ended]);
        }
        Ok(())
    }

    fn edits(&mut self) -> Vec<Edit> {
        std::mem::take(&mut self.edits)
    }

    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Swept::knob(LEVEL, "Level", self.knobs.level, (0.0, 1.0), (false, true)),
            Swept::knob(CUTOFF, "Cutoff", self.knobs.cutoff, (LEAST_CUTOFF, MOST_CUTOFF), (true, false)),
        ]
    }

    fn turn_parameter(&mut self, id: u32, value: f32) -> Result<(), Refused> {
        match id {
            LEVEL | CUTOFF => self.knobs = self.knobs.turned(&TurnAt { frame: 0, control: id, value }),
            _ => return Err(Refused(format!("the swept fake has no knob {id}"))),
        }
        self.edits.extend([Edit::Began, Edit::Changed, Edit::Ended]);
        Ok(())
    }
}

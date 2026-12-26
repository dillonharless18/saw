use std::fmt;

use crate::host_time::Transport;
use crate::steps::Edit;

pub const WINDOWS_OUT_OF_SIGHT: &str = "SAW_PLUGIN_WINDOWS_OUT_OF_SIGHT";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteEvent {
    On { pitch: u8, velocity: u8 },
    Off { pitch: u8 },
    Control { controller: u8, value: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteAt {
    pub frame: u32,
    pub event: NoteEvent,
}

pub const MOST_TURNS: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TurnAt {
    pub frame: u32,
    pub control: u32,
    pub value: f32,
}

pub fn in_frame_order(turns: &mut [TurnAt]) {
    for placed in 1..turns.len() {
        let mut at = placed;
        while at > 0 && turns[at - 1].frame > turns[at].frame {
            turns.swap(at - 1, at);
            at -= 1;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub left: f32,
    pub right: f32,
}

impl Frame {
    pub const SILENCE: Frame = Frame {
        left: 0.0,
        right: 0.0,
    };

    pub fn centred(sample: f32) -> Frame {
        Frame {
            left: sample,
            right: sample,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Setup {
    pub sample_rate: u32,
    pub most_frames_a_block: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockTooLong {
    pub frames: usize,
    pub most: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(pub String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preset {
    pub number: i32,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parameter {
    pub id: u32,
    pub name: String,
    pub value: f32,
    pub least: f32,
    pub most: f32,
    pub unit: String,
    pub writable: bool,
    pub logarithmic: bool,
    pub can_ramp: bool,
    pub value_names: Vec<String>,
}

pub const ON_OR_OFF: &str = "on or off";

pub fn no_parameters() -> Refused {
    Refused("this plugin has no parameters".to_string())
}

pub fn no_program_change() -> Refused {
    Refused("this plugin takes no program change".to_string())
}

pub fn no_sounds_of_its_own() -> Refused {
    Refused("this plugin has no sounds of its own".to_string())
}

pub fn preset_numbered(presets: &[Preset], number: i32) -> Result<&Preset, Refused> {
    if presets.is_empty() {
        return Err(no_sounds_of_its_own());
    }
    presets
        .iter()
        .find(|preset| preset.number == number)
        .ok_or_else(|| Refused(format!("this plugin lists no sound numbered {number}")))
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

pub trait Alongside: Send {
    fn state(&self) -> Result<Vec<u8>, Refused>;
    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused>;
    fn open_window(&mut self, title: &str) -> Result<(), Refused>;
    fn edits(&mut self) -> Vec<Edit>;

    fn close_window(&mut self) {}

    fn controls(&self) -> Vec<Parameter> {
        Vec::new()
    }

    fn turn_control(&mut self, _id: u32, _value: f32) -> Result<(), Refused> {
        Err(no_parameters())
    }
}

pub trait Plugin: Send {
    fn render(&mut self, notes: &[NoteAt], audio: &mut [Frame]);
    fn state(&self) -> Result<Vec<u8>, Refused>;
    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused>;
    fn latency_frames(&self) -> u32;
    fn tail_frames(&self) -> u32;
    fn reset(&mut self);

    fn told(&mut self, _now: Transport) {}

    fn schedule(&mut self, _turns: &[TurnAt]) {}

    fn open_window(&mut self, _title: &str) -> Result<(), Refused> {
        Err(Refused("this plugin has no window".to_string()))
    }

    fn close_window(&mut self) {}

    fn edits(&mut self) -> Vec<Edit> {
        Vec::new()
    }

    fn alongside(&mut self) -> Option<Box<dyn Alongside>> {
        None
    }

    fn parameters(&self) -> Vec<Parameter> {
        Vec::new()
    }

    fn turn_parameter(&mut self, _id: u32, _value: f32) -> Result<(), Refused> {
        Err(Refused("this plugin cannot tell its window of a change".to_string()))
    }
}

pub trait Probed: Plugin {
    fn presets(&self) -> Vec<Preset> {
        Vec::new()
    }

    fn pick_preset(&mut self, _number: i32) -> Result<(), Refused> {
        Err(no_sounds_of_its_own())
    }

    fn present_preset(&self) -> Option<Preset> {
        None
    }

    fn set_parameter(&mut self, _id: u32, _value: f32) -> Result<(), Refused> {
        Err(no_parameters())
    }

    fn change_program(&mut self, _program: u8) -> Result<(), Refused> {
        Err(no_program_change())
    }
}

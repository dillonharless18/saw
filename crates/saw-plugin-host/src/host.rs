use std::time::Instant;

use crate::keys::Pressed;
use crate::plugin::{BlockTooLong, Frame, NoteAt, Plugin, Refused, Setup};
use crate::steps::Steps;

const FORMAT_SEPARATOR: char = ':';

pub type Load = fn(name: &str, setup: Setup) -> Result<Box<dyn Plugin>, Refused>;
pub type Pump = fn() -> Vec<Pressed>;

#[derive(Clone, Copy)]
pub struct Format {
    pub prefix: &'static str,
    pub load: Load,
    pub pump: Pump,
}

pub fn no_pump() -> Vec<Pressed> {
    Vec::new()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Load { id: String },
    GetState,
    SetState { state: Vec<u8> },
    Reset,
    Report,
    OpenWindow { title: String },
    Settle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Loaded,
    State {
        state: Vec<u8>,
    },
    StateSet,
    Reset,
    Report {
        latency_frames: u32,
        tail_frames: u32,
    },
    WindowOpened,
    Settled,
    Refused {
        reason: String,
    },
}

impl From<Refused> for Reply {
    fn from(Refused(reason): Refused) -> Reply {
        Reply::Refused { reason }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edited {
    pub state: Vec<u8>,
    pub latency_frames: u32,
    pub tail_frames: u32,
}

pub struct Host {
    formats: Vec<Format>,
    setup: Setup,
    plugin: Option<Box<dyn Plugin>>,
    steps: Steps,
    known: Vec<u8>,
    edited: Vec<Edited>,
}

fn state_or_empty(plugin: &dyn Plugin) -> Vec<u8> {
    plugin.state().unwrap_or_default()
}

fn format_and_name<'id>(formats: &[Format], id: &'id str) -> Result<(Format, &'id str), Refused> {
    let (prefix, name) = id
        .split_once(FORMAT_SEPARATOR)
        .ok_or_else(|| Refused(format!("{id:?} names no plugin format before a colon")))?;
    let format = formats
        .iter()
        .find(|format| format.prefix == prefix)
        .ok_or_else(|| Refused(format!("this host has no plugin format {prefix:?}")))?;
    Ok((*format, name))
}

impl Host {
    pub fn new(formats: impl IntoIterator<Item = Format>, setup: Setup) -> Host {
        Host {
            formats: formats.into_iter().collect(),
            setup,
            plugin: None,
            steps: Steps::default(),
            known: Vec::new(),
            edited: Vec::new(),
        }
    }

    pub fn tick(&mut self, now: Instant) {
        let Some(plugin) = &mut self.plugin else { return };
        let mut closed = false;
        for edit in plugin.edits() {
            closed |= self.steps.heard(edit, now);
        }
        let quiet = self.steps.quiet_by(now);
        if closed || quiet {
            self.step_closed();
        }
    }

    pub fn take_edited(&mut self) -> Vec<Edited> {
        std::mem::take(&mut self.edited)
    }

    fn step_closed(&mut self) {
        let Some(plugin) = &self.plugin else { return };
        let state = state_or_empty(plugin.as_ref());
        if state != self.known {
            self.known.clone_from(&state);
            self.edited.push(Edited { state, latency_frames: plugin.latency_frames(), tail_frames: plugin.tail_frames() });
        }
    }

    fn knowing_its_state(&mut self) {
        self.known = self.plugin.as_deref().map(state_or_empty).unwrap_or_default();
        self.steps = Steps::default();
    }

    pub fn answer(&mut self, request: Request) -> Reply {
        self.answered(request).unwrap_or_else(Reply::from)
    }

    pub fn render(&mut self, notes: &[NoteAt], audio: &mut [Frame]) -> Result<(), BlockTooLong> {
        let most = self.setup.most_frames_a_block;
        if audio.len() > most {
            audio.fill(Frame::SILENCE);
            return Err(BlockTooLong { frames: audio.len(), most });
        }
        match &mut self.plugin {
            Some(plugin) => plugin.render(notes, audio),
            None => audio.fill(Frame::SILENCE),
        }
        Ok(())
    }

    fn answered(&mut self, request: Request) -> Result<Reply, Refused> {
        match request {
            Request::Load { id } => {
                let (format, name) = format_and_name(&self.formats, &id)?;
                self.plugin = Some((format.load)(name, self.setup)?);
                self.knowing_its_state();
                Ok(Reply::Loaded)
            }
            Request::GetState => Ok(Reply::State {
                state: state_or_empty(self.loaded()?.as_ref()),
            }),
            Request::SetState { state } => {
                self.loaded()?.set_state(&state)?;
                self.knowing_its_state();
                Ok(Reply::StateSet)
            }
            Request::Reset => {
                self.loaded()?.reset();
                Ok(Reply::Reset)
            }
            Request::Report => {
                let plugin = self.loaded()?;
                Ok(Reply::Report {
                    latency_frames: plugin.latency_frames(),
                    tail_frames: plugin.tail_frames(),
                })
            }
            Request::OpenWindow { title } => {
                self.loaded()?.open_window(&title)?;
                Ok(Reply::WindowOpened)
            }
            Request::Settle => {
                self.loaded()?;
                self.steps.settled();
                self.step_closed();
                Ok(Reply::Settled)
            }
        }
    }

    fn loaded(&mut self) -> Result<&mut Box<dyn Plugin>, Refused> {
        self.plugin
            .as_mut()
            .ok_or_else(|| Refused("no plugin is loaded".to_string()))
    }
}

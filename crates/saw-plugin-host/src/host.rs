use crate::plugin::{BlockTooLong, Frame, NoteAt, Plugin, Refused, Setup};

const FORMAT_SEPARATOR: char = ':';

pub type Load = fn(name: &str, setup: Setup) -> Result<Box<dyn Plugin>, Refused>;

#[derive(Clone, Copy)]
pub struct Format {
    pub prefix: &'static str,
    pub load: Load,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Load { id: String },
    GetState,
    SetState { state: Vec<u8> },
    Reset,
    Report,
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
    Refused {
        reason: String,
    },
}

impl From<Refused> for Reply {
    fn from(Refused(reason): Refused) -> Reply {
        Reply::Refused { reason }
    }
}

pub struct Host {
    formats: Vec<Format>,
    setup: Setup,
    plugin: Option<Box<dyn Plugin>>,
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
        }
    }

    pub fn answer(&mut self, request: Request) -> Reply {
        self.answered(request).unwrap_or_else(Reply::from)
    }

    pub fn render(&mut self, notes: &[NoteAt], out: &mut [Frame]) -> Result<(), BlockTooLong> {
        let most = self.setup.most_frames_a_block;
        if out.len() > most {
            out.fill(Frame::SILENCE);
            return Err(BlockTooLong { frames: out.len(), most });
        }
        match &mut self.plugin {
            Some(plugin) => plugin.render(notes, out),
            None => out.fill(Frame::SILENCE),
        }
        Ok(())
    }

    fn answered(&mut self, request: Request) -> Result<Reply, Refused> {
        match request {
            Request::Load { id } => {
                let (format, name) = format_and_name(&self.formats, &id)?;
                self.plugin = Some((format.load)(name, self.setup)?);
                Ok(Reply::Loaded)
            }
            Request::GetState => Ok(Reply::State {
                state: self.loaded()?.state(),
            }),
            Request::SetState { state } => {
                self.loaded()?.set_state(&state).map(|()| Reply::StateSet)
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
        }
    }

    fn loaded(&mut self) -> Result<&mut Box<dyn Plugin>, Refused> {
        self.plugin
            .as_mut()
            .ok_or_else(|| Refused("no plugin is loaded".to_string()))
    }
}

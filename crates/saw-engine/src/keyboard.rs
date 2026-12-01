use std::collections::BTreeMap;
use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use midir::MidiInput;
use saw_core::TrackId;

use crate::live::LiveKeys;
use crate::midi::{KeyEvent, MidiReader};

const CLIENT_NAME: &str = "SAW";
const INPUT_NAME: &str = "SAW keys";

pub type Port = usize;

pub type KeysHeard = Arc<dyn Fn(Port, &[u8]) + Send + Sync>;

pub type KeptOpen = Box<dyn Send>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub name: String,
}

pub trait KeyboardInput: Send {
    fn listed(&mut self) -> Vec<Listed>;
    fn open(&mut self, input: &Listed, port: Port, heard: KeysHeard) -> Result<KeptOpen, String>;
}

struct Opened {
    id: String,
    name: String,
    _kept_open: KeptOpen,
}

pub struct Keyboards {
    input: Box<dyn KeyboardInput>,
    heard: KeysHeard,
    keys: KeysShowing,
    open: Vec<Opened>,
    refused: Vec<String>,
    next_port: Port,
}

impl Keyboards {
    pub fn names(&self) -> Vec<String> {
        self.open.iter().map(|opened| opened.name.clone()).collect()
    }

    pub fn look_again(&mut self) -> Option<Vec<String>> {
        let before = self.names();
        let open = self.open.iter().map(|opened| opened.id.as_str()).collect::<Vec<_>>();
        let Plugged { appeared, gone, lets_go } = plugged(&open, &self.refused, &self.input.listed());
        self.open.retain(|opened| !gone.contains(&opened.id));
        self.refused.retain(|id| !gone.contains(id));
        if lets_go {
            self.keys.all_up();
        }
        appeared.into_iter().for_each(|input| self.open_one(input));
        Some(self.names()).filter(|names| *names != before)
    }

    fn open_one(&mut self, input: Listed) {
        let port = self.next_port;
        self.next_port += 1;
        match self.input.open(&input, port, Arc::clone(&self.heard)) {
            Ok(kept_open) => self.open.push(Opened { id: input.id, name: input.name, _kept_open: kept_open }),
            Err(error) => {
                eprintln!("midi input {} left closed: {error}", input.name);
                self.refused.push(input.id);
            }
        }
    }
}

#[derive(Debug, PartialEq)]
struct Plugged {
    appeared: Vec<Listed>,
    gone: Vec<String>,
    lets_go: bool,
}

fn plugged(open: &[&str], refused: &[String], listed: &[Listed]) -> Plugged {
    let still_listed = |id: &str| listed.iter().any(|input| input.id == id);
    let known = |id: &str| open.contains(&id) || refused.iter().any(|refused| refused == id);
    let gone_open = open.iter().filter(|id| !still_listed(id)).map(|id| id.to_string()).collect::<Vec<_>>();
    let gone_refused = refused.iter().filter(|id| !still_listed(id)).cloned();
    Plugged {
        appeared: listed.iter().filter(|input| !known(&input.id)).cloned().collect(),
        lets_go: !gone_open.is_empty(),
        gone: gone_open.into_iter().chain(gone_refused).collect(),
    }
}

pub struct MidiInputs(Option<MidiInput>);

impl MidiInputs {
    pub fn started() -> Self {
        match MidiInput::new(CLIENT_NAME) {
            Ok(client) => MidiInputs(Some(client)),
            Err(error) => {
                eprintln!("midi input: none, as MIDI could not start: {error}");
                MidiInputs(None)
            }
        }
    }
}

impl KeyboardInput for MidiInputs {
    fn listed(&mut self) -> Vec<Listed> {
        let Some(client) = &self.0 else {
            return Vec::new();
        };
        client
            .ports()
            .iter()
            .filter_map(|input| client.port_name(input).ok().map(|name| Listed { id: input.id(), name }))
            .collect()
    }

    fn open(&mut self, input: &Listed, port: Port, heard: KeysHeard) -> Result<KeptOpen, String> {
        let midi = MidiInput::new(CLIENT_NAME).map_err(|e| e.to_string())?;
        let found = midi.find_port_by_id(&input.id).ok_or_else(|| format!("{} is no longer there", input.name))?;
        let connection = midi
            .connect(&found, INPUT_NAME, move |_stamp, bytes, _| heard(port, bytes), ())
            .map_err(|e| e.to_string())?;
        Ok(Box::new(connection))
    }
}

#[derive(Default)]
struct FakeInputs {
    listed: Vec<String>,
    refusing: Vec<String>,
    opened: BTreeMap<String, Port>,
    tries: BTreeMap<String, usize>,
    heard: Option<KeysHeard>,
}

#[derive(Clone, Default)]
pub struct FakeKeyboard(Arc<Mutex<FakeInputs>>);

impl FakeKeyboard {
    pub fn named(names: &[&str]) -> Self {
        FakeKeyboard(Arc::new(Mutex::new(FakeInputs { listed: owned(names), ..FakeInputs::default() })))
    }

    pub fn refusing(self, names: &[&str]) -> Self {
        locked(&self.0).refusing = owned(names);
        self
    }

    pub fn plug_in(&self, name: &str) {
        locked(&self.0).listed.push(name.to_string());
    }

    pub fn pull_out(&self, name: &str) {
        let mut inputs = locked(&self.0);
        inputs.listed.retain(|listed| listed != name);
        inputs.opened.remove(name);
    }

    pub fn tries_to_open(&self, name: &str) -> usize {
        locked(&self.0).tries.get(name).copied().unwrap_or(0)
    }

    pub fn send(&self, name: &str, bytes: &[u8]) {
        let sent_to = {
            let inputs = locked(&self.0);
            inputs.opened.get(name).copied().zip(inputs.heard.clone())
        };
        if let Some((port, heard)) = sent_to {
            heard(port, bytes);
        }
    }
}

impl KeyboardInput for FakeKeyboard {
    fn listed(&mut self) -> Vec<Listed> {
        locked(&self.0).listed.iter().map(|name| Listed { id: name.clone(), name: name.clone() }).collect()
    }

    fn open(&mut self, input: &Listed, port: Port, heard: KeysHeard) -> Result<KeptOpen, String> {
        let mut inputs = locked(&self.0);
        *inputs.tries.entry(input.name.clone()).or_default() += 1;
        if inputs.refusing.contains(&input.name) {
            return Err(format!("{} would not open", input.name));
        }
        inputs.opened.insert(input.name.clone(), port);
        inputs.heard = Some(heard);
        Ok(Box::new(()))
    }
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[derive(Debug, Clone, Default)]
pub struct KeysRouted {
    readers: Vec<MidiReader>,
    held: BTreeMap<u8, TrackId>,
}

impl KeysRouted {
    pub fn after(mut self, port: Port, bytes: &[u8], showing: Option<TrackId>) -> (KeysRouted, Vec<(TrackId, KeyEvent)>) {
        if self.readers.len() <= port {
            self.readers.resize(port + 1, MidiReader::default());
        }
        let (reader, events) = self.readers[port].read(bytes);
        self.readers[port] = reader;
        let sent = events.into_iter().flat_map(|event| self.routed(event, showing)).collect();
        (self, sent)
    }

    pub fn all_up(self) -> KeysRouted {
        KeysRouted { held: BTreeMap::new(), ..self }
    }

    fn routed(&mut self, event: KeyEvent, showing: Option<TrackId>) -> Vec<(TrackId, KeyEvent)> {
        match event {
            KeyEvent::Down { pitch, .. } => match showing {
                Some(track) => {
                    let let_go_elsewhere = self.held.insert(pitch, track).filter(|held_on| *held_on != track);
                    let_go_elsewhere
                        .map(|held_on| (held_on, KeyEvent::Up { pitch }))
                        .into_iter()
                        .chain([(track, event)])
                        .collect()
                }
                None => Vec::new(),
            },
            KeyEvent::Up { pitch } => self.held.remove(&pitch).map(|held_on| (held_on, event)).into_iter().collect(),
        }
    }
}

struct KeysToTracks {
    live_keys: LiveKeys,
    routed: KeysRouted,
    showing: Option<TrackId>,
}

impl KeysToTracks {
    fn heard(&mut self, port: Port, bytes: &[u8]) {
        let (routed, sent) = mem::take(&mut self.routed).after(port, bytes, self.showing);
        self.routed = routed;
        for (track, event) in sent {
            self.live_keys.key(track, event);
        }
    }

    fn all_up(&mut self) {
        self.routed = mem::take(&mut self.routed).all_up();
        self.live_keys.all_keys_up();
    }
}

#[derive(Clone)]
pub struct KeysShowing(Arc<Mutex<KeysToTracks>>);

impl KeysShowing {
    pub fn show(&self, track: Option<TrackId>) {
        locked(&self.0).showing = track;
    }

    fn all_up(&self) {
        locked(&self.0).all_up();
    }
}

pub fn play_keys(input: impl KeyboardInput + 'static, live_keys: LiveKeys) -> (KeysShowing, Keyboards) {
    let keys = KeysShowing(Arc::new(Mutex::new(KeysToTracks { live_keys, routed: KeysRouted::default(), showing: None })));
    let heard_by = keys.clone();
    let heard: KeysHeard = Arc::new(move |port, bytes| locked(&heard_by.0).heard(port, bytes));
    let mut keyboards =
        Keyboards { input: Box::new(input), heard, keys: keys.clone(), open: Vec::new(), refused: Vec::new(), next_port: 0 };
    keyboards.look_again();
    (keys, keyboards)
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

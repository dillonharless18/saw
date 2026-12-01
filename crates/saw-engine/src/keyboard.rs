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

pub trait KeyboardInput {
    fn open(self, heard: KeysHeard) -> Keyboards;
}

type KeptOpen = Box<dyn Send>;

type Opening = Result<(String, KeptOpen), String>;

pub struct Keyboards {
    names: Vec<String>,
    _kept_open: Vec<KeptOpen>,
}

impl Keyboards {
    pub fn names(&self) -> &[String] {
        &self.names
    }

    fn of_openings(openings: impl IntoIterator<Item = (Port, Opening)>) -> (Keyboards, Vec<(Port, String)>) {
        let (opened, refused): (Vec<_>, Vec<_>) = openings.into_iter().partition(|(_, opening)| opening.is_ok());
        let (names, kept_open) = opened.into_iter().filter_map(|(_, opening)| opening.ok()).unzip();
        let refused = refused.into_iter().filter_map(|(port, opening)| opening.err().map(|error| (port, error))).collect();
        (Keyboards { names, _kept_open: kept_open }, refused)
    }
}

pub struct MidiInputs;

impl KeyboardInput for MidiInputs {
    fn open(self, heard: KeysHeard) -> Keyboards {
        let listed = match MidiInput::new(CLIENT_NAME) {
            Ok(listed) => listed,
            Err(error) => {
                eprintln!("midi input: none, as MIDI could not start: {error}");
                return Keyboards { names: Vec::new(), _kept_open: Vec::new() };
            }
        };
        let openings = listed.ports().iter().enumerate().map(|(port, input)| (port, connect(port, input, Arc::clone(&heard)))).collect::<Vec<_>>();
        let (keyboards, refused) = Keyboards::of_openings(openings);
        refused.iter().for_each(|(port, error)| eprintln!("midi input {port} left closed: {error}"));
        keyboards
    }
}

fn connect(port: Port, input: &midir::MidiInputPort, heard: KeysHeard) -> Opening {
    let midi = MidiInput::new(CLIENT_NAME).map_err(|e| e.to_string())?;
    let name = midi.port_name(input).map_err(|e| e.to_string())?;
    let connection = midi
        .connect(input, INPUT_NAME, move |_stamp, bytes, _| heard(port, bytes), ())
        .map_err(|e| e.to_string())?;
    Ok((name, Box::new(connection)))
}

#[derive(Clone, Default)]
pub struct FakeKeyboard {
    names: Vec<String>,
    refusing: Vec<String>,
    heard: Arc<Mutex<Option<KeysHeard>>>,
}

impl FakeKeyboard {
    pub fn named(names: &[&str]) -> Self {
        FakeKeyboard { names: owned(names), refusing: Vec::new(), heard: Arc::default() }
    }

    pub fn refusing(self, names: &[&str]) -> Self {
        FakeKeyboard { refusing: owned(names), ..self }
    }

    fn opening(&self, name: String) -> Opening {
        if self.refusing.contains(&name) {
            Err(format!("{name} would not open"))
        } else {
            Ok((name, Box::new(())))
        }
    }

    pub fn send(&self, port: Port, bytes: &[u8]) {
        if let Some(heard) = locked(&self.heard).as_ref() {
            heard(port, bytes);
        }
    }
}

impl KeyboardInput for FakeKeyboard {
    fn open(self, heard: KeysHeard) -> Keyboards {
        *locked(&self.heard) = Some(heard);
        let openings = self.names.iter().cloned().enumerate().map(|(port, name)| (port, self.opening(name))).collect::<Vec<_>>();
        Keyboards::of_openings(openings).0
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
}

#[derive(Clone)]
pub struct KeysShowing(Arc<Mutex<KeysToTracks>>);

impl KeysShowing {
    pub fn show(&self, track: Option<TrackId>) {
        locked(&self.0).showing = track;
    }
}

pub fn play_keys(input: impl KeyboardInput, live_keys: LiveKeys) -> (KeysShowing, Keyboards) {
    let keys = Arc::new(Mutex::new(KeysToTracks { live_keys, routed: KeysRouted::default(), showing: None }));
    let heard_by = Arc::clone(&keys);
    let keyboards = input.open(Arc::new(move |port, bytes| locked(&heard_by).heard(port, bytes)));
    (KeysShowing(keys), keyboards)
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

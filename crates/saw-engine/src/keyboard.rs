use std::collections::BTreeMap;
use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use midir::MidiInput;
use saw_core::TrackId;

use crate::live::LiveKeys;
use crate::midi::{Control, KeyEvent, MidiEvent, MidiReader, Pedal};

const CLIENT_NAME: &str = "SAW";
const INPUT_NAME: &str = "SAW keys";

pub type Port = usize;

pub type KeysHeard = Arc<dyn Fn(Port, &[u8]) + Send + Sync>;

pub type KeptOpen = Box<dyn Send>;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct InputId(pub String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: InputId,
    pub name: String,
}

pub trait KeyboardInput: Send {
    fn listed(&mut self) -> Vec<Listed>;
    fn open(&mut self, input: &Listed, port: Port, heard: KeysHeard) -> Result<KeptOpen, String>;
}

struct Opened {
    input: Listed,
    _kept_open: KeptOpen,
}

pub struct Keyboards {
    input: Box<dyn KeyboardInput>,
    heard: KeysHeard,
    keys: KeysShowing,
    open: Vec<Opened>,
    refused: Vec<InputId>,
    next_port: Port,
}

impl Keyboards {
    pub fn names(&self) -> Vec<String> {
        self.open.iter().map(|opened| opened.input.name.clone()).collect()
    }

    pub fn look_again(&mut self) -> Option<Vec<String>> {
        let before = self.names();
        let open = self.open.iter().map(|opened| &opened.input.id).collect::<Vec<_>>();
        let Plugged { appeared, gone } = plugged(&open, &self.input.listed());
        self.open.retain(|opened| !gone.contains(&opened.input.id));
        if !gone.is_empty() {
            self.keys.all_up();
        }
        let refused_before = mem::take(&mut self.refused);
        appeared.into_iter().for_each(|input| self.open_one(input, &refused_before));
        Some(self.names()).filter(|names| *names != before)
    }

    fn open_one(&mut self, input: Listed, refused_before: &[InputId]) {
        match self.input.open(&input, self.next_port, Arc::clone(&self.heard)) {
            Ok(kept_open) => {
                self.next_port += 1;
                self.open.push(Opened { input, _kept_open: kept_open });
            }
            Err(error) => {
                if !refused_before.contains(&input.id) {
                    eprintln!("midi input {} left closed, to be tried again: {error}", input.name);
                }
                self.refused.push(input.id);
            }
        }
    }
}

#[derive(Debug, PartialEq)]
struct Plugged {
    appeared: Vec<Listed>,
    gone: Vec<InputId>,
}

fn plugged(open: &[&InputId], listed: &[Listed]) -> Plugged {
    let still_listed = |id: &InputId| listed.iter().any(|input| input.id == *id);
    Plugged {
        appeared: listed.iter().filter(|input| !open.contains(&&input.id)).cloned().collect(),
        gone: open.iter().filter(|id| !still_listed(id)).map(|id| (*id).clone()).collect(),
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
            .filter_map(|input| client.port_name(input).ok().map(|name| Listed { id: InputId(input.id()), name }))
            .collect()
    }

    fn open(&mut self, input: &Listed, port: Port, heard: KeysHeard) -> Result<KeptOpen, String> {
        let midi = MidiInput::new(CLIENT_NAME).map_err(|e| e.to_string())?;
        let found = midi.find_port_by_id(&input.id.0).ok_or_else(|| format!("{} is no longer there", input.name))?;
        let connection = midi
            .connect(&found, INPUT_NAME, move |_stamp, bytes, _| heard(port, bytes), ())
            .map_err(|e| e.to_string())?;
        Ok(Box::new(connection))
    }
}

#[derive(Default)]
struct FakeInputs {
    listed: Vec<Listed>,
    plugged_in: usize,
    refusing: Vec<String>,
    opened: BTreeMap<InputId, Port>,
    heard: Option<KeysHeard>,
}

impl FakeInputs {
    fn plug_in(&mut self, name: &str) {
        self.plugged_in += 1;
        self.listed.push(Listed { id: InputId(format!("fake input {}", self.plugged_in)), name: name.to_string() });
    }

    fn first_named(&self, name: &str) -> Option<&Listed> {
        self.listed.iter().find(|input| input.name == name)
    }
}

#[derive(Clone, Default)]
pub struct FakeKeyboard(Arc<Mutex<FakeInputs>>);

impl FakeKeyboard {
    pub fn named(names: &[&str]) -> Self {
        let keyboard = FakeKeyboard::default();
        names.iter().for_each(|name| keyboard.plug_in(name));
        keyboard
    }

    pub fn refusing(self, names: &[&str]) -> Self {
        locked(&self.0).refusing = owned(names);
        self
    }

    pub fn no_longer_refusing(&self, name: &str) {
        locked(&self.0).refusing.retain(|refusing| refusing != name);
    }

    pub fn plug_in(&self, name: &str) {
        locked(&self.0).plug_in(name);
    }

    pub fn pull_out(&self, name: &str) {
        let mut inputs = locked(&self.0);
        if let Some(gone) = inputs.first_named(name).map(|input| input.id.clone()) {
            inputs.listed.retain(|input| input.id != gone);
            inputs.opened.remove(&gone);
        }
    }

    pub fn send(&self, name: &str, bytes: &[u8]) {
        let sent_to = {
            let inputs = locked(&self.0);
            let port = inputs.first_named(name).and_then(|input| inputs.opened.get(&input.id).copied());
            port.zip(inputs.heard.clone())
        };
        if let Some((port, heard)) = sent_to {
            heard(port, bytes);
        }
    }
}

impl KeyboardInput for FakeKeyboard {
    fn listed(&mut self) -> Vec<Listed> {
        locked(&self.0).listed.clone()
    }

    fn open(&mut self, input: &Listed, port: Port, heard: KeysHeard) -> Result<KeptOpen, String> {
        let mut inputs = locked(&self.0);
        if inputs.refusing.contains(&input.name) {
            return Err(format!("{} would not open", input.name));
        }
        inputs.opened.insert(input.id.clone(), port);
        inputs.heard = Some(heard);
        Ok(Box::new(()))
    }
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveEvent {
    Key(KeyEvent),
    Control(Control),
}

type Sent = Vec<(TrackId, LiveEvent)>;

#[derive(Debug, Clone, Default)]
pub struct KeysRouted {
    readers: Vec<MidiReader>,
    held: BTreeMap<u8, TrackId>,
    sustained: BTreeMap<u8, TrackId>,
    pedal_down: bool,
    pedal_down_on: Vec<TrackId>,
}

fn joined(mut tracks: Vec<TrackId>, showing: Option<TrackId>) -> Vec<TrackId> {
    tracks.extend(showing.filter(|track| !tracks.contains(track)));
    tracks
}

fn keys_to(sent: impl IntoIterator<Item = (TrackId, KeyEvent)>) -> impl Iterator<Item = (TrackId, LiveEvent)> {
    sent.into_iter().map(|(track, key)| (track, LiveEvent::Key(key)))
}

impl KeysRouted {
    pub fn after(mut self, port: Port, bytes: &[u8], showing: Option<TrackId>) -> (KeysRouted, Sent) {
        if self.readers.len() <= port {
            self.readers.resize(port + 1, MidiReader::default());
        }
        let (reader, events) = self.readers[port].read(bytes);
        self.readers[port] = reader;
        let sent = events.into_iter().flat_map(|event| self.routed(event, showing)).collect();
        (self, sent)
    }

    pub fn all_up(self) -> KeysRouted {
        KeysRouted { readers: self.readers, ..KeysRouted::default() }
    }

    fn routed(&mut self, event: MidiEvent, showing: Option<TrackId>) -> Sent {
        match event {
            MidiEvent::Key(key) => keys_to(self.key_routed(key, showing)).collect(),
            MidiEvent::Control(control) => self.control_routed(control, showing),
        }
    }

    fn control_routed(&mut self, control: Control, showing: Option<TrackId>) -> Sent {
        let (to, key_ups) = match control.pedal() {
            Some(Pedal::Down) => (self.pedal_pressed(showing), Vec::new()),
            Some(Pedal::Up) => self.pedal_let_go(showing),
            None => (showing.into_iter().collect(), Vec::new()),
        };
        to.into_iter().map(|track| (track, LiveEvent::Control(control))).chain(keys_to(key_ups)).collect()
    }

    fn key_routed(&mut self, event: KeyEvent, showing: Option<TrackId>) -> Vec<(TrackId, KeyEvent)> {
        match (event, showing) {
            (KeyEvent::Down { pitch, .. }, Some(track)) => self.pressed_on(track, pitch, event),
            (KeyEvent::Down { .. }, None) => Vec::new(),
            (KeyEvent::Up { pitch }, _) => self.let_go(pitch),
        }
    }

    fn pressed_on(&mut self, track: TrackId, pitch: u8, event: KeyEvent) -> Vec<(TrackId, KeyEvent)> {
        let struck_again = self.sustained.remove(&pitch);
        let let_go_elsewhere = self.held.insert(pitch, track).filter(|held_on| *held_on != track);
        struck_again
            .into_iter()
            .chain(let_go_elsewhere)
            .map(|held_on| (held_on, KeyEvent::Up { pitch }))
            .chain([(track, event)])
            .collect()
    }

    fn let_go(&mut self, pitch: u8) -> Vec<(TrackId, KeyEvent)> {
        let Some(held_on) = self.held.remove(&pitch) else { return Vec::new() };
        if self.pedal_down {
            self.sustained.insert(pitch, held_on);
            return Vec::new();
        }
        vec![(held_on, KeyEvent::Up { pitch })]
    }

    fn pedal_pressed(&mut self, showing: Option<TrackId>) -> Vec<TrackId> {
        self.pedal_down = true;
        self.pedal_down_on = joined(mem::take(&mut self.pedal_down_on), showing);
        showing.into_iter().collect()
    }

    fn pedal_let_go(&mut self, showing: Option<TrackId>) -> (Vec<TrackId>, Vec<(TrackId, KeyEvent)>) {
        self.pedal_down = false;
        let to = joined(mem::take(&mut self.pedal_down_on), showing);
        let key_ups = mem::take(&mut self.sustained).into_iter().map(|(pitch, track)| (track, KeyEvent::Up { pitch })).collect();
        (to, key_ups)
    }
}

struct KeysToTracks {
    live_keys: LiveKeys,
    routed: KeysRouted,
    showing: Option<TrackId>,
    recording: Option<TrackId>,
}

impl KeysToTracks {
    fn heard(&mut self, port: Port, bytes: &[u8]) {
        let (routed, sent) = mem::take(&mut self.routed).after(port, bytes, self.recording.or(self.showing));
        self.routed = routed;
        for (track, event) in sent {
            match event {
                LiveEvent::Key(key) => self.live_keys.key(track, key),
                LiveEvent::Control(control) => self.live_keys.control(track, control),
            }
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

    pub fn record_onto(&self, track: TrackId) -> bool {
        let mut keys = locked(&self.0);
        let begun = keys.recording.is_none();
        keys.recording.get_or_insert(track);
        begun
    }

    pub fn recording(&self) -> Option<TrackId> {
        locked(&self.0).recording
    }

    pub fn take_ended(&self) -> Option<TrackId> {
        locked(&self.0).recording.take()
    }

    fn all_up(&self) {
        locked(&self.0).all_up();
    }
}

pub fn play_keys(input: impl KeyboardInput + 'static, live_keys: LiveKeys) -> (KeysShowing, Keyboards) {
    let keys = KeysShowing(Arc::new(Mutex::new(KeysToTracks { live_keys, routed: KeysRouted::default(), showing: None, recording: None })));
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

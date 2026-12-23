use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use saw_plugin_host::audio_unit::{self, AudioUnitPlugin};
use saw_plugin_host::controls::{Outcome, Setter, listing_for_claude, probe};
use saw_plugin_host::{Alongside, Edit, Edited, Frame, Host, NoteAt, Parameter, Plugin, Probed, QUIET_CLOSES_A_STEP, Refused, Reply, Request, Setup};

use crate::common::{LONG_ENOUGH_TO_BE_TOLD, MOST_FRAMES_A_BLOCK, SAMPLE_RATE, loaded_with};

const DELAY_CODES: &str = "aufx:dely:appl";
const EQ_CODES: &str = "aufx:nbeq:appl";
const SETTLED_FOR: Duration = Duration::from_millis(50);
const PUMPED_EVERY: Duration = Duration::from_millis(5);

fn loaded(codes: &str) -> AudioUnitPlugin {
    AudioUnitPlugin::load(codes, Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: MOST_FRAMES_A_BLOCK }).expect("Apple's Audio Unit loads")
}

type Told = Arc<Mutex<Vec<Edit>>>;

fn taken(told: &Told) -> Vec<Edit> {
    std::mem::take(&mut *told.lock().unwrap_or_else(PoisonError::into_inner))
}

fn is_told(told: &Told) -> bool {
    !told.lock().unwrap_or_else(PoisonError::into_inner).is_empty()
}

fn settled_once_told(mut beside: Box<dyn Alongside>, told: Told) -> impl FnMut(&dyn Plugin) {
    move |_plugin| {
        let until = Instant::now() + LONG_ENOUGH_TO_BE_TOLD;
        while !is_told(&told) && Instant::now() < until {
            audio_unit::pump();
            told.lock().unwrap_or_else(PoisonError::into_inner).extend(beside.edits());
            thread::sleep(PUMPED_EVERY);
        }
    }
}

struct TellsWhatSettled {
    unit: AudioUnitPlugin,
    told: Told,
}

impl Plugin for TellsWhatSettled {
    fn render(&mut self, notes: &[NoteAt], audio: &mut [Frame]) {
        self.unit.render(notes, audio);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        self.unit.state()
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.unit.set_state(state)
    }

    fn latency_frames(&self) -> u32 {
        self.unit.latency_frames()
    }

    fn tail_frames(&self) -> u32 {
        self.unit.tail_frames()
    }

    fn reset(&mut self) {
        self.unit.reset();
    }

    fn edits(&mut self) -> Vec<Edit> {
        let mut edits = taken(&self.told);
        edits.extend(self.unit.edits());
        edits
    }

    fn parameters(&self) -> Vec<Parameter> {
        self.unit.parameters()
    }

    fn turn_parameter(&mut self, id: u32, value: f32) -> Result<(), Refused> {
        self.unit.turn_parameter(id, value)
    }
}

impl Probed for TellsWhatSettled {
    fn set_parameter(&mut self, id: u32, value: f32) -> Result<(), Refused> {
        self.unit.set_parameter(id, value)
    }
}

fn named(parameters: &[Parameter], name: &str) -> Parameter {
    parameters.iter().find(|parameter| parameter.name == name).cloned().unwrap_or_else(|| panic!("no {name:?} in {parameters:?}"))
}

fn announced(plugin: &mut dyn Probed, id: u32, value: f32) -> Result<(), Refused> {
    plugin.turn_parameter(id, value)
}

fn unannounced(plugin: &mut dyn Probed, id: u32, value: f32) -> Result<(), Refused> {
    plugin.set_parameter(id, value)
}

fn delays_mix_set(set: Setter) -> Outcome {
    let mut unit = loaded(DELAY_CODES);
    let from = unit.state().expect("a state");
    let mix = named(&unit.parameters(), "Dry/Wet Mix");
    let told = Told::default();
    let mut settled = settled_once_told(unit.alongside().expect("an Audio Unit is heard beside it"), Arc::clone(&told));
    let mut delay = TellsWhatSettled { unit, told };
    let probe = probe(&mut delay, &from, &[mix], set, &mut settled);
    probe.tried[0].outcome.clone().expect("the mix is set")
}

#[test]
fn apples_delay_offers_its_controls_by_name_with_units_and_ranges() {
    let parameters = loaded(DELAY_CODES).parameters();
    let cutoff = named(&parameters, "Lowpass Cutoff Frequency");
    assert_eq!((cutoff.unit.as_str(), cutoff.least, cutoff.most), ("Hz", 10.0, 24_000.0));
    assert_eq!(named(&parameters, "Delay Time").unit, "s");
    assert!(parameters.iter().all(|parameter| parameter.writable), "{parameters:?}");
}

#[test]
fn a_control_set_as_a_window_sets_it_changes_the_sound_and_the_state_and_is_heard() {
    let outcome = delays_mix_set(&mut announced);
    assert!(outcome.state_changed && outcome.sound_changed && outcome.heard, "{outcome:?}");
    assert_eq!(outcome.reads_back, 0.0);
}

#[test]
fn a_control_set_without_announcing_it_changes_the_state_but_is_not_heard() {
    let outcome = delays_mix_set(&mut unannounced);
    assert!(outcome.state_changed && !outcome.heard, "{outcome:?}");
}

#[test]
fn apples_eq_repeats_each_bands_control_names_so_claude_is_told_them_numbered() {
    let parameters = loaded(EQ_CODES).parameters();
    assert!(parameters.iter().filter(|parameter| parameter.name == "Frequency").count() > 1, "{parameters:?}");
    let listing = listing_for_claude(&parameters);
    assert!(listing.contains("\nFrequency 2: "), "{listing}");
}

fn delay_host() -> Host {
    loaded_with(audio_unit::FORMAT, &format!("au:{DELAY_CODES}"))
}

fn host_controls(host: &mut Host) -> Vec<Parameter> {
    match host.answer(Request::Controls) {
        Reply::Controls { controls } => controls,
        other => panic!("controls, not {other:?}"),
    }
}

fn ticked_for_a_while(host: &mut Host) -> Vec<Edited> {
    let until = Instant::now() + QUIET_CLOSES_A_STEP + SETTLED_FOR;
    let mut edited = Vec::new();
    while Instant::now() < until {
        audio_unit::pump();
        host.tick(Instant::now());
        edited.extend(host.take_edited());
        thread::sleep(Duration::from_millis(5));
    }
    edited
}

#[test]
fn the_host_lists_apples_delays_four_controls_by_name() {
    let listed = host_controls(&mut delay_host());
    let names: Vec<&str> = listed.iter().map(|control| control.name.as_str()).collect();
    assert_eq!(listed.len(), 4, "{names:?}");
    assert!(names.contains(&"Delay Time") && names.contains(&"Dry/Wet Mix"), "{names:?}");
}

#[test]
fn the_host_sets_apples_delay_time_announced_and_replies_with_its_new_state_making_no_second_step() {
    let mut host = delay_host();
    let Reply::State { state: before } = host.answer(Request::GetState) else { panic!("a state") };
    let time = named(&host_controls(&mut host), "Delay Time");
    let longer = (time.value + time.most) / 2.0;
    let Reply::ControlsSet { edited } = host.answer(Request::SetControls { settings: vec![(time.id, longer)] }) else { panic!("set") };
    assert_ne!(edited.state, before);
    assert_eq!(named(&host_controls(&mut host), "Delay Time").value, longer);
    let Reply::State { state: after } = host.answer(Request::GetState) else { panic!("a state") };
    assert_eq!(after, edited.state);
    assert_eq!(ticked_for_a_while(&mut host), Vec::new());
}

#[test]
fn a_control_turned_beside_an_audio_unit_is_announced_so_its_window_hears_it() {
    let mut delay = loaded(DELAY_CODES);
    let time = named(&delay.parameters(), "Delay Time");
    let mut alongside = delay.alongside().expect("an Audio Unit is turned beside its render");
    alongside.turn_control(time.id, (time.value + time.most) / 2.0).expect("the delay time turns");
    let until = Instant::now() + SETTLED_FOR * 20;
    let mut heard = Vec::new();
    while heard.is_empty() && Instant::now() < until {
        audio_unit::pump();
        heard = delay.edits();
    }
    assert!(heard.contains(&Edit::Changed), "{heard:?}");
}

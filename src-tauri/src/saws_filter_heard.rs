use saw_core::tool_input::{PluginControlsAsked, TrackChangeAsked};
use saw_core::{Clip, Command, Note, Output, PPQ, PluginRef, Project, Session, Sound, StripKey, StripRunning, TimeSignature, TrackChange};
use saw_engine::{AudioPool, AudioProcessor};

use crate::AppState;
use crate::built_in_effects::{SAWS_FILTER, as_added};
use crate::plugin_helpers::PluginHelpers;
use crate::plugin_scan::PluginsView;
use crate::testing::{app_state_on_an_engine, page_json, saws_filter, with_no_plugin_helper};

const RATE: u32 = 48_000;
const STEREO: usize = 2;
const A_SECOND: usize = RATE as usize;
const BAR: u64 = 4 * PPQ;
const A3: u8 = 57;
const SNARE: u8 = 38;
const MODERATE: u8 = 90;
const HEARD: f32 = 1e-3;
const INAUDIBLE_DB: f32 = 0.1;

fn keys_and_kit() -> Project {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    for (name, sound, pitch) in [("Keys", Sound::Synth, A3), ("Kit", Sound::DrumKit, SNARE)] {
        let clip = project.add_clip(Clip::midi(BAR, vec![Note::new(pitch, 0, BAR / 2, MODERATE)]));
        let track = project.add_track_playing(name, sound);
        project.place_clip(track, clip, 0);
    }
    project
}

fn the_strips(project: &Project) -> [StripKey; 3] {
    [StripKey::Track(project.tracks()[0].id), StripKey::Bus(project.buses()[0].id), StripKey::Master]
}

fn filter_at(mode: u8, resonance: u8, cutoff_hz: f32) -> PluginRef {
    PluginRef { state: [vec![mode, resonance], cutoff_hz.to_le_bytes().to_vec()].concat(), ..saws_filter() }
}

fn with_on_a_track_a_bus_and_the_master(filter: &PluginRef) -> Project {
    let mut session = Session::new(keys_and_kit());
    session.edit(vec![Command::AddBus { name: "Drums".to_string() }]).expect("the bus is made");
    let kit = session.project().tracks()[1].id;
    let bus = session.project().buses()[0].id;
    let mut edits = vec![Command::RouteTrack { track: kit, output: Output::Bus(bus) }];
    edits.extend(the_strips(session.project()).map(|strip| Command::AddEffect { strip, effect: filter.clone() }));
    session.edit(edits).expect("SAW's Filter goes on each");
    session.project().clone()
}

fn without_saws_filter() -> Project {
    let mut project = with_on_a_track_a_bus_and_the_master(&saws_filter());
    for strip in the_strips(&project) {
        project.apply(Command::RemoveEffect { strip, place: 0 }).expect("the filter comes off");
    }
    project
}

struct Playing {
    state: AppState,
    processor: AudioProcessor,
}

impl Playing {
    fn opened_with_nothing_scanned_and_no_plugin_helper(project: Project) -> Playing {
        let (state, processor) = app_state_on_an_engine(Session::new(Project::new(120.0, TimeSignature::new(4, 4))), RATE);
        *state.plugins.lock().unwrap() = PluginHelpers::new(with_no_plugin_helper(RATE));
        crate::replace_session(&state, Session::new(project), None, AudioPool::new(RATE)).expect("the project opens");
        Playing { state, processor }
    }

    fn heard_for_a_second(&mut self) -> Vec<f32> {
        {
            let mut engine = self.state.engine.lock().unwrap();
            engine.seek(0);
            engine.play();
        }
        let mut heard = vec![0.0; A_SECOND * STEREO];
        self.processor.process(&mut heard, STEREO);
        self.state.engine.lock().unwrap().stop();
        heard
    }

    fn what_the_page_is_told(&self) -> serde_json::Value {
        let scan = self.state.scan.lock().unwrap();
        let mut plugins = self.state.plugins.lock().unwrap();
        page_json(PluginsView::of(&scan, &plugins.not_running()))
    }

    fn the_project(&self) -> Project {
        crate::session_taken_now(&self.state.session).unwrap().project().clone()
    }
}

fn heard_with(project: Project) -> Vec<f32> {
    Playing::opened_with_nothing_scanned_and_no_plugin_helper(project).heard_for_a_second()
}

fn loudness(samples: &[f32]) -> f32 {
    (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
}

fn brightness(samples: &[f32]) -> f32 {
    let lefts: Vec<f32> = samples.iter().step_by(STEREO).copied().collect();
    loudness(&lefts.windows(2).map(|pair| pair[1] - pair[0]).collect::<Vec<_>>()) / loudness(&lefts)
}

fn decibels_apart(one: &[f32], other: &[f32]) -> f32 {
    20.0 * (loudness(one) / loudness(other)).log10()
}

#[test]
fn a_new_saws_filter_on_a_track_a_bus_and_the_master_runs_with_nothing_scanned_and_is_not_heard_until_a_knob_moves() {
    let project = with_on_a_track_a_bus_and_the_master(&as_added(SAWS_FILTER.to_string()));
    let mut playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(project.clone());

    let heard = playing.heard_for_a_second();

    let dry = heard_with(without_saws_filter());
    assert!(decibels_apart(&heard, &dry).abs() < INAUDIBLE_DB, "{} dB", decibels_apart(&heard, &dry));
    for strip in the_strips(&project) {
        assert_eq!(playing.state.plugins.lock().unwrap().running_on(&project, strip), StripRunning::Running, "{strip}");
    }
    let told = playing.what_the_page_is_told();
    assert_eq!(told["notRunning"], serde_json::json!([]));
    assert_eq!(told["effects"][1], serde_json::json!({ "id": SAWS_FILTER, "name": "Filter", "maker": "SAW", "kind": "Filter" }));
}

#[test]
fn saws_filter_turned_down_on_a_track_a_bus_or_the_master_darkens_what_is_heard() {
    let dark = filter_at(0, 30, 400.0);
    let dry = heard_with(without_saws_filter());
    for strip in 0..3 {
        let mut project = without_saws_filter();
        project.apply(Command::AddEffect { strip: the_strips(&project)[strip], effect: dark.clone() }).expect("the filter goes on");

        let heard = heard_with(project.clone());

        assert!(heard.iter().any(|sample| sample.abs() > HEARD), "{}", the_strips(&project)[strip]);
        assert!(brightness(&heard) < brightness(&dry) * 0.9, "{}: {} against {}", the_strips(&project)[strip], brightness(&heard), brightness(&dry));
    }
}

#[test]
fn a_project_saved_with_saws_filter_opens_with_nothing_scanned_still_has_it_and_plays_the_same() {
    let dark = filter_at(2, 60, 432.5);
    let project = with_on_a_track_a_bus_and_the_master(&dark);
    let reopened = Project::from_file_text(&project.to_file_text()).expect("a saved project opens");

    for strip in the_strips(&reopened) {
        assert_eq!(reopened.strip(strip).expect("the strip").effects, vec![dark.clone()], "{strip}");
    }
    let heard = heard_with(project);
    assert!(heard.iter().any(|sample| sample.abs() > HEARD));
    assert_eq!(heard_with(reopened), heard);
}

fn filter_on_the_master(session: &Session) -> PluginRef {
    session.project().strip(StripKey::Master).expect("the master").effects[0].clone()
}

#[test]
fn claude_reads_saws_filters_mode_cutoff_and_resonance_and_sets_them_as_one_undo_step_with_a_card() {
    let mut playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(with_on_a_track_a_bus_and_the_master(&as_added(SAWS_FILTER.to_string())));
    let found = playing.state.scan.lock().unwrap().found().to_vec();
    crate::plugin_controls::controls_followed(&playing.state, &found).expect("the controls are followed");
    let open = playing.heard_for_a_second();
    let mut session = crate::session_taken_now(&playing.state.session).unwrap();

    let listed = session.plugin_controls(&PluginControlsAsked { track: String::new(), place: 1, words: String::new() }).expect("the master's effect is listed");
    for shown in ["Mode", "Low-pass, Band-pass, High-pass", "Cutoff", "20000", "Hz", "Resonance"] {
        assert!(listed.contains(shown), "{shown}: {listed}");
    }

    let change = TrackChange::SetPluginControls { track: "", place: 1, said: "Cutoff 400, Resonance 30" };
    let made = session.change_track_with(change, |to_set| crate::plugin_controls::controls_set_through(&mut playing.state.plugins.lock().unwrap(), to_set)).expect("Claude's change is taken");

    assert_eq!(filter_on_the_master(&session), filter_at(0, 30, 400.0));
    assert!(made.changes.iter().any(|line| line.contains("Cutoff 400") && line.contains("Resonance 30")), "{:?}", made.changes);
    drop(session);
    assert!(brightness(&playing.heard_for_a_second()) < brightness(&open) * 0.8, "the sound darkens");

    let mut session = crate::session_taken_now(&playing.state.session).unwrap();
    session.undo().expect("the change undoes");
    assert_eq!(filter_on_the_master(&session), as_added(SAWS_FILTER.to_string()));
}

#[test]
fn claude_sets_saws_filters_mode_by_its_name() {
    let playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(with_on_a_track_a_bus_and_the_master(&filter_at(0, 0, 900.0)));
    let found = playing.state.scan.lock().unwrap().found().to_vec();
    crate::plugin_controls::controls_followed(&playing.state, &found).expect("the controls are followed");
    let mut session = crate::session_taken_now(&playing.state.session).unwrap();

    let change = TrackChange::SetPluginControls { track: "Drums", place: 1, said: "Mode High-pass" };
    session.change_track_with(change, |to_set| crate::plugin_controls::controls_set_through(&mut playing.state.plugins.lock().unwrap(), to_set)).expect("Claude's change is taken");

    let drums = StripKey::Bus(session.project().buses()[0].id);
    assert_eq!(session.project().strip(drums).expect("the bus").effects[0], filter_at(2, 0, 900.0));
}

#[test]
fn saws_filter_added_by_claude_starts_as_a_low_pass_fully_open() {
    let playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(keys_and_kit());
    let change: TrackChangeAsked = serde_json::from_value(serde_json::json!({ "type": "addEffect", "track": "Keys", "plugin": SAWS_FILTER })).expect("Claude's words");

    crate::tools::track_change_asked(&playing.state, change).expect("Claude's change is taken");

    let project = playing.the_project();
    let keys = project.strip(StripKey::Track(project.tracks()[0].id)).expect("Keys");
    assert_eq!(keys.effects, vec![filter_at(0, 0, 20_000.0)]);
}

use saw_core::{Clip, Command, Note, Output, PPQ, PluginRef, Project, Session, Sound, StripKey, StripRunning, TimeSignature};
use saw_engine::{AudioPool, AudioProcessor};

use crate::AppState;
use crate::built_in_effects::SAWS_REVERB;
use crate::plugin_helpers::PluginHelpers;
use crate::plugin_scan::PluginsView;
use crate::testing::{app_state_on_an_engine, page_json, saws_reverb, with_no_plugin_helper};

const RATE: u32 = 48_000;
const STEREO: usize = 2;
const A_SECOND: usize = RATE as usize;
const BAR: u64 = 4 * PPQ;
const A4: u8 = 69;
const KICK: u8 = 36;
const MODERATE: u8 = 90;
const HALF_SIZE_DRY: [u8; 2] = [50, 0];
const HEARD: f32 = 1e-3;

fn is_heard(samples: &[f32]) -> bool {
    samples.iter().any(|sample| sample.abs() > HEARD)
}

fn keys_and_kit() -> Project {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    for (name, sound, pitch) in [("Keys", Sound::Synth, A4), ("Kit", Sound::DrumKit, KICK)] {
        let clip = project.add_clip(Clip::midi(BAR, vec![Note::new(pitch, 0, BAR / 4, MODERATE)]));
        let track = project.add_track_playing(name, sound);
        project.place_clip(track, clip, 0);
    }
    project
}

fn the_strips(project: &Project) -> [StripKey; 3] {
    [StripKey::Track(project.tracks()[0].id), StripKey::Bus(project.buses()[0].id), StripKey::Master]
}

fn with_saws_reverb_on_a_track_a_bus_and_the_master() -> Project {
    let mut session = Session::new(keys_and_kit());
    session.edit(vec![Command::AddBus { name: "Room".to_string() }]).expect("the bus is made");
    let kit = session.project().tracks()[1].id;
    let bus = session.project().buses()[0].id;
    let mut edits = vec![Command::RouteTrack { track: kit, output: Output::Bus(bus) }];
    edits.extend(the_strips(session.project()).map(|strip| Command::AddEffect { strip, effect: saws_reverb() }));
    session.edit(edits).expect("SAW's Reverb goes on each");
    session.project().clone()
}

fn without_saws_reverb() -> Project {
    let mut project = with_saws_reverb_on_a_track_a_bus_and_the_master();
    for strip in the_strips(&project) {
        project.apply(Command::RemoveEffect { strip, place: 0 }).expect("the reverb comes off");
    }
    project
}

fn saved_and_opened_again(project: &Project) -> Project {
    Project::from_file_text(&project.to_file_text()).expect("a saved project opens")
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

    fn heard_for_a_second_and_a_second_after_stop(&mut self) -> Vec<f32> {
        {
            let mut engine = self.state.engine.lock().unwrap();
            engine.seek(0);
            engine.play();
        }
        let mut heard = vec![0.0; A_SECOND * STEREO];
        self.processor.process(&mut heard, STEREO);
        self.state.engine.lock().unwrap().stop();
        let mut after = vec![0.0; A_SECOND * STEREO];
        self.processor.process(&mut after, STEREO);
        heard.extend(after);
        heard
    }

    fn what_the_page_is_told(&self) -> serde_json::Value {
        let scan = self.state.scan.lock().unwrap();
        let mut plugins = self.state.plugins.lock().unwrap();
        page_json(PluginsView::of(&scan, &plugins.not_running()))
    }
}

fn heard_with(project: Project) -> Vec<f32> {
    Playing::opened_with_nothing_scanned_and_no_plugin_helper(project).heard_for_a_second_and_a_second_after_stop()
}

#[test]
fn saws_reverb_on_a_track_a_bus_and_the_master_is_heard_with_nothing_scanned_and_no_plugin_helper() {
    let project = with_saws_reverb_on_a_track_a_bus_and_the_master();
    let mut playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(project.clone());

    let heard = playing.heard_for_a_second_and_a_second_after_stop();

    assert_ne!(heard, heard_with(without_saws_reverb()), "the reverb is heard");
    for strip in the_strips(&project) {
        assert_eq!(playing.state.plugins.lock().unwrap().running_on(&project, strip), StripRunning::Running, "{strip}");
    }
    let told = playing.what_the_page_is_told();
    assert_eq!(told["notRunning"], serde_json::json!([]));
    assert_eq!(told["effects"][0]["id"], SAWS_REVERB);
}

#[test]
fn a_project_saved_with_saws_reverb_opens_with_nothing_scanned_still_has_it_and_plays_the_same() {
    let project = with_saws_reverb_on_a_track_a_bus_and_the_master();
    let reopened = saved_and_opened_again(&project);

    for strip in the_strips(&reopened) {
        assert_eq!(reopened.strip(strip).expect("the strip").effects, vec![saws_reverb()], "{strip}");
    }
    let heard = heard_with(project);
    assert!(is_heard(&heard));
    assert_eq!(heard_with(reopened), heard);
}

#[test]
fn saws_reverb_given_new_settings_is_heard_with_them() {
    let project = with_saws_reverb_on_a_track_a_bus_and_the_master();
    let mut playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(project.clone());

    crate::change(&playing.state, |session| {
        session.edit(the_strips(&project).map(|strip| Command::SetEffect { strip, place: 0, effect: PluginRef { state: HALF_SIZE_DRY.to_vec(), ..saws_reverb() } }).to_vec())
    })
    .expect("the settings are taken");

    let heard = playing.heard_for_a_second_and_a_second_after_stop();
    assert!(is_heard(&heard));
    assert_eq!(heard, heard_with(without_saws_reverb()), "at Mix 0 it is dry");
}

#[test]
fn opening_saws_reverbs_window_says_it_has_none_yet_rather_than_that_it_is_not_running() {
    let project = with_saws_reverb_on_a_track_a_bus_and_the_master();
    let playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(project);

    let opened = playing.state.plugins.lock().unwrap().open_effect_window(StripKey::Master, 0, "Master: Reverb");

    assert_eq!(opened.map_err(|error| error.to_string()), Err("it is built into SAW and has no window of its own yet".to_string()));
}

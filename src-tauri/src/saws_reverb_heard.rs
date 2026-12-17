use saw_core::tool_input::{PluginControlsAsked, TrackChangeAsked};
use saw_core::{Clip, Command, Note, Output, PPQ, PluginRef, Project, SendAmount, Session, Sound, StripKey, StripRunning, TimeSignature, TrackChange};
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

fn claude_asks(playing: &Playing, change: serde_json::Value) {
    let change: TrackChangeAsked = serde_json::from_value(change).expect("Claude's words");
    crate::tools::track_change_asked(&playing.state, change).expect("Claude's change is taken");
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
    let once_glided = A_SECOND / 2 * STEREO..A_SECOND * STEREO;
    let dry = heard_with(without_saws_reverb());
    assert!(heard[once_glided.clone()].iter().zip(&dry[once_glided]).all(|(heard, dry)| (heard - dry).abs() < HEARD), "at Mix 0 it is dry once it has glided there");
}

fn a_tenth_of_a_second_after(playing: &mut Playing) -> Vec<f32> {
    let mut heard = vec![0.0; A_SECOND / 10 * STEREO];
    playing.processor.process(&mut heard, STEREO);
    heard
}

fn a_kick_through(master_effects: Vec<PluginRef>) -> Project {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let clip = project.add_clip(Clip::midi(BAR, vec![Note::new(KICK, 0, BAR / 4, MODERATE)]));
    let kit = project.add_track_playing("Kit", Sound::DrumKit);
    project.place_clip(kit, clip, 0);
    for effect in master_effects {
        project.apply(Command::AddEffect { strip: StripKey::Master, effect }).expect("the effect goes on");
    }
    project
}

fn the_last_frame(heard: &[f32]) -> &[f32] {
    &heard[heard.len() - STEREO..]
}

#[test]
fn saws_reverb_given_new_settings_while_ringing_takes_them_in_place_with_its_tail_ringing_on() {
    let largest = PluginRef { state: vec![100, 100], ..saws_reverb() };
    let mut playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(a_kick_through(vec![largest]));
    let ringing = playing.heard_for_a_second_and_a_second_after_stop();
    assert!(is_heard(the_last_frame(&ringing)), "the reverb rings on after stop");
    assert!(!is_heard(the_last_frame(&heard_with(a_kick_through(Vec::new())))), "the dry kick has died away by then");

    let changed = {
        let mut session = crate::session_taken_now(&playing.state.session).unwrap();
        session.edit(vec![Command::SetEffect { strip: StripKey::Master, place: 0, effect: PluginRef { state: vec![90, 100], ..saws_reverb() } }]).expect("the settings are taken");
        session.project().clone()
    };
    playing.state.plugins.lock().unwrap().follow(&changed, &mut *playing.state.engine.lock().unwrap());

    assert!(is_heard(&a_tenth_of_a_second_after(&mut playing)), "the tail rings on: the reverb was not started again");
}

#[test]
fn the_shell_opens_no_plugin_window_for_saws_reverb_since_saw_draws_its_window() {
    let project = with_saws_reverb_on_a_track_a_bus_and_the_master();
    let playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(project);

    let opened = playing.state.plugins.lock().unwrap().open_effect_window(StripKey::Master, 0, "Master: Reverb");

    assert_eq!(opened.map_err(|error| error.to_string()), Err("SAW draws its window itself".to_string()));
}

fn reverb_on_the_master(session: &Session) -> Vec<u8> {
    session.project().strip(StripKey::Master).expect("the master").effects[0].state.clone()
}

#[test]
fn claude_reads_saws_reverbs_size_and_mix_and_sets_them_as_one_undo_step_with_a_card() {
    let playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(a_kick_through(vec![saws_reverb()]));
    let found = playing.state.scan.lock().unwrap().found().to_vec();
    crate::plugin_controls::controls_followed(&playing.state, &found).expect("the controls are followed");
    let mut session = crate::session_taken_now(&playing.state.session).unwrap();

    let listed = session.plugin_controls(&PluginControlsAsked { track: String::new(), place: 1, words: String::new() }).expect("the master's effect is listed");
    assert!(listed.contains("Size") && listed.contains("Mix") && listed.contains("50"), "{listed}");

    let change = TrackChange::SetPluginControls { track: "", place: 1, said: "Size 30, Mix 20" };
    let made = session.change_track_with(change, |to_set| crate::plugin_controls::controls_set_through(&mut playing.state.plugins.lock().unwrap(), to_set)).expect("Claude's change is taken");

    assert_eq!(reverb_on_the_master(&session), vec![30, 20]);
    assert!(made.changes.iter().any(|line| line.contains("Size 30") && line.contains("Mix 20")), "{:?}", made.changes);
    session.undo().expect("the change undoes");
    assert_eq!(reverb_on_the_master(&session), Vec::<u8>::new());
}

#[test]
fn claude_sets_saws_reverbs_size_and_mix_on_a_bus_by_the_bus_name() {
    let playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(with_saws_reverb_on_a_track_a_bus_and_the_master());
    let found = playing.state.scan.lock().unwrap().found().to_vec();
    crate::plugin_controls::controls_followed(&playing.state, &found).expect("the controls are followed");
    let mut session = crate::session_taken_now(&playing.state.session).unwrap();
    let room = StripKey::Bus(session.project().buses()[0].id);

    let listed = session.plugin_controls(&PluginControlsAsked { track: "Room".to_string(), place: 1, words: String::new() }).expect("the bus's effect is listed");
    assert!(listed.contains("Size") && listed.contains("Mix"), "{listed}");
    assert!(session.plugin_controls_in_words().contains("the bus \"Room\""), "{}", session.plugin_controls_in_words());

    let change = TrackChange::SetPluginControls { track: "Room", place: 1, said: "Mix 100" };
    session.change_track_with(change, |to_set| crate::plugin_controls::controls_set_through(&mut playing.state.plugins.lock().unwrap(), to_set)).expect("Claude's change is taken");

    assert_eq!(session.project().strip(room).expect("the bus").effects[0].state, vec![50, 100]);
}

#[test]
fn saws_reverb_added_by_claude_starts_at_size_50_and_mix_40() {
    let playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(keys_and_kit());

    claude_asks(&playing, serde_json::json!({ "type": "addEffect", "track": "Keys", "plugin": SAWS_REVERB }));

    let project = crate::session_taken_now(&playing.state.session).unwrap().project().clone();
    let keys = project.strip(StripKey::Track(project.tracks()[0].id)).expect("Keys");
    assert_eq!(keys.effects, vec![PluginRef { state: vec![50, 40], ..saws_reverb() }]);
}

#[test]
fn saws_reverb_saved_untouched_or_at_another_mix_reopens_with_the_mix_it_was_saved_with() {
    for saved in [saws_reverb(), PluginRef { state: vec![50, 70], ..saws_reverb() }, PluginRef { state: vec![50, 40], ..saws_reverb() }] {
        let mut project = keys_and_kit();
        project.apply(Command::AddEffect { strip: StripKey::Master, effect: saved.clone() }).expect("the effect goes on");

        let reopened = saved_and_opened_again(&project);

        let effect = &reopened.strip(StripKey::Master).expect("the master").effects[0];
        let mix = |plugin: &PluginRef| crate::built_in_effects::built_in_controls(plugin).expect("SAW's Reverb")[1].value;
        assert_eq!(mix(effect), mix(&saved), "{saved:?}");
        assert_eq!(effect, &saved);
    }
}

#[test]
fn with_no_reverb_plugin_scanned_claudes_recipe_makes_a_reverb_bus_with_saws_reverb_all_wet_and_sends_keys_to_it() {
    let mut playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(keys_and_kit());

    claude_asks(&playing, serde_json::json!({ "type": "addBus", "name": "Reverb" }));
    claude_asks(&playing, serde_json::json!({ "type": "addEffect", "track": "Reverb", "plugin": SAWS_REVERB }));
    claude_asks(&playing, serde_json::json!({ "type": "setPluginControls", "track": "Reverb", "place": 1, "controls": "Mix 100" }));
    claude_asks(&playing, serde_json::json!({ "type": "setSend", "track": "Keys", "to": "Reverb", "amount": 25 }));

    let project = crate::session_taken_now(&playing.state.session).unwrap().project().clone();
    let reverb = project.buses()[0].clone();
    assert_eq!(reverb.name, "Reverb");
    let bus = project.strip(StripKey::Bus(reverb.id)).expect("the bus");
    assert_eq!(bus.effects, vec![PluginRef { state: vec![50, 100], ..saws_reverb() }], "SAW's Reverb, all wet");
    let keys = project.strip(StripKey::Track(project.tracks()[0].id)).expect("Keys");
    assert_eq!(keys.sends.iter().map(|send| (send.bus, send.amount)).collect::<Vec<_>>(), vec![(reverb.id, SendAmount::of(25).unwrap())]);
    assert_eq!(playing.state.plugins.lock().unwrap().running_on(&project, StripKey::Bus(reverb.id)), StripRunning::Running);
    assert_ne!(playing.heard_for_a_second_and_a_second_after_stop(), heard_with(keys_and_kit()), "the reverb is heard");
}

use saw_core::{Automated, Command, ControlId, CurveEdit, KnobScale, PPQ, PluginRef, Project, Session, StripKey, StripRunning, TrackChange, Which};
use saw_engine::Filter;
use saw_core::tool_input::PluginControlsAsked;

use crate::built_in_effects::{SAWS_FILTER, as_added};
use crate::testing::three_strips::{KeysAndKit, the_strips, with_the_first_effect_off_each_strip};
use crate::testing::{Playing, saws_filter, saws_filter_at, saws_filter_wobbling};

const STEREO: usize = 2;
const A3: u8 = 57;
const SNARE: u8 = 38;
const HEARD: f32 = 1e-3;
const INAUDIBLE_DB: f32 = 0.1;
const HALF_AN_EIGHTH_AT_120_BPM: usize = 6_000;
const KEYS_AND_KIT: KeysAndKit = KeysAndKit { keys: A3, kit: SNARE, notes_last: 2 * PPQ };

fn with_on_a_track_a_bus_and_the_master(filter: &PluginRef) -> Project {
    KEYS_AND_KIT.with_on_a_track_a_bus_and_the_master("Drums", filter)
}

fn without_saws_filter() -> Project {
    with_the_first_effect_off_each_strip(with_on_a_track_a_bus_and_the_master(&saws_filter()))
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

fn halves_of_each_eighth(samples: &[f32], half: usize) -> Vec<f32> {
    samples.chunks(HALF_AN_EIGHTH_AT_120_BPM * STEREO).skip(half).step_by(2).flatten().copied().collect()
}

fn dipped_against_open(samples: &[f32]) -> f32 {
    brightness(&halves_of_each_eighth(samples, 1)) / brightness(&halves_of_each_eighth(samples, 0))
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
    assert_eq!(told["effects"][1], serde_json::json!({ "id": SAWS_FILTER, "name": "Filter", "maker": "SAW", "kind": "Filter", "drawn": true }));
}

#[test]
fn saws_filter_turned_down_on_a_track_a_bus_or_the_master_darkens_what_is_heard() {
    let dark = saws_filter_at(0, 30, 400.0);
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
    let dark = saws_filter_at(2, 60, 432.5);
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
    playing.follow_the_controls();
    let open = playing.heard_for_a_second();
    let mut session = crate::session_taken_now(&playing.state.session).unwrap();

    let listed = session.plugin_controls(&PluginControlsAsked { track: String::new(), place: 1, words: String::new() }).expect("the master's effect is listed");
    for shown in ["Mode", "Low-pass, Band-pass, High-pass", "Cutoff", "20000", "Hz", "Resonance"] {
        assert!(listed.contains(shown), "{shown}: {listed}");
    }

    let change = TrackChange::SetPluginControls { track: "", place: 1, said: "Cutoff 400, Resonance 30" };
    let made = playing.claude_sets(&mut session, change);

    assert_eq!(filter_on_the_master(&session), saws_filter_at(0, 30, 400.0));
    assert!(made.changes.iter().any(|line| line.contains("Cutoff 400") && line.contains("Resonance 30")), "{:?}", made.changes);
    drop(session);
    assert!(brightness(&playing.heard_for_a_second()) < brightness(&open) * 0.8, "the sound darkens");

    let mut session = crate::session_taken_now(&playing.state.session).unwrap();
    session.undo().expect("the change undoes");
    assert_eq!(filter_on_the_master(&session), as_added(SAWS_FILTER.to_string()));
}

#[test]
fn claude_reads_saws_filters_wobble_and_sets_its_rate_depth_and_shape_by_name_as_one_undo_step_with_a_card_and_it_is_heard() {
    let mut playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(with_on_a_track_a_bus_and_the_master(&as_added(SAWS_FILTER.to_string())));
    playing.follow_the_controls();
    let still = playing.heard_for_a_second();
    let mut session = crate::session_taken_now(&playing.state.session).unwrap();

    let listed = session.plugin_controls(&PluginControlsAsked { track: String::new(), place: 1, words: String::new() }).expect("the master's effect is listed");
    for shown in ["Wobble Rate", "Off, 1/1, 1/2, 1/4, 1/8, 1/16, 1/4T, 1/8T, 1/16T, 1/8.", "Wobble Depth", "Wobble Shape", "Sine, Triangle, Saw down, Square"] {
        assert!(listed.contains(shown), "{shown}: {listed}");
    }

    let before = session.done_step_ids().len();
    let change = TrackChange::SetPluginControls { track: "", place: 1, said: "Wobble Rate 1/8, Wobble Depth 70, Wobble Shape Square" };
    let made = playing.claude_sets(&mut session, change);

    assert_eq!(filter_on_the_master(&session), saws_filter_wobbling(0, 0, 20_000.0, [4, 70, 3]));
    assert_eq!(session.done_step_ids().len(), before + 1, "one undo step");
    assert!(made.changes.iter().any(|line| line.contains("Wobble Rate 1/8") && line.contains("Wobble Depth 70")), "{:?}", made.changes);
    drop(session);
    let wobbling = playing.heard_for_a_second();
    assert!(dipped_against_open(&wobbling) < dipped_against_open(&still) * 0.6, "the wobble is heard: {} against {} still", dipped_against_open(&wobbling), dipped_against_open(&still));

    let mut session = crate::session_taken_now(&playing.state.session).unwrap();
    session.undo().expect("the change undoes");
    assert_eq!(filter_on_the_master(&session), as_added(SAWS_FILTER.to_string()));
}

#[test]
fn the_shell_opens_no_plugin_window_for_saws_filter_since_saw_draws_its_window() {
    let playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(with_on_a_track_a_bus_and_the_master(&saws_filter()));

    let opened = playing.state.plugins.lock().unwrap().open_effect_window(StripKey::Master, 0, "Master: Filter");

    assert_eq!(opened.map_err(|error| error.to_string()), Err("SAW draws its window itself".to_string()));
}

#[test]
fn claude_sets_saws_filters_mode_by_its_name() {
    let playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(with_on_a_track_a_bus_and_the_master(&saws_filter_at(0, 0, 900.0)));
    playing.follow_the_controls();
    let mut session = crate::session_taken_now(&playing.state.session).unwrap();

    let change = TrackChange::SetPluginControls { track: "Drums", place: 1, said: "Mode High-pass" };
    playing.claude_sets(&mut session, change);

    let drums = StripKey::Bus(session.project().buses()[0].id);
    assert_eq!(session.project().strip(drums).expect("the bus").effects[0], saws_filter_at(2, 0, 900.0));
}

#[test]
fn saws_filter_added_by_claude_starts_as_a_low_pass_fully_open() {
    let playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(KEYS_AND_KIT.project());

    playing.claude_asks(serde_json::json!({ "type": "addEffect", "track": "Keys", "plugin": SAWS_FILTER }));

    let project = crate::session_taken_now(&playing.state.session).unwrap().project().clone();
    let keys = project.strip(StripKey::Track(project.tracks()[0].id)).expect("Keys");
    assert_eq!(keys.effects, vec![saws_filter_at(0, 0, 20_000.0)]);
}

const HELD_LOW: f32 = 0.3;

fn held_low_hz() -> f32 {
    KnobScale::logarithmic(20.0, 20_000.0).units_at(HELD_LOW)
}

fn cutoff_curve_of(project: &Project, strip: StripKey, place: usize) -> Automated {
    Automated::Control { strip, effect: project.strip(strip).expect("the strip").effect_slots[place].id, control: ControlId(Filter::CUTOFF) }
}

fn with_its_cutoff_held_low(mut project: Project, strip: StripKey, place: usize) -> Project {
    project.apply(Command::EditCurve { of: cutoff_curve_of(&project, strip, place), edit: CurveEdit::Add { tick: 0, value: HELD_LOW } }).expect("the point is drawn");
    project
}

fn with_saved(mut project: Project, strip: StripKey, place: usize, effect: PluginRef) -> Project {
    project.apply(Command::SetEffect { strip, place, effect }).expect("the filter is set");
    project
}

#[test]
fn a_curve_on_saws_filters_cutoff_on_a_track_a_bus_or_the_master_sounds_as_that_cutoff_saved_and_cleared_gives_the_saved_cutoff_back() {
    let open = with_on_a_track_a_bus_and_the_master(&as_added(SAWS_FILTER.to_string()));
    let heard_open = heard_with(open.clone());
    for strip in the_strips(&open) {
        let mut curved = with_its_cutoff_held_low(open.clone(), strip, 0);

        let heard = heard_with(curved.clone());

        assert_ne!(heard, heard_open, "{strip}: the curve is heard");
        assert_eq!(heard, heard_with(with_saved(open.clone(), strip, 0, saws_filter_at(0, 0, held_low_hz()))), "{strip}: as if saved there");
        curved.apply(Command::EditCurve { of: cutoff_curve_of(&curved, strip, 0), edit: CurveEdit::Delete { tick: 0, which: Which::First } }).expect("the curve is cleared");
        assert_eq!(heard_with(curved), heard_open, "{strip}: cleared");
    }
}

#[test]
fn a_curve_on_the_second_of_two_saws_filters_moves_that_one_though_the_first_is_off() {
    let mut project = KEYS_AND_KIT.project();
    let keys = StripKey::Track(project.tracks()[0].id);
    for _ in 0..2 {
        project.apply(Command::AddEffect { strip: keys, effect: as_added(SAWS_FILTER.to_string()) }).expect("the filter goes on");
    }
    project.apply(Command::SwitchEffect { strip: keys, place: 0, on: false }).expect("the first goes off");

    let heard = heard_with(with_its_cutoff_held_low(project.clone(), keys, 1));

    assert_ne!(heard, heard_with(project.clone()));
    assert_eq!(heard, heard_with(with_saved(project, keys, 1, saws_filter_at(0, 0, held_low_hz()))));
}

#[test]
fn a_curve_on_saws_filter_after_a_plugin_that_could_not_start_moves_saws_filter() {
    let mut project = KEYS_AND_KIT.project();
    let keys = StripKey::Track(project.tracks()[0].id);
    for effect in [PluginRef { id: "fake:missing".to_string(), state: Vec::new() }, as_added(SAWS_FILTER.to_string())] {
        project.apply(Command::AddEffect { strip: keys, effect }).expect("the effect goes on");
    }

    let heard = heard_with(with_its_cutoff_held_low(project.clone(), keys, 1));

    assert_ne!(heard, heard_with(project.clone()));
    assert_eq!(heard, heard_with(with_saved(project, keys, 1, saws_filter_at(0, 0, held_low_hz()))));
}

#[test]
fn claude_writes_a_curve_on_saws_filters_cutoff_in_hz_with_a_card_naming_the_filter_and_its_knob_it_is_heard_and_undo_takes_it_back() {
    let open = with_on_a_track_a_bus_and_the_master(&as_added(SAWS_FILTER.to_string()));
    let mut playing = Playing::opened_with_nothing_scanned_and_no_plugin_helper(open.clone());
    playing.follow_the_controls();
    let heard_open = playing.heard_for_a_second();
    let asked = serde_json::json!({ "type": "setCurve", "track": "", "setting": "control", "to": "Cutoff", "place": 1, "points": [{ "at": "1", "value": "400 Hz", "bend": 0 }] });

    let made = crate::tools::track_change_asked(&playing.state, serde_json::from_value(asked).expect("Claude's words")).expect("the curve is written");

    let summary = serde_json::to_value(made).expect("the result")["summary"].as_str().unwrap_or_default().to_string();
    assert!(summary.contains("Cutoff curve of \"Filter\", effect 1 on the master: 400 Hz at 1.1.000"), "{summary}");
    let session = crate::session_taken_now(&playing.state.session).unwrap();
    let held = session.project().curve(cutoff_curve_of(session.project(), StripKey::Master, 0)).expect("the curve").points()[0].value;
    assert!((KnobScale::logarithmic(20.0, 20_000.0).units_at(held) - 400.0).abs() < 0.01, "{held}");
    drop(session);
    let heard = playing.heard_for_a_second();
    assert!(brightness(&heard) < brightness(&heard_open) * 0.8, "{} against {}", brightness(&heard), brightness(&heard_open));

    crate::session_taken_now(&playing.state.session).unwrap().undo().expect("the curve undoes");
    assert_eq!(crate::session_taken_now(&playing.state.session).unwrap().project().curve(cutoff_curve_of(&open, StripKey::Master, 0)).map(|curve| curve.points().len()), Some(0));
}

use std::time::SystemTime;

use saw_core::{Clip, Command, ControlsChanged, ControlsOf, ControlsToSet, Note, PPQ, PluginControl, PluginControls, NO_PLUGINS_RUNNING, PluginPlace, PluginRef, HeldIn, Project, Proposer, Session, TimeSignature};
use serde_json::{Value, json};

use crate::answers::{Asked, ControlsAnswered, answer};
use crate::changing::controls_wanted;
use crate::core_table::every_placeholder_of_with;

const BAR: u64 = 4 * PPQ;
const C4: u8 = 60;
const DELAY: &str = "au:aufx:dely:appl";

fn session() -> Session {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.apply(Command::SetLength { bars: 8 }).unwrap();
    let track = p.add_track("Synth");
    let clip = p.add_clip(Clip::midi(8 * BAR, vec![Note::new(C4, 0, PPQ, 100)]));
    p.place_clip(track, clip, 0);
    Session::new(p)
}

fn called_by(s: &mut Session, by: &Proposer, tool: &str, fields: Value) -> Result<String, String> {
    answer(s, &Asked { tool, fields: &fields, by, at: SystemTime::now(), seen: None, recording: false, controls: None })
}

fn called(s: &mut Session, tool: &str, fields: Value) -> Result<String, String> {
    called_by(s, &Proposer::App("Cursor".to_string()), tool, fields)
}

#[test]
fn an_added_audio_track_is_said_to_stay_empty() {
    let mut s = session();

    let told = called(&mut s, "change_track", json!({ "operation": "add", "sound": "audio" })).unwrap();

    assert!(told.ends_with("It is an audio track: it holds no notes and stays empty until the user imports audio, so write no notes on it."), "{told}");
}

#[test]
fn an_app_moves_a_track_up_the_list_with_change_track() {
    let mut s = session();
    called(&mut s, "change_track", json!({ "operation": "add", "sound": "bass", "name": "Bass" })).unwrap();

    let told = called(&mut s, "change_track", json!({ "operation": "move", "track": "Bass", "amount": 1 })).unwrap();

    let names: Vec<&str> = s.project().tracks().iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Bass", "Synth"]);
    assert!(told.contains("Moved the track \"Bass\" to place 1 (it was in place 2)"), "{told}");
}

#[test]
fn an_app_is_refused_a_plugin_or_an_effect_on_a_track_and_nothing_changes() {
    let mut s = session();
    let refused = "INVALID_INPUT: change_track's set_plugin, clear_plugin, add_effect, remove_effect, move_effect, effect_off and effect_on are not offered to outside apps: the user picks a track's or the master's plugins in SAW.";

    let set = called(&mut s, "change_track", json!({ "operation": "set_plugin", "track": "Synth", "plugin": "au:aumu:Smpl:ACME" }));
    let cleared = called(&mut s, "change_track", json!({ "operation": "clear_plugin", "track": "Synth" }));
    let added = called(&mut s, "change_track", json!({ "operation": "add_effect", "track": "Synth", "plugin": "au:aufx:Echo:ACME" }));
    let removed = called(&mut s, "change_track", json!({ "operation": "remove_effect", "track": "Synth", "amount": 1 }));
    let switched = called(&mut s, "change_track", json!({ "operation": "effect_off", "track": "Synth", "amount": 1 }));

    assert!([set, cleared, added, removed, switched].iter().all(|answer| answer == &Err(refused.to_string())));
    assert_eq!((&s.project().tracks()[0].instrument, s.project().tracks()[0].strip.effects.len()), (&None, 0));
}

#[test]
fn an_app_is_refused_an_effect_on_the_master_as_on_a_track_and_nothing_changes() {
    let mut s = session();
    let refused = Err("INVALID_INPUT: change_track's set_plugin, clear_plugin, add_effect, remove_effect, move_effect, effect_off and effect_on are not offered to outside apps: the user picks a track's or the master's plugins in SAW.".to_string());

    let added = called(&mut s, "change_track", json!({ "operation": "add_effect", "track": "", "plugin": "au:aufx:Echo:ACME" }));
    let added_with_no_track = called(&mut s, "change_track", json!({ "operation": "add_effect", "plugin": "au:aufx:Echo:ACME" }));
    let switched = called(&mut s, "change_track", json!({ "operation": "effect_on", "track": "", "amount": 1 }));
    let moved = called(&mut s, "change_track", json!({ "operation": "move_effect", "track": "", "amount": 1, "name": "" }));

    assert_eq!([added, added_with_no_track, switched, moved], [refused.clone(), refused.clone(), refused.clone(), refused]);
    assert!(s.project().strip(saw_core::StripKey::Master).unwrap().effects.is_empty());
}

#[test]
fn an_app_writes_a_curve_at_a_beat_moves_a_point_and_clears_it_with_change_track() {
    let mut s = session();
    let fade_in = json!([{ "at": "1", "value": 0 }, { "at": "4.3", "value": 100 }]);

    let told = called(&mut s, "change_track", json!({ "operation": "set_curve", "track": "Synth", "setting": "volume", "points": fade_in })).unwrap();
    let synth = s.project().tracks()[0].id;
    let moved = called(&mut s, "change_track", json!({ "operation": "change_point", "track": "Synth", "setting": "volume", "points": [{ "at": "4.3.000", "value": 100 }, { "at": "5", "value": 100 }] })).unwrap();
    let points = s.project().curve(saw_core::Automated::Volume(synth)).unwrap().points().len();
    let cleared = called(&mut s, "change_track", json!({ "operation": "set_curve", "setting": "volume", "track": "Synth", "points": [] })).unwrap();

    assert!(told.starts_with("Done: Volume curve on \"Synth\": 0% at 1.1.000 → 100% at 4.3.000."), "{told}");
    assert!(moved.starts_with("Done: Volume curve on \"Synth\": moved 100% at 4.3.000 to 100% at 5.1.000."), "{moved}");
    assert_eq!(points, 2);
    assert!(cleared.starts_with("Done: Cleared the volume curve on \"Synth\"."), "{cleared}");
}

#[test]
fn an_app_bends_a_ramp_as_it_writes_a_curve() {
    let mut s = session();
    let gentle_fade_in = json!([{ "at": "1", "value": 0, "bend": -50 }, { "at": "5", "value": 100 }]);

    let told = called(&mut s, "change_track", json!({ "operation": "set_curve", "track": "Synth", "setting": "volume", "points": gentle_fade_in })).unwrap();

    assert!(told.starts_with("Done: Volume curve on \"Synth\": 0% at 1.1.000 (ramp bent down 50%) → 100% at 5.1.000."), "{told}");
    let synth = s.project().tracks()[0].id;
    assert_eq!(s.project().curve(saw_core::Automated::Volume(synth)).unwrap().points()[0].bend, -0.5);
}

#[test]
fn an_app_changes_a_tracks_sound_settings_and_the_overview_says_which_differ() {
    let mut s = session();

    let told = called(&mut s, "change_track", json!({ "operation": "set_sound_settings", "track": "Synth", "sound_settings": "brightness 1200" })).unwrap();

    assert!(told.starts_with("Done: Sound settings of \"Synth\": brightness 2500 → 1200."), "{told}");
    assert!(s.project().overview().contains("sound settings changed from Synth's: brightness 1200 (Synth's 2500)"));
}

#[test]
fn shortening_the_project_past_an_open_proposal_says_it_was_set_aside() {
    let mut s = session();
    called(&mut s, "write_notes", json!({ "track": "Synth", "start_bar": 8, "end_bar": 8, "notes": "8.1.000 G4 1/4 v100", "summary": "A G." })).unwrap();

    let told = called(&mut s, "set_project", json!({ "length_bars": 4 })).unwrap();

    assert!(told.ends_with("The proposal that was open (number 1) was set aside; the user can bring it back."), "{told}");
}

#[test]
fn a_change_after_the_apps_proposal_was_accepted_says_so_first() {
    let mut s = session();
    called(&mut s, "write_notes", json!({ "track": "Synth", "start_bar": 2, "end_bar": 2, "notes": "2.1.000 G4 1/4 v100", "summary": "A G." })).unwrap();
    s.accept(1).unwrap();

    let told = called(&mut s, "mix_track", json!({ "track": "Synth", "volume": 50 })).unwrap();

    assert!(told.starts_with("The user accepted your last proposal, number 1"), "{told}");
    assert!(told.ends_with("Done: Volume \"Synth\" 100% → 50%. It took effect at once and the user sees it in SAW's track list. It is not an undo step: to take it back, set it back."), "{told}");
}

#[test]
fn a_bad_request_gets_the_shared_checks_refusal() {
    let mut s = session();

    let refused = called(&mut s, "mix_track", json!({ "track": "Synth" })).unwrap_err();

    assert!(refused.starts_with("INVALID_INPUT: mix_track needs track (its name) and at least one of muted"), "{refused}");
}

#[test]
fn saws_assistant_is_not_an_app_and_changes_nothing_here() {
    let mut s = session();

    let refused = called_by(&mut s, &Proposer::Assistant, "set_project", json!({ "tempo_bpm": 90 })).unwrap_err();

    assert_eq!(refused, "INVALID_INPUT: these tools work for an outside app, and the asker is not one.");
    assert_eq!(s.project().tempo_bpm(), 120.0);
}

#[test]
fn the_placeholders_a_refusal_names_leave_a_field_alone() {
    let mut s = session();

    let told = called(&mut s, "change_clip", json!({ "operation": "resize", "track": "Synth", "bar": 1, "start_bar": 0, "end_bar": 4, "to_bar": 0, "to_track": "", "name": "" }));
    let set = called(&mut s, "set_project", json!({ "length_bars": 0, "tempo_bpm": 100, "cycle_start_bar": 0, "cycle_end_bar": 0 }));

    assert!(told.as_ref().is_ok_and(|told| told.starts_with("Done: ")), "{told:?}");
    assert_eq!(set, Ok("Done: Tempo 120 → 100 bpm. It took effect at once: the user hears it, sees it in SAW and can undo it there.".to_string()));
}

#[test]
fn an_outside_app_can_loop_a_clip_and_unloop_it() {
    let mut s = session();
    let mut clip = |fields: serde_json::Value| called(&mut s, "change_clip", fields);

    clip(json!({ "operation": "resize", "track": "Synth", "bar": 1, "end_bar": 1 })).unwrap();
    let looped = clip(json!({ "operation": "loop", "track": "Synth", "bar": 1, "end_bar": 4 }));
    let unlooped = clip(json!({ "operation": "unloop", "track": "Synth", "bar": 3 }));

    assert!(looped.as_ref().is_ok_and(|told| told.contains("now loops to bar 4")), "{looped:?}");
    assert!(unlooped.as_ref().is_ok_and(|told| told.contains("no longer loops")), "{unlooped:?}");
}

#[test]
fn a_volume_of_0_still_silences_the_track() {
    let mut s = session();

    called(&mut s, "mix_track", json!({ "track": "Synth", "volume": 0, "muted": "" })).unwrap();

    assert_eq!(s.project().tracks()[0].strip.volume, 0.0);
}

#[test]
fn a_whole_number_past_any_bound_is_refused_and_the_session_still_takes_changes() {
    use crate::server::OpenSession;
    let open = std::sync::Mutex::new(session());
    let fields = json!({ "target": "bars", "track": "Synth", "start_bar": 1, "end_bar": 1, "operation": "move", "step": "1/16", "count": i64::MIN, "summary": "x" });

    let answered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| open.change(|s| called(s, "transform_notes", fields), |answered, _| answered, |answered| answered)));

    assert!(matches!(&answered, Ok(Ok(Err(refused))) if refused.starts_with("INVALID_INPUT")), "{answered:?}");
    assert!(!open.is_poisoned());
}

#[test]
fn looping_a_clip_shorter_than_a_beat_is_refused_and_the_project_still_saves() {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.apply(Command::SetLength { bars: 8 }).unwrap();
    let vocals = p.add_track("Vocals");
    let blip = p.add_clip(Clip::midi(PPQ - 1, vec![Note::new(C4, 0, PPQ / 4, 100)]));
    p.place_clip(vocals, blip, 0);
    let mut s = Session::new(p);

    let answered = called(&mut s, "change_clip", json!({ "operation": "loop", "track": "Vocals", "bar": 1, "end_bar": 8 }));

    assert!(answered.as_ref().is_err_and(|refused| refused.contains("shorter than a beat")), "{answered:?}");
    assert!(Project::from_file_text(&s.project().to_file_text()).is_ok());
}

#[test]
fn a_mix_change_is_said_to_be_an_undo_step_only_while_the_user_has_made_it_one() {
    let mut s = session();
    let off = called(&mut s, "mix_track", json!({ "track": "Synth", "volume": 50 })).unwrap();
    s.set_mix_changes_undoable(true);

    let on = called(&mut s, "mix_track", json!({ "track": "Synth", "volume": 40 })).unwrap();

    assert!(off.ends_with("It is not an undo step: to take it back, set it back."), "{off}");
    assert!(on.ends_with("Done: Volume \"Synth\" 50% → 40%. It took effect at once and the user sees it in SAW's track list. It is one undo step: the user can undo it in SAW."), "{on}");
    assert_eq!(s.done_step_ids().len(), 1);
}

fn with_a_delay_read() -> (Session, saw_core::TrackId) {
    let mut s = session();
    let track = s.project().tracks()[0].id;
    s.edit(vec![Command::AddEffect { strip: saw_core::StripKey::Track(track), effect: PluginRef { id: DELAY.to_string(), state: vec![1] } }]).unwrap();
    let delay_time = PluginControl { id: 0, name: "Delay Time".to_string(), unit: "s".to_string(), least: 0.0, most: 2.0, value: 1.0, value_names: Vec::new(), logarithmic: false };
    s.know_plugin_controls(PluginControls { read: vec![ControlsOf { held_in: HeldIn::EffectSlot(s.project().tracks()[0].strip.effect_slots[0].id), plugin: DELAY.to_string(), name: "AUDelay".to_string(), controls: vec![delay_time] }] });
    (s, track)
}

fn set_delay_time(fields: &Value) -> Asked<'_> {
    Asked { tool: "change_track", fields, by: &CURSOR, at: SystemTime::now(), seen: None, recording: false, controls: None }
}

static CURSOR: std::sync::LazyLock<Proposer> = std::sync::LazyLock::new(|| Proposer::App("Cursor".to_string()));

#[test]
fn an_app_sets_a_plugins_controls_through_saws_plugins_as_one_step() {
    let (mut s, track) = with_a_delay_read();
    let fields = json!({ "operation": "set_plugin_controls", "track": "Synth", "amount": 1, "controls": "Delay Time 0.5" });
    let wanted = controls_wanted(&s, &set_delay_time(&fields)).expect("the app's set is wanted of the plugin");
    let set = Command::SetEffect { strip: saw_core::StripKey::Track(track), place: 0, effect: PluginRef { id: DELAY.to_string(), state: vec![2] } };
    let answered = ControlsAnswered { asked: wanted.clone(), changed: Ok(ControlsChanged { window_edits: Vec::new(), set }) };

    let told = answer(&mut s, &Asked { controls: Some(&answered), ..set_delay_time(&fields) }).unwrap();

    assert!(told.starts_with("Done: Controls of \"AUDelay\", effect 1 on \"Synth\": Delay Time 0.5 s (was 1 s)."), "{told}");
    let held_in = HeldIn::EffectSlot(s.project().tracks()[0].strip.effect_slots[0].id);
    assert_eq!(wanted.to_set, ControlsToSet { strip: saw_core::StripKey::Track(track), place: PluginPlace::Effect(0), held_in, plugin: DELAY.to_string(), settings: vec![(0, 0.5)] });
    assert_eq!(s.project().tracks()[0].strip.effects[0].state, vec![2]);
}

#[test]
fn nothing_is_wanted_of_the_plugin_when_the_app_must_wait_names_no_control_or_is_not_an_app() {
    let (s, _) = with_a_delay_read();
    let fields = json!({ "operation": "set_plugin_controls", "track": "Synth", "amount": 1, "controls": "Delay Time 0.5" });
    let not_listed = json!({ "operation": "set_plugin_controls", "track": "Synth", "amount": 1, "controls": "Feedback 0.5" });

    assert_eq!(controls_wanted(&s, &Asked { recording: true, ..set_delay_time(&fields) }), None);
    assert_eq!(controls_wanted(&s, &set_delay_time(&not_listed)), None);
    assert_eq!(controls_wanted(&s, &Asked { by: &Proposer::Assistant, ..set_delay_time(&fields) }), None);
}

#[test]
fn a_plugin_that_did_not_take_the_controls_changes_nothing_and_the_app_is_told_why() {
    let (mut s, _) = with_a_delay_read();
    let fields = json!({ "operation": "set_plugin_controls", "track": "Synth", "amount": 1, "controls": "Delay Time 0.5" });
    let wanted = controls_wanted(&s, &set_delay_time(&fields)).expect("wanted");
    let answered = ControlsAnswered { asked: wanted, changed: Err("it did not answer in time".to_string()) };
    let before = s.project().clone();

    let refused = answer(&mut s, &Asked { controls: Some(&answered), ..set_delay_time(&fields) }).unwrap_err();

    assert_eq!(refused, "nothing was changed: the plugin did not take the controls: it did not answer in time");
    assert_eq!(s.project(), &before);
}

#[test]
fn where_saws_plugins_are_not_running_an_app_is_told_no_control_was_set() {
    let (mut s, _) = with_a_delay_read();

    let refused = called(&mut s, "change_track", json!({ "operation": "set_plugin_controls", "track": "Synth", "amount": 1, "controls": "Delay Time 0.5" })).unwrap_err();

    assert_eq!(refused, format!("nothing was changed: the plugin did not take the controls: {NO_PLUGINS_RUNNING}"));
}

#[test]
fn a_master_volume_of_minus_1_leaves_it_as_set_projects_refusal_says() {
    let mut s = session();

    let set = called(&mut s, "set_project", json!({ "tempo_bpm": 100, "master_volume": -1 }));

    assert_eq!(set, Ok("Done: Tempo 120 → 100 bpm. It took effect at once: the user hears it, sees it in SAW and can undo it there.".to_string()));
}

#[test]
fn key_root_none_with_key_scale_unchanged_clears_the_key_as_set_projects_refusal_says() {
    let mut s = session();
    called(&mut s, "set_project", json!({ "key_root": "A", "key_scale": "minor" })).unwrap();

    let cleared = called(&mut s, "set_project", json!({ "key_root": "none", "key_scale": "unchanged" }));

    assert!(cleared.as_ref().is_ok_and(|told| told.starts_with("Done: ")), "{cleared:?}");
    assert_eq!(s.project().key(), None);
}

#[test]
fn mix_tracks_switch_words_and_a_volume_of_minus_1_do_as_its_refusal_says() {
    let mut s = session();

    let muted = called(&mut s, "mix_track", json!({ "track": "Synth", "muted": "on", "soloed": "unchanged", "volume": -1 }));

    let strip = &s.project().tracks()[0].strip;
    assert!(muted.is_ok(), "{muted:?}");
    assert_eq!((strip.muted, strip.soloed, strip.volume), (true, false, 1.0));
}

#[test]
fn set_project_sent_every_placeholder_in_the_core_table_changes_only_the_field_given() {
    let mut s = session();

    let set = called(&mut s, "set_project", every_placeholder_of_with("set_project", json!({ "tempo_bpm": 100 })));

    assert_eq!(set, Ok("Done: Tempo 120 → 100 bpm. It took effect at once: the user hears it, sees it in SAW and can undo it there.".to_string()));
}

#[test]
fn mix_track_sent_every_placeholder_in_the_core_table_changes_only_the_field_given() {
    let mut s = session();

    let mixed = called(&mut s, "mix_track", every_placeholder_of_with("mix_track", json!({ "track": "Synth", "muted": "on" })));

    let strip = &s.project().tracks()[0].strip;
    assert!(mixed.is_ok(), "{mixed:?}");
    assert_eq!((strip.muted, strip.soloed, strip.volume), (true, false, 1.0));
}

#[test]
fn change_track_sent_every_placeholder_in_the_core_table_changes_only_the_field_given() {
    let mut s = session();

    let renamed = called(&mut s, "change_track", every_placeholder_of_with("change_track", json!({ "operation": "rename", "track": "Synth", "name": "Lead" })));

    assert!(renamed.is_ok(), "{renamed:?}");
    assert_eq!(s.project().tracks()[0].name, "Lead");
}

#[test]
fn cycle_on_and_off_turn_the_cycle_as_set_projects_refusal_says() {
    let mut s = session();
    called(&mut s, "set_project", json!({ "cycle_start_bar": 1, "cycle_end_bar": 2 })).unwrap();

    let off = called(&mut s, "set_project", json!({ "cycle": "off" }));
    let on = called(&mut s, "set_project", json!({ "cycle": "on" }));

    assert!(off.as_ref().is_ok_and(|told| told.contains("Cycle on → off")), "{off:?}");
    assert!(on.as_ref().is_ok_and(|told| told.contains("Cycle off → on")), "{on:?}");
}

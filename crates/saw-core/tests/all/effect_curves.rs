use saw_core::{
    Automated, BusId, Command, CommandError, ControlId, Curve, CurveEdit, EffectSlotId, PluginRef, Project, Session, StripKey, TimeSignature,
    TrackId,
};
use serde_json::{Value, json};

const LOWPASS: &str = "au:aufx:lpas:ACME";
const DELAY: &str = "au:aufx:dely:ACME";
const SAWS_FILTER: &str = "saw:filter";
const SAWS_FILTERS_CUTOFF: ControlId = ControlId(1);
const CUTOFF: ControlId = ControlId(0);
const RESONANCE: ControlId = ControlId(1);
const BAR: u64 = 3840;

fn effect(id: &str) -> PluginRef {
    PluginRef { id: id.to_string(), state: vec![7] }
}

struct Song {
    session: Session,
    synth: TrackId,
    bass: TrackId,
}

fn a_synth_and_a_bass() -> Song {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let synth = project.tracks()[0].id;
    let bass = project.add_track("Bass");
    Song { session: Session::new(project), synth, bass }
}

fn added(song: &mut Song, strip: StripKey, id: &str) -> EffectSlotId {
    song.session.edit(vec![Command::AddEffect { strip, effect: effect(id) }]).unwrap();
    *song.session.project().strip(strip).unwrap().effect_slots.last().map(|slot| &slot.id).unwrap()
}

fn knob(strip: StripKey, effect: EffectSlotId, control: ControlId) -> Automated {
    Automated::Control { strip, effect, control }
}

fn points(project: &Project, of: Automated) -> Vec<(u64, f32)> {
    project.curve(of).map(|curve| curve.points().iter().map(|point| (point.tick, point.value)).collect()).unwrap_or_default()
}

fn draw(song: &mut Song, of: Automated, drawn: &[(u64, f32)]) {
    for &(tick, value) in drawn {
        song.session.edit(vec![Command::EditCurve { of, edit: CurveEdit::Add { tick, value } }]).unwrap();
    }
}

fn a_synth_with_a_swept_lowpass() -> (Song, StripKey, EffectSlotId) {
    let mut song = a_synth_and_a_bass();
    let strip = StripKey::Track(song.synth);
    let lowpass = added(&mut song, strip, LOWPASS);
    draw(&mut song, knob(strip, lowpass, CUTOFF), &[(0, 0.2), (2 * BAR, 0.9)]);
    (song, strip, lowpass)
}

#[test]
fn a_curve_on_an_effects_knob_is_made_edited_and_cleared_each_one_undo_step() {
    let mut song = a_synth_and_a_bass();
    let strip = StripKey::Track(song.synth);
    let lowpass = added(&mut song, strip, LOWPASS);
    let cutoff = knob(strip, lowpass, CUTOFF);
    assert_eq!(song.session.project().curve(cutoff), Some(&Curve::EMPTY));

    draw(&mut song, cutoff, &[(0, 0.2)]);
    song.session.edit(vec![Command::EditCurve { of: cutoff, edit: CurveEdit::Move { from_tick: 0, from_which: saw_core::Which::First, tick: BAR, value: 0.5 } }]).unwrap();
    assert_eq!(points(song.session.project(), cutoff), vec![(BAR, 0.5)]);

    song.session.edit(vec![Command::EditCurve { of: cutoff, edit: CurveEdit::Clear }]).unwrap();
    assert_eq!(song.session.project().curve(cutoff), Some(&Curve::EMPTY));
    assert!(song.session.project().strip(strip).unwrap().effect_slots[0].curves.is_empty(), "a cleared curve leaves nothing behind");

    song.session.undo().unwrap();
    assert_eq!(points(song.session.project(), cutoff), vec![(BAR, 0.5)]);
    song.session.undo().unwrap();
    assert_eq!(points(song.session.project(), cutoff), vec![(0, 0.2)]);
    song.session.undo().unwrap();
    assert_eq!(song.session.project().curve(cutoff), Some(&Curve::EMPTY));
}

#[test]
fn a_knobs_curve_runs_from_its_least_at_0_to_its_most_at_1() {
    let (mut song, strip, lowpass) = a_synth_with_a_swept_lowpass();
    let resonance = knob(strip, lowpass, RESONANCE);

    assert_eq!(resonance.range(), 0.0..=1.0);
    draw(&mut song, resonance, &[(0, 1.5), (BAR, -2.0)]);

    assert_eq!(points(song.session.project(), resonance), vec![(0, 1.0), (BAR, 0.0)]);
    assert_eq!(points(song.session.project(), knob(strip, lowpass, CUTOFF)), vec![(0, 0.2), (2 * BAR, 0.9)], "each knob has its own curve");
    assert_eq!(resonance.track(), Some(song.synth));
}

#[test]
fn a_curve_on_an_effect_the_strip_does_not_hold_is_refused() {
    let (mut song, strip, lowpass) = a_synth_with_a_swept_lowpass();
    let on_the_bass = knob(StripKey::Track(song.bass), lowpass, CUTOFF);
    let no_such_effect = knob(strip, EffectSlotId(999), CUTOFF);

    for of in [on_the_bass, no_such_effect] {
        assert_eq!(song.session.project().curve(of), None);
        let refused = song.session.edit(vec![Command::EditCurve { of, edit: CurveEdit::Add { tick: 0, value: 0.5 } }]);
        assert!(matches!(refused, Err(CommandError::NoEffectSlot { .. })), "{refused:?}");
    }
}

#[test]
fn every_effect_gets_a_slot_id_of_its_own_across_every_strip() {
    let mut song = a_synth_and_a_bass();
    let (synth, bass) = (StripKey::Track(song.synth), StripKey::Track(song.bass));
    let ids = [
        added(&mut song, synth, LOWPASS),
        added(&mut song, synth, LOWPASS),
        added(&mut song, bass, LOWPASS),
        added(&mut song, StripKey::Master, DELAY),
    ];

    let mut distinct = ids.to_vec();
    distinct.sort_unstable_by_key(|id| id.0);
    distinct.dedup();
    assert_eq!(distinct.len(), ids.len(), "{ids:?}");
    for track in song.session.project().tracks() {
        assert!(!ids.iter().any(|id| id.0 == track.id.0), "a slot id is never a track's id");
    }
}

#[test]
fn an_effect_moved_in_its_chain_keeps_its_slot_and_its_curves() {
    let (mut song, strip, lowpass) = a_synth_with_a_swept_lowpass();
    added(&mut song, strip, DELAY);

    song.session.edit(vec![Command::MoveEffect { strip, place: 0, to_strip: strip, to_place: 1 }]).unwrap();

    let slots = &song.session.project().strip(strip).unwrap().effect_slots;
    assert_eq!(slots[1].id, lowpass);
    assert_eq!(points(song.session.project(), knob(strip, lowpass, CUTOFF)), vec![(0, 0.2), (2 * BAR, 0.9)]);
}

#[test]
fn an_effect_moved_to_another_strip_takes_its_curves_and_undo_brings_them_back() {
    let (mut song, synth, lowpass) = a_synth_with_a_swept_lowpass();
    let bass = StripKey::Track(song.bass);

    song.session.edit(vec![Command::MoveEffect { strip: synth, place: 0, to_strip: bass, to_place: 0 }]).unwrap();

    assert_eq!(song.session.project().curve(knob(synth, lowpass, CUTOFF)), None);
    assert_eq!(points(song.session.project(), knob(bass, lowpass, CUTOFF)), vec![(0, 0.2), (2 * BAR, 0.9)]);

    song.session.undo().unwrap();
    assert_eq!(points(song.session.project(), knob(synth, lowpass, CUTOFF)), vec![(0, 0.2), (2 * BAR, 0.9)]);
    assert_eq!(song.session.project().curve(knob(bass, lowpass, CUTOFF)), None);
}

#[test]
fn removing_an_effect_removes_its_curves_in_the_same_undo_step_and_undo_brings_both_back() {
    let (mut song, strip, lowpass) = a_synth_with_a_swept_lowpass();
    let before = song.session.project().clone();

    song.session.edit(vec![Command::RemoveEffect { strip, place: 0 }]).unwrap();
    assert!(song.session.project().strip(strip).unwrap().effect_slots.is_empty());
    assert_eq!(song.session.project().curve(knob(strip, lowpass, CUTOFF)), None);

    song.session.undo().unwrap();
    assert_eq!(song.session.project(), &before);

    song.session.redo().unwrap();
    song.session.undo().unwrap();
    assert_eq!(song.session.project(), &before, "undo after redo restores the same slot");
}

#[test]
fn switching_an_effect_to_another_plugin_drops_its_curves_names_them_and_undo_brings_both_back() {
    let (mut song, strip, lowpass) = a_synth_with_a_swept_lowpass();
    draw(&mut song, knob(strip, lowpass, RESONANCE), &[(BAR, 0.3)]);
    let before = song.session.project().clone();

    let dropped = song.session.replace_effect(strip, 0, effect(DELAY)).unwrap();

    assert_eq!(dropped, vec![knob(strip, lowpass, CUTOFF), knob(strip, lowpass, RESONANCE)]);
    let on_the_strip = song.session.project().strip(strip).unwrap();
    assert_eq!(on_the_strip.effects, vec![effect(DELAY)]);
    assert_eq!(on_the_strip.effect_slots[0].id, lowpass, "the slot stays; only what is in it changes");
    assert!(on_the_strip.effect_slots[0].curves.is_empty());

    song.session.undo().unwrap();
    assert_eq!(song.session.project(), &before);
}

#[test]
fn switching_an_effect_with_no_curves_names_none() {
    let mut song = a_synth_and_a_bass();
    added(&mut song, StripKey::Master, LOWPASS);

    assert_eq!(song.session.replace_effect(StripKey::Master, 0, effect(DELAY)), Ok(Vec::new()));
}

#[test]
fn switching_an_effect_to_the_plugin_already_there_is_refused_and_keeps_its_curves() {
    let (mut song, strip, lowpass) = a_synth_with_a_swept_lowpass();

    let refused = song.session.replace_effect(strip, 0, effect(LOWPASS));

    assert!(matches!(refused, Err(CommandError::SameEffectThere { .. })), "{refused:?}");
    assert_eq!(points(song.session.project(), knob(strip, lowpass, CUTOFF)), vec![(0, 0.2), (2 * BAR, 0.9)]);
}

#[test]
fn a_duplicated_track_gets_new_slots_holding_copies_of_the_curves() {
    let (mut song, strip, lowpass) = a_synth_with_a_swept_lowpass();

    song.session.edit(vec![Command::DuplicateTrack { track: song.synth, name: "Synth 2".to_string() }]).unwrap();

    let copy = song.session.project().tracks()[1].id;
    let copied = song.session.project().strip(StripKey::Track(copy)).unwrap().effect_slots[0].id;
    assert_ne!(copied, lowpass);
    assert_eq!(points(song.session.project(), knob(StripKey::Track(copy), copied, CUTOFF)), vec![(0, 0.2), (2 * BAR, 0.9)]);
    assert_eq!(points(song.session.project(), knob(strip, lowpass, CUTOFF)), vec![(0, 0.2), (2 * BAR, 0.9)]);
}

#[test]
fn removing_a_track_and_undoing_it_brings_its_effects_curves_back() {
    let (mut song, strip, lowpass) = a_synth_with_a_swept_lowpass();

    song.session.edit(vec![Command::RemoveTrack { track: song.synth }]).unwrap();
    song.session.undo().unwrap();

    assert_eq!(points(song.session.project(), knob(strip, lowpass, CUTOFF)), vec![(0, 0.2), (2 * BAR, 0.9)]);
}

fn saved(project: &Project) -> Value {
    serde_json::from_str(&project.to_file_text()).unwrap()
}

fn opened(file: &Value) -> Result<Project, String> {
    Project::from_file_text(&file.to_string()).map_err(|refusal| refusal.to_string())
}

#[test]
fn a_project_with_a_curve_on_a_knob_reopens_with_it() {
    let (song, strip, lowpass) = a_synth_with_a_swept_lowpass();
    let project = song.session.project().clone();

    let file = saved(&project);

    assert_eq!(file["tracks"][0]["effects"][0]["slot"], json!(lowpass.0));
    assert_eq!(
        file["tracks"][0]["effects"][0]["curves"],
        json!([{ "control": CUTOFF.0, "points": [{ "tick": 0, "value": 0.2 }, { "tick": 2 * BAR, "value": 0.9 }] }])
    );
    assert_eq!(opened(&file), Ok(project.clone()));
    assert_eq!(points(&opened(&file).unwrap(), knob(strip, lowpass, CUTOFF)), vec![(0, 0.2), (2 * BAR, 0.9)]);
}

#[test]
fn a_curve_on_saws_own_filter_is_named_and_kept_as_a_plugins_is() {
    let mut song = a_synth_and_a_bass();
    let filter = added(&mut song, StripKey::Master, SAWS_FILTER);
    let cutoff = knob(StripKey::Master, filter, SAWS_FILTERS_CUTOFF);

    draw(&mut song, cutoff, &[(0, 0.1), (4 * BAR, 1.0)]);
    let reopened = opened(&saved(song.session.project())).unwrap();

    assert_eq!(points(&reopened, cutoff), vec![(0, 0.1), (4 * BAR, 1.0)]);
}

#[test]
fn a_missing_plugins_curves_open_and_save_again_unchanged() {
    let mut song = a_synth_and_a_bass();
    let gone = added(&mut song, StripKey::Master, "au:aufx:gone:ACME");
    draw(&mut song, knob(StripKey::Master, gone, ControlId(42)), &[(BAR, 0.75)]);
    let file = saved(song.session.project());

    let reopened = opened(&file).unwrap();

    assert_eq!(points(&reopened, knob(StripKey::Master, gone, ControlId(42))), vec![(BAR, 0.75)]);
    assert_eq!(saved(&reopened), file);
}

#[test]
fn a_track_or_bus_restored_with_an_effect_but_no_slot_for_it_is_refused() {
    let (mut song, strip, _) = a_synth_with_a_swept_lowpass();
    let synth = song.session.project().strip(strip).unwrap().clone();
    let track = song.session.project().tracks()[0].clone();
    let out_of_step = saw_core::Track { strip: saw_core::Strip { effect_slots: Vec::new(), ..synth }, ..track };

    let refused = song.session.edit(vec![
        Command::RemoveTrack { track: song.synth },
        Command::RestoreTrack { index: 0, track: out_of_step, clips: Vec::new() },
    ]);

    assert!(matches!(refused, Err(CommandError::EffectsOutOfStep { .. })), "{refused:?}");
}

#[test]
fn an_effect_with_no_curves_saves_no_curves() {
    let mut song = a_synth_and_a_bass();
    added(&mut song, StripKey::Master, LOWPASS);

    let file = saved(song.session.project());

    assert!(file["master_effects"][0].get("curves").is_none(), "{file}");
}

fn a_version_18_file_with_effects() -> Value {
    let mut file: Value = serde_json::from_str(include_str!("../fixtures/project-version-18.json")).unwrap();
    let plugin = |id: &str| json!({ "id": id, "state": "" });
    file["tracks"][0]["effects"] = json!([plugin(LOWPASS), plugin(DELAY)]);
    file["buses"] = json!([{ "id": 6, "name": "Verb", "muted": false, "soloed": false, "volume": 1.0, "pan": 0, "effects": [plugin(DELAY)] }]);
    file["master_effects"] = json!([plugin(LOWPASS)]);
    file["next_id"] = json!(7);
    file
}

#[test]
fn a_project_from_before_slot_ids_opens_unchanged_and_gains_them_from_its_counter() {
    let file = a_version_18_file_with_effects();

    let project = opened(&file).unwrap();

    let slots = |strip: StripKey| project.strip(strip).unwrap().effect_slots.iter().map(|slot| slot.id).collect::<Vec<_>>();
    let synth = project.tracks()[0].id;
    assert_eq!(slots(StripKey::Track(synth)), vec![EffectSlotId(7), EffectSlotId(8)]);
    assert_eq!(slots(StripKey::Bus(BusId(6))), vec![EffectSlotId(9)]);
    assert_eq!(slots(StripKey::Master), vec![EffectSlotId(10)]);
    assert_eq!(project.strip(StripKey::Track(synth)).unwrap().effects.len(), 2);
    let saved_again = saved(&project);
    assert_eq!(saved_again["next_id"], json!(11));
    assert_eq!(opened(&saved_again), Ok(project.clone()), "the ids it gained are kept from then on");
}

#[test]
fn an_older_project_whose_counter_has_no_ids_left_for_its_effects_is_refused_as_such() {
    let mut file = a_version_18_file_with_effects();
    file["next_id"] = json!((1u32 << 31) - 1);

    assert_eq!(opened(&file), Err("it is damaged: its id counter is too large".to_string()));
}

#[test]
fn an_effect_saved_with_no_slot_is_given_one_whatever_the_files_version() {
    let mut file = saved(a_synth_with_a_swept_lowpass().0.session.project());
    let next = file["next_id"].clone();
    file["tracks"][0]["effects"][0].as_object_mut().unwrap().remove("slot");
    file["tracks"][0]["effects"][0].as_object_mut().unwrap().remove("curves");

    let project = opened(&file).unwrap();

    let synth = project.tracks()[0].id;
    assert_eq!(project.strip(StripKey::Track(synth)).unwrap().effect_slots[0].id.0, next.as_u64().unwrap() as u32);
}

#[test]
fn every_older_project_fixture_still_opens() {
    for older in [include_str!("../fixtures/project-version-15.json"), include_str!("../fixtures/project-version-18.json")] {
        assert!(Project::from_file_text(older).is_ok());
    }
}

#[test]
fn a_damaged_slot_or_knob_curve_is_refused_saying_what_is_wrong() {
    type Damage = fn(&mut Value);
    let cases: Vec<(&str, Damage, &str)> = vec![
        ("a slot given twice", |f| f["master_effects"][0]["slot"] = json!(8), "two effects, tracks, buses, clips or sections share the id 8"),
        ("a slot that is a track's id", |f| f["master_effects"][0]["slot"] = json!(2), "two effects, tracks, buses, clips or sections share the id 2"),
        ("a slot past the counter", |f| f["master_effects"][0]["slot"] = json!(70), "its id counter would give out an id already in use"),
        (
            "a knob value past 1",
            |f| f["tracks"][0]["effects"][0]["curves"] = json!([{ "control": 3, "points": [{ "tick": 0, "value": 1.5 }] }]),
            "the curve of control 3 of effect 1 on track \"Synth\": the point at tick 0 is not from 0 to 1",
        ),
        (
            "one knob with two curves",
            |f| {
                let curve = json!({ "control": 3, "points": [{ "tick": 0, "value": 0.5 }] });
                f["tracks"][0]["effects"][0]["curves"] = json!([curve.clone(), curve]);
            },
            "effect 1 on track \"Synth\" has two curves for control 3",
        ),
    ];
    for (what, damage, said) in cases {
        let mut file = a_version_18_file_with_effects();
        file["version"] = json!(19);
        file["tracks"][0]["effects"][0]["slot"] = json!(7);
        file["tracks"][0]["effects"][1]["slot"] = json!(8);
        file["buses"][0]["effects"][0]["slot"] = json!(9);
        file["master_effects"][0]["slot"] = json!(10);
        file["next_id"] = json!(11);
        assert!(opened(&file).is_ok(), "{what}: the file before it is damaged opens");
        damage(&mut file);

        let refused = opened(&file).unwrap_err();

        assert!(refused.contains(said), "{what}: {refused}");
    }
}

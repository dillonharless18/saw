use saw_core::{Command, CommandError, EffectSlot, EffectSlotId, MAX_EFFECTS, PluginRef, Project, StripKey, TimeSignature, TrackId};
use serde_json::{Value, json};

const REVERB: &str = "saw:reverb";

fn reverb() -> PluginRef {
    PluginRef { id: REVERB.to_string(), state: Vec::new() }
}

fn reverbs_saved(count: usize) -> Value {
    Value::Array(vec![json!({ "id": REVERB, "state": "" }); count])
}

fn saved_with_effects(on_the_master: usize, on_the_track: usize) -> Value {
    let mut file: Value = serde_json::from_str(&Project::empty_with_track_named("Synth", TimeSignature::new(4, 4)).to_file_text()).unwrap();
    file["master_effects"] = reverbs_saved(on_the_master);
    file["tracks"][0]["effects"] = reverbs_saved(on_the_track);
    file
}

fn opened(file: &Value) -> Project {
    Project::from_file_text(&file.to_string()).unwrap()
}

fn refusal(file: &Value) -> String {
    Project::from_file_text(&file.to_string()).unwrap_err().to_string()
}

fn synth(project: &Project) -> TrackId {
    project.tracks()[0].id
}

fn effects_on(project: &Project, strip: StripKey) -> usize {
    project.strip(strip).unwrap().effects.len()
}

fn too_many() -> CommandError {
    CommandError::TooManyEffects { max: MAX_EFFECTS }
}

#[test]
fn a_file_of_more_effects_than_a_project_holds_is_damaged_and_one_at_the_limit_opens() {
    let over = format!("it is damaged: it has {} effects, and a project holds at most {MAX_EFFECTS}", MAX_EFFECTS + 1);
    assert_eq!(refusal(&saved_with_effects(MAX_EFFECTS + 1, 0)), over);
    assert_eq!(refusal(&saved_with_effects(MAX_EFFECTS - 10, 11)), over);

    let at_the_limit = opened(&saved_with_effects(MAX_EFFECTS - 10, 10));
    assert_eq!(at_the_limit.effects_held(), MAX_EFFECTS);
    assert_eq!(Project::from_file_text(&at_the_limit.to_file_text()).unwrap(), at_the_limit);
}

#[test]
fn a_project_holding_all_its_effects_takes_no_more_until_one_is_removed() {
    let mut project = opened(&saved_with_effects(MAX_EFFECTS, 0));
    let track = StripKey::Track(synth(&project));

    assert_eq!(project.apply(Command::AddEffect { strip: track, effect: reverb() }), Err(too_many()));
    assert_eq!(project.apply(Command::AddEffect { strip: StripKey::Master, effect: reverb() }), Err(too_many()));
    assert_eq!(project.effects_held(), MAX_EFFECTS);
    assert_eq!(too_many().to_string(), format!("a project holds at most {MAX_EFFECTS} effects; remove one before adding another"));

    project.apply(Command::RemoveEffect { strip: StripKey::Master, place: 0 }).unwrap();
    project.apply(Command::AddEffect { strip: track, effect: reverb() }).unwrap();
    assert_eq!((effects_on(&project, track), project.effects_held()), (1, MAX_EFFECTS));
}

#[test]
fn a_track_is_not_duplicated_past_the_effects_a_project_holds() {
    let mut project = opened(&saved_with_effects(MAX_EFFECTS - 3, 2));
    let track = synth(&project);

    assert_eq!(project.apply(Command::DuplicateTrack { track, name: "Synth 2".to_string() }), Err(too_many()));
    assert_eq!((project.tracks().len(), project.effects_held()), (1, MAX_EFFECTS - 1));

    project.apply(Command::RemoveEffect { strip: StripKey::Master, place: 0 }).unwrap();
    project.apply(Command::DuplicateTrack { track, name: "Synth 2".to_string() }).unwrap();
    assert_eq!((project.tracks().len(), project.effects_held()), (2, MAX_EFFECTS));
}

#[test]
fn putting_an_effect_a_track_or_a_bus_back_is_held_to_the_effects_a_project_holds() {
    let mut project = opened(&saved_with_effects(MAX_EFFECTS - 2, 1));
    let bass = project.add_track("Bass");
    project.apply(Command::AddBus { name: "Room".to_string() }).unwrap();
    let room = project.buses()[0].clone();
    project.apply(Command::AddEffect { strip: StripKey::Bus(room.id), effect: reverb() }).unwrap();
    let room = project.buses()[0].clone();
    let synth_track = project.tracks()[0].clone();
    project.apply(Command::RemoveBus { bus: room.id }).unwrap();
    project.apply(Command::RemoveTrack { track: synth_track.id }).unwrap();
    for _ in 0..2 {
        project.apply(Command::AddEffect { strip: StripKey::Track(bass), effect: reverb() }).unwrap();
    }
    assert_eq!(project.effects_held(), MAX_EFFECTS);

    let slot = EffectSlot::new(EffectSlotId(4_000_000));
    assert_eq!(project.apply(Command::RestoreEffect { strip: StripKey::Master, place: 0, effect: reverb(), on: true, slot }), Err(too_many()));
    assert_eq!(project.apply(Command::RestoreTrack { index: 0, track: synth_track, clips: Vec::new() }), Err(too_many()));
    assert_eq!(project.apply(Command::RestoreBus { index: 0, bus: room, routed: Vec::new(), sends: Vec::new() }), Err(too_many()));
    assert_eq!(project.effects_held(), MAX_EFFECTS);
}

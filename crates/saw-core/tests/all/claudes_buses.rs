use crate::common;

use common::open_proposal_on;
use saw_core::{BusId, Command, Output, Project, Session, Sound, StripSetting, TimeSignature, TrackChange, TrackId, TrackSetting};

struct Band {
    session: Session,
    kick: TrackId,
    snare: TrackId,
}

fn synth_kick_and_snare() -> Band {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let kick = project.add_track_playing("Kick", Sound::DrumKit);
    let snare = project.add_track_playing("Snare", Sound::DrumKit);
    Band { session: Session::new(project), kick, snare }
}

fn bus_names(s: &Session) -> Vec<String> {
    s.project().buses().iter().map(|bus| bus.name.clone()).collect()
}

fn bus_called(s: &Session, name: &str) -> BusId {
    s.project().buses().iter().find(|bus| bus.name == name).expect("the bus").id
}

fn output_of(s: &Session, track: TrackId) -> Output {
    s.project().tracks().iter().find(|t| t.id == track).expect("the track").output
}

fn refusal(s: &mut Session, change: TrackChange) -> String {
    s.change_track(change).unwrap_err().to_string()
}

fn with_a_drums_bus_taking_kick_and_snare() -> Band {
    let mut band = synth_kick_and_snare();
    band.session.change_track(TrackChange::AddBus { name: Some("Drums") }).unwrap();
    band.session.change_track(TrackChange::Route { track: "Kick", to: "Drums" }).unwrap();
    band.session.change_track(TrackChange::Route { track: "Snare", to: "Drums" }).unwrap();
    band
}

#[test]
fn claude_makes_a_bus_by_name_or_numbered_as_one_undo_step_with_a_card_and_keeps_a_proposal_open() {
    let mut band = synth_kick_and_snare();
    let open = open_proposal_on(&mut band.session, "Synth", 1);

    let made = band.session.change_track(TrackChange::AddBus { name: Some(" Drums ") }).unwrap();
    let numbered = band.session.change_track(TrackChange::AddBus { name: None }).unwrap();

    assert_eq!(made.changes, vec!["Made the bus \"Drums\"".to_string()]);
    assert_eq!(numbered.changes, vec!["Made the bus \"Bus 1\"".to_string()]);
    assert_eq!(made.proposal_set_aside, None);
    assert_eq!(band.session.proposal(), Some(&open));
    assert_eq!(bus_names(&band.session), ["Drums", "Bus 1"]);
    assert!(band.session.undo_step(numbered.step).unwrap());
    assert!(band.session.undo_step(made.step).unwrap());
    assert!(bus_names(&band.session).is_empty());
}

#[test]
fn claude_renames_a_bus_as_one_undo_step() {
    let mut band = with_a_drums_bus_taking_kick_and_snare();

    let renamed = band.session.change_track(TrackChange::RenameBus { bus: "Drums", name: "Kit" }).unwrap();

    assert_eq!(renamed.changes, vec!["Renamed the bus \"Drums\" to \"Kit\"".to_string()]);
    assert_eq!(bus_names(&band.session), ["Kit"]);
    assert_eq!(output_of(&band.session, band.snare), Output::Bus(bus_called(&band.session, "Kit")));
    band.session.undo_step(renamed.step).unwrap();
    assert_eq!(bus_names(&band.session), ["Drums"]);
}

#[test]
fn claude_routes_a_track_to_a_bus_and_back_to_master_each_as_one_undo_step() {
    let mut band = synth_kick_and_snare();
    band.session.change_track(TrackChange::AddBus { name: Some("Drums") }).unwrap();
    let drums = bus_called(&band.session, "Drums");

    let onto = band.session.change_track(TrackChange::Route { track: "Snare", to: "Drums" }).unwrap();
    assert_eq!(onto.changes, vec!["\"Snare\" goes to the bus \"Drums\" (it went to Master)".to_string()]);
    assert_eq!(output_of(&band.session, band.snare), Output::Bus(drums));

    let back = band.session.change_track(TrackChange::Route { track: "Snare", to: "" }).unwrap();
    assert_eq!(back.changes, vec!["\"Snare\" goes to Master (it went to the bus \"Drums\")".to_string()]);
    assert_eq!(output_of(&band.session, band.snare), Output::Master);

    band.session.undo_step(back.step).unwrap();
    assert_eq!(output_of(&band.session, band.snare), Output::Bus(drums));
    band.session.undo_step(onto.step).unwrap();
    assert_eq!(output_of(&band.session, band.snare), Output::Master);
}

#[test]
fn master_by_its_name_is_the_master_unless_a_bus_is_called_that() {
    let mut band = with_a_drums_bus_taking_kick_and_snare();

    band.session.change_track(TrackChange::Route { track: "Kick", to: "master" }).unwrap();
    assert_eq!(output_of(&band.session, band.kick), Output::Master);

    band.session.change_track(TrackChange::AddBus { name: Some("Master") }).unwrap();
    band.session.change_track(TrackChange::Route { track: "Kick", to: "Master" }).unwrap();
    assert_eq!(output_of(&band.session, band.kick), Output::Bus(bus_called(&band.session, "Master")));
}

#[test]
fn claude_deletes_a_bus_and_its_tracks_go_to_master_in_the_same_undo_step() {
    let mut band = with_a_drums_bus_taking_kick_and_snare();
    let drums = bus_called(&band.session, "Drums");

    let deleted = band.session.change_track(TrackChange::DeleteBus { bus: "Drums" }).unwrap();

    assert_eq!(deleted.changes, vec!["Deleted the bus \"Drums\"; \"Kick\" and \"Snare\" go to Master now".to_string()]);
    assert!(bus_names(&band.session).is_empty());
    assert_eq!(output_of(&band.session, band.kick), Output::Master);
    assert_eq!(output_of(&band.session, band.snare), Output::Master);
    band.session.undo_step(deleted.step).unwrap();
    assert_eq!(bus_names(&band.session), ["Drums"]);
    assert_eq!(output_of(&band.session, band.kick), Output::Bus(drums));
    assert_eq!(output_of(&band.session, band.snare), Output::Bus(drums));
}

#[test]
fn deleting_a_bus_no_track_goes_to_says_only_that_it_went() {
    let mut band = synth_kick_and_snare();
    band.session.change_track(TrackChange::AddBus { name: Some("Keys") }).unwrap();

    let deleted = band.session.change_track(TrackChange::DeleteBus { bus: "Keys" }).unwrap();

    assert_eq!(deleted.changes, vec!["Deleted the bus \"Keys\"".to_string()]);
}

#[test]
fn claudes_bus_changes_are_refused_in_words_naming_the_buses() {
    let mut band = synth_kick_and_snare();
    assert_eq!(refusal(&mut band.session, TrackChange::DeleteBus { bus: "Drums" }), "nothing was changed: there is no bus named \"Drums\". There are no buses.");

    band.session.change_track(TrackChange::AddBus { name: Some("Drums") }).unwrap();
    band.session.change_track(TrackChange::AddBus { name: Some("Keys") }).unwrap();

    assert_eq!(
        refusal(&mut band.session, TrackChange::RenameBus { bus: "Vox", name: "Vocals" }),
        "nothing was changed: there is no bus named \"Vox\". The buses are: \"Drums\", \"Keys\"."
    );
    assert_eq!(
        refusal(&mut band.session, TrackChange::Route { track: "Snare", to: "Vox" }),
        "nothing was changed: there is no bus named \"Vox\". The buses are: \"Drums\", \"Keys\"."
    );
    assert_eq!(
        refusal(&mut band.session, TrackChange::Route { track: "Bass", to: "Drums" }),
        "nothing was changed: there is no track named \"Bass\". The tracks are: \"Synth\", \"Kick\", \"Snare\"."
    );
    assert_eq!(refusal(&mut band.session, TrackChange::AddBus { name: Some("Keys") }), "nothing was changed: there is already a bus called \"Keys\"");
    assert_eq!(refusal(&mut band.session, TrackChange::RenameBus { bus: "Drums", name: "Keys" }), "nothing was changed: there is already a bus called \"Keys\"");
    assert_eq!(refusal(&mut band.session, TrackChange::RenameBus { bus: "Drums", name: "Drums" }), "nothing was changed: the track is already as asked");
    assert_eq!(refusal(&mut band.session, TrackChange::Route { track: "Snare", to: "" }), "nothing was changed: the track is already as asked");
    assert_eq!(bus_names(&band.session), ["Drums", "Keys"]);
}

#[test]
fn claude_is_told_where_each_track_goes_and_each_bus_with_its_strip_and_tracks() {
    let mut band = with_a_drums_bus_taking_kick_and_snare();
    band.session.change_track(TrackChange::AddBus { name: Some("Keys") }).unwrap();
    let drums = bus_called(&band.session, "Drums");
    band.session.edit(vec![Command::SetBusPan { bus: drums, pan: -20 }]).unwrap();
    band.session.set_bus_setting(drums, StripSetting::Muted(true)).unwrap();

    let told = band.session.project().overview();

    assert!(told.contains("open-hat; out to the bus \"Drums\"): no clips"), "{told}");
    assert!(told.contains("\"Synth\" (a synth): one clip"), "{told}");
    assert!(
        told.contains("Buses, which each go to Master, with the tracks that go to them:\n\"Drums\" (muted, pan L20): \"Kick\", \"Snare\"\n\"Keys\": no track\n"),
        "{told}"
    );
}

#[test]
fn a_bus_kept_heard_by_a_soloed_track_is_said_so() {
    let mut band = with_a_drums_bus_taking_kick_and_snare();
    band.session.set_track_setting(band.snare, TrackSetting::Soloed(true)).unwrap();

    let told = band.session.project().overview();

    assert!(told.contains("\"Drums\" (kept heard by a soloed track): \"Kick\", \"Snare\""), "{told}");
}

#[test]
fn a_project_without_buses_says_nothing_of_them() {
    let band = synth_kick_and_snare();

    let told = band.session.project().overview();

    assert!(!told.contains("bus"), "{told}");
    assert!(!told.contains("Buses"), "{told}");
}

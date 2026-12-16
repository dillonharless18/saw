use crate::common;

use common::{open_proposal_on, refused_changing_nothing};
use saw_core::{Bus, BusId, Command, CommandError, Output, Project, Session, Sound, StripSetting, TimeSignature, TrackId, TrackSetting, MAX_BUSES};
use serde_json::{Value, json};

struct Band {
    session: Session,
    synth: TrackId,
    snare: TrackId,
}

fn a_synth_and_snare() -> Band {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let synth = project.tracks()[0].id;
    let snare = project.add_track_playing("Snare", Sound::DrumKit);
    Band { session: Session::new(project), synth, snare }
}

fn add_bus(s: &mut Session, name: &str) -> BusId {
    s.edit(vec![Command::AddBus { name: name.to_string() }]).unwrap();
    s.project().buses().last().expect("the bus was made").id
}

fn route(s: &mut Session, track: TrackId, output: Output) {
    s.edit(vec![Command::RouteTrack { track, output }]).unwrap();
}

fn output_of(s: &Session, track: TrackId) -> Output {
    s.project().tracks().iter().find(|t| t.id == track).unwrap().output
}

fn bus_names(p: &Project) -> Vec<&str> {
    p.buses().iter().map(|bus| bus.name.as_str()).collect()
}

fn bus(s: &Session, id: BusId) -> &Bus {
    s.project().bus_with(id).expect("the bus is there")
}

#[test]
fn a_new_project_has_no_buses_and_every_track_goes_to_the_master() {
    let band = a_synth_and_snare();
    assert!(band.session.project().buses().is_empty());
    assert_eq!(output_of(&band.session, band.synth), Output::Master);
    assert!(Project::demo().tracks().iter().all(|t| t.output == Output::Master));
}

#[test]
fn making_a_bus_is_one_undo_step_and_the_bus_starts_at_rest() {
    let mut band = a_synth_and_snare();

    let drums = add_bus(&mut band.session, "Drums");

    let made = bus(&band.session, drums);
    assert_eq!(made.name, "Drums");
    assert_eq!(made.strip, saw_core::Strip::AT_REST);
    assert_eq!(band.session.done_step_ids().len(), 1);
    band.session.undo().unwrap();
    assert!(band.session.project().buses().is_empty());
    band.session.redo().unwrap();
    assert_eq!(bus_names(band.session.project()), ["Drums"]);
    assert_eq!(band.session.project().buses()[0].id, drums, "redo brings back the same bus");
}

#[test]
fn a_bus_takes_its_id_from_the_projects_one_counter_so_it_never_shares_one_with_a_track_or_clip() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    let p = band.session.project();
    assert!(p.tracks().iter().all(|t| t.id.0 != drums.0));
    assert!(p.tracks().iter().flat_map(|t| &t.placements).all(|placed| placed.clip.0 != drums.0));
}

#[test]
fn the_next_free_bus_name_counts_up_from_bus_1() {
    let mut band = a_synth_and_snare();
    assert_eq!(band.session.project().first_free_bus_name(), "Bus 1");
    add_bus(&mut band.session, "Bus 1");
    add_bus(&mut band.session, "Bus 3");
    assert_eq!(band.session.project().first_free_bus_name(), "Bus 2");
}

#[test]
fn a_bus_with_no_name_or_a_name_another_bus_has_is_refused() {
    let mut band = a_synth_and_snare();
    add_bus(&mut band.session, "Drums");

    let blank = refused_changing_nothing(&mut band.session, vec![Command::AddBus { name: "  ".into() }]);
    let taken = refused_changing_nothing(&mut band.session, vec![Command::AddBus { name: " Drums ".into() }]);

    assert_eq!(blank, CommandError::BadBusName { name: String::new() }.to_string());
    assert_eq!(taken, CommandError::BadBusName { name: "Drums".into() }.to_string());
}

const MASTER_IS_TAKEN: &str = "the master strip is already called \"Master\"";

#[test]
fn a_bus_cannot_be_made_or_renamed_master_whatever_its_case_or_spaces() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");

    for name in ["Master", " master ", "MASTER", "\tmAsTeR"] {
        let made = refused_changing_nothing(&mut band.session, vec![Command::AddBus { name: name.into() }]);
        let renamed = refused_changing_nothing(&mut band.session, vec![Command::RenameBus { bus: drums, name: name.into() }]);
        assert_eq!(made, MASTER_IS_TAKEN, "{name:?}");
        assert_eq!(renamed, made, "{name:?}");
    }
    assert_eq!(CommandError::BadBusName { name: "master".into() }.to_string(), MASTER_IS_TAKEN);
}

#[test]
fn a_bus_name_that_only_starts_or_ends_with_master_is_free() {
    let mut band = a_synth_and_snare();
    add_bus(&mut band.session, "Master Bus");
    add_bus(&mut band.session, "Premaster");
    assert_eq!(bus_names(band.session.project()), ["Master Bus", "Premaster"]);
}

fn opened_with_a_bus_named_master() -> (Session, BusId, TrackId) {
    let (project, _, snare) = saved_with_a_bus();
    let mut file: Value = serde_json::from_str(&project.to_file_text()).unwrap();
    file["buses"][1]["name"] = json!("Master");
    let opened = Project::from_file_text(&file.to_string()).expect("an old project with a bus named Master opens");
    let master_bus = opened.buses()[1].id;
    (Session::new(opened), master_bus, snare)
}

#[test]
fn an_old_project_with_a_bus_named_master_opens_and_the_bus_keeps_working() {
    let (mut session, master_bus, snare) = opened_with_a_bus_named_master();
    assert_eq!(bus(&session, master_bus).name, "Master");

    route(&mut session, snare, Output::Bus(master_bus));
    session.set_bus_setting(master_bus, StripSetting::Muted(true)).unwrap();
    session.edit(vec![Command::SetBusPan { bus: master_bus, pan: 20 }]).unwrap();

    assert_eq!(output_of(&session, snare), Output::Bus(master_bus));
    assert!(bus(&session, master_bus).strip.muted);
    assert_eq!(Project::from_file_text(&session.project().to_file_text()).unwrap(), *session.project(), "it saves and opens again");
}

#[test]
fn an_old_bus_named_master_keeps_its_name_unasked_but_takes_no_new_master_name() {
    let (mut session, master_bus, _) = opened_with_a_bus_named_master();
    let steps = session.done_step_ids().len();

    session.edit(vec![Command::RenameBus { bus: master_bus, name: "Master".into() }]).unwrap();
    assert_eq!(session.done_step_ids().len(), steps, "its own name is no change");

    let refusal = refused_changing_nothing(&mut session, vec![Command::RenameBus { bus: master_bus, name: "MASTER".into() }]);
    assert_eq!(refusal, MASTER_IS_TAKEN);
}

#[test]
fn an_old_bus_named_master_given_its_own_name_beside_another_change_takes_that_change() {
    let (mut session, master_bus, _) = opened_with_a_bus_named_master();

    session.edit(vec![Command::RenameBus { bus: master_bus, name: "Master".into() }, Command::SetBusPan { bus: master_bus, pan: 20 }]).unwrap();

    assert_eq!(bus(&session, master_bus).name, "Master");
    assert_eq!(bus(&session, master_bus).strip.pan.towards_the_right(), 20);
}

#[test]
fn renaming_an_old_bus_named_master_undoes_back_to_master_and_redoes() {
    let (mut session, master_bus, _) = opened_with_a_bus_named_master();

    session.edit(vec![Command::RenameBus { bus: master_bus, name: "Group".into() }]).unwrap();
    assert_eq!(bus(&session, master_bus).name, "Group");
    session.undo().unwrap();
    assert_eq!(bus(&session, master_bus).name, "Master");
    session.redo().unwrap();
    assert_eq!(bus(&session, master_bus).name, "Group");
}

#[test]
fn deleting_an_old_bus_named_master_undoes_back_to_it() {
    let (mut session, master_bus, _) = opened_with_a_bus_named_master();

    session.edit(vec![Command::RemoveBus { bus: master_bus }]).unwrap();
    session.undo().unwrap();

    assert_eq!(bus(&session, master_bus).name, "Master");
}

#[test]
fn a_bus_may_share_a_name_with_a_track() {
    let mut band = a_synth_and_snare();
    add_bus(&mut band.session, "Synth");
    assert_eq!(bus_names(band.session.project()), ["Synth"]);
}

#[test]
fn a_project_holds_at_most_as_many_buses_as_the_engine_has_slots() {
    let mut band = a_synth_and_snare();
    for n in 1..=MAX_BUSES {
        add_bus(&mut band.session, &format!("Bus {n}"));
    }
    let refusal = refused_changing_nothing(&mut band.session, vec![Command::AddBus { name: "One more".into() }]);
    assert_eq!(refusal, CommandError::TooManyBuses { max: MAX_BUSES }.to_string());
}

#[test]
fn renaming_a_bus_is_one_undo_step() {
    let mut band = a_synth_and_snare();
    let bus_id = add_bus(&mut band.session, "Bus 1");

    band.session.edit(vec![Command::RenameBus { bus: bus_id, name: " Drums ".into() }]).unwrap();

    assert_eq!(bus(&band.session, bus_id).name, "Drums");
    band.session.undo().unwrap();
    assert_eq!(bus(&band.session, bus_id).name, "Bus 1");
}

#[test]
fn renaming_a_bus_to_its_own_name_changes_nothing_and_to_anothers_is_refused() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    add_bus(&mut band.session, "Keys");
    let steps = band.session.done_step_ids().len();

    band.session.edit(vec![Command::RenameBus { bus: drums, name: "Drums".into() }]).unwrap();
    assert_eq!(band.session.done_step_ids().len(), steps, "no step for no change");

    let refusal = refused_changing_nothing(&mut band.session, vec![Command::RenameBus { bus: drums, name: "Keys".into() }]);
    assert_eq!(refusal, CommandError::BadBusName { name: "Keys".into() }.to_string());
}

#[test]
fn routing_a_track_to_a_bus_and_back_to_the_master_are_undo_steps() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");

    route(&mut band.session, band.snare, Output::Bus(drums));
    assert_eq!(output_of(&band.session, band.snare), Output::Bus(drums));
    assert_eq!(output_of(&band.session, band.synth), Output::Master);

    route(&mut band.session, band.snare, Output::Master);
    assert_eq!(output_of(&band.session, band.snare), Output::Master);

    band.session.undo().unwrap();
    assert_eq!(output_of(&band.session, band.snare), Output::Bus(drums));
    band.session.undo().unwrap();
    assert_eq!(output_of(&band.session, band.snare), Output::Master);
}

#[test]
fn routing_to_a_bus_that_is_not_there_or_a_track_that_is_not_there_is_refused() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    let nowhere = BusId(9_999);

    let no_bus = refused_changing_nothing(&mut band.session, vec![Command::RouteTrack { track: band.snare, output: Output::Bus(nowhere) }]);
    let no_track = refused_changing_nothing(&mut band.session, vec![Command::RouteTrack { track: TrackId(9_999), output: Output::Bus(drums) }]);

    assert_eq!(no_bus, CommandError::UnknownBus(nowhere).to_string());
    assert_eq!(no_track, CommandError::UnknownTrack(TrackId(9_999)).to_string());
}

#[test]
fn routing_a_track_where_it_already_goes_takes_no_step() {
    let mut band = a_synth_and_snare();
    let steps = band.session.done_step_ids().len();
    route(&mut band.session, band.snare, Output::Master);
    assert_eq!(band.session.done_step_ids().len(), steps);
}

#[test]
fn deleting_a_bus_sends_its_tracks_to_the_master_in_the_same_undo_step() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    let keys = add_bus(&mut band.session, "Keys");
    route(&mut band.session, band.snare, Output::Bus(drums));
    route(&mut band.session, band.synth, Output::Bus(keys));
    let steps = band.session.done_step_ids().len();

    band.session.edit(vec![Command::RemoveBus { bus: drums }]).unwrap();

    assert_eq!(bus_names(band.session.project()), ["Keys"]);
    assert_eq!(output_of(&band.session, band.snare), Output::Master);
    assert_eq!(output_of(&band.session, band.synth), Output::Bus(keys), "a track on another bus stays there");
    assert_eq!(band.session.done_step_ids().len(), steps + 1);

    band.session.undo().unwrap();
    assert_eq!(bus_names(band.session.project()), ["Drums", "Keys"], "the bus comes back in its place");
    assert_eq!(output_of(&band.session, band.snare), Output::Bus(drums));

    band.session.redo().unwrap();
    assert_eq!(bus_names(band.session.project()), ["Keys"]);
    assert_eq!(output_of(&band.session, band.snare), Output::Master);
}

#[test]
fn a_deleted_bus_comes_back_with_its_strip() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    band.session.set_bus_setting(drums, StripSetting::Volume(0.5)).unwrap();
    band.session.set_bus_setting(drums, StripSetting::Muted(true)).unwrap();

    band.session.edit(vec![Command::RemoveBus { bus: drums }]).unwrap();
    band.session.undo().unwrap();

    let back = bus(&band.session, drums);
    assert_eq!((back.strip.volume, back.strip.muted), (0.5, true));
}

#[test]
fn deleting_a_bus_that_is_not_there_is_refused() {
    let mut band = a_synth_and_snare();
    let refusal = refused_changing_nothing(&mut band.session, vec![Command::RemoveBus { bus: BusId(77) }]);
    assert_eq!(refusal, CommandError::UnknownBus(BusId(77)).to_string());
}

#[test]
fn a_buss_fader_mute_and_solo_are_not_undo_steps_but_mark_the_project_unsaved() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    let saved = band.session.save_point();
    band.session.mark_saved(saved);
    let steps = band.session.done_step_ids().len();

    assert!(band.session.set_bus_setting(drums, StripSetting::Volume(0.25)).unwrap());
    assert!(band.session.set_bus_setting(drums, StripSetting::Muted(true)).unwrap());
    assert!(band.session.set_bus_setting(drums, StripSetting::Soloed(true)).unwrap());
    assert!(!band.session.set_bus_setting(drums, StripSetting::Soloed(true)).unwrap(), "no change the second time");

    let set = &bus(&band.session, drums).strip;
    assert_eq!((set.volume, set.muted, set.soloed), (0.25, true, true));
    assert_eq!(band.session.done_step_ids().len(), steps);
    assert!(band.session.has_unsaved_changes());
    band.session.undo().unwrap();
    assert!(band.session.project().buses().is_empty(), "undo takes back the making of the bus, the step before");
}

#[test]
fn a_bus_volume_off_the_fader_or_a_bus_that_is_not_there_is_refused() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    assert_eq!(band.session.set_bus_setting(drums, StripSetting::Volume(1.5)), Err(CommandError::BadVolume));
    assert_eq!(band.session.set_bus_setting(BusId(42), StripSetting::Muted(true)), Err(CommandError::UnknownBus(BusId(42))));
}

#[test]
fn a_tracks_fader_mute_and_solo_are_the_same_strip_settings_a_bus_has() {
    let mut band = a_synth_and_snare();
    band.session.set_track_setting(band.snare, TrackSetting::Volume(0.5)).unwrap();
    band.session.set_track_setting(band.snare, TrackSetting::Soloed(true)).unwrap();
    let strip = &band.session.project().tracks()[1].strip;
    assert_eq!((strip.volume, strip.soloed), (0.5, true));
}

#[test]
fn making_renaming_routing_and_deleting_a_bus_leave_an_open_proposal_open() {
    let mut band = a_synth_and_snare();
    let proposal = open_proposal_on(&mut band.session, "Synth", 1);

    let drums = add_bus(&mut band.session, "Drums");
    band.session.edit(vec![Command::RenameBus { bus: drums, name: "Beats".into() }]).unwrap();
    route(&mut band.session, band.snare, Output::Bus(drums));
    band.session.edit(vec![Command::RemoveBus { bus: drums }]).unwrap();

    assert_eq!(band.session.proposal().map(|open| open.id), Some(proposal.id));
}

#[test]
fn soloing_a_bus_plays_its_tracks_and_silences_the_others() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    route(&mut band.session, band.snare, Output::Bus(drums));

    band.session.set_bus_setting(drums, StripSetting::Soloed(true)).unwrap();

    assert_eq!(band.session.project().silent_tracks(), vec![band.synth]);
    assert!(band.session.project().buses_kept_heard_by_a_solo().is_empty(), "a bus soloed itself shows its own S");
}

#[test]
fn soloing_a_track_on_a_bus_keeps_the_bus_heard_and_says_so() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    let keys = add_bus(&mut band.session, "Keys");
    route(&mut band.session, band.snare, Output::Bus(drums));

    band.session.set_track_setting(band.snare, TrackSetting::Soloed(true)).unwrap();

    assert_eq!(band.session.project().silent_tracks(), vec![band.synth]);
    assert_eq!(band.session.project().buses_kept_heard_by_a_solo(), vec![drums]);
    assert!(!band.session.project().buses_kept_heard_by_a_solo().contains(&keys));
}

#[test]
fn muting_a_bus_leaves_its_tracks_own_strips_alone() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    route(&mut band.session, band.snare, Output::Bus(drums));

    band.session.set_bus_setting(drums, StripSetting::Muted(true)).unwrap();

    assert!(band.session.project().silent_tracks().is_empty());
}

#[test]
fn a_duplicated_track_goes_where_its_original_goes() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    route(&mut band.session, band.snare, Output::Bus(drums));

    band.session.edit(vec![Command::DuplicateTrack { track: band.snare, name: "Snare 2".into() }]).unwrap();

    let copy = band.session.project().tracks().iter().find(|t| t.name == "Snare 2").unwrap();
    assert_eq!(copy.output, Output::Bus(drums));
}

#[test]
fn a_deleted_track_comes_back_on_its_bus() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    route(&mut band.session, band.snare, Output::Bus(drums));

    band.session.edit(vec![Command::RemoveTrack { track: band.snare }]).unwrap();
    band.session.undo().unwrap();

    assert_eq!(output_of(&band.session, band.snare), Output::Bus(drums));
}

fn saved_with_a_bus() -> (Project, BusId, TrackId) {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    add_bus(&mut band.session, "Keys");
    route(&mut band.session, band.snare, Output::Bus(drums));
    band.session.set_bus_setting(drums, StripSetting::Volume(0.5)).unwrap();
    band.session.set_bus_setting(drums, StripSetting::Soloed(true)).unwrap();
    band.session.edit(vec![Command::SetBusPan { bus: drums, pan: -30 }, Command::SetBusSend { bus: drums, send: 40 }]).unwrap();
    (band.session.project().clone(), drums, band.snare)
}

#[test]
fn buses_and_where_each_track_goes_round_trip_through_the_file() {
    let (project, _, _) = saved_with_a_bus();

    let opened = Project::from_file_text(&project.to_file_text()).unwrap();

    assert_eq!(opened, project);
}

#[test]
fn the_file_lists_each_bus_with_its_strip_and_names_a_tracks_bus_only_when_it_has_one() {
    let (project, drums, snare) = saved_with_a_bus();
    let file: Value = serde_json::from_str(&project.to_file_text()).unwrap();

    assert_eq!(file["version"], json!(15));
    assert_eq!(file["buses"][0], json!({"id": drums.0, "name": "Drums", "muted": false, "soloed": true, "volume": 0.5, "pan": -30, "reverb_send": 40}));
    assert_eq!(file["buses"][1], json!({"id": drums.0 + 1, "name": "Keys", "muted": false, "soloed": false, "volume": 1.0}));
    let tracks = file["tracks"].as_array().unwrap();
    let saved = |id: TrackId| tracks.iter().find(|t| t["id"] == id.0).unwrap();
    assert_eq!(saved(snare)["output_bus"], json!(drums.0));
    assert!(saved(project.tracks()[0].id).get("output_bus").is_none());
}

#[test]
fn a_project_with_no_buses_writes_no_buses() {
    let band = a_synth_and_snare();
    let file: Value = serde_json::from_str(&band.session.project().to_file_text()).unwrap();
    assert!(file.get("buses").is_none());
}

#[test]
fn a_version_10_file_from_before_buses_opens_with_none_and_every_track_on_the_master() {
    let opened = Project::from_file_text(include_str!("../fixtures/project-version-10.json")).unwrap();
    assert!(opened.buses().is_empty());
    assert!(!opened.tracks().is_empty());
    assert!(opened.tracks().iter().all(|t| t.output == Output::Master));
}

fn refusal_of(file: &Value) -> String {
    Project::from_file_text(&file.to_string()).unwrap_err().to_string()
}

#[test]
fn a_file_with_a_track_going_to_a_bus_it_does_not_hold_is_refused_as_damaged() {
    let (project, _, snare) = saved_with_a_bus();
    let mut file: Value = serde_json::from_str(&project.to_file_text()).unwrap();
    let tracks = file["tracks"].as_array_mut().unwrap();
    tracks.iter_mut().find(|t| t["id"] == snare.0).unwrap()["output_bus"] = json!(5_000);

    assert!(refusal_of(&file).contains("track \"Snare\" goes to bus 5000, which is not in the file"), "{}", refusal_of(&file));
}

#[test]
fn a_file_with_a_bus_sharing_an_id_or_a_name_or_off_the_fader_is_refused_as_damaged() {
    let (project, _, snare) = saved_with_a_bus();
    let file: Value = serde_json::from_str(&project.to_file_text()).unwrap();

    let mut shares_an_id = file.clone();
    shares_an_id["buses"][1]["id"] = json!(snare.0);
    assert!(refusal_of(&shares_an_id).contains(&format!("share the id {}", snare.0)), "{}", refusal_of(&shares_an_id));

    let mut shares_a_name = file.clone();
    shares_a_name["buses"][1]["name"] = json!("Drums");
    assert!(refusal_of(&shares_a_name).contains("two buses are called \"Drums\""), "{}", refusal_of(&shares_a_name));

    let mut too_loud = file.clone();
    too_loud["buses"][0]["volume"] = json!(2.0);
    assert!(refusal_of(&too_loud).contains("bus \"Drums\" has a volume of 2"), "{}", refusal_of(&too_loud));
}

#[test]
fn a_buss_pan_and_send_are_undo_steps_like_a_tracks() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");

    band.session.edit(vec![Command::SetBusPan { bus: drums, pan: 20 }]).unwrap();
    band.session.edit(vec![Command::SetBusSend { bus: drums, send: 60 }]).unwrap();
    assert_eq!((bus(&band.session, drums).strip.pan.towards_the_right(), bus(&band.session, drums).strip.reverb_send.percent()), (20, 60));

    band.session.undo().unwrap();
    band.session.undo().unwrap();
    assert_eq!(bus(&band.session, drums).strip, saw_core::Strip::AT_REST);
    assert_eq!(
        refused_changing_nothing(&mut band.session, vec![Command::SetBusSend { bus: drums, send: 101 }]),
        CommandError::BadSend { send: 101 }.to_string()
    );
}

#[test]
fn claude_is_not_told_a_track_on_a_soloed_bus_is_silent_and_is_told_what_a_soloed_bus_does() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    route(&mut band.session, band.snare, Output::Bus(drums));
    band.session.set_bus_setting(drums, StripSetting::Soloed(true)).unwrap();

    let context = band.session.chat_context(&[], None);

    assert!(context.contains("\"Synth\" (a synth; silent while another track is soloed)"), "{context}");
    let snare_line = context.lines().find(|line| line.starts_with("\"Snare\" (")).expect("the snare is described");
    assert!(!snare_line.contains("silent"), "{snare_line}");
    assert!(context.contains("While a track or bus is soloed, only soloed tracks and the tracks on a soloed bus are heard.\n"), "{context}");
}

#[test]
fn a_track_put_back_after_its_bus_has_gone_comes_back_on_the_master() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    route(&mut band.session, band.snare, Output::Bus(drums));
    let mut project = band.session.project().clone();
    let snare = project.tracks()[1].clone();
    project.apply(Command::RemoveTrack { track: band.snare }).unwrap();
    project.apply(Command::RemoveBus { bus: drums }).unwrap();

    project.apply(Command::RestoreTrack { index: 1, track: snare, clips: Vec::new() }).unwrap();

    assert_eq!(project.tracks()[1].output, Output::Master);
    assert_eq!(Project::from_file_text(&project.to_file_text()).unwrap(), project);
}

#[test]
fn a_bus_name_read_from_a_file_is_trimmed_as_a_given_one_is() {
    let (project, _, _) = saved_with_a_bus();
    let mut file: Value = serde_json::from_str(&project.to_file_text()).unwrap();
    file["buses"][1]["name"] = json!("  Keys  ");

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(bus_names(&opened), ["Drums", "Keys"]);
}

#[test]
fn a_bus_made_for_tracks_is_the_next_free_bus_n_with_them_routed_to_it_in_one_undo_step() {
    let mut band = a_synth_and_snare();
    add_bus(&mut band.session, "Bus 1");
    let steps_before = band.session.done_step_ids().len();

    let commands = band.session.project().commands_making_a_bus_for(&[band.synth, band.snare]);
    band.session.edit(commands).unwrap();

    let made = band.session.project().buses().last().unwrap().clone();
    assert_eq!(made.name, "Bus 2");
    assert_eq!([output_of(&band.session, band.synth), output_of(&band.session, band.snare)], [Output::Bus(made.id); 2]);
    assert_eq!(band.session.done_step_ids().len(), steps_before + 1);
    band.session.undo().unwrap();
    assert_eq!(bus_names(band.session.project()), ["Bus 1"]);
    assert_eq!(output_of(&band.session, band.snare), Output::Master);
}

#[test]
fn a_bus_made_for_no_track_is_only_the_new_bus() {
    let band = a_synth_and_snare();

    assert_eq!(band.session.project().commands_making_a_bus_for(&[]), [Command::AddBus { name: "Bus 1".into() }]);
}

#[test]
fn a_bus_kept_heard_names_the_soloed_tracks_that_keep_it_heard() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    let keys = add_bus(&mut band.session, "Keys");
    route(&mut band.session, band.snare, Output::Bus(drums));
    route(&mut band.session, band.synth, Output::Bus(drums));
    band.session.set_track_setting(band.snare, TrackSetting::Soloed(true)).unwrap();
    band.session.set_track_setting(band.synth, TrackSetting::Soloed(true)).unwrap();

    let p = band.session.project();
    assert_eq!(p.soloed_strips_keeping_heard(drums), [saw_core::StripKey::Track(band.synth), saw_core::StripKey::Track(band.snare)]);
    assert!(p.soloed_strips_keeping_heard(keys).is_empty());
}

#[test]
fn a_soloed_bus_is_kept_heard_by_nothing_but_itself() {
    let mut band = a_synth_and_snare();
    let drums = add_bus(&mut band.session, "Drums");
    route(&mut band.session, band.snare, Output::Bus(drums));
    band.session.set_track_setting(band.snare, TrackSetting::Soloed(true)).unwrap();

    band.session.set_bus_setting(drums, StripSetting::Soloed(true)).unwrap();

    assert!(band.session.project().soloed_strips_keeping_heard(drums).is_empty());
    assert!(band.session.project().soloed_strips_keeping_heard(BusId(9_999)).is_empty());
}

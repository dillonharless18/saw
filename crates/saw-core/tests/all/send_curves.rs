use crate::common;

use common::saved_json;
use saw_core::{Automated, BusId, Command, CommandError, CurveEdit, Project, Session, Sound, StripKey, TimeSignature, TrackId};
use serde_json::json;

struct Band {
    session: Session,
    synth: TrackId,
    drums: BusId,
    verb: BusId,
}

fn a_synth_sending_to_two_buses() -> Band {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let synth = project.tracks()[0].id;
    project.add_track_playing("Snare", Sound::DrumKit);
    let mut session = Session::new(project);
    let drums = add_bus(&mut session, "Drums");
    let verb = add_bus(&mut session, "Verb");
    for (place, bus) in [drums, verb].into_iter().enumerate() {
        session.edit(vec![Command::AddSend { strip: StripKey::Track(synth), place, bus, amount: 20 }]).unwrap();
    }
    Band { session, synth, drums, verb }
}

fn add_bus(s: &mut Session, name: &str) -> BusId {
    s.edit(vec![Command::AddBus { name: name.to_string() }]).unwrap();
    s.project().buses().last().expect("the bus was made").id
}

fn send_lane(from: TrackId, to: BusId) -> Automated {
    Automated::Send { from: StripKey::Track(from), to }
}

fn drawn(s: &mut Session, of: Automated, points: &[(u64, f32)]) -> Result<(), CommandError> {
    let edits = points.iter().map(|&(tick, value)| Command::EditCurve { of, edit: CurveEdit::Add { tick, value } }).collect();
    s.edit(edits).map(|_| ())
}

fn points_of(s: &Session, of: Automated) -> Option<Vec<(u64, f32)>> {
    s.project().curve(of).map(|curve| curve.points().iter().map(|point| (point.tick, point.value)).collect())
}

#[test]
fn a_send_lane_runs_from_0_to_100_and_names_its_strip() {
    let lane = Automated::Send { from: StripKey::Bus(BusId(3)), to: BusId(4) };

    assert_eq!(lane.range(), 0.0..=100.0);
    assert_eq!(lane.track(), None);
    assert_eq!(send_lane(TrackId(2), BusId(4)).track(), Some(TrackId(2)));
}

#[test]
fn each_send_has_its_own_curve_drawn_as_one_undo_step() {
    let mut band = a_synth_sending_to_two_buses();
    let (to_drums, to_verb) = (send_lane(band.synth, band.drums), send_lane(band.synth, band.verb));

    drawn(&mut band.session, to_verb, &[(0, 0.0), (1_920, 80.0)]).unwrap();

    assert_eq!(points_of(&band.session, to_verb), Some(vec![(0, 0.0), (1_920, 80.0)]));
    assert_eq!(points_of(&band.session, to_drums), Some(Vec::new()), "the other send's curve is its own");
    band.session.undo().unwrap();
    assert_eq!(points_of(&band.session, to_verb), Some(Vec::new()));
    band.session.redo().unwrap();
    assert_eq!(points_of(&band.session, to_verb), Some(vec![(0, 0.0), (1_920, 80.0)]));
}

#[test]
fn a_point_drawn_past_100_is_held_to_100() {
    let mut band = a_synth_sending_to_two_buses();
    let to_verb = send_lane(band.synth, band.verb);

    drawn(&mut band.session, to_verb, &[(0, 130.0)]).unwrap();

    assert_eq!(points_of(&band.session, to_verb), Some(vec![(0, 100.0)]));
}

#[test]
fn a_bus_sends_curve_is_drawn_as_a_tracks_is() {
    let mut band = a_synth_sending_to_two_buses();
    band.session.edit(vec![Command::AddSend { strip: StripKey::Bus(band.drums), place: 0, bus: band.verb, amount: 50 }]).unwrap();
    let lane = Automated::Send { from: StripKey::Bus(band.drums), to: band.verb };

    drawn(&mut band.session, lane, &[(480, 30.0)]).unwrap();

    assert_eq!(points_of(&band.session, lane), Some(vec![(480, 30.0)]));
    assert_eq!(points_of(&band.session, Automated::MasterVolume), Some(Vec::new()), "a bus's send never falls through to the master");
}

#[test]
fn a_curve_for_a_send_not_there_is_refused_and_there_is_none_to_read() {
    let mut band = a_synth_sending_to_two_buses();
    let snare = band.session.project().tracks()[1].id;

    let refused = drawn(&mut band.session, send_lane(snare, band.verb), &[(0, 10.0)]);

    assert!(matches!(refused, Err(CommandError::NoSendTo { .. })), "{refused:?}");
    assert_eq!(points_of(&band.session, send_lane(snare, band.verb)), None);
}

#[test]
fn removing_a_send_takes_its_curve_and_undo_puts_both_back() {
    let mut band = a_synth_sending_to_two_buses();
    let to_drums = send_lane(band.synth, band.drums);
    drawn(&mut band.session, to_drums, &[(0, 10.0), (960, 90.0)]).unwrap();

    band.session.edit(vec![Command::RemoveSend { strip: StripKey::Track(band.synth), bus: band.drums }]).unwrap();
    assert_eq!(points_of(&band.session, to_drums), None);
    band.session.undo().unwrap();

    assert_eq!(points_of(&band.session, to_drums), Some(vec![(0, 10.0), (960, 90.0)]));
    let buses: Vec<BusId> = band.session.project().strip(StripKey::Track(band.synth)).unwrap().buses_sent_to().collect();
    assert_eq!(buses, [band.drums, band.verb], "back in its place");
}

#[test]
fn a_send_added_again_after_its_removal_starts_with_no_curve() {
    let mut band = a_synth_sending_to_two_buses();
    let to_drums = send_lane(band.synth, band.drums);
    drawn(&mut band.session, to_drums, &[(0, 10.0)]).unwrap();

    band.session.edit(vec![Command::RemoveSend { strip: StripKey::Track(band.synth), bus: band.drums }]).unwrap();
    band.session.edit(vec![Command::AddSend { strip: StripKey::Track(band.synth), place: 0, bus: band.drums, amount: 20 }]).unwrap();

    assert_eq!(points_of(&band.session, to_drums), Some(Vec::new()));
}

#[test]
fn deleting_a_bus_takes_the_curves_of_the_sends_to_it_and_of_its_own_sends_and_undo_puts_them_back() {
    let mut band = a_synth_sending_to_two_buses();
    band.session.edit(vec![Command::AddSend { strip: StripKey::Bus(band.drums), place: 0, bus: band.verb, amount: 50 }]).unwrap();
    let (to_drums, drums_to_verb) = (send_lane(band.synth, band.drums), Automated::Send { from: StripKey::Bus(band.drums), to: band.verb });
    drawn(&mut band.session, to_drums, &[(0, 40.0)]).unwrap();
    drawn(&mut band.session, drums_to_verb, &[(0, 60.0)]).unwrap();

    band.session.edit(vec![Command::RemoveBus { bus: band.drums }]).unwrap();
    assert_eq!((points_of(&band.session, to_drums), points_of(&band.session, drums_to_verb)), (None, None));
    band.session.undo().unwrap();

    assert_eq!(points_of(&band.session, to_drums), Some(vec![(0, 40.0)]));
    assert_eq!(points_of(&band.session, drums_to_verb), Some(vec![(0, 60.0)]));
}

#[test]
fn deleting_a_track_takes_its_send_curves_and_undo_puts_them_back() {
    let mut band = a_synth_sending_to_two_buses();
    let to_verb = send_lane(band.synth, band.verb);
    drawn(&mut band.session, to_verb, &[(0, 70.0)]).unwrap();

    band.session.edit(vec![Command::RemoveTrack { track: band.synth }]).unwrap();
    assert_eq!(points_of(&band.session, to_verb), None);
    band.session.undo().unwrap();

    assert_eq!(points_of(&band.session, to_verb), Some(vec![(0, 70.0)]));
}

#[test]
fn a_sends_curve_is_saved_with_the_send_and_comes_back() {
    let mut band = a_synth_sending_to_two_buses();
    drawn(&mut band.session, send_lane(band.synth, band.verb), &[(0, 5.0), (1_920, 95.0)]).unwrap();
    let p = band.session.project();

    let file = saved_json(p);
    let sends = &file["tracks"][0]["sends"];

    assert_eq!(sends[0], json!({ "bus": band.drums.0, "amount": 20 }), "a send with no curve saves none");
    assert_eq!(sends[1], json!({ "bus": band.verb.0, "amount": 20, "curve": [{ "tick": 0, "value": 5.0 }, { "tick": 1_920, "value": 95.0 }] }));
    assert_eq!(&Project::from_file_text(&p.to_file_text()).unwrap(), p);
}

#[test]
fn a_bus_sends_curve_is_saved_and_comes_back() {
    let mut band = a_synth_sending_to_two_buses();
    band.session.edit(vec![Command::AddSend { strip: StripKey::Bus(band.drums), place: 0, bus: band.verb, amount: 50 }]).unwrap();
    drawn(&mut band.session, Automated::Send { from: StripKey::Bus(band.drums), to: band.verb }, &[(960, 25.0)]).unwrap();
    let p = band.session.project();

    let reopened = Project::from_file_text(&p.to_file_text()).unwrap();

    assert_eq!(&reopened, p);
    assert_eq!(reopened.curve(Automated::Send { from: StripKey::Bus(band.drums), to: band.verb }).map(|curve| curve.points().len()), Some(1));
}

#[test]
fn a_duplicate_track_takes_its_sends_curves() {
    let mut band = a_synth_sending_to_two_buses();
    drawn(&mut band.session, send_lane(band.synth, band.verb), &[(0, 70.0)]).unwrap();

    band.session.edit(vec![Command::DuplicateTrack { track: band.synth, name: "Synth copy".to_string() }]).unwrap();

    let copy = band.session.project().tracks().iter().find(|t| t.name == "Synth copy").unwrap().id;
    assert_eq!(points_of(&band.session, send_lane(copy, band.verb)), Some(vec![(0, 70.0)]));
}

#[test]
fn a_file_with_a_send_curve_point_over_100_is_damaged() {
    let band = a_synth_sending_to_two_buses();
    let mut file = saved_json(band.session.project());
    file["tracks"][0]["sends"][1]["curve"] = json!([{ "tick": 0, "value": 120.0 }]);

    let refusal = Project::from_file_text(&file.to_string()).unwrap_err().to_string();

    assert!(refusal.starts_with("it is damaged: the curve of track \"Synth\"'s send to bus"), "{refusal}");
}

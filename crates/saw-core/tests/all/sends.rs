use crate::common;

use common::{open_proposal_on, refused_changing_nothing, saved_json};
use saw_core::{BusId, Command, LiveSetting, Output, Project, SendAmount, SendRefusal, Session, Sound, StripKey, TimeSignature, TrackId, TrackSetting};
use serde_json::{Value, json};

struct Band {
    session: Session,
    synth: TrackId,
    snare: TrackId,
    drums: BusId,
    verb: BusId,
}

fn a_band_with_two_buses() -> Band {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let synth = project.tracks()[0].id;
    let snare = project.add_track_playing("Snare", Sound::DrumKit);
    let mut session = Session::new(project);
    let drums = add_bus(&mut session, "Drums");
    let verb = add_bus(&mut session, "Verb");
    Band { session, synth, snare, drums, verb }
}

fn add_bus(s: &mut Session, name: &str) -> BusId {
    s.edit(vec![Command::AddBus { name: name.to_string() }]).unwrap();
    s.project().buses().last().expect("the bus was made").id
}

fn add_send(s: &mut Session, strip: StripKey, bus: BusId, amount: u8) {
    let place = s.project().strip(strip).expect("the strip is there").sends.len();
    s.edit(vec![Command::AddSend { strip, place, bus, amount }]).unwrap();
}

fn sends_of(s: &Session, strip: StripKey) -> Vec<(BusId, u8)> {
    s.project().strip(strip).expect("the strip is there").sends.iter().map(|send| (send.bus, send.amount.percent())).collect()
}

fn refusal_words(p: &Project, from: StripKey, to: BusId) -> Option<String> {
    p.send_refusal(from, to).map(|refusal| refusal.to_string())
}

#[test]
fn a_strip_at_rest_sends_nowhere_and_an_amount_runs_from_0_to_100() {
    assert!(saw_core::Strip::AT_REST.sends.is_empty());
    assert_eq!(SendAmount::of(0).map(SendAmount::percent), Some(0));
    assert_eq!(SendAmount::of(100).map(SendAmount::percent), Some(100));
    assert_eq!(SendAmount::of(101), None);
}

#[test]
fn adding_a_send_is_one_undo_step_and_a_track_can_send_to_two_buses_at_once() {
    let mut band = a_band_with_two_buses();
    let synth = StripKey::Track(band.synth);
    let steps_before = band.session.done_step_ids().len();

    add_send(&mut band.session, synth, band.drums, 30);
    add_send(&mut band.session, synth, band.verb, 45);

    assert_eq!(sends_of(&band.session, synth), [(band.drums, 30), (band.verb, 45)]);
    assert_eq!(band.session.done_step_ids().len(), steps_before + 2);
    band.session.undo().unwrap();
    assert_eq!(sends_of(&band.session, synth), [(band.drums, 30)]);
    band.session.redo().unwrap();
    assert_eq!(sends_of(&band.session, synth), [(band.drums, 30), (band.verb, 45)]);
}

#[test]
fn a_bus_sends_to_another_bus() {
    let mut band = a_band_with_two_buses();

    add_send(&mut band.session, StripKey::Bus(band.drums), band.verb, 20);

    assert_eq!(sends_of(&band.session, StripKey::Bus(band.drums)), [(band.verb, 20)]);
}

#[test]
fn a_track_may_send_to_the_bus_it_goes_out_to() {
    let mut band = a_band_with_two_buses();
    band.session.edit(vec![Command::RouteTrack { track: band.snare, output: Output::Bus(band.drums) }]).unwrap();

    assert_eq!(band.session.project().send_refusal(StripKey::Track(band.snare), band.drums), None);
}

#[test]
fn the_check_refuses_a_send_to_itself_with_a_reason() {
    let band = a_band_with_two_buses();
    let p = band.session.project();

    assert_eq!(p.send_refusal(StripKey::Bus(band.drums), band.drums), Some(SendRefusal::ToItself { bus: "Drums".to_string() }));
    assert_eq!(refusal_words(p, StripKey::Bus(band.drums), band.drums).unwrap(), "the bus \"Drums\" cannot send to itself");
}

#[test]
fn the_check_refuses_a_send_that_closes_a_loop_and_names_the_way_round() {
    let mut band = a_band_with_two_buses();
    let bass = add_bus(&mut band.session, "Bass");
    add_send(&mut band.session, StripKey::Bus(band.drums), band.verb, 20);
    add_send(&mut band.session, StripKey::Bus(band.verb), bass, 20);
    let p = band.session.project();

    assert_eq!(
        refusal_words(p, StripKey::Bus(bass), band.drums).unwrap(),
        "a send from \"Bass\" to \"Drums\" would make a loop: \"Drums\" already reaches \"Bass\" through \"Drums\" → \"Verb\" → \"Bass\""
    );
    assert!(matches!(p.send_refusal(StripKey::Bus(band.verb), band.drums), Some(SendRefusal::MakesALoop { .. })));
    assert_eq!(p.send_refusal(StripKey::Bus(band.drums), bass), None, "a second way to the same bus is no loop");
}

#[test]
fn the_check_refuses_the_master_a_second_send_to_one_bus_and_a_bus_not_there() {
    let mut band = a_band_with_two_buses();
    let synth = StripKey::Track(band.synth);
    add_send(&mut band.session, synth, band.drums, 10);
    let p = band.session.project();

    assert_eq!(refusal_words(p, StripKey::Master, band.drums).unwrap(), "the master sends to no bus");
    assert_eq!(refusal_words(p, synth, band.drums).unwrap(), "\"Synth\" already sends to \"Drums\"");
    assert_eq!(refusal_words(p, synth, BusId(999)).unwrap(), "there is no bus 999");
    assert_eq!(refusal_words(p, StripKey::Track(TrackId(998)), band.drums).unwrap(), "there is no track 998");
}

#[test]
fn the_buses_a_strip_may_send_to_leave_out_what_the_check_refuses() {
    let mut band = a_band_with_two_buses();
    let bass = add_bus(&mut band.session, "Bass");
    add_send(&mut band.session, StripKey::Bus(band.drums), band.verb, 20);
    let p = band.session.project();

    assert_eq!(p.buses_it_may_send_to(StripKey::Bus(band.verb)), [bass]);
    assert_eq!(p.buses_it_may_send_to(StripKey::Bus(band.drums)), [bass]);
    assert_eq!(p.buses_it_may_send_to(StripKey::Track(band.synth)), [band.drums, band.verb, bass]);
    assert!(p.buses_it_may_send_to(StripKey::Master).is_empty());
}

#[test]
fn a_refused_send_changes_nothing_and_says_why() {
    let mut band = a_band_with_two_buses();
    add_send(&mut band.session, StripKey::Bus(band.drums), band.verb, 20);

    let looping = refused_changing_nothing(&mut band.session, vec![Command::AddSend { strip: StripKey::Bus(band.verb), place: 0, bus: band.drums, amount: 10 }]);
    let too_much = refused_changing_nothing(&mut band.session, vec![Command::AddSend { strip: StripKey::Track(band.synth), place: 0, bus: band.drums, amount: 101 }]);
    let nowhere = refused_changing_nothing(&mut band.session, vec![Command::AddSend { strip: StripKey::Track(band.synth), place: 1, bus: band.drums, amount: 10 }]);

    assert!(looping.contains("would make a loop"), "{looping}");
    assert_eq!(too_much, "a send is a whole number from 0 (nothing sent) to 100 (got 101)");
    assert_eq!(nowhere, "\"Synth\" has no send at place 2");
}

#[test]
fn changing_a_sends_amount_is_one_undo_step() {
    let mut band = a_band_with_two_buses();
    let snare = StripKey::Track(band.snare);
    add_send(&mut band.session, snare, band.drums, 10);

    band.session.edit(vec![Command::SetSend { strip: snare, bus: band.drums, amount: 70 }]).unwrap();

    assert_eq!(sends_of(&band.session, snare), [(band.drums, 70)]);
    band.session.undo().unwrap();
    assert_eq!(sends_of(&band.session, snare), [(band.drums, 10)]);
}

#[test]
fn changing_a_send_that_is_not_there_is_refused_and_to_the_same_amount_makes_no_step() {
    let mut band = a_band_with_two_buses();
    let snare = StripKey::Track(band.snare);
    add_send(&mut band.session, snare, band.drums, 10);
    let steps_before = band.session.done_step_ids().len();

    let missing = refused_changing_nothing(&mut band.session, vec![Command::SetSend { strip: snare, bus: band.verb, amount: 5 }]);
    band.session.edit(vec![Command::SetSend { strip: snare, bus: band.drums, amount: 10 }]).unwrap();

    assert_eq!(missing, "\"Snare\" sends nothing to \"Verb\"");
    assert_eq!(band.session.done_step_ids().len(), steps_before);
}

#[test]
fn a_drag_of_a_send_is_one_undo_step_and_each_send_is_its_own_control() {
    let mut band = a_band_with_two_buses();
    let snare = StripKey::Track(band.snare);
    add_send(&mut band.session, snare, band.drums, 10);
    add_send(&mut band.session, snare, band.verb, 0);
    let steps_before = band.session.done_step_ids().len();

    for amount in [20, 40, 60] {
        band.session.drag(LiveSetting::Send { strip: snare, bus: band.drums, amount }).unwrap();
        assert_eq!(sends_of(&band.session, snare)[0], (band.drums, amount), "heard at once");
    }
    band.session.drag(LiveSetting::Send { strip: snare, bus: band.verb, amount: 33 }).unwrap();
    band.session.end_drag();

    assert_eq!(band.session.done_step_ids().len(), steps_before + 2, "moving another send ends the first drag");
    band.session.undo().unwrap();
    assert_eq!(sends_of(&band.session, snare), [(band.drums, 60), (band.verb, 0)]);
    band.session.undo().unwrap();
    assert_eq!(sends_of(&band.session, snare), [(band.drums, 10), (band.verb, 0)]);
}

#[test]
fn removing_a_send_is_one_undo_step_and_undo_puts_it_back_in_its_place() {
    let mut band = a_band_with_two_buses();
    let bass = add_bus(&mut band.session, "Bass");
    let synth = StripKey::Track(band.synth);
    for (bus, amount) in [(band.drums, 10), (band.verb, 20), (bass, 30)] {
        add_send(&mut band.session, synth, bus, amount);
    }

    band.session.edit(vec![Command::RemoveSend { strip: synth, bus: band.verb }]).unwrap();
    assert_eq!(sends_of(&band.session, synth), [(band.drums, 10), (bass, 30)]);
    band.session.undo().unwrap();

    assert_eq!(sends_of(&band.session, synth), [(band.drums, 10), (band.verb, 20), (bass, 30)]);
}

#[test]
fn deleting_a_bus_removes_every_send_to_it_in_the_same_step_and_undo_puts_them_back() {
    let mut band = a_band_with_two_buses();
    let bass = add_bus(&mut band.session, "Bass");
    let [synth, snare, drums] = [StripKey::Track(band.synth), StripKey::Track(band.snare), StripKey::Bus(band.drums)];
    add_send(&mut band.session, synth, band.drums, 10);
    add_send(&mut band.session, synth, band.verb, 20);
    add_send(&mut band.session, synth, bass, 30);
    add_send(&mut band.session, snare, band.verb, 40);
    add_send(&mut band.session, drums, band.verb, 50);
    let steps_before = band.session.done_step_ids().len();

    band.session.edit(vec![Command::RemoveBus { bus: band.verb }]).unwrap();

    assert_eq!(band.session.done_step_ids().len(), steps_before + 1);
    assert_eq!(sends_of(&band.session, synth), [(band.drums, 10), (bass, 30)]);
    assert!(sends_of(&band.session, snare).is_empty());
    assert!(sends_of(&band.session, drums).is_empty());
    band.session.undo().unwrap();
    assert_eq!(sends_of(&band.session, synth), [(band.drums, 10), (band.verb, 20), (bass, 30)]);
    assert_eq!(sends_of(&band.session, snare), [(band.verb, 40)]);
    assert_eq!(sends_of(&band.session, drums), [(band.verb, 50)]);
    band.session.redo().unwrap();
    assert_eq!(sends_of(&band.session, synth), [(band.drums, 10), (bass, 30)]);
}

#[test]
fn a_deleted_bus_keeps_its_own_sends_for_undo() {
    let mut band = a_band_with_two_buses();
    add_send(&mut band.session, StripKey::Bus(band.drums), band.verb, 25);

    band.session.edit(vec![Command::RemoveBus { bus: band.drums }]).unwrap();
    band.session.undo().unwrap();

    assert_eq!(sends_of(&band.session, StripKey::Bus(band.drums)), [(band.verb, 25)]);
}

#[test]
fn a_duplicate_track_takes_its_originals_sends() {
    let mut band = a_band_with_two_buses();
    add_send(&mut band.session, StripKey::Track(band.snare), band.verb, 35);

    band.session.edit(vec![Command::DuplicateTrack { track: band.snare, name: "Snare copy".to_string() }]).unwrap();

    let copy = band.session.project().tracks().iter().find(|t| t.name == "Snare copy").unwrap().id;
    assert_eq!(sends_of(&band.session, StripKey::Track(copy)), [(band.verb, 35)]);
}

#[test]
fn send_changes_by_hand_leave_an_open_proposal_open() {
    let mut band = a_band_with_two_buses();
    let open = open_proposal_on(&mut band.session, "Synth", 1);
    let synth = StripKey::Track(band.synth);

    add_send(&mut band.session, synth, band.drums, 10);
    band.session.edit(vec![Command::SetSend { strip: synth, bus: band.drums, amount: 20 }]).unwrap();
    band.session.drag(LiveSetting::Send { strip: synth, bus: band.drums, amount: 30 }).unwrap();
    band.session.end_drag();
    band.session.edit(vec![Command::RemoveSend { strip: synth, bus: band.drums }]).unwrap();

    assert_eq!(band.session.proposal(), Some(&open));
}

#[test]
fn a_bus_a_soloed_track_sends_to_is_kept_heard_and_so_is_every_bus_it_reaches() {
    let mut band = a_band_with_two_buses();
    let bass = add_bus(&mut band.session, "Bass");
    let keys = add_bus(&mut band.session, "Keys");
    add_send(&mut band.session, StripKey::Track(band.snare), band.drums, 0);
    add_send(&mut band.session, StripKey::Bus(band.drums), band.verb, 10);
    add_send(&mut band.session, StripKey::Track(band.synth), bass, 10);

    band.session.set_track_setting(band.snare, TrackSetting::Soloed(true)).unwrap();

    let kept = band.session.project().buses_kept_heard_by_a_solo();
    assert_eq!(kept, [band.drums, band.verb]);
    assert!(!kept.contains(&bass) && !kept.contains(&keys));
}

#[test]
fn a_bus_reached_from_a_soloed_tracks_output_bus_is_kept_heard() {
    let mut band = a_band_with_two_buses();
    band.session.edit(vec![Command::RouteTrack { track: band.snare, output: Output::Bus(band.drums) }]).unwrap();
    add_send(&mut band.session, StripKey::Bus(band.drums), band.verb, 10);

    band.session.set_track_setting(band.snare, TrackSetting::Soloed(true)).unwrap();

    assert_eq!(band.session.project().buses_kept_heard_by_a_solo(), [band.drums, band.verb]);
}

#[test]
fn a_soloed_bus_keeps_heard_the_buses_its_sends_reach() {
    let mut band = a_band_with_two_buses();
    add_send(&mut band.session, StripKey::Bus(band.drums), band.verb, 10);

    band.session.set_bus_setting(band.drums, saw_core::StripSetting::Soloed(true)).unwrap();

    assert_eq!(band.session.project().buses_kept_heard_by_a_solo(), [band.verb]);
}

fn with_sends() -> Band {
    let mut band = a_band_with_two_buses();
    add_send(&mut band.session, StripKey::Track(band.synth), band.verb, 15);
    add_send(&mut band.session, StripKey::Track(band.synth), band.drums, 0);
    add_send(&mut band.session, StripKey::Bus(band.drums), band.verb, 60);
    band
}

fn bus_in(file: &mut Value, bus: BusId) -> &mut Value {
    file["buses"].as_array_mut().unwrap().iter_mut().find(|b| b["id"] == json!(bus.0)).unwrap()
}

fn track_in(file: &mut Value, track: TrackId) -> &mut Value {
    file["tracks"].as_array_mut().unwrap().iter_mut().find(|t| t["id"] == json!(track.0)).unwrap()
}

#[test]
fn sends_are_saved_in_the_project_in_order_and_come_back() {
    let band = with_sends();
    let p = band.session.project();
    let mut file = saved_json(p);

    assert_eq!(track_in(&mut file, band.synth)["sends"], json!([{ "bus": band.verb.0, "amount": 15 }, { "bus": band.drums.0, "amount": 0 }]));
    assert_eq!(bus_in(&mut file, band.drums)["sends"], json!([{ "bus": band.verb.0, "amount": 60 }]));
    assert_eq!(track_in(&mut file, band.snare).get("sends"), None, "a strip with no sends saves none");
    assert_eq!(bus_in(&mut file, band.verb).get("sends"), None);
    assert_eq!(&Project::from_file_text(&p.to_file_text()).unwrap(), p);
}

fn refusal_after(damage: impl FnOnce(&mut Value, &Band)) -> String {
    let band = with_sends();
    let mut file = saved_json(band.session.project());
    damage(&mut file, &band);
    Project::from_file_text(&file.to_string()).unwrap_err().to_string()
}

#[test]
fn a_file_with_a_send_to_a_bus_not_in_it_is_damaged() {
    let refusal = refusal_after(|file, band| track_in(file, band.synth)["sends"][0]["bus"] = json!(999));
    assert_eq!(refusal, "it is damaged: track \"Synth\" sends to bus 999, which is not in the file");
}

#[test]
fn a_file_with_a_send_over_100_is_damaged() {
    let refusal = refusal_after(|file, band| bus_in(file, band.drums)["sends"][0]["amount"] = json!(101));
    assert_eq!(refusal, "it is damaged: bus \"Drums\" has a send of 101, which is not from 0 to 100");
}

#[test]
fn a_file_with_a_bus_sending_to_itself_twice_to_one_bus_or_round_a_loop_is_damaged() {
    let to_itself = refusal_after(|file, band| bus_in(file, band.drums)["sends"][0]["bus"] = json!(band.drums.0));
    let twice = refusal_after(|file, band| {
        let to_verb = json!({ "bus": band.verb.0, "amount": 1 });
        track_in(file, band.synth)["sends"].as_array_mut().unwrap().push(to_verb);
    });
    let round = refusal_after(|file, band| bus_in(file, band.verb)["sends"] = json!([{ "bus": band.drums.0, "amount": 5 }]));

    assert_eq!(to_itself, "it is damaged: the bus \"Drums\" cannot send to itself");
    assert_eq!(twice, "it is damaged: \"Synth\" already sends to \"Verb\"");
    assert!(round.starts_with("it is damaged: a send from "), "{round}");
    assert!(round.contains("would make a loop"), "{round}");
}

#[test]
fn a_soloed_bus_keeping_another_heard_by_its_send_is_named_for_it() {
    let mut band = a_band_with_two_buses();
    add_send(&mut band.session, StripKey::Bus(band.drums), band.verb, 10);
    add_send(&mut band.session, StripKey::Track(band.snare), band.verb, 10);

    band.session.set_bus_setting(band.drums, saw_core::StripSetting::Soloed(true)).unwrap();
    band.session.set_track_setting(band.snare, TrackSetting::Soloed(true)).unwrap();

    assert_eq!(band.session.project().soloed_strips_keeping_heard(band.verb), [StripKey::Track(band.snare), StripKey::Bus(band.drums)]);
}

#[test]
fn a_buss_pan_and_reverb_send_drag_as_one_undo_step_each() {
    let mut band = a_band_with_two_buses();
    let steps_before = band.session.done_step_ids().len();

    for pan in [-10, -20, -30] {
        band.session.drag(LiveSetting::BusPan { bus: band.drums, pan }).unwrap();
    }
    for send in [10, 20] {
        band.session.drag(LiveSetting::BusSend { bus: band.drums, send }).unwrap();
    }
    band.session.end_drag();

    let strip = &band.session.project().bus_with(band.drums).unwrap().strip;
    assert_eq!((strip.pan.towards_the_right(), strip.reverb_send.percent()), (-30, 20));
    assert_eq!(band.session.done_step_ids().len(), steps_before + 2);
    band.session.undo().unwrap();
    assert_eq!(band.session.project().bus_with(band.drums).unwrap().strip.reverb_send.percent(), 0);
    band.session.undo().unwrap();
    assert_eq!(band.session.project().bus_with(band.drums).unwrap().strip.pan.towards_the_right(), 0);
}

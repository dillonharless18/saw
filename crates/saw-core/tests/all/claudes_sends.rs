use crate::common;

use common::open_proposal_on;
use saw_core::{Automated, BusId, CurveSetting, EffectKind, PluginFound, PluginsFound, PointAsked, Project, Session, Sound, StripKey, TimeSignature, TrackChange, TrackId};

const PLATE: &str = "au:aufx:Plat:ACME";

struct Band {
    session: Session,
    keys: TrackId,
}

fn keys_and_bass_with_a_reverb_and_an_echo_bus() -> Band {
    let mut project = Project::empty_with_track_named("Bass", TimeSignature::new(4, 4));
    let keys = project.add_track_playing("Keys", Sound::Synth);
    let mut session = Session::new(project);
    session.change_track(TrackChange::AddBus { name: Some("Reverb") }).unwrap();
    session.change_track(TrackChange::AddBus { name: Some("Echo") }).unwrap();
    Band { session, keys }
}

fn bus_called(s: &Session, name: &str) -> BusId {
    s.project().buses().iter().find(|bus| bus.name == name).expect("the bus").id
}

fn sends_of(s: &Session, strip: StripKey) -> Vec<(String, u8)> {
    let buses = s.project().buses();
    let name_of = |id: BusId| buses.iter().find(|bus| bus.id == id).expect("the bus").name.clone();
    s.project().strip(strip).expect("the strip").sends.iter().map(|send| (name_of(send.bus), send.amount.percent())).collect()
}

fn sent(bus: &str, percent: u8) -> (String, u8) {
    (bus.to_string(), percent)
}

fn set_send<'a>(track: &'a str, to: &'a str, amount: u8) -> TrackChange<'a> {
    TrackChange::SetSend { track, to, amount }
}

fn refusal(s: &mut Session, change: TrackChange) -> String {
    s.change_track(change).unwrap_err().to_string()
}

#[test]
fn claude_sends_a_track_to_a_bus_as_one_undo_step_with_a_card_keeping_a_proposal_open() {
    let mut band = keys_and_bass_with_a_reverb_and_an_echo_bus();
    let open = open_proposal_on(&mut band.session, "Keys", 1);

    let added = band.session.change_track(set_send("Keys", "Reverb", 25)).unwrap();

    assert_eq!(added.changes, vec!["\"Keys\" sends 25% to the bus \"Reverb\"".to_string()]);
    assert_eq!(added.proposal_set_aside, None);
    assert_eq!(band.session.proposal(), Some(&open));
    assert_eq!(sends_of(&band.session, StripKey::Track(band.keys)), [sent("Reverb", 25)]);
    assert!(band.session.undo_step(added.step).unwrap());
    assert!(sends_of(&band.session, StripKey::Track(band.keys)).is_empty());
}

#[test]
fn a_second_send_goes_last_and_a_send_already_there_has_its_amount_changed() {
    let mut band = keys_and_bass_with_a_reverb_and_an_echo_bus();
    band.session.change_track(set_send("Keys", "Reverb", 25)).unwrap();
    band.session.change_track(set_send("Keys", "Echo", 10)).unwrap();

    let changed = band.session.change_track(set_send("Keys", " Reverb ", 40)).unwrap();

    assert_eq!(changed.changes, vec!["\"Keys\" sends 40% to the bus \"Reverb\" (it sent 25%)".to_string()]);
    assert_eq!(sends_of(&band.session, StripKey::Track(band.keys)), [sent("Reverb", 40), sent("Echo", 10)]);
    band.session.undo_step(changed.step).unwrap();
    assert_eq!(sends_of(&band.session, StripKey::Track(band.keys)), [sent("Reverb", 25), sent("Echo", 10)]);
}

#[test]
fn claude_takes_a_send_off_as_one_undo_step_that_puts_it_back_in_its_place() {
    let mut band = keys_and_bass_with_a_reverb_and_an_echo_bus();
    band.session.change_track(set_send("Keys", "Reverb", 25)).unwrap();
    band.session.change_track(set_send("Keys", "Echo", 10)).unwrap();

    let removed = band.session.change_track(TrackChange::RemoveSend { track: "Keys", to: "Reverb" }).unwrap();

    assert_eq!(removed.changes, vec!["\"Keys\" no longer sends to the bus \"Reverb\" (it sent 25%)".to_string()]);
    assert_eq!(sends_of(&band.session, StripKey::Track(band.keys)), [sent("Echo", 10)]);
    band.session.undo_step(removed.step).unwrap();
    assert_eq!(sends_of(&band.session, StripKey::Track(band.keys)), [sent("Reverb", 25), sent("Echo", 10)]);
}

#[test]
fn a_bus_sends_by_its_name_and_a_send_back_the_way_it_came_is_refused_as_a_loop() {
    let mut band = keys_and_bass_with_a_reverb_and_an_echo_bus();
    let echo = bus_called(&band.session, "Echo");

    band.session.change_track(set_send("Echo", "Reverb", 30)).unwrap();

    assert_eq!(sends_of(&band.session, StripKey::Bus(echo)), [sent("Reverb", 30)]);
    assert_eq!(
        refusal(&mut band.session, set_send("Reverb", "Echo", 20)),
        "nothing was changed: a send from \"Reverb\" to \"Echo\" would make a loop: \"Echo\" already reaches \"Reverb\" through \"Echo\" → \"Reverb\""
    );
    assert!(sends_of(&band.session, StripKey::Bus(bus_called(&band.session, "Reverb"))).is_empty());
}

#[test]
fn claudes_send_changes_are_refused_in_words() {
    let mut band = keys_and_bass_with_a_reverb_and_an_echo_bus();
    band.session.change_track(set_send("Keys", "Reverb", 25)).unwrap();

    assert_eq!(refusal(&mut band.session, set_send("Reverb", "Reverb", 20)), "nothing was changed: the bus \"Reverb\" cannot send to itself");
    assert_eq!(
        refusal(&mut band.session, set_send("Keys", "Plate", 20)),
        "nothing was changed: there is no bus named \"Plate\". The buses are: \"Reverb\", \"Echo\"."
    );
    assert_eq!(
        refusal(&mut band.session, set_send("Vox", "Reverb", 20)),
        "nothing was changed: there is no track or bus named \"Vox\". The tracks are: \"Bass\", \"Keys\". The buses are: \"Reverb\", \"Echo\"."
    );
    assert_eq!(refusal(&mut band.session, set_send("Keys", "Reverb", 101)), "nothing was changed: a send is a whole number from 0 (nothing sent) to 100 (got 101)");
    assert_eq!(refusal(&mut band.session, set_send("Keys", "Reverb", 25)), "nothing was changed: \"Keys\" already sends 25% to \"Reverb\"");
    assert_eq!(
        refusal(&mut band.session, TrackChange::RemoveSend { track: "Bass", to: "Reverb" }),
        "nothing was changed: \"Bass\" sends nothing to \"Reverb\""
    );
    assert_eq!(sends_of(&band.session, StripKey::Track(band.keys)), [sent("Reverb", 25)]);
}

fn at(position: &str, value: i64) -> PointAsked {
    PointAsked { at: position.to_string(), value: value.into(), bend: 0 }
}

#[test]
fn claude_draws_a_sends_curve_and_changes_one_of_its_points() {
    let mut band = keys_and_bass_with_a_reverb_and_an_echo_bus();
    band.session.change_track(set_send("Keys", "Reverb", 25)).unwrap();
    let lane = Automated::Send { from: StripKey::Track(band.keys), to: bus_called(&band.session, "Reverb") };
    let swell = [at("1", 0), at("5", 60)];

    let drawn = band.session.change_track(TrackChange::SetCurve { track: "Keys", setting: CurveSetting::Send, to: "Reverb", place: 0, points: &swell }).unwrap();

    assert_eq!(drawn.changes, vec!["Send to \"Reverb\" curve on \"Keys\": 0% at 1.1.000 → 60% at 5.1.000".to_string()]);
    let points = |s: &Session| s.project().curve(lane).unwrap().points().iter().map(|p| (p.tick, p.value)).collect::<Vec<_>>();
    assert_eq!(points(&band.session), [(0, 0.0), (4 * 3840, 60.0)]);

    let moved = [at("5", 60), at("5", 80)];
    let changed = band.session.change_track(TrackChange::ChangePoint { track: "Keys", setting: CurveSetting::Send, to: "Reverb", place: 0, points: &moved }).unwrap();

    assert_eq!(changed.changes, vec!["Send to \"Reverb\" curve on \"Keys\": moved 60% at 5.1.000 to 80% at 5.1.000".to_string()]);
    assert_eq!(points(&band.session), [(0, 0.0), (4 * 3840, 80.0)]);
    band.session.undo_step(changed.step).unwrap();
    band.session.undo_step(drawn.step).unwrap();
    assert!(points(&band.session).is_empty());
}

#[test]
fn a_send_curve_needs_its_send_and_values_from_0_to_100() {
    let mut band = keys_and_bass_with_a_reverb_and_an_echo_bus();
    let swell = [at("1", 0), at("5", 60)];
    let too_much = [at("1", 120)];

    assert_eq!(
        refusal(&mut band.session, TrackChange::SetCurve { track: "Keys", setting: CurveSetting::Send, to: "Reverb", place: 0, points: &swell }),
        "nothing was changed: \"Keys\" sends nothing to \"Reverb\""
    );
    band.session.change_track(set_send("Keys", "Reverb", 25)).unwrap();
    assert_eq!(
        refusal(&mut band.session, TrackChange::SetCurve { track: "Keys", setting: CurveSetting::Send, to: "Reverb", place: 0, points: &too_much }),
        "nothing was changed: a send curve's values are whole numbers from 0 to 100 (got 120 at 1.1.000)"
    );
}

fn the_scan() -> PluginsFound {
    PluginsFound {
        scanning: false,
        instruments: Vec::new(),
        effects: vec![PluginFound { id: PLATE.to_string(), name: "Fake Plate".to_string(), maker: "ACME".to_string(), kind: Some(EffectKind::Reverb), starts_with: Vec::new() }],
    }
}

#[test]
fn claude_puts_an_effect_on_a_bus_by_its_name_as_on_a_track() {
    let mut band = keys_and_bass_with_a_reverb_and_an_echo_bus();
    let scan = the_scan();
    let reverb = bus_called(&band.session, "Reverb");

    let added = band.session.change_track(TrackChange::AddEffect { track: "Reverb", effect: PLATE, found: &scan }).unwrap();

    assert_eq!(added.changes, vec!["Added the effect \"Fake Plate\" to the bus \"Reverb\", in place 1".to_string()]);
    let effects = |s: &Session| s.project().strip(StripKey::Bus(reverb)).unwrap().effects.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
    assert_eq!(effects(&band.session), [PLATE]);
    let off = band.session.change_track(TrackChange::SwitchEffect { track: "Reverb", place: 0, on: false, found: &scan }).unwrap();
    assert_eq!(off.changes, vec!["Switched off the effect \"Fake Plate\" in place 1 on the bus \"Reverb\"".to_string()]);
    band.session.change_track(TrackChange::RemoveEffect { track: "Reverb", place: 0, found: &scan }).unwrap();
    assert!(effects(&band.session).is_empty());
}

#[test]
fn claude_is_told_what_each_track_and_bus_sends_and_each_sends_curve() {
    let mut band = keys_and_bass_with_a_reverb_and_an_echo_bus();
    band.session.change_track(set_send("Keys", "Reverb", 25)).unwrap();
    band.session.change_track(set_send("Keys", "Echo", 10)).unwrap();
    band.session.change_track(set_send("Echo", "Reverb", 30)).unwrap();
    let swell = [at("1", 0), at("5", 60)];
    band.session.change_track(TrackChange::SetCurve { track: "Keys", setting: CurveSetting::Send, to: "Echo", place: 0, points: &swell }).unwrap();

    let told = band.session.project().overview();

    assert!(
        told.contains("\"Keys\" (a synth; sends 25% to the bus \"Reverb\" and 10% to the bus \"Echo\", send to \"Echo\" curve 0% at 1.1.000 → 60% at 5.1.000)"),
        "{told}"
    );
    assert!(told.contains("\"Echo\" (sends 30% to the bus \"Reverb\"): no track"), "{told}");
    assert!(told.contains("\"Bass\" (a synth): one clip"), "{told}");
}

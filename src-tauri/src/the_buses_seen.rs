use saw_core::{Automated, Command, CurveEdit, Output, Project, Session, StripKey, StripSetting, TimeSignature, TrackSetting};
use serde_json::{Value, json};

use crate::ProjectView;
use crate::testing::page_json;

fn track_view<'a>(view: &'a Value, name: &str) -> &'a Value {
    view["tracks"].as_array().unwrap().iter().find(|t| t["name"] == name).unwrap()
}

#[test]
fn the_page_lists_each_bus_with_its_strip_and_says_where_each_track_goes() {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let snare = project.add_track_playing("Snare", saw_core::Sound::DrumKit);
    let mut session = Session::new(project);
    session.edit(vec![Command::AddBus { name: "Drums".into() }, Command::AddBus { name: "Keys".into() }]).unwrap();
    let (drums, keys) = (session.project().buses()[0].id, session.project().buses()[1].id);
    session.edit(vec![Command::RouteTrack { track: snare, output: Output::Bus(drums) }, Command::SetBusPan { bus: drums, pan: -20 }]).unwrap();
    session.set_bus_setting(drums, StripSetting::Volume(0.5)).unwrap();
    session.set_bus_setting(keys, StripSetting::Muted(true)).unwrap();
    session.set_track_setting(snare, TrackSetting::Soloed(true)).unwrap();

    let view = page_json(ProjectView::of(&session));

    assert_eq!(
        view["buses"],
        json!([
            {"id": drums.0, "name": "Drums", "volume": 0.5, "pan": -20, "reverbSend": 0, "muted": false, "soloed": false, "keptHeardBySolo": true, "keptHeardBy": ["Snare"], "effects": [], "effectsOn": [], "sends": [], "busesItMaySendTo": [keys.0]},
            {"id": keys.0, "name": "Keys", "volume": 1.0, "pan": 0, "reverbSend": 0, "muted": true, "soloed": false, "keptHeardBySolo": false, "keptHeardBy": [], "effects": [], "effectsOn": [], "sends": [], "busesItMaySendTo": [drums.0]},
        ])
    );
    assert_eq!(track_view(&view, "Snare")["outputBus"], json!(drums.0));
    assert_eq!(track_view(&view, "Synth")["outputBus"], Value::Null);
}

#[test]
fn each_track_lists_its_sends_in_order_with_their_amounts_and_curves() {
    let project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let synth = project.tracks()[0].id;
    let mut session = Session::new(project);
    session.edit(vec![Command::AddBus { name: "Verb".into() }, Command::AddBus { name: "Delay".into() }]).unwrap();
    let (verb, delay) = (session.project().buses()[0].id, session.project().buses()[1].id);
    let strip = StripKey::Track(synth);
    session
        .edit(vec![
            Command::AddSend { strip, place: 0, bus: delay, amount: 30 },
            Command::AddSend { strip, place: 1, bus: verb, amount: 15 },
            Command::EditCurve { of: Automated::Send { from: strip, to: verb }, edit: CurveEdit::Add { tick: 960, value: 60.0 } },
        ])
        .unwrap();

    let view = page_json(ProjectView::of(&session));

    assert_eq!(
        track_view(&view, "Synth")["sends"],
        json!([{"busId": delay.0, "amount": 30, "curve": []}, {"busId": verb.0, "amount": 15, "curve": [{"tick": 960, "value": 60.0}]}])
    );
}

#[test]
fn each_track_names_the_buses_it_may_still_send_to() {
    let project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let synth = project.tracks()[0].id;
    let mut session = Session::new(project);
    session.edit(vec![Command::AddBus { name: "Verb".into() }, Command::AddBus { name: "Delay".into() }]).unwrap();
    let (verb, delay) = (session.project().buses()[0].id, session.project().buses()[1].id);
    session.edit(vec![Command::AddSend { strip: StripKey::Track(synth), place: 0, bus: verb, amount: 30 }]).unwrap();

    let view = page_json(ProjectView::of(&session));

    assert_eq!(track_view(&view, "Synth")["busesItMaySendTo"], json!([delay.0]));
}

#[test]
fn a_bus_lists_its_own_sends_and_the_buses_it_may_still_send_to() {
    let project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let mut session = Session::new(project);
    session.edit(vec![Command::AddBus { name: "Drums".into() }, Command::AddBus { name: "Verb".into() }, Command::AddBus { name: "Delay".into() }]).unwrap();
    let [drums, verb, delay] = [0, 1, 2].map(|place| session.project().buses()[place].id);
    session.edit(vec![Command::AddSend { strip: StripKey::Bus(drums), place: 0, bus: verb, amount: 40 }]).unwrap();
    session.edit(vec![Command::AddSend { strip: StripKey::Bus(delay), place: 0, bus: drums, amount: 10 }]).unwrap();

    let view = page_json(ProjectView::of(&session));

    assert_eq!(view["buses"][0]["sends"], json!([{"busId": verb.0, "amount": 40, "curve": []}]));
    assert_eq!(view["buses"][0]["busesItMaySendTo"], json!([]), "Verb is sent to already, and Delay feeds Drums");
    assert_eq!(view["buses"][1]["busesItMaySendTo"], json!([]), "Drums and Delay both reach Verb");
}

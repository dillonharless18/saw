use saw_core::{Command, Output, Project, Session, StripSetting, TimeSignature, TrackSetting};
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
            {"id": drums.0, "name": "Drums", "volume": 0.5, "pan": -20, "reverbSend": 0, "muted": false, "soloed": false, "keptHeardBySolo": true, "effects": [], "effectsOn": []},
            {"id": keys.0, "name": "Keys", "volume": 1.0, "pan": 0, "reverbSend": 0, "muted": true, "soloed": false, "keptHeardBySolo": false, "effects": [], "effectsOn": []},
        ])
    );
    assert_eq!(track_view(&view, "Snare")["outputBus"], json!(drums.0));
    assert_eq!(track_view(&view, "Synth")["outputBus"], Value::Null);
}

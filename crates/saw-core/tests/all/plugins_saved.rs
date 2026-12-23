use saw_core::{PluginRef, Project, TimeSignature, TrackKind};
use serde_json::{Value, json};

const SYNTH: usize = 0;
const VOCALS: usize = 1;

fn every_byte() -> impl Iterator<Item = u8> + Clone {
    0..=255
}

fn saved_with_an_audio_track() -> Value {
    let mut p = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    p.add_track_of_kind("Vocals", TrackKind::Audio);
    serde_json::from_str(&p.to_file_text()).unwrap()
}

fn plugin(id: &str, state: &[u8]) -> PluginRef {
    PluginRef { id: id.to_string(), state: state.to_vec() }
}

fn opened(file: &Value) -> Project {
    Project::from_file_text(&file.to_string()).unwrap()
}

fn reopened(project: &Project) -> Project {
    Project::from_file_text(&project.to_file_text()).unwrap()
}

type Damage = fn(&mut Value);

fn refusal(file: &Value) -> String {
    Project::from_file_text(&file.to_string()).unwrap_err().to_string()
}

#[test]
fn a_track_with_an_instrument_saves_and_reopens_with_the_same_id_and_state() {
    let mut file = saved_with_an_audio_track();
    file["tracks"][SYNTH]["instrument"] = json!({ "id": "aumu:Smpl:ACME", "state": "aGVsbG8=" });

    let project = opened(&file);

    assert_eq!(project.tracks()[SYNTH].instrument, Some(plugin("aumu:Smpl:ACME", b"hello")));
    assert_eq!(reopened(&project), project);
    let again: Value = serde_json::from_str(&project.to_file_text()).unwrap();
    assert_eq!(again["tracks"][SYNTH]["instrument"], json!({ "id": "aumu:Smpl:ACME", "state": "aGVsbG8=" }));
}

#[test]
fn an_effect_saved_before_effects_could_be_switched_opens_on_and_only_an_off_effect_writes_its_switch() {
    let mut file = saved_with_an_audio_track();
    file["tracks"][VOCALS]["effects"] = json!([{ "id": "aufx:dely:ACME", "state": "" }, { "id": "aufx:verb:ACME", "state": "", "on": false }]);

    let project = opened(&file);

    assert_eq!(project.tracks()[VOCALS].strip.effects_on, vec![true, false]);
    let again: Value = serde_json::from_str(&project.to_file_text()).unwrap();
    let [delay, verb] = slots_of(&project, VOCALS);
    assert_eq!(
        again["tracks"][VOCALS]["effects"],
        json!([{ "id": "aufx:dely:ACME", "state": "", "slot": delay }, { "id": "aufx:verb:ACME", "state": "", "on": false, "slot": verb }])
    );
}

#[test]
fn a_track_with_two_effects_saves_and_reopens_with_both_in_order_with_their_states() {
    let mut file = saved_with_an_audio_track();
    file["tracks"][VOCALS]["effects"] = json!([
        { "id": "aufx:dely:ACME", "state": "AQID" },
        { "id": "aufx:verb:ACME", "state": "" },
    ]);

    let project = opened(&file);

    assert_eq!(project.tracks()[VOCALS].strip.effects, vec![plugin("aufx:dely:ACME", &[1, 2, 3]), plugin("aufx:verb:ACME", &[])]);
    assert_eq!(reopened(&project), project);
    let again: Value = serde_json::from_str(&project.to_file_text()).unwrap();
    let [delay, verb] = slots_of(&project, VOCALS);
    assert_eq!(again["tracks"][VOCALS]["effects"], json!([{ "id": "aufx:dely:ACME", "state": "AQID", "slot": delay }, { "id": "aufx:verb:ACME", "state": "", "slot": verb }]));
}

fn slots_of(project: &Project, track: usize) -> [u32; 2] {
    let slots: Vec<u32> = project.tracks()[track].strip.effect_slots.iter().map(|slot| slot.id.0).collect();
    slots.try_into().unwrap()
}

#[test]
fn every_byte_of_a_state_comes_back_whatever_its_length() {
    for length in [0, 1, 2, 3, 4, 255, 256] {
        let state: Vec<u8> = every_byte().cycle().skip(7).take(length).collect();
        let mut file = saved_with_an_audio_track();
        file["tracks"][SYNTH]["instrument"] = json!({ "id": "aumu:Smpl:ACME", "state": standard_base64(&state) });

        let project = opened(&file);

        assert_eq!(project.tracks()[SYNTH].instrument, Some(plugin("aumu:Smpl:ACME", &state)), "length {length}");
        assert_eq!(reopened(&project), project, "length {length}");
    }
}

fn standard_base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes
        .chunks(3)
        .flat_map(|chunk| {
            let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
            (0..4).map(move |i| if i <= chunk.len() { ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' })
        })
        .collect()
}

#[test]
fn a_new_track_has_no_instrument_and_no_effects_and_writes_neither() {
    let file = saved_with_an_audio_track();
    let project = opened(&file);

    for track in project.tracks() {
        assert_eq!(track.instrument, None);
        assert!(track.strip.effects.is_empty());
    }
    for track in file["tracks"].as_array().unwrap() {
        assert!(track.get("instrument").is_none(), "{track}");
        assert!(track.get("effects").is_none(), "{track}");
    }
}

#[test]
fn a_damaged_plugin_is_refused_saying_what_is_wrong() {
    let cases: Vec<(&str, Damage, &str)> = vec![
        (
            "blank id",
            |f| f["tracks"][SYNTH]["instrument"] = json!({ "id": " ", "state": "" }),
            "track \"Synth\" has an instrument with no plugin id",
        ),
        (
            "bad state",
            |f| f["tracks"][SYNTH]["instrument"] = json!({ "id": "aumu:Smpl:ACME", "state": "not base64!" }),
            "track \"Synth\" has an instrument whose saved state is not base64",
        ),
        (
            "cut state",
            |f| f["tracks"][SYNTH]["instrument"] = json!({ "id": "aumu:Smpl:ACME", "state": "aGVsbG8" }),
            "track \"Synth\" has an instrument whose saved state is not base64",
        ),
        (
            "bits left over after one pad",
            |f| f["tracks"][SYNTH]["instrument"] = json!({ "id": "aumu:Smpl:ACME", "state": "aGVsbG9=" }),
            "track \"Synth\" has an instrument whose saved state is not base64",
        ),
        (
            "bits left over after two pads",
            |f| f["tracks"][SYNTH]["instrument"] = json!({ "id": "aumu:Smpl:ACME", "state": "AB==" }),
            "track \"Synth\" has an instrument whose saved state is not base64",
        ),
        (
            "pad before the end",
            |f| f["tracks"][SYNTH]["instrument"] = json!({ "id": "aumu:Smpl:ACME", "state": "AA==AAAA" }),
            "track \"Synth\" has an instrument whose saved state is not base64",
        ),
        (
            "blank effect",
            |f| f["tracks"][VOCALS]["effects"] = json!([{ "id": "aufx:dely:ACME", "state": "" }, { "id": "", "state": "" }]),
            "track \"Vocals\" has effect 2 with no plugin id",
        ),
        (
            "bad effect state",
            |f| f["tracks"][VOCALS]["effects"] = json!([{ "id": "aufx:dely:ACME", "state": "A===" }]),
            "track \"Vocals\" has effect 1 whose saved state is not base64",
        ),
        (
            "audio instrument",
            |f| f["tracks"][VOCALS]["instrument"] = json!({ "id": "aumu:Smpl:ACME", "state": "" }),
            "track \"Vocals\" is an audio track, so it has no instrument, but the file gives it \"aumu:Smpl:ACME\"",
        ),
    ];
    for (name, damage, expected) in cases {
        let mut file = saved_with_an_audio_track();
        damage(&mut file);
        let said = refusal(&file);
        assert_eq!(said, format!("it is damaged: {expected}"), "{name}");
    }
}

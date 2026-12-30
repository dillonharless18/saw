use crate::common;

use common::{BAR, saved_json};
use saw_core::storage::{self, StorageError};
use saw_core::{Command, Project, TimeSignature};
use serde_json::{Value, json};

type DamagedCase = (&'static str, fn(&mut Value), &'static str);

fn song_with_two_sections() -> Project {
    let mut project = Project::empty_with_track_named("Keys", TimeSignature::new(4, 4));
    project.apply(Command::AddSection { name: "Chorus".into(), start_tick: 8 * BAR, end_tick: 16 * BAR }).unwrap();
    project.apply(Command::AddSection { name: "Verse 1".into(), start_tick: 0, end_tick: 8 * BAR }).unwrap();
    project
}

fn refusal_to_open(file: &Value) -> String {
    match storage::project_from_saved_bytes(file.to_string().into_bytes()) {
        Err(StorageError::Damaged(what)) => what,
        other => panic!("not refused as damaged: {other:?}"),
    }
}

#[test]
fn a_song_with_sections_survives_save_and_reopen() {
    let project = song_with_two_sections();

    let reopened = Project::from_file_text(&project.to_file_text()).unwrap();

    assert_eq!(reopened, project);
    assert_eq!(reopened.sections(), project.sections());
}

#[test]
fn the_file_lists_the_sections_in_song_order_under_version_20() {
    let file = saved_json(&song_with_two_sections());
    let keys = file["tracks"][0]["id"].as_u64().unwrap();

    assert_eq!(file["version"], 20);
    assert_eq!(
        file["sections"],
        json!([
            { "id": keys + 2, "name": "Verse 1", "start_tick": 0, "end_tick": 8 * BAR },
            { "id": keys + 1, "name": "Chorus", "start_tick": 8 * BAR, "end_tick": 16 * BAR },
        ])
    );
}

#[test]
fn a_song_without_sections_leaves_them_out_of_the_file() {
    let file = saved_json(&Project::empty_with_track_named("Keys", TimeSignature::new(4, 4)));

    assert!(file.get("sections").is_none(), "{file}");
}

#[test]
fn a_version_19_file_from_before_sections_opens_with_none_and_saves_again_changed_only_in_its_version() {
    let fixture = include_str!("../fixtures/project-version-19.json");
    assert!(fixture.contains("\"version\": 19,"), "{fixture}");

    let opened = Project::from_file_text(fixture).unwrap();

    assert!(opened.sections().is_empty());
    let mut expected: Value = serde_json::from_str(fixture).unwrap();
    expected["version"] = json!(20);
    assert_eq!(saved_json(&opened), expected);
}

#[test]
fn a_file_whose_sections_break_a_rule_is_refused_as_damaged() {
    let good = saved_json(&song_with_two_sections());
    let cases: [DamagedCase; 7] = [
        ("overlapping", |f| f["sections"][1]["start_tick"] = json!(7 * BAR), "\"Verse 1\" is in the way"),
        ("out of order", |f| f["sections"].as_array_mut().unwrap().reverse(), "not in song order"),
        ("no length", |f| f["sections"][0]["end_tick"] = json!(0), "must end after it starts"),
        ("no name", |f| f["sections"][0]["name"] = json!(""), "needs a name"),
        ("an untrimmed name", |f| f["sections"][0]["name"] = json!(" Verse 1"), "cannot name a section"),
        ("an id a track has", |f| f["sections"][0]["id"] = f["tracks"][0]["id"].clone(), "share the id"),
        ("an id not yet given out", |f| f["sections"][0]["id"] = json!(1000), "id counter would give out"),
    ];
    for (what, damage, said) in cases {
        let mut file = good.clone();
        damage(&mut file);

        let refusal = refusal_to_open(&file);

        assert!(refusal.contains(said), "{what}: {refusal}");
    }
}

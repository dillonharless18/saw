//! The project's key and scale: the table of scales, setting and clearing
//! the key as an undoable edit, and saving it with the project.

mod common;

use common::{C4, project_with};
use saw_core::{
    Command, History, Key, KeyChange, Note, NotesWrite, Project, ProjectSettings, SCALES, Session, TimeSignature,
};
use serde_json::{Value, json};

/// The 12 notes by number, as far as the tests name them.
const C: u8 = 0;
const D: u8 = 2;
const E: u8 = 4;
const F: u8 = 5;
const G: u8 = 7;
const A: u8 = 9;
const B: u8 = 11;
/// The white keys of a piano: what C major and each of its modes contain.
const WHITE_KEYS: [u8; 7] = [C, D, E, F, G, A, B];

fn key(root: u8, scale: &str) -> Key {
    Key::new(root, scale).unwrap_or_else(|| panic!("there is no key {root} {scale}"))
}

fn set(root: u8, scale: &str) -> Command {
    Command::SetKey { key: Some(key(root, scale)) }
}

#[test]
fn the_seven_modes_from_the_white_keys_are_each_the_white_keys() {
    let modes = [
        (C, "major"),
        (D, "dorian"),
        (E, "phrygian"),
        (F, "lydian"),
        (G, "mixolydian"),
        (A, "minor"),
        (B, "locrian"),
    ];
    for (root, scale) in modes {
        assert_eq!(key(root, scale).pitch_classes(), WHITE_KEYS, "{scale} from note {root}");
    }
}

#[test]
fn the_pentatonics_leave_out_the_two_notes_a_semitone_from_another() {
    // C major pentatonic and A minor pentatonic are the same five notes: no F, no B.
    assert_eq!(key(C, "major-pentatonic").pitch_classes(), [C, D, E, G, A]);
    assert_eq!(key(A, "minor-pentatonic").pitch_classes(), [C, D, E, G, A]);
}

#[test]
fn a_key_from_another_root_is_the_same_shape_moved() {
    // D major: two sharps, F# (6) and C# (1).
    assert_eq!(key(D, "major").pitch_classes(), [1, D, E, 6, G, A, B]);
    assert!(key(D, "major").contains(66), "F#4 is in D major");
    assert!(!key(D, "major").contains(C4), "C4 is not");
    assert!(key(D, "major").contains(D), "the lowest D is");
}

#[test]
fn the_table_holds_the_nine_scales_each_with_its_own_id_and_name() {
    let ids: Vec<&str> = SCALES.iter().map(|s| s.id).collect();
    assert_eq!(
        ids,
        ["major", "minor", "dorian", "phrygian", "lydian", "mixolydian", "locrian", "major-pentatonic", "minor-pentatonic"]
    );
    for scale in SCALES {
        assert!(!scale.name.is_empty());
        // Every scale starts on its root and climbs within the octave.
        assert_eq!(scale.steps[0], 0, "{}", scale.id);
        assert!(scale.steps.windows(2).all(|pair| pair[0] < pair[1]), "{}", scale.id);
        assert!(scale.steps.iter().all(|step| *step < 12), "{}", scale.id);
    }
    let mut names: Vec<&str> = SCALES.iter().map(|s| s.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), SCALES.len());
}

#[test]
fn there_is_no_key_on_a_note_or_a_scale_that_does_not_exist() {
    assert!(Key::new(12, "major").is_none());
    assert!(Key::new(C, "whole-tone").is_none());
}

#[test]
fn a_project_starts_with_no_key_and_takes_and_drops_one() {
    for mut p in [Project::empty(TimeSignature::new(4, 4)), Project::demo()] {
        assert_eq!(p.key(), None);

        p.apply(set(A, "minor")).unwrap();
        assert_eq!(p.key(), Some(key(A, "minor")));

        p.apply(Command::SetKey { key: None }).unwrap();
        assert_eq!(p.key(), None);
    }
}

#[test]
fn setting_the_key_changes_no_note_and_is_undone_and_redone() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, 240, 100)]);
    let mut history = History::new();
    let notes = p.timeline_notes();

    history.apply(&mut p, vec![set(D, "dorian")]).unwrap();
    history.apply(&mut p, vec![set(E, "phrygian")]).unwrap();
    assert_eq!(p.timeline_notes(), notes);

    history.undo(&mut p).unwrap();
    assert_eq!(p.key(), Some(key(D, "dorian")));
    history.undo(&mut p).unwrap();
    assert_eq!(p.key(), None);
    history.redo(&mut p).unwrap();
    assert_eq!(p.key(), Some(key(D, "dorian")));
}

#[test]
fn setting_the_key_it_already_has_is_not_a_step() {
    let (mut p, _) = project_with(vec![]);
    let mut history = History::new();
    history.apply(&mut p, vec![set(G, "mixolydian")]).unwrap();

    history.apply(&mut p, vec![set(G, "mixolydian")]).unwrap();

    history.undo(&mut p).unwrap();
    assert_eq!(p.key(), None, "one undo is back to no key");
    assert_eq!(history.undo(&mut p), Ok(None));
}

#[test]
fn a_change_of_key_keeps_an_open_proposal() {
    let mut s = Session::new(project_with(vec![Note::new(C4, 0, 960, 100)]).0);
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C3 1/4 v100")).unwrap().id;

    s.edit(vec![set(C, "minor")]).unwrap();

    assert_eq!(s.proposal().map(|p| p.id), Some(id));
    assert!(s.has_unsaved_changes(), "and it is a change to save");
}

/// The saved text of `p`, as JSON.
fn saved(p: &Project) -> Value {
    serde_json::from_str(&p.to_file_text()).unwrap()
}

#[test]
fn the_key_is_saved_with_the_project_and_comes_back() {
    let mut p = Project::demo();
    assert_eq!(saved(&p)["key"], Value::Null);

    p.apply(set(F, "lydian")).unwrap();

    assert_eq!(saved(&p)["key"], json!({ "root": F, "scale": "lydian" }));
    let back = Project::from_file_text(&p.to_file_text()).unwrap();
    assert_eq!(back.key(), Some(key(F, "lydian")));
    assert_eq!(back, p);
}

#[test]
fn a_project_saved_before_there_were_keys_opens_with_none() {
    let mut file = saved(&Project::demo());
    file.as_object_mut().unwrap().remove("key");

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.key(), None);
    assert_eq!(opened, Project::demo());
}

#[test]
fn a_file_with_a_key_that_does_not_exist_is_damaged() {
    for bad in [json!({ "root": 12, "scale": "major" }), json!({ "root": 0, "scale": "blues" })] {
        let mut file = saved(&Project::demo());
        file["key"] = bad.clone();

        let refusal = Project::from_file_text(&file.to_string()).unwrap_err().to_string();

        assert!(refusal.starts_with("it is damaged"), "{bad}: {refusal}");
        assert!(refusal.contains("key"), "{bad}: {refusal}");
    }
}

// What an AI is told, and how it changes the key.

/// A session over the fixture: 4 bars at 120 bpm, one note.
fn session() -> Session {
    Session::new(project_with(vec![Note::new(C4, 0, 960, 100)]).0)
}

fn in_key(root: u8, scale: &str) -> ProjectSettings {
    ProjectSettings { key: Some(KeyChange::Set(key(root, scale))), ..ProjectSettings::default() }
}

#[test]
fn the_text_an_ai_reads_says_the_key_and_its_notes_or_that_there_is_none() {
    let mut s = session();
    assert!(s.chat_context(&[], None).contains("No key is set."), "{}", s.chat_context(&[], None));
    assert!(s.project().read_region(1, 1).unwrap().contains("No key is set."));

    s.edit(vec![set(C, "minor")]).unwrap();

    let told = "Key: C minor (C D D# F G G# A#).";
    assert!(s.chat_context(&[], None).contains(told), "{}", s.chat_context(&[], None));
    assert!(s.project().read_region(1, 1).unwrap().contains(told));
}

#[test]
fn a_key_describes_itself_with_its_notes_for_whoever_just_set_it() {
    assert_eq!(key(A, "minor").described(), "A minor (C D E F G A B)");
}

#[test]
fn a_key_is_named_by_its_root_and_scale_in_small_letters() {
    let mut s = session();
    s.edit(vec![set(6, "major-pentatonic")]).unwrap();
    assert!(s.chat_context(&[], None).contains("Key: F# major pentatonic (C# D# F# G# A#)."), "{}", s.chat_context(&[], None));
}

#[test]
fn set_project_sets_changes_and_clears_the_key_saying_what_changed() {
    let mut s = session();

    assert_eq!(s.set_project(in_key(A, "minor")).unwrap().changes, ["Key none → A minor"]);
    assert_eq!(s.project().key(), Some(key(A, "minor")));

    assert_eq!(s.set_project(in_key(A, "dorian")).unwrap().changes, ["Key A minor → A dorian"]);

    let clear = ProjectSettings { key: Some(KeyChange::Clear), ..ProjectSettings::default() };
    assert_eq!(s.set_project(clear).unwrap().changes, ["Key A dorian → none"]);
    assert_eq!(s.project().key(), None);
}

#[test]
fn the_key_and_other_settings_asked_for_together_are_one_undo_step() {
    let mut s = session();
    let settings = ProjectSettings { tempo_bpm: Some(90.0), ..in_key(D, "major") };

    let change = s.set_project(settings).unwrap();

    assert_eq!(change.changes, ["Tempo 120 → 90 bpm", "Key none → D major"]);
    s.undo().unwrap();
    assert_eq!((s.project().tempo_bpm(), s.project().key()), (120.0, None));
}

#[test]
fn asking_for_the_key_it_already_has_changes_nothing_and_says_so() {
    let mut s = session();
    s.set_project(in_key(E, "phrygian")).unwrap();

    let again = s.set_project(in_key(E, "phrygian")).unwrap_err();

    assert_eq!(again.to_string(), "nothing was changed: the project already has those settings");
}

#[test]
fn a_key_that_does_not_exist_is_refused_with_the_scales_there_are() {
    let no_scale = Key::named(C, "blues").unwrap_err().to_string();
    assert!(no_scale.starts_with("there is no scale \"blues\""), "{no_scale}");
    for scale in SCALES {
        assert!(no_scale.contains(scale.id), "{no_scale} should list {}", scale.id);
    }
    // Said in the terms it was asked in: a scale, not a root number nobody gave.
    assert!(!no_scale.contains("root"), "{no_scale}");
    assert!(Key::named(12, "major").unwrap_err().to_string().contains("12"));
    assert_eq!(Key::named(C, "major"), Ok(key(C, "major")));
}

#[test]
fn a_key_with_neither_its_root_nor_its_scale_is_refused_for_its_root_first() {
    assert_eq!(
        Key::named(12, "blues").unwrap_err().to_string(),
        "there is no note number 12: a key's root is 0 (C) to 11 (B)"
    );
}

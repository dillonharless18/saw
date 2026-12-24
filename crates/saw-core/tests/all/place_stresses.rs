use crate::common;

use common::{BAR, C4, QUARTER, add_sixteenth, new_session, ref_of_note_at, saved_json};
use saw_core::{Command, MOST_PLACE_STRESSES, Place, PlaceMark, PlaceStress, Project, Session, StressOverride, TrackId};
use serde_json::json;

struct Sung {
    s: Session,
    track: TrackId,
    first: Place,
    second: Place,
}

fn for_sung_in_bars_1_and_2() -> Sung {
    let mut s = new_session();
    let track = s.project().tracks()[0].id;
    s.edit(vec![add_sixteenth(track, C4, 0), add_sixteenth(track, C4, BAR)]).unwrap();
    let first = Place { track, note: ref_of_note_at(&s, track, 0) };
    let second = Place { track, note: ref_of_note_at(&s, track, BAR) };
    Sung { s, track, first, second }
}

fn marked(place: Place, word: &str, stresses: &str) -> PlaceStress {
    PlaceStress::new(place, "en", word, stresses).unwrap()
}

fn mark(place: Place, word: &str, stresses: &str) -> PlaceMark {
    PlaceMark { place, language: "en".to_string(), word: word.to_string(), stresses: stresses.to_string() }
}

#[test]
fn a_new_project_has_no_place_marked() {
    assert!(new_session().project().place_stresses().is_empty());
}

#[test]
fn a_place_mark_is_kept_for_its_note_alone_leaves_the_project_unsaved_and_is_no_step_to_undo() {
    let Sung { mut s, first, .. } = for_sung_in_bars_1_and_2();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert_eq!(s.set_place_stress(marked(first, "for", "1")), Ok(true));

    assert_eq!(s.project().place_stresses(), [mark(first, "for", "1")]);
    assert!(s.has_unsaved_changes());
    let mut steps = 0;
    while s.undo().unwrap().is_some() {
        steps += 1;
    }
    assert_eq!(steps, 1, "only the notes written are a step to undo");
}

#[test]
fn marking_a_place_again_replaces_it_the_same_mark_is_no_change_and_none_clears_it() {
    let Sung { mut s, first, second, .. } = for_sung_in_bars_1_and_2();
    s.set_place_stress(marked(second, "for", "1")).unwrap();
    s.set_place_stress(marked(first, "for", "1")).unwrap();

    assert_eq!(s.set_place_stress(marked(first, "for", "0")), Ok(true));
    assert_eq!(s.set_place_stress(marked(first, "for", "0")), Ok(false));
    assert_eq!(s.project().place_stresses(), [mark(first, "for", "0"), mark(second, "for", "1")]);

    assert_eq!(s.set_place_stress(marked(first, "for", "")), Ok(true));
    assert_eq!(s.project().place_stresses(), [mark(second, "for", "1")]);
}

#[test]
fn a_place_mark_and_the_words_mark_are_kept_apart() {
    let Sung { mut s, first, .. } = for_sung_in_bars_1_and_2();
    s.set_stress_override(StressOverride::new("en", "for", "0").unwrap()).unwrap();

    s.set_place_stress(marked(first, "for", "1")).unwrap();

    assert_eq!(s.project().stress_overrides()["en"]["for"], "0");
    assert_eq!(s.project().place_stresses(), [mark(first, "for", "1")]);
}

#[test]
fn a_mark_that_is_not_a_language_word_and_stresses_is_refused() {
    let Sung { first, .. } = for_sung_in_bars_1_and_2();

    assert!(PlaceStress::new(first, "English", "for", "1").is_err());
    assert!(PlaceStress::new(first, "en", "for you", "1").is_err());
    assert!(PlaceStress::new(first, "en", "for", "3").is_err());
    assert!(PlaceStress::new(first, "en", "for", "").is_ok());
}

#[test]
fn a_note_that_is_not_on_that_track_is_refused_and_nothing_changes() {
    let Sung { mut s, first, .. } = for_sung_in_bars_1_and_2();
    let elsewhere = Place { track: TrackId(first.track.0 + 50), note: first.note };
    let no_such_note = Place { track: first.track, note: saw_core::NoteRef { clip: first.note.clip, note: saw_core::NoteId(9_999) } };

    let refused = s.set_place_stress(marked(elsewhere, "for", "1")).unwrap_err();

    assert!(refused.contains("No note on that track"), "{refused}");
    assert!(s.set_place_stress(marked(no_such_note, "for", "1")).is_err());
    assert!(s.project().place_stresses().is_empty());
}

#[test]
fn moving_the_note_keeps_the_mark() {
    let Sung { mut s, first, .. } = for_sung_in_bars_1_and_2();
    s.set_place_stress(marked(first, "for", "1")).unwrap();

    s.edit(vec![Command::MoveNotes { notes: vec![first.note], delta_ticks: QUARTER as _, delta_pitch: 2 }]).unwrap();

    assert_eq!(s.project().place_stresses(), [mark(first, "for", "1")]);
}

#[test]
fn deleting_the_note_drops_the_mark_and_undoing_the_delete_brings_it_back() {
    let Sung { mut s, first, second, .. } = for_sung_in_bars_1_and_2();
    s.set_place_stress(marked(first, "for", "1")).unwrap();
    s.set_place_stress(marked(second, "for", "0")).unwrap();

    s.edit(vec![Command::DeleteNotes { notes: vec![first.note] }]).unwrap();

    assert_eq!(s.project().place_stresses(), [mark(second, "for", "0")]);
    assert_eq!(saved_json(s.project())["place_stresses"].as_array().map(Vec::len), Some(1), "a dropped mark is not saved");
    s.undo().unwrap();
    assert_eq!(s.project().place_stresses(), [mark(first, "for", "1"), mark(second, "for", "0")]);
}

#[test]
fn the_place_marks_are_saved_with_the_project_and_come_back() {
    let Sung { mut s, track, first, second } = for_sung_in_bars_1_and_2();
    s.set_place_stress(marked(second, "record", "01")).unwrap();
    s.set_place_stress(marked(first, "for", "1")).unwrap();

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(
        saved_json(s.project())["place_stresses"],
        json!([
            { "track": track.0, "clip": first.note.clip.0, "note": first.note.note.0, "language": "en", "word": "for", "stresses": "1" },
            { "track": track.0, "clip": second.note.clip.0, "note": second.note.note.0, "language": "en", "word": "record", "stresses": "01" },
        ])
    );
    assert_eq!(back.place_stresses(), s.project().place_stresses());
    assert_eq!(&back, s.project());
}

#[test]
fn none_is_left_out_of_the_file() {
    assert_eq!(saved_json(&Project::demo()).get("place_stresses"), None);
}

#[test]
fn an_unreadable_place_mark_is_dropped_when_the_file_opens_and_the_rest_are_kept() {
    let Sung { s, track, first, .. } = for_sung_in_bars_1_and_2();
    let mut file = saved_json(s.project());
    let at = |word: &str, stresses: &str| json!({ "track": track.0, "clip": first.note.clip.0, "note": first.note.note.0, "language": "en", "word": word, "stresses": stresses });
    file["place_stresses"] = json!([at("for", "1"), at("two words", "1"), at("for", "13"), { "track": "x" }, 7]);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.place_stresses(), [mark(first, "for", "1")]);
}

#[test]
fn a_file_whose_place_marks_are_not_a_list_opens_with_none() {
    let mut file = saved_json(&Project::demo());
    file["place_stresses"] = json!({ "en": "for" });

    assert!(Project::from_file_text(&file.to_string()).unwrap().place_stresses().is_empty());
}

#[test]
fn a_new_place_past_the_most_kept_is_refused_but_a_kept_one_can_still_change_or_go() {
    let mut s = new_session();
    let track = s.project().tracks()[0].id;
    let starts: Vec<u64> = (0..=MOST_PLACE_STRESSES as u64).map(|at| at * 3).collect();
    let apart_by_pitch = |start: u64| add_sixteenth(track, 40 + (start / 3 % 80) as u8, start);
    s.edit(starts.iter().map(|start| apart_by_pitch(*start)).collect()).unwrap();
    let mut sung = s.project().timeline_notes();
    sung.sort_by_key(|note| note.start_tick);
    let places: Vec<Place> = sung.iter().map(|note| Place { track, note: note.id }).collect();
    for place in &places[..MOST_PLACE_STRESSES] {
        s.set_place_stress(marked(*place, "la", "1")).unwrap();
    }
    let last = places[MOST_PLACE_STRESSES];

    assert!(s.set_place_stress(marked(last, "la", "1")).is_err());
    assert_eq!(s.set_place_stress(marked(places[10], "la", "0")), Ok(true));
    assert_eq!(s.set_place_stress(marked(places[1], "la", "")), Ok(true));
    assert_eq!(s.set_place_stress(marked(last, "la", "1")), Ok(true));
}

use crate::common;

use common::{new_session, refused_changing_nothing, saved_json, track_in};
use saw_core::{Command, CommandError, Project, Session, TrackColour, TrackId};
use serde_json::json;

fn colours(s: &Session) -> Vec<TrackColour> {
    s.project().tracks().iter().map(|track| track.colour).collect()
}

fn add(s: &mut Session, name: &str) -> TrackId {
    s.edit(vec![Command::AddTrack { name: name.to_string(), kind: saw_core::TrackKind::Instrument(saw_core::Sound::Synth) }]).unwrap();
    s.project().tracks().last().unwrap().id
}

fn colour_of(s: &Session, track: TrackId) -> TrackColour {
    s.project().tracks().iter().find(|t| t.id == track).unwrap().colour
}

#[test]
fn the_palette_is_eight_colours_in_a_fixed_order() {
    use TrackColour::*;
    assert_eq!(TrackColour::ALL, [Blue, Orange, Green, Yellow, Purple, Teal, Red, Pink]);
}

#[test]
fn each_new_track_takes_the_colour_after_the_last_tracks_and_the_palette_comes_round_again() {
    let mut s = new_session();
    for place in 1..10 {
        add(&mut s, &format!("Track {place}"));
    }
    let in_turn: Vec<TrackColour> = (0..10).map(|place| TrackColour::ALL[place % 8]).collect();
    assert_eq!(colours(&s), in_turn);
}

#[test]
fn a_new_track_follows_the_last_tracks_colour_even_when_it_was_picked() {
    let mut s = new_session();
    let first = s.project().tracks()[0].id;
    s.edit(vec![Command::SetTrackColour { track: first, colour: TrackColour::Red }]).unwrap();

    let added = add(&mut s, "Lead");

    assert_eq!(colour_of(&s, added), TrackColour::Pink);
}

#[test]
fn picking_a_colour_is_one_undo_step_that_brings_the_old_colour_back() {
    let mut s = new_session();
    let track = s.project().tracks()[0].id;

    s.edit(vec![Command::SetTrackColour { track, colour: TrackColour::Teal }]).unwrap();
    assert_eq!(colour_of(&s, track), TrackColour::Teal);
    assert!(s.has_unsaved_changes());

    s.undo().unwrap();
    assert_eq!(colour_of(&s, track), TrackColour::Blue);
    s.redo().unwrap();
    assert_eq!(colour_of(&s, track), TrackColour::Teal);
}

#[test]
fn picking_the_colour_a_track_already_has_takes_no_undo_step() {
    let mut s = new_session();
    let track = s.project().tracks()[0].id;

    s.edit(vec![Command::SetTrackColour { track, colour: TrackColour::Blue }]).unwrap();

    assert!(!s.has_unsaved_changes());
}

#[test]
fn picking_a_colour_for_a_track_that_is_not_there_is_refused() {
    let mut s = new_session();

    let refusal = refused_changing_nothing(&mut s, vec![Command::SetTrackColour { track: TrackId(999), colour: TrackColour::Red }]);

    assert_eq!(refusal, CommandError::UnknownTrack(TrackId(999)).to_string());
}

#[test]
fn a_duplicate_keeps_its_originals_colour() {
    let mut s = new_session();
    let track = s.project().tracks()[0].id;
    s.edit(vec![Command::SetTrackColour { track, colour: TrackColour::Purple }]).unwrap();

    s.edit(vec![Command::DuplicateTrack { track, name: "Synth copy".to_string() }]).unwrap();

    assert_eq!(colours(&s), [TrackColour::Purple, TrackColour::Purple]);
}

#[test]
fn a_deleted_track_comes_back_with_its_colour() {
    let mut s = new_session();
    let lead = add(&mut s, "Lead");
    s.edit(vec![Command::SetTrackColour { track: lead, colour: TrackColour::Yellow }]).unwrap();

    s.edit(vec![Command::RemoveTrack { track: lead }]).unwrap();
    s.undo().unwrap();

    assert_eq!(colour_of(&s, lead), TrackColour::Yellow);
}

#[test]
fn each_tracks_colour_is_saved_by_name_and_read_back() {
    let mut s = new_session();
    let lead = add(&mut s, "Lead");
    s.edit(vec![Command::SetTrackColour { track: lead, colour: TrackColour::Pink }]).unwrap();
    let mut file = saved_json(s.project());

    assert_eq!(track_in(&mut file, lead)["colour"], json!("pink"));
    assert_eq!(Project::from_file_text(&s.project().to_file_text()).unwrap(), *s.project());
}

#[test]
fn a_version_11_file_from_before_colours_gives_its_tracks_colours_in_turn() {
    let opened = Project::from_file_text(include_str!("../fixtures/project-version-11.json")).unwrap();

    let colours: Vec<TrackColour> = opened.tracks().iter().map(|t| t.colour).collect();
    assert_eq!(colours, [TrackColour::Blue, TrackColour::Orange, TrackColour::Green]);
}

#[test]
fn a_file_with_a_colour_not_in_the_palette_is_refused_as_damaged() {
    let s = new_session();
    let track = s.project().tracks()[0].id;
    let mut file = saved_json(s.project());
    track_in(&mut file, track)["colour"] = json!("mauve");

    let refusal = Project::from_file_text(&file.to_string()).unwrap_err().to_string();

    assert!(refusal.contains("mauve"), "{refusal}");
}

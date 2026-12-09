use crate::common;

use common::audio_takes::{Part, Takes, a_synth_and_two_takes, claude, moved, open_proposal_id, part, parts_on_vocals, proposal_open, source, takes_and};
use common::{BAR, BAR_9, FOUR_BARS, assert_as_before_but_the_id_counter};
use saw_core::{AudioOnto, Clip, ClipChange, ClipId, Command, HandStep, TrackKind};

const BAR_2: u64 = BAR;
const BAR_3: u64 = 2 * BAR;
const BAR_7: u64 = 6 * BAR;
const BAR_11: u64 = 10 * BAR;
const BAR_14: u64 = 13 * BAR;
const TWO_BARS: u64 = 2 * BAR;

fn takes_and_a_hit_at_bar_14() -> (Takes, ClipId) {
    let mut hit = None;
    let takes = takes_and(|project, vocals| {
        let placed = project.add_clip(Clip::audio(BAR, source("audio/hit.wav")).named("Hit"));
        project.place_clip(vocals, placed, BAR_14);
        hit = Some(placed);
    });
    (takes, hit.expect("the hit is placed"))
}

fn the_verse_split_around_a_bar_2_clip(name: &str, file: &str) -> Vec<Part> {
    vec![
        part(0, 0, BAR, "Verse take", "audio/verse.wav"),
        part(BAR_2, 0, BAR, name, file),
        part(BAR_3, BAR_3, TWO_BARS, "Verse take", "audio/verse.wav"),
        part(BAR_9, 0, FOUR_BARS, "Chorus take", "audio/chorus.wav"),
    ]
}

const VERSE_SPLIT_AROUND_BAR_2: &str = "It split the audio clip \"Verse take\" (bars 1 to 4) into bar 1 and bars 3 to 4";

#[test]
fn a_clip_moved_inside_an_audio_clip_by_hand_splits_it_each_part_playing_its_file_where_it_did_and_one_undo_restores_it() {
    let (mut takes, hit) = takes_and_a_hit_at_bar_14();
    let before = takes.session.project().clone();

    takes.session.edit(moved(hit, BAR_2)).unwrap();

    assert_eq!(parts_on_vocals(takes.session.project(), &takes), the_verse_split_around_a_bar_2_clip("Hit", "audio/hit.wav"));
    assert_eq!(takes.session.done_step_ids().len(), 1);
    takes.session.undo().unwrap();
    assert_as_before_but_the_id_counter(takes.session.project(), &before);
}

#[test]
fn claudes_move_inside_an_audio_clip_splits_it_the_same_way_and_the_card_says_audio_clip() {
    let (mut takes, _) = takes_and_a_hit_at_bar_14();

    let lines = claude(&mut takes, ClipChange::Move { track: "Vocals", bar: 14, to_bar: 2, to_track: None });

    assert_eq!(
        lines,
        Ok(vec!["Moved the audio clip \"Hit\" on \"Vocals\" from bar 14 to bar 2".to_string(), VERSE_SPLIT_AROUND_BAR_2.to_string()])
    );
    assert_eq!(parts_on_vocals(takes.session.project(), &takes), the_verse_split_around_a_bar_2_clip("Hit", "audio/hit.wav"));
}

fn the_chorus_trimmed_to_bar_11_by_the_verse_at_bar_7() -> Vec<Part> {
    vec![part(BAR_7, 0, FOUR_BARS, "Verse take", "audio/verse.wav"), part(BAR_11, TWO_BARS, TWO_BARS, "Chorus take", "audio/chorus.wav")]
}

#[test]
fn a_clip_moved_over_an_audio_clips_start_trims_it_and_the_rest_plays_when_it_did_and_one_undo_restores_it() {
    let mut takes = a_synth_and_two_takes();
    let before = takes.session.project().clone();

    takes.session.edit(moved(takes.verse, BAR_7)).unwrap();

    assert_eq!(parts_on_vocals(takes.session.project(), &takes), the_chorus_trimmed_to_bar_11_by_the_verse_at_bar_7());
    takes.session.undo().unwrap();
    assert_eq!(takes.session.project(), &before);
}

#[test]
fn claudes_move_over_an_audio_clips_start_trims_it_and_the_card_says_audio_clip_and_what_audio_is_hidden() {
    let mut takes = a_synth_and_two_takes();

    let lines = claude(&mut takes, ClipChange::Move { track: "Vocals", bar: 1, to_bar: 7, to_track: None });

    assert_eq!(
        lines,
        Ok(vec![
            "Moved the audio clip \"Verse take\" on \"Vocals\" from bars 1 to 4 to bars 7 to 10".to_string(),
            "It trimmed the audio clip \"Chorus take\" to start at bar 11; its audio in bars 9 to 10 is hidden, not deleted".to_string(),
        ])
    );
    assert_eq!(parts_on_vocals(takes.session.project(), &takes), the_chorus_trimmed_to_bar_11_by_the_verse_at_bar_7());
}

#[test]
fn audio_imported_inside_an_audio_clip_splits_it() {
    let mut takes = a_synth_and_two_takes();
    let import_at_bar_2 = Command::PlaceAudio { onto: AudioOnto::Track(takes.vocals), start_tick: BAR_2, clip: Clip::audio(BAR, source("audio/hit.wav")).named("Hit") };

    takes.session.edit(vec![import_at_bar_2]).unwrap();

    assert_eq!(parts_on_vocals(takes.session.project(), &takes), the_verse_split_around_a_bar_2_clip("Hit", "audio/hit.wav"));
}

#[test]
fn a_duplicate_landing_inside_an_audio_clip_splits_it() {
    let (mut takes, hit) = takes_and_a_hit_at_bar_14();

    takes.session.edit(vec![Command::DuplicateClip { clip: hit, start_tick: BAR_2, to_track: None }]).unwrap();

    let mut parts = the_verse_split_around_a_bar_2_clip("Hit", "audio/hit.wav");
    parts.push(part(BAR_14, 0, BAR, "Hit", "audio/hit.wav"));
    assert_eq!(parts_on_vocals(takes.session.project(), &takes), parts);
}

#[test]
fn an_audio_clip_lengthened_over_another_audio_clips_start_trims_it() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(moved(takes.chorus, BAR_7)).unwrap();

    takes.session.edit(vec![Command::ResizeClip { clip: takes.verse, start_tick: 0, end_tick: BAR_9 }]).unwrap();

    assert_eq!(
        parts_on_vocals(takes.session.project(), &takes),
        vec![part(0, 0, 2 * FOUR_BARS, "Verse take", "audio/verse.wav"), part(BAR_9, TWO_BARS, TWO_BARS, "Chorus take", "audio/chorus.wav")]
    );
}

#[test]
fn an_open_proposal_stays_open_through_a_landing_that_splits_an_audio_clip_and_its_undo() {
    let (mut takes, hit) = takes_and_a_hit_at_bar_14();
    let open = Some(open_proposal_id(&mut takes));

    assert!(!takes.session.would_set_aside(&HandStep::Edit(moved(hit, BAR_2))));
    takes.session.edit(moved(hit, BAR_2)).unwrap();
    assert!(!takes.session.would_set_aside(&HandStep::Undo));
    takes.session.undo().unwrap();
    assert_eq!(proposal_open(&takes), open);
}

#[test]
fn a_clip_moved_from_another_audio_track_inside_an_audio_clip_splits_it_the_same_way() {
    let mut takes = takes_and(|project, _| {
        let drums = project.add_track_of_kind("Drums", TrackKind::Audio);
        let hit = project.add_clip(Clip::audio(BAR, source("audio/hit.wav")).named("Hit"));
        project.place_clip(drums, hit, 0);
    });

    let lines = claude(&mut takes, ClipChange::Move { track: "Drums", bar: 1, to_bar: 2, to_track: Some("Vocals") });

    assert_eq!(lines.map(|lines| lines.last().cloned()), Ok(Some(VERSE_SPLIT_AROUND_BAR_2.to_string())));
    assert_eq!(parts_on_vocals(takes.session.project(), &takes), the_verse_split_around_a_bar_2_clip("Hit", "audio/hit.wav"));
}

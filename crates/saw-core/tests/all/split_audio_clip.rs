use crate::common;

use common::audio_takes::{Takes, a_synth_and_two_takes, claude, open_proposal_id, proposal_open, source};
use common::{BAR, BAR_9, FOUR_BARS, clip_ids_in_list_order, clips_on_track};
use saw_core::{AudioSource, ClipChange, Command, HandStep, Project};

const BAR_3: u64 = 2 * BAR;
const TWO_BARS: u64 = 2 * BAR;

#[derive(Debug, PartialEq)]
struct Part {
    start_tick: u64,
    offset_ticks: u64,
    length_ticks: u64,
    name: String,
    source: AudioSource,
}

fn part(start_tick: u64, offset_ticks: u64, length_ticks: u64, name: &str, file: &str) -> Part {
    Part { start_tick, offset_ticks, length_ticks, name: name.to_string(), source: source(file) }
}

fn parts_on_vocals(p: &Project, takes: &Takes) -> Vec<Part> {
    clips_on_track(p, takes.vocals)
        .iter()
        .map(|on| Part {
            start_tick: on.placement.start_tick,
            offset_ticks: on.placement.offset_ticks,
            length_ticks: on.clip.length_ticks,
            name: on.clip.name().to_string(),
            source: on.clip.audio_source().cloned().expect("an audio clip"),
        })
        .collect()
}

fn verse_split_at_bar_3() -> Vec<Part> {
    vec![
        part(0, 0, TWO_BARS, "Verse take", "audio/verse.wav"),
        part(BAR_3, TWO_BARS, TWO_BARS, "Verse take", "audio/verse.wav"),
        part(BAR_9, 0, FOUR_BARS, "Chorus take", "audio/chorus.wav"),
    ]
}

fn split_verse_at_bar_3(takes: &Takes) -> Vec<Command> {
    vec![Command::SplitClip { clip: takes.verse, bar: 3 }]
}

#[test]
fn an_audio_clip_split_by_hand_plays_its_file_on_from_the_cut_in_its_second_part_as_one_step() {
    let mut takes = a_synth_and_two_takes();

    takes.session.edit(split_verse_at_bar_3(&takes)).unwrap();

    assert_eq!(parts_on_vocals(takes.session.project(), &takes), verse_split_at_bar_3());
    assert_eq!(takes.session.done_step_ids().len(), 1);
}

#[test]
fn undo_of_an_audio_split_gives_back_the_clip_exactly_and_redo_splits_it_again() {
    let mut takes = a_synth_and_two_takes();
    let before = takes.session.project().clone();
    takes.session.edit(split_verse_at_bar_3(&takes)).unwrap();
    let after = takes.session.project().clone();

    takes.session.undo().unwrap();
    let undone = takes.session.project();
    assert_eq!(undone.tracks(), before.tracks());
    assert_eq!(clip_ids_in_list_order(undone), clip_ids_in_list_order(&before));
    assert_eq!(undone.clip(takes.verse), before.clip(takes.verse));
    takes.session.redo().unwrap();
    assert_eq!(takes.session.project(), &after);
}

#[test]
fn a_part_split_from_an_audio_clip_already_started_later_plays_on_from_as_far_into_the_file() {
    let mut takes = a_synth_and_two_takes();
    let chorus_from_bar_10 = Command::ResizeClip { clip: takes.chorus, start_tick: BAR_9 + BAR, end_tick: BAR_9 + FOUR_BARS };
    takes.session.edit(vec![chorus_from_bar_10]).unwrap();

    takes.session.edit(vec![Command::SplitClip { clip: takes.chorus, bar: 11 }]).unwrap();

    let chorus_parts = &parts_on_vocals(takes.session.project(), &takes)[1..];
    assert_eq!(
        chorus_parts,
        [part(BAR_9 + BAR, BAR, BAR, "Chorus take", "audio/chorus.wav"), part(BAR_9 + TWO_BARS, TWO_BARS, TWO_BARS, "Chorus take", "audio/chorus.wav")]
    );
}

#[test]
fn a_split_audio_clip_is_saved_and_opened_with_its_second_part_playing_from_the_cut() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(split_verse_at_bar_3(&takes)).unwrap();

    let opened = Project::from_file_text(&takes.session.project().to_file_text()).unwrap();

    assert_eq!(parts_on_vocals(&opened, &takes), verse_split_at_bar_3());
}

#[test]
fn claudes_split_of_an_audio_clip_makes_the_same_parts_and_its_card_says_audio_clip() {
    let mut takes = a_synth_and_two_takes();

    let lines = claude(&mut takes, ClipChange::Split { track: "Vocals", bar: 3 });

    assert_eq!(lines, Ok(vec!["Split the audio clip \"Verse take\" (bars 1 to 4) into bars 1 to 2 and 3 to 4".to_string()]));
    assert_eq!(parts_on_vocals(takes.session.project(), &takes), verse_split_at_bar_3());
}

#[test]
fn an_open_proposal_stays_open_through_an_audio_split_by_hand_and_its_undo_and_redo() {
    let mut takes = a_synth_and_two_takes();
    let open = Some(open_proposal_id(&mut takes));

    assert!(!takes.session.would_set_aside(&HandStep::Edit(split_verse_at_bar_3(&takes))));
    takes.session.edit(split_verse_at_bar_3(&takes)).unwrap();
    assert_eq!(proposal_open(&takes), open);
    assert!(!takes.session.would_set_aside(&HandStep::Undo));
    takes.session.undo().unwrap();
    assert!(!takes.session.would_set_aside(&HandStep::Redo));
    takes.session.redo().unwrap();
    assert_eq!(proposal_open(&takes), open);
}

#[test]
fn claudes_split_of_an_audio_clip_leaves_an_open_proposal_open() {
    let mut takes = a_synth_and_two_takes();
    let open = Some(open_proposal_id(&mut takes));

    let split = takes.session.change_clip(ClipChange::Split { track: "Vocals", bar: 3 }).unwrap();

    assert_eq!(split.proposal_set_aside, None);
    assert_eq!(proposal_open(&takes), open);
}

#[test]
fn splitting_a_clip_of_notes_still_asks_with_a_proposal_open() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(vec![Command::ResizeClip { clip: takes.riff, start_tick: 0, end_tick: TWO_BARS }]).unwrap();
    open_proposal_id(&mut takes);

    assert!(takes.session.would_set_aside(&HandStep::Edit(vec![Command::SplitClip { clip: takes.riff, bar: 2 }])));
}

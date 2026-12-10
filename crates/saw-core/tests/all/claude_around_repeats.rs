use crate::common;

use common::{BAR, C4, E4, QUARTER, four_four_bars_long, quarter_note, refs};
use saw_core::{BarsCopy, Clip, ClipPlacement, CopyError, Note, NotesWrite, Project, Session, Transform, TransformError, TransformTarget, WriteError};

const BARS: u32 = 16;
const BAR_5: u64 = 4 * BAR;
const VERSE_REPEATED_IN_BARS_9_TO_16: &str = "bars 9 to 16 of \"Keys\" repeat bars 5 to 8 of \"Verse\"";

fn a_four_bar_verse_on_bar_5_repeated_to_the_end() -> Session {
    let mut p = four_four_bars_long(BARS);
    let keys = p.add_track("Keys");
    let verse = p.add_clip(Clip::midi(4 * BAR, vec![quarter_note(C4, 0), quarter_note(E4, BAR)]).named("Verse"));
    p.place(keys, ClipPlacement::at(verse, BAR_5).looping_over(12 * BAR));
    Session::new(p)
}

fn a_one_bar_riff_on_bar_1_repeated_to_bar_16() -> Session {
    let mut p = four_four_bars_long(BARS);
    let keys = p.add_track("Keys");
    let riff = p.add_clip(Clip::midi(BAR, vec![quarter_note(C4, 0), quarter_note(E4, 3 * QUARTER)]).named("Riff"));
    p.place(keys, ClipPlacement::at(riff, 0).looping_over(BARS as u64 * BAR));
    Session::new(p)
}

fn nothing_changed(session: &Session, before: &Project) {
    assert_eq!(session.project(), before, "the clip's own notes are untouched");
    assert!(session.proposal().is_none(), "nothing was proposed");
}

fn copy(from_start_bar: u32, from_end_bar: u32, to_start_bar: u32, track: Option<&str>) -> BarsCopy<'_> {
    BarsCopy { track, to_track: None, from_start_bar, from_end_bar, to_start_bar, to_beat: 0, times: 1, variation: None, into: None, summary: "", on_top: false }
}

fn added_by_the_proposal(session: &Session) -> Vec<Note> {
    session.proposal().expect("a proposal is open").variations[0].parts.iter().flat_map(|part| part.added.clone()).collect()
}

#[test]
fn a_write_over_bars_that_run_into_a_loops_repeats_is_refused_naming_the_bars_the_clip_plays_and_the_clip_is_untouched() {
    let mut session = a_four_bar_verse_on_bar_5_repeated_to_the_end();
    let before = session.project().clone();

    let written = session.write_notes(NotesWrite::new("Keys", 7, 10, "7.1.000 G4 1/4 v100")).map(|proposal| proposal.id);

    let refused = written.expect_err("bars 9 and 10 repeat the verse");
    assert!(matches!(refused, WriteError::InRepeats(_)), "{refused:?}");
    assert_eq!(
        refused.to_string(),
        format!("nothing was written: {VERSE_REPEATED_IN_BARS_9_TO_16}: write bars 5 to 8 to change every repeat, or unloop first.")
    );
    nothing_changed(&session, &before);
}

#[test]
fn a_write_of_no_notes_over_repeats_is_refused_too() {
    let mut session = a_four_bar_verse_on_bar_5_repeated_to_the_end();

    let written = session.write_notes(NotesWrite::new("Keys", 12, 12, "")).map(|proposal| proposal.id);

    assert!(matches!(written, Err(WriteError::InRepeats(_))), "{written:?}");
}

#[test]
fn a_write_over_the_bars_the_looped_clip_itself_plays_is_proposed() {
    let mut session = a_four_bar_verse_on_bar_5_repeated_to_the_end();

    session.write_notes(NotesWrite::new("Keys", 5, 8, "5.1.000 G4 1/4 v100")).expect("bars 5 to 8 are the verse's own");
}

#[test]
fn copying_from_repeats_copies_the_notes_heard_there_as_new_notes() {
    let mut session = a_four_bar_verse_on_bar_5_repeated_to_the_end();
    let clips_notes = refs(session.project());

    session.copy_bars(copy(9, 10, 1, Some("Keys"))).expect("bars 9 and 10 are heard");

    assert_eq!(added_by_the_proposal(&session), [quarter_note(C4, 0), quarter_note(E4, BAR)]);
    session.accept(session.proposal().unwrap().id).unwrap();
    let after = refs(session.project());
    assert_eq!(after.len(), 4, "two new notes beside the verse's two");
    assert!(clips_notes.iter().all(|note| after.contains(note)));
}

#[test]
fn copying_bars_that_reach_from_a_clip_into_its_repeats_copies_both_as_heard() {
    let mut session = a_four_bar_verse_on_bar_5_repeated_to_the_end();

    session.copy_bars(copy(6, 9, 1, Some("Keys"))).expect("bars 6 to 9 are heard");

    assert_eq!(added_by_the_proposal(&session), [quarter_note(E4, 0), quarter_note(C4, 3 * BAR)]);
}

#[test]
fn copying_into_bars_that_run_into_repeats_is_refused_naming_the_bars_to_copy_into_instead() {
    for track in [Some("Keys"), None] {
        let mut session = a_four_bar_verse_on_bar_5_repeated_to_the_end();
        let before = session.project().clone();

        let copied = session.copy_bars(copy(1, 2, 8, track)).map(|copied| copied.id);

        let refused = copied.expect_err("bar 9 repeats the verse");
        assert!(matches!(refused, CopyError::InRepeats(_)), "{refused:?}");
        assert_eq!(
            refused.to_string(),
            format!("nothing was copied: {VERSE_REPEATED_IN_BARS_9_TO_16}: copy into bars 5 to 8 to change every repeat, or unloop first.")
        );
        nothing_changed(&session, &before);
    }
}

#[test]
fn a_transform_over_bars_that_run_into_repeats_is_refused_whatever_pitches_are_named() {
    for pitches in ["", "C4"] {
        let mut session = a_four_bar_verse_on_bar_5_repeated_to_the_end();
        let before = session.project().clone();

        let transformed = session.transform_notes(TransformTarget::Bars { track: "Keys", start_bar: 6, end_bar: 9, pitches }, Transform::Transpose { semitones: 2 }).map(|proposal| proposal.id);

        let refused = transformed.expect_err("bar 9 repeats the verse");
        assert!(matches!(refused, TransformError::InRepeats(_)), "{pitches}: {refused:?}");
        assert_eq!(
            refused.to_string(),
            format!("nothing was proposed: {VERSE_REPEATED_IN_BARS_9_TO_16}: transform bars 5 to 8 to change every repeat, or unloop first.")
        );
        nothing_changed(&session, &before);
    }
}

#[test]
fn a_transform_over_the_bars_the_looped_clip_itself_plays_is_proposed_and_its_repeats_follow() {
    let mut session = a_four_bar_verse_on_bar_5_repeated_to_the_end();

    session.transform_notes(TransformTarget::Bars { track: "Keys", start_bar: 5, end_bar: 8, pitches: "" }, Transform::Transpose { semitones: 2 }).expect("bars 5 to 8 are the verse's own");
    session.accept(session.proposal().unwrap().id).unwrap();

    assert!(session.project().heard_notes().iter().all(|heard| heard.note.pitch == C4 + 2 || heard.note.pitch == E4 + 2));
}

#[test]
fn read_region_gives_a_run_of_repeats_one_line_rather_than_their_notes() {
    let session = a_one_bar_riff_on_bar_1_repeated_to_bar_16();

    let read = session.project().read_region(1, 16).unwrap();

    assert!(read.contains("\"Keys\": one clip, \"Riff\" bar 1, repeated in bars 2-16\n"), "{read}");
    assert!(read.contains("\nRepeats, each playing its clip's notes again, so their notes are not listed:\nbars 2 to 16 of \"Keys\" repeat bar 1 of \"Riff\"\n"), "{read}");
    let note_lines: Vec<&str> = read.lines().filter(|line| line.ends_with(" v100")).collect();
    assert_eq!(note_lines, ["1.1.000 C4 1/4 v100", "1.4.000 E4 1/4 v100"]);
    assert!(read.lines().count() < 12, "a few lines: {read}");
}

#[test]
fn read_region_over_repeats_alone_names_the_looped_clip_and_the_bars_it_repeats_there() {
    let session = a_one_bar_riff_on_bar_1_repeated_to_bar_16();

    let read = session.project().read_region(5, 6).unwrap();

    assert!(read.contains("\"Keys\": one clip, \"Riff\" bar 1, repeated in bars 2-16\n"), "{read}");
    assert!(read.contains("bars 5 to 6 of \"Keys\" repeat bar 1 of \"Riff\"\n"), "{read}");
    assert!(!read.contains("No notes start in"), "{read}");
}

#[test]
fn describe_selection_counts_each_note_of_a_looped_clip_once() {
    let session = a_one_bar_riff_on_bar_1_repeated_to_bar_16();
    let p = session.project();

    let described = p.describe_selection(&refs(p));

    assert!(described.contains("Selected: 2 notes, bar 1\n"), "{described}");
}

#[test]
fn the_overview_marks_the_bars_a_looped_clip_repeats_in() {
    let session = a_four_bar_verse_on_bar_5_repeated_to_the_end();

    let overview = session.project().overview();

    assert!(overview.contains("\"Keys\" (a synth): one clip, \"Verse\" bars 5-8, repeated in bars 9-16; 2 notes, by bar 5-6:1\n"), "{overview}");
}

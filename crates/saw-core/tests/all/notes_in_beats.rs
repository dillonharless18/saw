use crate::common;

use common::{BAR, C4, EIGHTH, QUARTER, four_four_bars_long, quarter_note};
use saw_core::{BarsAndBeats, BeatRefused, Clip, NoteRef, NotesStartingInError, Pad, PositionRefused, Project, Sound, TimeSignature, TrackId};

const EVERY_PITCH: &str = "";
const D4: u8 = 62;
const E4: u8 = 64;
const F4: u8 = 65;

struct OnTrack {
    project: Project,
    track: TrackId,
}

fn beats(start_bar: u32, start_beat: u32, end_bar: u32, end_beat: u32) -> BarsAndBeats {
    let beat = |asked: u32| (asked != 0).then_some(asked);
    BarsAndBeats { start_bar, start_beat: beat(start_beat), end_bar, end_beat: beat(end_beat) }
}

fn refs_starting_in(p: &Project, track: TrackId, ticks: std::ops::Range<u64>) -> Vec<NoteRef> {
    p.timeline_notes().into_iter().filter(|n| n.track == track && ticks.contains(&n.start_tick)).map(|n| n.id).collect()
}

fn quarters_c_d_e_f_in_every_bar_of_four_four() -> OnTrack {
    let mut project = four_four_bars_long(8);
    let track = project.add_track("Keys");
    let notes = (0..8u64)
        .flat_map(|bar| [C4, D4, E4, F4].into_iter().enumerate().map(move |(beat, pitch)| quarter_note(pitch, bar * BAR + beat as u64 * QUARTER)))
        .collect();
    let clip = project.add_clip(Clip::midi(8 * BAR, notes).named("Chords"));
    project.place_clip(track, clip, 0);
    OnTrack { project, track }
}

const SIX_EIGHT_BAR: u64 = 6 * EIGHTH;

fn eighths_in_two_bars_of_six_eight() -> OnTrack {
    let mut project = Project::new(120.0, TimeSignature::new(6, 8));
    let track = project.add_track("Keys");
    let notes = (0..12u64).map(|eighth| quarter_note(C4, eighth * EIGHTH)).collect();
    let clip = project.add_clip(Clip::midi(2 * SIX_EIGHT_BAR, notes).named("Run"));
    project.place_clip(track, clip, 0);
    OnTrack { project, track }
}

#[test]
fn the_last_beat_of_bar_4_in_four_four_is_only_the_notes_starting_in_that_beat() {
    let OnTrack { project, track } = quarters_c_d_e_f_in_every_bar_of_four_four();
    let fourth_beat_of_bar_4 = 3 * BAR + 3 * QUARTER..4 * BAR;

    let found = project.notes_starting_in_beats(track, beats(4, 4, 4, 4), EVERY_PITCH).expect("the F of bar 4");

    assert_eq!(found, refs_starting_in(&project, track, fourth_beat_of_bar_4));
    assert_eq!(found.len(), 1);
}

#[test]
fn beats_3_and_4_of_bars_7_to_8_run_from_beat_3_of_bar_7_to_the_end_of_bar_8() {
    let OnTrack { project, track } = quarters_c_d_e_f_in_every_bar_of_four_four();

    let found = project.notes_starting_in_beats(track, beats(7, 3, 8, 4), EVERY_PITCH).expect("bar 7's last two beats and bar 8");

    assert_eq!(found, refs_starting_in(&project, track, 6 * BAR + 2 * QUARTER..8 * BAR));
    assert_eq!(found.len(), 6);
}

#[test]
fn a_beat_of_0_is_the_whole_bar_at_either_end() {
    let OnTrack { project, track } = quarters_c_d_e_f_in_every_bar_of_four_four();

    let whole_bars = project.notes_starting_in_beats(track, beats(2, 0, 3, 0), EVERY_PITCH).expect("bars 2 to 3");
    let to_the_end_of_bar_3 = project.notes_starting_in_beats(track, beats(2, 2, 3, 0), EVERY_PITCH).expect("from beat 2 of bar 2");

    assert_eq!(whole_bars, project.notes_starting_in(track, BAR..3 * BAR, EVERY_PITCH).expect("bars 2 to 3 in ticks"));
    assert_eq!(to_the_end_of_bar_3, refs_starting_in(&project, track, BAR + QUARTER..3 * BAR));
}

#[test]
fn the_pitches_named_keep_to_those_within_the_beats() {
    let OnTrack { project, track } = quarters_c_d_e_f_in_every_bar_of_four_four();

    let found = project.notes_starting_in_beats(track, beats(4, 3, 5, 2), "E4, D4").expect("the E of bar 4 and the D of bar 5");

    let e_of_bar_4 = refs_starting_in(&project, track, 3 * BAR + 2 * QUARTER..3 * BAR + 3 * QUARTER);
    let d_of_bar_5 = refs_starting_in(&project, track, 4 * BAR + QUARTER..4 * BAR + 2 * QUARTER);
    assert_eq!(found, [e_of_bar_4, d_of_bar_5].concat());
}

#[test]
fn pitches_that_start_nowhere_in_the_beats_are_refused_naming_the_beats() {
    let OnTrack { project, track } = quarters_c_d_e_f_in_every_bar_of_four_four();

    let refused = project.notes_starting_in_beats(track, beats(4, 4, 4, 4), "C4").expect_err("only an F starts there").to_string();

    assert!(refused.starts_with("no C4 starts in beat 4 of bar 4 of \"Keys\""), "{refused}");
    assert!(refused.contains("what starts there: F4"), "{refused}");
}

#[test]
fn in_six_eight_the_beats_are_eighths() {
    let OnTrack { project, track } = eighths_in_two_bars_of_six_eight();

    let found = project.notes_starting_in_beats(track, beats(2, 5, 2, 6), EVERY_PITCH).expect("the last two eighths of bar 2");

    assert_eq!(found, refs_starting_in(&project, track, SIX_EIGHT_BAR + 4 * EIGHTH..2 * SIX_EIGHT_BAR));
    assert_eq!(found.len(), 2);
}

#[test]
fn a_selection_from_bar_0_is_refused_in_words_as_bars_count_from_1() {
    let OnTrack { project, track } = quarters_c_d_e_f_in_every_bar_of_four_four();

    let refused = project.notes_starting_in_beats(track, beats(0, 0, 1, 0), EVERY_PITCH).expect_err("there is no bar 0");

    assert_eq!(refused, NotesStartingInError::Beats(BeatRefused::Uncounted(PositionRefused::BarZero)));
    assert_eq!(refused.to_string(), "bars count from 1, so there is no bar 0, and so nothing is selected");
}

#[test]
fn in_six_eight_beat_7_is_refused_at_either_end_in_words() {
    let OnTrack { project, track } = eighths_in_two_bars_of_six_eight();

    let at_the_start = project.notes_starting_in_beats(track, beats(1, 7, 2, 0), EVERY_PITCH).expect_err("no beat 7 in 6/8");
    let at_the_end = project.notes_starting_in_beats(track, beats(1, 0, 1, 7), EVERY_PITCH).expect_err("no beat 7 in 6/8");

    let past = NotesStartingInError::Beats(BeatRefused::PastTheMeter { beat: 7, time_signature: TimeSignature::new(6, 8) });
    assert_eq!(at_the_start, past);
    assert_eq!(at_the_end, past);
    assert_eq!(
        past.to_string(),
        "a bar of 6/8 has 6 beats, each an eighth note, so a beat of the selection is 1 to 6, or 0 for the whole bar \
         (got beat 7), so nothing is selected"
    );
}

#[test]
fn a_start_beat_after_the_end_beat_within_one_bar_is_refused_in_words() {
    let OnTrack { project, track } = quarters_c_d_e_f_in_every_bar_of_four_four();

    let refused = project.notes_starting_in_beats(track, beats(4, 4, 4, 2), EVERY_PITCH).expect_err("beat 4 comes after beat 2");

    assert_eq!(refused, NotesStartingInError::Beats(BeatRefused::StartsAfterItsEnd { bar: 4, start_beat: 4, end_beat: 2 }));
    assert_eq!(
        refused.to_string(),
        "the selection must start before it ends, but in bar 4 it would start on beat 4 and end after beat 2, so nothing \
         is selected. Give an end beat the same as the start beat or later"
    );
}

#[test]
fn a_start_beat_after_the_end_beat_across_bars_is_a_selection_over_the_bar_line() {
    let OnTrack { project, track } = quarters_c_d_e_f_in_every_bar_of_four_four();

    let found = project.notes_starting_in_beats(track, beats(4, 4, 5, 1), EVERY_PITCH).expect("bar 4's last beat and bar 5's first");

    assert_eq!(found, refs_starting_in(&project, track, 3 * BAR + 3 * QUARTER..4 * BAR + QUARTER));
}

#[test]
fn a_drum_kit_selects_its_hats_within_a_beat() {
    let mut project = four_four_bars_long(1);
    let track = project.add_track_playing("Drums", Sound::DrumKit);
    let hats = (0..8u64).map(|eighth| quarter_note(Pad::ClosedHat.pitch(), eighth * EIGHTH));
    let clip = project.add_clip(Clip::midi(BAR, hats.chain([quarter_note(Pad::Kick.pitch(), 3 * QUARTER)]).collect()).named("Beat"));
    project.place_clip(track, clip, 0);

    let found = project.notes_starting_in_beats(track, beats(1, 4, 1, 4), "closed-hat").expect("the hats of beat 4");

    assert_eq!(found.len(), 2);
}

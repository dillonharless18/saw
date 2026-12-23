use crate::common;

use common::{BAR, C4, EIGHTH, QUARTER, four_four_bars_long, quarter_note};
use saw_core::{Clip, CommandError, NoNotesOnAudio, NoteRef, NotesStartingInError, Pad, Project, Sound, TrackId, TrackKind};

const G2: u8 = 43;
const A2: u8 = 45;
const EVERY_PITCH: &str = "";

struct OnTrack {
    project: Project,
    track: TrackId,
}

fn a_beat_of_kick_snare_and_hats_over_two_bars_then_kicks_alone() -> OnTrack {
    let mut project = four_four_bars_long(4);
    let track = project.add_track_playing("Drums", Sound::DrumKit);
    let bar = |at: u64| {
        vec![
            quarter_note(Pad::Kick.pitch(), at),
            quarter_note(Pad::ClosedHat.pitch(), at),
            quarter_note(Pad::ClosedHat.pitch(), at + EIGHTH),
            quarter_note(Pad::Snare.pitch(), at + QUARTER),
            quarter_note(Pad::OpenHat.pitch(), at + QUARTER + EIGHTH),
        ]
    };
    let mut notes = bar(0);
    notes.extend(bar(BAR));
    notes.extend([quarter_note(Pad::Kick.pitch(), 2 * BAR), quarter_note(Pad::Kick.pitch(), 3 * BAR)]);
    let clip = project.add_clip(Clip::midi(4 * BAR, notes).named("Beat"));
    project.place_clip(track, clip, 0);
    OnTrack { project, track }
}

fn a_bass_of_g2s_and_a2s_in_bar_1() -> OnTrack {
    let mut project = four_four_bars_long(4);
    let track = project.add_track("Bass");
    let notes = vec![quarter_note(G2, 0), quarter_note(A2, QUARTER), quarter_note(G2, 2 * QUARTER), quarter_note(C4, 3 * QUARTER)];
    let clip = project.add_clip(Clip::midi(BAR, notes).named("Line"));
    project.place_clip(track, clip, 0);
    OnTrack { project, track }
}

fn refs_of_pitches_in(p: &Project, track: TrackId, pitches: &[u8], ticks: std::ops::Range<u64>) -> Vec<NoteRef> {
    p.timeline_notes()
        .into_iter()
        .filter(|n| n.track == track && pitches.contains(&n.pitch) && ticks.contains(&n.start_tick))
        .map(|n| n.id)
        .collect()
}

#[test]
fn the_hats_over_bars_1_to_2_of_a_beat_are_only_the_hat_hits() {
    let OnTrack { project, track } = a_beat_of_kick_snare_and_hats_over_two_bars_then_kicks_alone();

    let hats = project.notes_starting_in(track, 0..2 * BAR, "closed-hat, open-hat").expect("the hats");

    assert_eq!(hats, refs_of_pitches_in(&project, track, &[Pad::ClosedHat.pitch(), Pad::OpenHat.pitch()], 0..2 * BAR));
    assert_eq!(hats.len(), 6);
}

#[test]
fn a_pad_may_be_written_as_two_words_and_in_any_case() {
    let OnTrack { project, track } = a_beat_of_kick_snare_and_hats_over_two_bars_then_kicks_alone();

    let hats = project.notes_starting_in(track, 0..BAR, " Closed Hat ,open_hat").expect("the hats of bar 1");

    assert_eq!(hats, refs_of_pitches_in(&project, track, &[Pad::ClosedHat.pitch(), Pad::OpenHat.pitch()], 0..BAR));
}

#[test]
fn every_g2_in_the_bass_is_found_and_no_other_pitch() {
    let OnTrack { project, track } = a_bass_of_g2s_and_a2s_in_bar_1();

    let g2s = project.notes_starting_in(track, 0..BAR, "G2").expect("the G2s");

    assert_eq!(g2s, refs_of_pitches_in(&project, track, &[G2], 0..BAR));
    assert_eq!(g2s.len(), 2);
}

#[test]
fn no_names_is_every_pitch() {
    let OnTrack { project, track } = a_bass_of_g2s_and_a2s_in_bar_1();

    let every = project.notes_starting_in(track, 0..BAR, EVERY_PITCH).expect("every note");

    assert_eq!(every, refs_of_pitches_in(&project, track, &[G2, A2, C4], 0..BAR));
}

#[test]
fn a_pitch_name_on_a_kit_is_refused_with_the_pad_words_and_nothing_is_found() {
    let OnTrack { project, track } = a_beat_of_kick_snare_and_hats_over_two_bars_then_kicks_alone();

    let refused = project.notes_starting_in(track, 0..BAR, "closed-hat, G2").expect_err("G2 is no pad");

    let NotesStartingInError::Names(_) = &refused else { panic!("expected bad names, got {refused:?}") };
    let words = refused.to_string();
    assert!(words.contains("nothing is selected"), "{words}");
    assert!(words.contains("`G2` is not a pad of the drum kit"), "{words}");
    assert!(words.contains("kick, rim, snare, clap, low-tom, mid-tom, high-tom, closed-hat, open-hat, crash, ride, china, splash, tambourine, cowbell, high-bongo, low-bongo, high-conga, low-conga, high-timbale, low-timbale, shaker, clave"), "{words}");
    assert!(!words.contains("`closed-hat`:"), "{words}");
}

#[test]
fn a_pad_word_on_a_pitched_track_is_refused_in_words() {
    let OnTrack { project, track } = a_bass_of_g2s_and_a2s_in_bar_1();

    let words = project.notes_starting_in(track, 0..BAR, "G2, open hat").expect_err("a pad on a bass").to_string();

    assert!(words.contains("`open-hat` is a pad of the drum kit, and this is not a drum track: write a note name such as C3"), "{words}");
}

#[test]
fn pitches_that_start_nowhere_in_those_bars_are_refused_as_nothing_to_select_saying_what_does_start_there() {
    let OnTrack { project, track } = a_beat_of_kick_snare_and_hats_over_two_bars_then_kicks_alone();

    let refused = project.notes_starting_in(track, 2 * BAR..4 * BAR, "closed-hat, open-hat").expect_err("only kicks there");

    assert_eq!(
        refused.to_string(),
        "no closed-hat or open-hat starts in bars 3 to 4 of \"Drums\", so there is nothing to select there; what starts there: kick. Name one of those, or other bars"
    );
}

#[test]
fn a_pitch_that_starts_nowhere_on_a_track_with_no_notes_there_says_so() {
    let OnTrack { project, track } = a_bass_of_g2s_and_a2s_in_bar_1();

    let refused = project.notes_starting_in(track, BAR..2 * BAR, "G2").expect_err("bar 2 is empty");

    assert_eq!(refused.to_string(), "no G2 starts in bar 2 of \"Bass\", so there is nothing to select there; no notes start there at all. Name other bars");
}

#[test]
fn pitches_named_on_an_audio_track_are_refused_in_the_cores_audio_words() {
    let mut project = four_four_bars_long(4);
    let track = project.add_track_of_kind("Vocal", TrackKind::Audio);

    let refused = project.notes_starting_in(track, 0..BAR, "G2");

    assert_eq!(refused, Err(NotesStartingInError::Track(CommandError::AudioTrack(NoNotesOnAudio { track: "Vocal".to_string() }))));
}

#[test]
fn two_words_that_are_no_pad_on_a_pitched_track_are_refused_as_they_were_written() {
    let OnTrack { project, track } = a_bass_of_g2s_and_a2s_in_bar_1();

    let words = project.notes_starting_in(track, 0..BAR, "G2, low note").expect_err("no pitch is called low note").to_string();

    assert!(words.contains("`low note`: pitch `low note` is not a note name from C-1 to G9"), "{words}");
    assert!(!words.contains("low-note"), "{words}");
}

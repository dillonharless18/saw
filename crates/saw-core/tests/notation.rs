//! The text an AI model reads the music as: `Project::read_region`,
//! `Project::describe_selection` and `Project::position_at`.

mod common;

use common::{BAR, C4, E4, project_with, refs};
use saw_core::{Clip, Note, Position, Project, RegionError, TimeSignature};

const G4: u8 = 67;
const QUARTER: u64 = 960;
const EIGHTH: u64 = 480;

/// The note lines of a listing: everything after the line that ends in a note count.
fn note_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| l.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .collect()
}

/// The length column of a single note of `ticks`, in 4/4.
fn length_of(ticks: u64) -> String {
    let (p, _) = project_with(vec![Note::new(C4, 0, ticks, 100)]);
    let text = p.read_region(3, 3).unwrap();
    note_lines(&text)[0].split(' ').nth(2).unwrap().to_string()
}

#[test]
fn a_tick_is_named_by_bar_beat_and_ticks_into_the_beat() {
    let (p, _) = project_with(vec![]);
    assert_eq!(p.position_at(0), Position::new(1, 1, 0));
    assert_eq!(p.position_at(2 * BAR + QUARTER + 5), Position::new(3, 2, 5));
    assert_eq!(p.position_at(BAR - 1), Position::new(1, 4, 959));
}

#[test]
fn positions_follow_the_time_signature() {
    // 6/8: six eighth-note beats to a bar.
    let p = Project::new(120.0, TimeSignature::new(6, 8));
    assert_eq!(p.position_at(6 * EIGHTH), Position::new(2, 1, 0));
    assert_eq!(p.position_at(5 * EIGHTH + 10), Position::new(1, 6, 10));
    // Naming a tick and looking it up again agree.
    assert_eq!(p.tick_at(p.position_at(4_321)), 4_321);
}

#[test]
fn a_region_lists_each_note_as_position_pitch_length_velocity() {
    let (p, _) = project_with(vec![
        Note::new(C4, 0, QUARTER, 100),
        Note::new(E4, EIGHTH, 420, 96),
    ]);
    let text = p.read_region(3, 3).unwrap();
    assert_eq!(note_lines(&text), ["3.1.000 C4 1/4 v100", "3.1.480 E4 420tk v96"]);
}

#[test]
fn a_region_only_lists_notes_that_start_in_its_bars() {
    let (p, _) = project_with(vec![
        Note::new(C4, 0, QUARTER, 100),
        Note::new(E4, BAR - EIGHTH, QUARTER, 100), // starts in bar 3, rings into bar 4
        Note::new(G4, BAR, QUARTER, 100),
    ]);
    assert_eq!(
        note_lines(&p.read_region(3, 3).unwrap()),
        ["3.1.000 C4 1/4 v100", "3.4.480 E4 1/4 v100"]
    );
    assert_eq!(note_lines(&p.read_region(4, 9).unwrap()), ["4.1.000 G4 1/4 v100"]);
    assert_eq!(note_lines(&p.read_region(1, 2).unwrap()), Vec::<&str>::new());
}

#[test]
fn a_region_says_which_track_and_how_many_notes() {
    let (p, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(G4, BAR, QUARTER, 100)]);
    let text = p.read_region(3, 4).unwrap();
    assert!(text.contains("Track \"Synth\", bars 3 to 4: 2 notes"), "{text}");
    let text = p.read_region(4, 4).unwrap();
    assert!(text.contains("Track \"Synth\", bar 4: 1 note\n"), "{text}");
    let text = p.read_region(1, 1).unwrap();
    assert!(text.contains("No notes start in bar 1."), "{text}");
}

#[test]
fn a_region_opens_with_the_project_facts() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(G4, BAR, 2 * BAR, 100)]);
    p.set_loop(2 * BAR, 4 * BAR);
    let text = p.read_region(3, 3).unwrap();
    assert!(
        // The G4 rings on past the end of the 4-bar project, where it stops sounding.
        text.contains(
            "Tempo 120 bpm, time signature 4/4. Loop: 3.1.000 up to 5.1.000. Notes sound in bars 3 to 4. \
             The project is 4 bars long."
        ),
        "{text}"
    );

    let (empty, _) = project_with(vec![]);
    assert!(empty.read_region(1, 1).unwrap().contains("The project has no notes."));
}

#[test]
fn pitches_are_named_with_sharps_and_middle_c_as_c4() {
    let (p, _) = project_with(vec![
        Note::new(0, 0, QUARTER, 100),
        Note::new(61, 0, QUARTER, 100),
        Note::new(127, 0, QUARTER, 100),
    ]);
    let text = p.read_region(3, 3).unwrap();
    let names: Vec<&str> = note_lines(&text).iter().map(|l| l.split(' ').nth(1).unwrap()).collect();
    assert_eq!(names, ["C-1", "C#4", "G9"]);
}

#[test]
fn lengths_are_note_values_when_exact_and_ticks_otherwise() {
    assert_eq!(length_of(3_840), "1/1");
    assert_eq!(length_of(1_920), "1/2");
    assert_eq!(length_of(480), "1/8");
    assert_eq!(length_of(60), "1/64");
    assert_eq!(length_of(720), "1/8."); // dotted eighth
    assert_eq!(length_of(1_440), "1/4.");
    assert_eq!(length_of(320), "1/8t"); // eighth triplet
    assert_eq!(length_of(640), "1/4t");
    assert_eq!(length_of(420), "420tk");
    assert_eq!(length_of(7_680), "7680tk");
}

#[test]
fn a_bar_range_that_makes_no_sense_is_refused() {
    let (p, _) = project_with(vec![]);
    assert_eq!(p.read_region(0, 2), Err(RegionError::BadBarRange { start_bar: 0, end_bar: 2 }));
    assert_eq!(p.read_region(3, 2), Err(RegionError::BadBarRange { start_bar: 3, end_bar: 2 }));
    let message = p.read_region(3, 2).unwrap_err().to_string();
    assert!(message.contains("start_bar") && message.contains("3") && message.contains("2"), "{message}");
}

#[test]
fn a_selection_is_listed_with_the_bars_it_spans() {
    let (p, _) = project_with(vec![
        Note::new(C4, 0, QUARTER, 100),
        Note::new(E4, EIGHTH, QUARTER, 90),
        Note::new(G4, BAR, QUARTER, 80),
    ]);
    let all = refs(&p);
    let text = p.describe_selection(&[all[2], all[0]]);
    assert!(text.contains("Selected: 2 notes, bars 3 to 4"), "{text}");
    // Under its track, as a region is, so a selection across tracks stays readable.
    assert!(text.contains("Track \"Synth\": 2 notes\n3.1.000 C4"), "{text}");
    // Timeline order, whatever order they were picked in.
    assert_eq!(note_lines(&text), ["3.1.000 C4 1/4 v100", "4.1.000 G4 1/4 v80"]);
    assert!(text.contains("Tempo 120 bpm"), "{text}");
}

#[test]
fn an_empty_or_stale_selection_says_nothing_is_selected() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100)]);
    assert!(p.describe_selection(&[]).contains("Nothing is selected."));

    let gone = refs(&p);
    p.apply(saw_core::Command::DeleteNotes { notes: gone.clone() }).unwrap();
    let text = p.describe_selection(&gone);
    assert!(text.contains("Nothing is selected."), "{text}");
    assert_eq!(note_lines(&text), Vec::<&str>::new());
}

#[test]
fn notes_on_two_tracks_are_listed_under_their_tracks() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100)]);
    let bass_clip = p.add_clip(Clip::midi(BAR, vec![Note::new(36, 0, QUARTER, 110)]));
    let bass = p.add_track("Bass");
    p.place_clip(bass, bass_clip, 2 * BAR);
    let text = p.read_region(3, 3).unwrap();
    let synth = text.find("Track \"Synth\", bar 3: 1 note\n3.1.000 C4 1/4 v100").expect(&text);
    let bass = text.find("Track \"Bass\", bar 3: 1 note\n3.1.000 C2 1/4 v110").expect(&text);
    assert!(synth < bass);
}

// --- Reading notes back: `Project::parse_notes`, the formatter's inverse. ---

/// (pitch, absolute start, duration, velocity) of parsed notes.
fn parsed(p: &Project, text: &str) -> Vec<(u8, u64, u64, u8)> {
    p.parse_notes(text)
        .unwrap()
        .iter()
        .map(|n| (n.pitch, n.start_tick, n.duration_ticks, n.velocity))
        .collect()
}

/// What is wrong with each bad line of `text`, as (line number, problem).
fn problems(p: &Project, text: &str) -> Vec<(usize, String)> {
    let error = p.parse_notes(text).unwrap_err();
    error.lines.iter().map(|l| (l.line, l.problem.clone())).collect()
}

#[test]
fn what_the_formatter_writes_parses_back_to_the_same_notes() {
    let (p, _) = project_with(vec![
        Note::new(C4, 0, QUARTER, 100),
        Note::new(61, EIGHTH + 7, 420, 96),   // off the grid, odd length
        Note::new(0, QUARTER, 720, 0),        // lowest pitch and velocity, dotted eighth
        Note::new(127, 2 * QUARTER, 320, 127), // highest pitch, eighth triplet
        Note::new(G4, BAR + 959, 3_840, 64),
        Note::new(E4, BAR + QUARTER, 60, 80),
        Note::new(E4, BAR + 2 * QUARTER, 7_680, 80),
    ]);
    let text = p.read_region(1, 9).unwrap();
    let listed = note_lines(&text).join("\n");
    assert_eq!(parsed(&p, &listed), common::summary(&p));
}

#[test]
fn the_demo_project_survives_the_round_trip() {
    let p = Project::demo();
    let listed = note_lines(&p.read_region(1, 2).unwrap()).join("\n");
    assert_eq!(parsed(&p, &listed), common::summary(&p));
}

#[test]
fn positions_follow_the_time_signature_when_parsing() {
    let p = Project::new(120.0, TimeSignature::new(6, 8));
    assert_eq!(parsed(&p, "2.6.010 C4 1/8 v100"), [(C4, 6 * EIGHTH + 5 * EIGHTH + 10, EIGHTH, 100)]);
}

#[test]
fn parsing_is_forgiving_about_spacing_flats_and_tick_padding() {
    let (p, _) = project_with(vec![]);
    let text = "\n  3.1.0   Bb3  1/4   v90  \n\n3.2.5 Db4 1/8. v80\r\n3.3.000 c4 1/8T V70\n";
    assert_eq!(
        parsed(&p, text),
        [
            (58, 2 * BAR, QUARTER, 90),
            (61, 2 * BAR + QUARTER + 5, 720, 80),
            (C4, 2 * BAR + 2 * QUARTER, 320, 70),
        ]
    );
    assert_eq!(parsed(&p, ""), []);
}

#[test]
fn each_bad_line_is_reported_with_its_number_and_what_is_wrong() {
    let (p, _) = project_with(vec![]);
    let text = "3.1.000 C4 1/4 v100\n3.1.000 C4 1/4\n\n3.5.000 C4 1/4 v100\n3.1.960 C4 1/4 v100\n0.1.000 C4 1/4 v100";
    let found = problems(&p, text);
    assert_eq!(found.iter().map(|(line, _)| *line).collect::<Vec<_>>(), [2, 4, 5, 6]);
    assert!(found[0].1.contains("4 parts"), "{found:?}");
    assert!(found[1].1.contains("beat") && found[1].1.contains('4'), "{found:?}");
    assert!(found[2].1.contains("tick") && found[2].1.contains("959"), "{found:?}");
    assert!(found[3].1.contains("bar"), "{found:?}");

    // The message Claude gets names every bad line and quotes it.
    let message = p.parse_notes(text).unwrap_err().to_string();
    assert!(message.contains("line 2") && message.contains("3.1.000 C4 1/4"), "{message}");
    assert!(message.contains("line 6"), "{message}");
}

#[test]
fn bad_pitches_lengths_and_velocities_are_explained() {
    let (p, _) = project_with(vec![]);
    let cases = [
        ("3.1.000 H4 1/4 v100", "pitch"),
        ("3.1.000 C10 1/4 v100", "pitch"),
        ("3.1.000 C200000000 1/4 v100", "pitch"),
        ("3.1.000 Cb-1 1/4 v100", "pitch"),
        ("3.1.000 G#9 1/4 v100", "pitch"),
        ("3.1.000 60 1/4 v100", "pitch"),
        ("3.1.000 C4 1/5 v100", "length"),
        ("3.1.000 C4 1/128 v100", "length"),
        ("3.1.000 C4 0tk v100", "length"),
        ("3.1.000 C4 1099511627777tk v100", "length"),
        ("3.1.000 C4 18446744073709551615tk v100", "length"),
        ("3.1.000 C4 quarter v100", "length"),
        ("3.1.000 C4 1/4 100", "velocity"),
        ("3.1.000 C4 1/4 v128", "velocity"),
        ("3.1 C4 1/4 v100", "position"),
        ("three.1.000 C4 1/4 v100", "position"),
    ];
    for (line, about) in cases {
        let found = problems(&p, line);
        assert_eq!(found.len(), 1, "{line}");
        assert!(found[0].1.contains(about), "{line}: {found:?}");
    }
}

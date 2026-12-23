use crate::common;

use common::{BAR, C4, C5, E4, QUARTER, SIXTEENTH, four_four_bars_long, quarter_note};
use saw_core::{Clip, ClipPlacement, Command, CommandError, MAX_NAMED_NOTE_LINES, NamedNotesError, NoNotesOnAudio, Note, NoteRef, Pad, Project, Sound, TimeSignature, TrackId, TrackKind};

const BAR_3: u64 = 2 * BAR;
const BAR_5: u64 = 4 * BAR;
const E5: u8 = 76;
const BEAT_2: u64 = QUARTER;
const C5_ON_THE_BEAT: u64 = BAR_3 + BEAT_2;
const C5_A_SIXTEENTH_LATER: u64 = C5_ON_THE_BEAT + SIXTEENTH;

struct Lead {
    project: Project,
    track: TrackId,
}

fn a_lead_with_two_c5s_in_one_beat() -> Lead {
    let mut project = four_four_bars_long(8);
    let track = project.add_track("Lead");
    let notes = vec![
        quarter_note(C5, BEAT_2),
        Note::new(C5, BEAT_2 + SIXTEENTH, SIXTEENTH, 90),
        quarter_note(E5, BEAT_2 + SIXTEENTH),
        quarter_note(C4, 3 * QUARTER),
    ];
    let clip = project.add_clip(Clip::midi(BAR, notes).named("Hook"));
    project.place_clip(track, clip, BAR_3);
    Lead { project, track }
}

fn refs_starting_at(p: &Project, track: TrackId, pitch: u8, start_tick: u64) -> Vec<NoteRef> {
    p.timeline_notes().into_iter().filter(|n| n.track == track && n.pitch == pitch && n.start_tick == start_tick).map(|n| n.id).collect()
}

fn refused_lines(refused: NamedNotesError) -> String {
    let NamedNotesError::Lines(_) = &refused else { panic!("expected bad lines, got {refused:?}") };
    refused.to_string()
}

#[test]
fn a_position_and_a_pitch_find_that_one_note_and_not_its_neighbour_in_the_same_beat() {
    let Lead { project, track } = a_lead_with_two_c5s_in_one_beat();

    let found = project.notes_named(track, "3.2.240 C5").expect("the C5 a sixteenth after beat 2");

    assert_eq!(found, refs_starting_at(&project, track, C5, C5_A_SIXTEENTH_LATER));
    assert_eq!(found.len(), 1);
}

#[test]
fn a_whole_read_region_line_names_its_note_and_a_line_given_twice_selects_it_once() {
    let Lead { project, track } = a_lead_with_two_c5s_in_one_beat();

    let found = project.notes_named(track, "3.2.240 C5 1/16 v90\n\n  3.2.000 C5 1/4 v100 \n3.2.240 C5").expect("two named notes");

    let mut both = refs_starting_at(&project, track, C5, C5_ON_THE_BEAT);
    both.extend(refs_starting_at(&project, track, C5, C5_A_SIXTEENTH_LATER));
    assert_eq!(found, both);
}

#[test]
fn a_line_that_finds_no_note_is_refused_by_its_number_with_what_starts_near_it_and_nothing_is_found() {
    let Lead { project, track } = a_lead_with_two_c5s_in_one_beat();

    let refused = project.notes_named(track, "3.2.000 C5\n3.2.120 C5").expect_err("nothing starts at 3.2.120");

    let words = refused_lines(refused);
    assert!(words.contains("nothing is selected"), "{words}");
    assert!(words.contains("line 2 `3.2.120 C5`: no C5 starts at 3.2.120 on \"Lead\"; nearest: 3.2.000 C5, 3.2.240 C5, 3.2.240 E5"), "{words}");
    assert!(!words.contains("line 1"), "{words}");
}

#[test]
fn a_line_that_does_not_read_as_a_note_is_refused_in_the_notations_words() {
    let Lead { project, track } = a_lead_with_two_c5s_in_one_beat();

    let words = refused_lines(project.notes_named(track, "3.5.000 C5\n3.2.000 H5\n3.2.000").expect_err("none read"));

    assert!(words.contains("line 1 `3.5.000 C5`: position `3.5.000`: beat must be 1 to 4 in 4/4"), "{words}");
    assert!(words.contains("line 2 `3.2.000 H5`: pitch `H5` is not a note name"), "{words}");
    assert!(words.contains("line 3 `3.2.000`: "), "{words}");
}

#[test]
fn naming_no_note_at_all_is_refused() {
    let Lead { project, track } = a_lead_with_two_c5s_in_one_beat();

    assert_eq!(project.notes_named(track, " \n "), Err(NamedNotesError::NoneNamed));
}

#[test]
fn a_track_that_is_not_there_is_refused_in_the_cores_words() {
    let Lead { project, track } = a_lead_with_two_c5s_in_one_beat();
    let not_a_track = TrackId(track.0 + 100);

    assert_eq!(project.notes_named(not_a_track, "3.2.000 C5"), Err(NamedNotesError::Track(CommandError::UnknownTrack(not_a_track))));
}

struct Kit {
    project: Project,
    track: TrackId,
}

fn a_kit_with_kick_and_snare_together_on_bar_5() -> Kit {
    let mut project = four_four_bars_long(8);
    let track = project.add_track_playing("Drums", Sound::DrumKit);
    let notes = vec![quarter_note(Pad::Kick.pitch(), 0), quarter_note(Pad::Snare.pitch(), 0), quarter_note(Pad::ClosedHat.pitch(), QUARTER)];
    let clip = project.add_clip(Clip::midi(BAR, notes).named("Beat"));
    project.place_clip(track, clip, BAR_5);
    Kit { project, track }
}

#[test]
fn on_a_kit_a_pad_word_finds_that_hit_and_a_pad_may_be_written_as_two_words() {
    let Kit { project, track } = a_kit_with_kick_and_snare_together_on_bar_5();

    let snare = project.notes_named(track, "5.1.000 snare").expect("the snare hit");
    let hat = project.notes_named(track, "5.2.000 closed hat 1/4 v100").expect("the hat hit");

    assert_eq!(snare, refs_starting_at(&project, track, Pad::Snare.pitch(), BAR_5));
    assert_eq!(hat, refs_starting_at(&project, track, Pad::ClosedHat.pitch(), BAR_5 + QUARTER));
}

#[test]
fn on_a_kit_a_pitch_name_is_refused_with_the_pad_words() {
    let Kit { project, track } = a_kit_with_kick_and_snare_together_on_bar_5();

    let words = refused_lines(project.notes_named(track, "5.1.000 D2").expect_err("a pitch on a kit"));

    assert!(words.contains("line 1 `5.1.000 D2`: `D2` is not a pad of the drum kit. On a drum track, write the pad that is hit in place of a pitch: kick, rim, snare"), "{words}");
}

#[test]
fn a_kit_names_what_is_near_by_its_pads() {
    let Kit { project, track } = a_kit_with_kick_and_snare_together_on_bar_5();

    let words = refused_lines(project.notes_named(track, "5.3.000 snare").expect_err("no snare there"));

    assert!(words.contains("no snare starts at 5.3.000 on \"Drums\"; nearest: 5.1.000 kick, 5.1.000 snare, 5.2.000 closed-hat"), "{words}");
}

fn a_one_bar_riff_on_bar_3_looping_to_bar_10() -> Lead {
    let mut project = four_four_bars_long(16);
    let track = project.add_track("Keys");
    let riff = project.add_clip(Clip::midi(BAR, vec![quarter_note(C4, 0), quarter_note(E4, 3 * QUARTER)]).named("Riff"));
    project.place(track, ClipPlacement::at(riff, BAR_3).looping_over(8 * BAR));
    Lead { project, track }
}

#[test]
fn a_note_heard_in_a_loops_repeats_is_refused_in_words_that_say_which_bars_it_repeats_and_where_the_clip_plays_it() {
    let Lead { project, track } = a_one_bar_riff_on_bar_3_looping_to_bar_10();

    let words = refused_lines(project.notes_named(track, "5.1.000 C4").expect_err("bar 5 is a repeat"));

    assert!(
        words.contains(
            "line 1 `5.1.000 C4`: bars 4 to 10 of \"Keys\" repeat bar 3 of \"Riff\", and a note heard in a repeat cannot be selected; \
             every repeat plays the clip's note at 3.1.000 C4"
        ),
        "{words}"
    );
    assert_eq!(project.notes_named(track, "3.1.000 C4").expect("the clip's own note"), refs_starting_at(&project, track, C4, BAR_3));
}

#[test]
fn a_line_in_a_loops_repeats_that_names_no_note_heard_there_is_refused_in_the_repeat_words_alone() {
    let Lead { project, track } = a_one_bar_riff_on_bar_3_looping_to_bar_10();

    let words = refused_lines(project.notes_named(track, "6.2.000 C4").expect_err("bar 6 is a repeat"));

    assert!(
        words.contains("line 1 `6.2.000 C4`: bars 4 to 10 of \"Keys\" repeat bar 3 of \"Riff\", and a note heard in a repeat cannot be selected\n"),
        "{words}"
    );
}

#[test]
fn a_position_past_the_end_of_the_project_finds_nothing_and_says_what_is_nearest() {
    let Lead { project, track } = a_lead_with_two_c5s_in_one_beat();

    let words = refused_lines(project.notes_named(track, "40.1.000 C4").expect_err("past the end"));

    assert!(words.contains("line 1 `40.1.000 C4`: no C4 starts at 40.1.000 on \"Lead\"; nearest: 3.2.240 C5, 3.2.240 E5, 3.4.000 C4"), "{words}");
}

#[test]
fn on_a_kit_a_line_of_three_parts_that_is_no_pad_in_two_words_is_refused_by_its_parts() {
    let Kit { project, track } = a_kit_with_kick_and_snare_together_on_bar_5();

    let words = refused_lines(project.notes_named(track, "5.1.000 snare 1/4").expect_err("three parts"));

    assert!(words.contains("line 1 `5.1.000 snare 1/4`: expected the position and the pitch"), "{words}");
    assert!(words.contains("found 3 part(s)"), "{words}");
}

#[test]
fn an_audio_track_is_refused_in_the_cores_audio_words() {
    let mut project = four_four_bars_long(8);
    let audio = project.add_track_of_kind("Vox", TrackKind::Audio);

    assert_eq!(
        project.notes_named(audio, "1.1.000 C4"),
        Err(NamedNotesError::Track(CommandError::AudioTrack(NoNotesOnAudio { track: "Vox".to_string() })))
    );
}

#[test]
fn in_six_eight_a_beat_is_an_eighth_so_beat_4_is_half_way_through_the_bar() {
    let mut project = Project::new(120.0, TimeSignature::new(6, 8));
    project.apply(Command::SetLength { bars: 4 }).expect("an empty project can be lengthened");
    let track = project.add_track("Lead");
    let bar = project.time_signature().ticks_per_bar();
    let eighth = project.time_signature().ticks_per_beat();
    let clip = project.add_clip(Clip::midi(bar, vec![quarter_note(C5, 3 * eighth)]).named("Hook"));
    project.place_clip(track, clip, bar);

    let found = project.notes_named(track, "2.4.000 C5").expect("the C5 half way through bar 2");
    let words = refused_lines(project.notes_named(track, "2.7.000 C5").expect_err("6/8 has six beats"));

    assert_eq!(found, refs_starting_at(&project, track, C5, bar + 3 * eighth));
    assert!(words.contains("position `2.7.000`: beat must be 1 to 6 in 6/8"), "{words}");
}

fn chords_either_side_of_a_gap() -> Lead {
    let mut project = four_four_bars_long(8);
    let track = project.add_track("Pads");
    let notes = vec![
        quarter_note(E4, 0),
        quarter_note(C4, 0),
        quarter_note(C5, 0),
        Note::new(C4, QUARTER, SIXTEENTH, 80),
        Note::new(E4, QUARTER, SIXTEENTH, 80),
        quarter_note(E5, 3 * QUARTER),
        quarter_note(C4, 3 * QUARTER),
        quarter_note(C5, BAR + QUARTER),
    ];
    let clip = project.add_clip(Clip::midi(2 * BAR, notes).named("Pads"));
    project.place_clip(track, clip, BAR_3);
    Lead { project, track }
}

#[test]
fn a_line_naming_nothing_says_the_three_nearest_notes_on_either_side_in_the_order_they_play() {
    let Lead { project, track } = chords_either_side_of_a_gap();
    let lines = ["1.1.000 C4", "3.1.000 G4", "3.1.120 C4", "3.1.480 C4", "3.2.120 E4", "3.3.000 E4", "3.3.480 C4", "3.4.240 C4", "4.1.000 C4", "4.3.000 C4", "8.4.000 C4"];

    let words = refused_lines(project.notes_named(track, &lines.join("\n")).expect_err("no line names a note"));

    assert_eq!(
        words,
        concat!(
        "11 of the lines found no note, so nothing is selected. Each line names one note as read_region lists it: its bar.beat.tick and its pitch, or its pad on a drum kit's track, such as `3.2.240 C5` or `5.1.000 snare`.\n",
        "line 1 `1.1.000 C4`: no C4 starts at 1.1.000 on \"Pads\"; nearest: 3.1.000 C4, 3.1.000 E4, 3.1.000 C5\n",
        "line 2 `3.1.000 G4`: no G4 starts at 3.1.000 on \"Pads\"; nearest: 3.1.000 C4, 3.1.000 E4, 3.1.000 C5\n",
        "line 3 `3.1.120 C4`: no C4 starts at 3.1.120 on \"Pads\"; nearest: 3.1.000 C4, 3.1.000 E4, 3.1.000 C5\n",
        "line 4 `3.1.480 C4`: no C4 starts at 3.1.480 on \"Pads\"; nearest: 3.1.000 C4, 3.1.000 E4, 3.1.000 C5\n",
        "line 5 `3.2.120 E4`: no E4 starts at 3.2.120 on \"Pads\"; nearest: 3.1.000 C4, 3.2.000 C4, 3.2.000 E4\n",
        "line 6 `3.3.000 E4`: no E4 starts at 3.3.000 on \"Pads\"; nearest: 3.2.000 C4, 3.2.000 E4, 3.4.000 C4\n",
        "line 7 `3.3.480 C4`: no C4 starts at 3.3.480 on \"Pads\"; nearest: 3.2.000 C4, 3.4.000 C4, 3.4.000 E5\n",
        "line 8 `3.4.240 C4`: no C4 starts at 3.4.240 on \"Pads\"; nearest: 3.4.000 C4, 3.4.000 E5, 4.2.000 C5\n",
        "line 9 `4.1.000 C4`: no C4 starts at 4.1.000 on \"Pads\"; nearest: 3.4.000 C4, 3.4.000 E5, 4.2.000 C5\n",
        "line 10 `4.3.000 C4`: no C4 starts at 4.3.000 on \"Pads\"; nearest: 3.4.000 C4, 3.4.000 E5, 4.2.000 C5\n",
        "line 11 `8.4.000 C4`: no C4 starts at 8.4.000 on \"Pads\"; nearest: 3.4.000 C4, 3.4.000 E5, 4.2.000 C5\n",
    )
    );
}

const NOTES_A_BAR: u64 = 100;
const LINES: usize = 2_000;

fn a_dense_bar_looping_to_the_end_and_a_dense_track_beside_it() -> (Project, TrackId, TrackId) {
    let mut project = four_four_bars_long(999);
    let looped = project.add_track("Looped");
    let step = BAR / NOTES_A_BAR;
    let bar_of_notes = (0..NOTES_A_BAR).map(|n| Note::new(C4, n * step, step, 100)).collect();
    let riff = project.add_clip(Clip::midi(BAR, bar_of_notes).named("Riff"));
    project.place(looped, ClipPlacement::at(riff, 0).looping_over(999 * BAR));
    let dense = project.add_track("Dense");
    let every_bar = (0..999 * NOTES_A_BAR).map(|n| Note::new(C4, n * step, step, 100)).collect();
    let long = project.add_clip(Clip::midi(999 * BAR, every_bar).named("Long"));
    project.place_clip(dense, long, 0);
    (project, looped, dense)
}

#[test]
fn naming_notes_costs_about_the_same_for_each_line_however_many_notes_the_project_plays() {
    let (project, looped, dense) = a_dense_bar_looping_to_the_end_and_a_dense_track_beside_it();
    let in_repeats: Vec<String> = (0..LINES).map(|n| format!("{}.1.000 C4", 2 + n % 990)).collect();
    let naming_nothing: Vec<String> = (0..LINES).map(|n| format!("{}.1.000 D4", 1 + n % 990)).collect();

    let started = std::time::Instant::now();
    let repeats_refused = project.notes_named(looped, &in_repeats.join("\n"));
    let nothing_refused = project.notes_named(dense, &naming_nothing.join("\n"));
    let took = started.elapsed();

    assert!(matches!(repeats_refused, Err(NamedNotesError::Lines(ref bad)) if bad.len() == LINES));
    assert!(matches!(nothing_refused, Err(NamedNotesError::Lines(ref bad)) if bad.len() == LINES));
    assert!(took < std::time::Duration::from_secs(5), "{took:?}");
}

#[test]
fn a_text_of_more_lines_than_a_selection_names_is_refused_before_any_line_is_looked_up() {
    let Lead { project, track } = a_lead_with_two_c5s_in_one_beat();
    let lines = |count: usize| vec!["3.2.240 C5"; count].join("\n");

    let refused = project.notes_named(track, &lines(MAX_NAMED_NOTE_LINES + 1)).unwrap_err();

    assert_eq!(refused, NamedNotesError::TooManyLines);
    assert_eq!(refused.to_string(), format!("a selection names at most {MAX_NAMED_NOTE_LINES} notes, one a line, so nothing is selected; name fewer, or select by bars and pitches"));
    assert!(project.notes_named(track, &lines(MAX_NAMED_NOTE_LINES)).is_ok());
}

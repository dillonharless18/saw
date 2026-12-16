use crate::common;

use common::{BAR, C4, E4, four_four, project_with, refs, two_clips_with_a_gap};
use saw_core::{Clip, Command, MissingAudio, Note, Position, Project, RegionError, Session, TimeSignature};

const G4: u8 = 67;
const QUARTER: u64 = 960;
const EIGHTH: u64 = 480;

type PitchStartLengthVelocity = (u8, u64, u64, u8);
type LineAndProblem = (usize, String);

fn note_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line_starting_with_a_position| line_starting_with_a_position.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .collect()
}

fn length_of_one_note_in_4_4(ticks: u64) -> String {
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
    let six_eighth_beats_a_bar = Project::new(120.0, TimeSignature::new(6, 8));
    assert_eq!(six_eighth_beats_a_bar.position_at(6 * EIGHTH), Position::new(2, 1, 0));
    assert_eq!(six_eighth_beats_a_bar.position_at(5 * EIGHTH + 10), Position::new(1, 6, 10));
}

#[test]
fn naming_a_tick_and_looking_it_up_again_agree() {
    let p = Project::new(120.0, TimeSignature::new(6, 8));
    assert_eq!(p.tick_at(p.position_at(4_321)).unwrap(), 4_321);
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
    let starts_in_bar_3_rings_into_bar_4 = Note::new(E4, BAR - EIGHTH, QUARTER, 100);
    let (p, _) = project_with(vec![
        Note::new(C4, 0, QUARTER, 100),
        starts_in_bar_3_rings_into_bar_4,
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
    let g4_ringing_past_the_end_of_the_4_bars = Note::new(G4, BAR, 2 * BAR, 100);
    let (mut p, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100), g4_ringing_past_the_end_of_the_4_bars]);
    p.set_loop(2 * BAR, 4 * BAR);
    let text = p.read_region(3, 3).unwrap();
    assert!(
        text.contains(
            "Tempo 120 bpm, time signature 4/4. Cycle: 3.1.000 up to 5.1.000. Notes sound in bars 3 to 4. \
             The project is 4 bars long."
        ),
        "the G4 stops sounding at the project's end: {text}"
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
    assert_eq!(length_of_one_note_in_4_4(3_840), "1/1");
    assert_eq!(length_of_one_note_in_4_4(1_920), "1/2");
    assert_eq!(length_of_one_note_in_4_4(480), "1/8");
    assert_eq!(length_of_one_note_in_4_4(60), "1/64");
    assert_eq!(length_of_one_note_in_4_4(720), "1/8.", "a dotted eighth");
    assert_eq!(length_of_one_note_in_4_4(1_440), "1/4.");
    assert_eq!(length_of_one_note_in_4_4(320), "1/8t", "an eighth triplet");
    assert_eq!(length_of_one_note_in_4_4(640), "1/4t");
    assert_eq!(length_of_one_note_in_4_4(420), "420tk");
    assert_eq!(length_of_one_note_in_4_4(7_680), "7680tk");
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
    assert!(
        text.contains("Track \"Synth\": 2 notes\n3.1.000 C4"),
        "under its track, as a region is, so a selection across tracks stays readable: {text}"
    );
    assert_eq!(
        note_lines(&text),
        ["3.1.000 C4 1/4 v100", "4.1.000 G4 1/4 v80"],
        "in timeline order, whatever order they were picked in"
    );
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

fn parsed(p: &Project, text: &str) -> Vec<PitchStartLengthVelocity> {
    p.parse_notes(text)
        .unwrap()
        .iter()
        .map(|n| (n.pitch, n.start_tick, n.duration_ticks, n.velocity))
        .collect()
}

fn problems(p: &Project, text: &str) -> Vec<LineAndProblem> {
    let error = p.parse_notes(text).unwrap_err();
    error.lines.iter().map(|l| (l.line, l.problem.clone())).collect()
}

#[test]
fn what_the_formatter_writes_parses_back_to_the_same_notes() {
    let off_the_grid_odd_length = Note::new(61, EIGHTH + 7, 420, 96);
    let lowest_pitch_and_velocity_dotted_eighth = Note::new(0, QUARTER, 720, 0);
    let highest_pitch_eighth_triplet = Note::new(127, 2 * QUARTER, 320, 127);
    let (p, _) = project_with(vec![
        Note::new(C4, 0, QUARTER, 100),
        off_the_grid_odd_length,
        lowest_pitch_and_velocity_dotted_eighth,
        highest_pitch_eighth_triplet,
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

fn sung(text: &str) -> saw_core::Lyric {
    saw_core::Lyric::new(text).unwrap()
}

#[test]
fn a_sung_note_ends_its_line_with_its_lyric_in_quotes_escaped_as_in_json() {
    let (p, _) = project_with(vec![
        Note::new(C4, 0, QUARTER, 100).sung(sung("twinkle little")),
        Note::new(E4, QUARTER, QUARTER, 100).sung(sung(r#"say "hi" \ o"#)),
        Note::new(G4, 2 * QUARTER, QUARTER, 100),
    ]);

    let text = p.read_region(3, 3).unwrap();

    assert_eq!(note_lines(&text), ["3.1.000 C4 1/4 v100 \"twinkle little\"", r#"3.2.000 E4 1/4 v100 "say \"hi\" \\ o""#, "3.3.000 G4 1/4 v100"]);
}

#[test]
fn what_the_formatter_writes_parses_back_to_the_same_lyrics() {
    let notes = vec![
        Note::new(C4, 0, QUARTER, 100).sung(sung("きら")),
        Note::new(E4, QUARTER, QUARTER, 100).sung(sung(r#"a "quote" \ and"#)),
        Note::new(G4, 2 * QUARTER, QUARTER, 100),
    ];
    let (p, _) = project_with(notes.clone());

    let listed = note_lines(&p.read_region(3, 3).unwrap()).join("\n");

    let lyrics: Vec<saw_core::Lyric> = p.parse_notes(&listed).unwrap().iter().map(|n| n.lyric).collect();
    assert_eq!(lyrics, notes.iter().map(|n| n.lyric).collect::<Vec<_>>());
}

#[test]
fn a_line_with_empty_quotes_or_none_has_no_lyric_and_spacing_around_them_is_forgiven() {
    let (p, _) = project_with(vec![]);

    let lyrics: Vec<String> = p.parse_notes("3.1.000 C4 1/4 v100 \"\"\n3.2.000 C4 1/4 v100\n3.3.000 C4 1/4 v100   \"  star \"  ").unwrap().iter().map(|n| n.lyric.to_string()).collect();

    assert_eq!(lyrics, ["", "", "star"]);
}

#[test]
fn a_lyric_that_cannot_be_read_or_that_a_note_cannot_hold_is_a_bad_line() {
    let (p, _) = project_with(vec![]);
    let text = format!(
        "3.1.000 C4 1/4 v100 \"star\n3.2.000 C4 1/4 v100 \"star\" light\n3.3.000 C4 1/4 v100 \"{}\"\n3.4.000 C4 1/4 \"star\"\n3.4.000 C4 1/4 v100 \"a\\x\"",
        "a".repeat(32)
    );

    let found = problems(&p, &text);

    assert_eq!(found.iter().map(|(line, _)| *line).collect::<Vec<_>>(), [1, 2, 3, 4, 5]);
    assert!(found[0].1.contains("closing"), "{found:?}");
    assert!(found[1].1.contains("after"), "{found:?}");
    assert!(found[2].1.contains("31 bytes"), "{found:?}");
    assert!(found[3].1.contains("4 parts"), "{found:?}");
    assert!(found[4].1.contains("backslash"), "{found:?}");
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

    let to_claude = p.parse_notes(text).unwrap_err().to_string();
    assert!(to_claude.contains("line 2") && to_claude.contains("3.1.000 C4 1/4"), "names every bad line and quotes it: {to_claude}");
    assert!(to_claude.contains("line 6"), "{to_claude}");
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

fn track_lines(project: Project) -> Vec<String> {
    let context = Session::new(project).chat_context(&[], None);
    context.lines().filter(|line| line.starts_with('"')).map(str::to_string).collect()
}

fn clip_lines(text: &str) -> Vec<&str> {
    let mut from_the_heading = text.lines().skip_while(|line| !line.starts_with("Clips that reach into "));
    from_the_heading.next().into_iter().chain(from_the_heading.take_while(|line| line.starts_with('"'))).collect()
}

fn a_note_in_each_clip_of_the_gap_fixture() -> Project {
    let (p, _) = two_clips_with_a_gap(vec![Note::new(C4, 0, QUARTER, 100)], vec![Note::new(G4, QUARTER, QUARTER, 90)]);
    p
}

#[test]
fn the_track_list_gives_each_clip_by_its_name_and_bars_before_the_notes_counted() {
    let p = a_note_in_each_clip_of_the_gap_fixture();

    assert_eq!(track_lines(p), ["\"Synth\" (a synth): 2 clips, \"Verse\" bars 3-4, \"Chorus\" bars 7-8; 2 notes, by bar 3:1 7:1"]);
}

#[test]
fn a_track_with_one_clip_over_the_whole_project_says_one_clip_every_bar() {
    assert_eq!(track_lines(Project::empty_with_track_named("Synth", TimeSignature::new(4, 4))), ["\"Synth\" (a synth): one clip, \"Synth\" every bar; no notes"]);
    assert_eq!(
        read_region_clip_lines(&Project::empty_with_track_named("Synth", TimeSignature::new(4, 4)), 2, 3),
        ["Clips that reach into bars 2 to 3, each given whole, by track:", "\"Synth\": one clip, \"Synth\" every bar"]
    );
}

fn read_region_clip_lines(p: &Project, start_bar: u32, end_bar: u32) -> Vec<String> {
    clip_lines(&p.read_region(start_bar, end_bar).unwrap()).into_iter().map(str::to_string).collect()
}

#[test]
fn a_region_names_the_clips_it_touches_whole() {
    let p = a_note_in_each_clip_of_the_gap_fixture();
    let both = "\"Synth\": 2 clips, \"Verse\" bars 3-4, \"Chorus\" bars 7-8";

    assert_eq!(read_region_clip_lines(&p, 1, 8), ["Clips that reach into bars 1 to 8, each given whole, by track:", both]);
    assert_eq!(read_region_clip_lines(&p, 4, 7), ["Clips that reach into bars 4 to 7, each given whole, by track:", both]);
    assert_eq!(read_region_clip_lines(&p, 3, 3), ["Clips that reach into bar 3, each given whole, by track:", "\"Synth\": one clip, \"Verse\" bars 3-4"]);
    assert_eq!(read_region_clip_lines(&p, 7, 7), ["Clips that reach into bar 7, each given whole, by track:", "\"Synth\": one clip, \"Chorus\" bars 7-8"]);
}

#[test]
fn a_region_in_a_gap_says_the_track_has_no_clips_there() {
    let p = a_note_in_each_clip_of_the_gap_fixture();

    assert_eq!(read_region_clip_lines(&p, 5, 6), ["Clips that reach into bars 5 to 6, each given whole, by track:", "\"Synth\": no clips"]);
    assert!(p.read_region(5, 6).unwrap().contains("No notes start in bars 5 to 6.\n"));
}

#[test]
fn a_region_lists_the_clips_before_the_notes_in_them() {
    let p = a_note_in_each_clip_of_the_gap_fixture();
    let text = p.read_region(1, 8).unwrap();

    assert!(text.contains("\"Synth\": 2 clips, \"Verse\" bars 3-4, \"Chorus\" bars 7-8\nTrack \"Synth\", bars 1 to 8: 2 notes\n"), "{text}");
    assert_eq!(note_lines(&text), ["3.1.000 C4 1/4 v100", "7.2.000 G4 1/4 v90"]);
}

#[test]
fn a_clip_is_given_up_to_the_projects_end_and_one_wholly_past_it_is_left_out() {
    let mut p = a_note_in_each_clip_of_the_gap_fixture();

    p.apply(Command::SetLength { bars: 7 }).unwrap();
    assert_eq!(track_lines(p.clone()), ["\"Synth\" (a synth): 2 clips, \"Verse\" bars 3-4, \"Chorus\" bar 7; 2 notes, by bar 3:1 7:1"]);

    p.apply(Command::SetLength { bars: 6 }).unwrap();
    assert_eq!(track_lines(p), ["\"Synth\" (a synth): one clip, \"Verse\" bars 3-4; 1 note, by bar 3:1"]);
}

fn a_bass_track_with_a_clip_over_bars_3_to_4() -> (Project, saw_core::ClipId) {
    let mut p = four_four();
    p.apply(Command::SetLength { bars: 8 }).expect("an empty project can be lengthened");
    p.add_track("Synth");
    let bass = p.add_track("Bass");
    let verse = p.add_clip(Clip::midi(2 * BAR, vec![Note::new(C4, 0, QUARTER, 100)]).named("Verse"));
    p.place_clip(bass, verse, 2 * BAR);
    (p, verse)
}

#[test]
fn a_selected_clip_is_named_with_its_track_and_the_bars_it_covers() {
    let (p, verse) = a_bass_track_with_a_clip_over_bars_3_to_4();

    let text = p.describe_selected_clip(verse, &MissingAudio::none());

    assert!(text.contains("Selected: clip \"Verse\" on \"Bass\", bars 3 to 4\n"), "{text}");
    assert!(!text.contains("3.1.000 C4"), "a clip is one thing selected, not its notes: {text}");
    assert!(text.contains("Tempo 120 bpm"), "{text}");
}

#[test]
fn a_selected_clip_of_one_bar_says_bar() {
    let mut p = four_four();
    let bass = p.add_track("Bass");
    let hit = p.add_clip(Clip::midi(BAR, vec![]).named("Fill"));
    p.place_clip(bass, hit, BAR);

    assert!(p.describe_selected_clip(hit, &MissingAudio::none()).contains("Selected: clip \"Fill\" on \"Bass\", bar 2\n"));
}

#[test]
fn a_selected_clip_that_is_gone_says_nothing_is_selected() {
    let (p, _) = a_bass_track_with_a_clip_over_bars_3_to_4();
    let not_a_clip = saw_core::ClipId(999);

    let text = p.describe_selected_clip(not_a_clip, &MissingAudio::none());

    assert!(text.contains("Nothing is selected.\n"), "{text}");
    assert!(!text.contains("Selected: clip"), "{text}");
}

fn after_line<'a>(text: &'a str, line: &str) -> &'a str {
    text.split_once(line).map(|(_, rest)| rest).unwrap_or_else(|| panic!("{line:?} in {text}"))
}

#[test]
fn claude_is_told_the_selected_clip_and_then_the_tracks_as_for_notes() {
    let (p, verse) = a_bass_track_with_a_clip_over_bars_3_to_4();
    let session = Session::new(p);

    let for_the_clip = session.clip_chat_context(verse, None);
    let for_no_notes = session.chat_context(&[], None);

    assert_eq!(
        after_line(&for_the_clip, "Selected: clip \"Verse\" on \"Bass\", bars 3 to 4\n"),
        after_line(&for_no_notes, "Nothing is selected.\n"),
        "the tracks and the proposal follow, worded as they are for notes"
    );
}

#[test]
fn the_overview_is_the_assistants_context_without_a_selection_a_track_in_view_or_the_mix_undo_switch() {
    let (p, track) = project_with(vec![Note::new(C4, 0, QUARTER, 100)]);
    let context = Session::new(p.clone()).chat_context(&[], Some(track));

    let overview = p.overview();

    let only_for_the_assistant = ["Nothing is selected.\n", "The user is looking at \"Synth\".\n", "Your mix_track changes are not undo steps: Undo Claude's Mix Changes is off in SAW's Settings.\n"];
    assert_eq!(only_for_the_assistant.iter().fold(context, |left, line| left.replace(line, "")), overview);
    assert!(overview.contains("Tempo 120 bpm"), "{overview}");
    assert!(overview.contains("\"Synth\" ("), "{overview}");
}

#[test]
fn a_beat_on_every_pad_reads_as_the_same_lines_and_only_hits_at_one_moment_come_in_general_midi_note_order() {
    use saw_core::{Pad, Sound};
    let mut p = four_four();
    let drums = p.add_track_playing("Drums", Sound::DrumKit);
    let hit = |pad: Pad, start: u64| Note::new(pad.pitch(), start, EIGHTH, 100);
    let beat = vec![
        hit(Pad::Kick, 0),
        hit(Pad::ClosedHat, 0),
        hit(Pad::Snare, QUARTER),
        hit(Pad::Clap, QUARTER),
        hit(Pad::HighTom, 2 * QUARTER),
        hit(Pad::ClosedHat, 2 * QUARTER),
        hit(Pad::LowTom, 3 * QUARTER),
        hit(Pad::MidTom, 3 * QUARTER + EIGHTH),
        hit(Pad::OpenHat, 3 * QUARTER + EIGHTH),
    ];
    let clip = p.add_clip(Clip::midi(BAR, beat));
    p.place_clip(drums, clip, 0);

    let read = p.read_region(1, 1).unwrap();

    assert_eq!(
        note_lines(&read),
        [
            "1.1.000 kick 1/8 v100",
            "1.1.000 closed-hat 1/8 v100",
            "1.2.000 snare 1/8 v100",
            "1.2.000 clap 1/8 v100",
            "1.3.000 closed-hat 1/8 v100",
            "1.3.000 high-tom 1/8 v100",
            "1.4.000 low-tom 1/8 v100",
            "1.4.480 open-hat 1/8 v100",
            "1.4.480 mid-tom 1/8 v100",
        ],
        "before General MIDI the high tom came before the closed hat at 1.3, and the mid tom before the open hat at 1.4.480: {read}"
    );
}

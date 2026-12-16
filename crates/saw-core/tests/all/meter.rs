use saw_core::{Command, Lyric, NotesWrite, Position, Project, Session, TimeSignature};

const QUARTER: u64 = 960;
const EIGHTH: u64 = 480;

fn three_four() -> Project {
    Project::empty_with_track_named("Synth", TimeSignature::new(3, 4))
}

fn six_eight() -> Project {
    Project::empty_with_track_named("Synth", TimeSignature::new(6, 8))
}

#[test]
fn a_new_project_is_empty_four_bars_at_120_with_one_synth_track_called_track_1() {
    let p = Project::empty(TimeSignature::new(4, 4));
    assert_eq!((p.length_bars(), p.tempo_bpm()), (4, 120.0));
    assert_eq!(p.loop_range(), (0, p.length_ticks()));
    assert!(p.timeline_notes().is_empty());
    let names: Vec<&str> = p.tracks().iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Track 1"]);
}

#[test]
fn a_new_project_can_be_written_into_anywhere_up_to_its_end() {
    let mut p = three_four();
    let track = p.tracks()[0].id;
    let last_beat = p.length_ticks() - QUARTER;
    let note = |start_tick| Command::AddNote { track, pitch: 60, start_tick, duration_ticks: QUARTER, velocity: 100, lyric: Lyric::NONE };
    p.apply(note(0)).unwrap();
    p.apply(note(last_beat)).unwrap();
    assert!(p.apply(note(p.length_ticks())).is_err());
}

#[test]
fn its_length_and_loop_are_counted_in_bars_of_its_own_meter() {
    assert_eq!(three_four().length_ticks(), 4 * 3 * QUARTER);
    assert_eq!(six_eight().length_ticks(), 4 * 6 * EIGHTH);

    let mut p = six_eight();
    p.apply(Command::SetLength { bars: 2 }).unwrap();
    assert_eq!(p.loop_range(), (0, 12 * EIGHTH));
}

#[test]
fn positions_count_the_meters_own_beats() {
    let p = three_four();
    assert_eq!(p.position_at(3 * QUARTER), Position::new(2, 1, 0));
    assert_eq!(p.position_at(5 * QUARTER + 100), Position::new(2, 3, 100));
}

#[test]
fn in_6_8_the_beat_is_the_eighth_note_six_to_a_bar() {
    let p = six_eight();
    assert_eq!(p.position_at(5 * EIGHTH), Position::new(1, 6, 0));
    assert_eq!(p.position_at(6 * EIGHTH), Position::new(2, 1, 0));
    assert_eq!(p.tick_at(Position::new(2, 4, 0)).unwrap(), 9 * EIGHTH);
}

#[test]
fn claude_reads_and_writes_notes_in_the_projects_meter() {
    let mut s = Session::new(six_eight());
    let id = s
        .write_notes(NotesWrite::new("Synth", 1, 2, "1.6.000 C4 1/8 v100\n2.4.000 E4 1/8. v90"))
        .unwrap()
        .id;
    s.accept(id).unwrap();

    let starts: Vec<u64> = s.project().timeline_notes().iter().map(|n| n.start_tick).collect();
    let (bar_1_beat_6, bar_2_beat_4) = (5 * EIGHTH, 9 * EIGHTH);
    assert_eq!(starts, [bar_1_beat_6, bar_2_beat_4]);

    let text = s.project().read_region(1, 2).unwrap();
    assert!(text.contains("1.6.000 C4 1/8 v100"), "{text}");
    assert!(text.contains("2.4.000 E4 1/8. v90"), "{text}");
}

#[test]
fn a_beat_the_meter_does_not_have_is_refused_with_the_meter_named() {
    let mut s = Session::new(three_four());
    let error = s.write_notes(NotesWrite::new("Synth", 1, 1, "1.4.000 C4 1/4 v100")).unwrap_err();
    assert!(error.to_string().contains("beat must be 1 to 3 in 3/4"), "{error}");
}

#[test]
fn the_facts_claude_is_given_name_the_meter_and_what_a_beat_is() {
    let text = Session::new(six_eight()).chat_context(&[], None);
    assert!(
        text.contains(
            "Tempo 120 bpm, time signature 6/8 (a beat is an eighth note, 480 ticks; the tempo still counts \
             quarter notes a minute). Cycle: 1.1.000 up to 5.1.000."
        ),
        "{text}"
    );
    assert!(text.contains("The project is 4 bars long."), "{text}");

    let text = Session::new(three_four()).chat_context(&[], None);
    assert!(text.contains("time signature 3/4. Cycle: 1.1.000 up to 5.1.000."), "{text}");
}

#[test]
fn a_beat_of_a_half_or_a_sixteenth_note_is_named_for_claude_too() {
    let in_meter = |numerator, denominator| {
        Session::new(Project::empty_with_track_named("Synth", TimeSignature::new(numerator, denominator))).chat_context(&[], None)
    };
    let text = in_meter(2, 2);
    assert!(
        text.contains("time signature 2/2 (a beat is a half note, 1920 ticks; the tempo still counts quarter notes a minute)"),
        "{text}"
    );
    let text = in_meter(7, 16);
    assert!(
        text.contains("time signature 7/16 (a beat is a sixteenth note, 240 ticks; the tempo still counts quarter notes a minute)"),
        "{text}"
    );
}

#[test]
fn only_meters_the_app_can_count_are_accepted() {
    for (numerator, denominator) in [(4, 4), (3, 4), (6, 8), (12, 8), (5, 4), (7, 16), (2, 2)] {
        let ts = TimeSignature::try_new(numerator, denominator).unwrap();
        assert_eq!((ts.numerator, ts.denominator), (numerator, denominator));
    }
    for (numerator, denominator) in [(0, 4), (4, 0), (4, 3), (4, 32), (33, 4), (4, 1)] {
        let error = TimeSignature::try_new(numerator, denominator).unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("{numerator}/{denominator} is not a time signature SAW can use: 1 to 32 beats of a half, quarter, eighth or sixteenth note")
        );
    }
}

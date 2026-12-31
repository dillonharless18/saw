use crate::common;

use common::{BAR, C4, E4, G4, QUARTER, add_a_quarter_by_hand, four_four_bars_long, summary};
use saw_core::{BarsCopy, Command, CopyError, NotesWrite, Project, Session, TimeSignature, TrackId};

const BEAT: u64 = QUARTER;
const AT_1_1: u64 = 0;
const AT_1_4: u64 = 3 * BEAT;
const AT_3_2: u64 = 2 * BAR + BEAT;
const AT_3_3: u64 = 2 * BAR + 2 * BEAT;
const AT_4_1: u64 = 3 * BAR;
const AT_4_2: u64 = 3 * BAR + BEAT;
const AT_4_3: u64 = 3 * BAR + 2 * BEAT;

fn eight_bars_with_c4_and_e4_in_bar_1() -> (Session, TrackId) {
    let mut project = four_four_bars_long(8);
    let synth = project.add_track("Synth");
    let mut s = Session::new(project);
    add_a_quarter_by_hand(&mut s, synth, C4, AT_1_1);
    add_a_quarter_by_hand(&mut s, synth, E4, AT_1_4);
    (s, synth)
}

fn bar_1_to(to_start_bar: u32, to_beat: u32) -> BarsCopy<'static> {
    BarsCopy {
        track: Some("Synth"),
        to_track: None,
        from_start_bar: 1,
        from_end_bar: 1,
        to_start_bar,
        to_beat,
        times: 1,
        variation: None,
        into: None,
        summary: "",
        on_top: false,
    }
}

#[test]
fn a_copy_to_beat_3_runs_over_the_bar_line_as_long_as_the_bar_copied() {
    let (mut s, _) = eight_bars_with_c4_and_e4_in_bar_1();

    let copied = s.copy_bars(bar_1_to(3, 3)).unwrap();

    assert_eq!(copied.to, "the stretch from 3.3.000 up to 4.3.000", "off the bar lines, the stretch is named by position");
    s.accept(copied.id).unwrap();
    assert_eq!(
        summary(s.project()),
        [(C4, AT_1_1, QUARTER, 100), (E4, AT_1_4, QUARTER, 100), (C4, AT_3_3, QUARTER, 100), (E4, AT_4_2, QUARTER, 100)],
        "1.1.000 lands on 3.3.000 and 1.4.000 on 4.2.000"
    );
}

#[test]
fn in_place_the_notes_starting_in_the_stretch_copied_to_give_way_and_those_either_side_stay() {
    let (mut s, synth) = eight_bars_with_c4_and_e4_in_bar_1();
    for start_tick in [AT_3_2, AT_3_3, AT_4_1, AT_4_2, AT_4_3] {
        add_a_quarter_by_hand(&mut s, synth, G4, start_tick);
    }

    let copied = s.copy_bars(bar_1_to(3, 3)).unwrap();

    assert_eq!(copied.replaced, 3, "the G4s at 3.3.000, 4.1.000 and 4.2.000");
    s.accept(copied.id).unwrap();
    let after_bar_1: Vec<(u8, u64)> = summary(s.project()).into_iter().skip(2).map(|(pitch, start, _, _)| (pitch, start)).collect();
    assert_eq!(after_bar_1, [(G4, AT_3_2), (C4, AT_3_3), (E4, AT_4_2), (G4, AT_4_3)]);
}

#[test]
fn a_copy_on_top_to_a_beat_takes_nothing_away() {
    let (mut s, synth) = eight_bars_with_c4_and_e4_in_bar_1();
    add_a_quarter_by_hand(&mut s, synth, G4, AT_4_1);

    let copied = s.copy_bars(BarsCopy { on_top: true, ..bar_1_to(3, 3) }).unwrap();

    assert_eq!(copied.replaced, 0);
    s.accept(copied.id).unwrap();
    assert_eq!(summary(s.project()).len(), 5, "bar 1's two notes, the G4 and the two copied");
}

#[test]
fn beat_0_is_the_bar_line_and_names_the_bars() {
    let (mut s, _) = eight_bars_with_c4_and_e4_in_bar_1();

    let copied = s.copy_bars(bar_1_to(3, 0)).unwrap();

    assert_eq!(copied.to, "bar 3");
    assert_eq!(s.proposal().unwrap().picked_ignoring_locks()[0].added[0].start_tick, 2 * BAR);
}

#[test]
fn a_beat_beyond_the_meter_is_refused_in_words() {
    let (mut s, _) = eight_bars_with_c4_and_e4_in_bar_1();

    let refused = s.copy_bars(bar_1_to(3, 5)).unwrap_err();

    assert_eq!(refused, CopyError::BeatPastTheMeter { beat: 5, time_signature: TimeSignature::new(4, 4) });
    assert_eq!(
        refused.to_string(),
        "nothing was copied: a bar of 4/4 has 4 beats, each a quarter note, so to_beat is 1 to 4, or 0 for the bar line \
         (got beat 5)."
    );
    assert!(s.proposal().is_none());
}

#[test]
fn a_copy_from_a_beat_that_would_run_past_the_end_of_the_project_is_refused_by_position() {
    let (mut s, _) = eight_bars_with_c4_and_e4_in_bar_1();

    let refused = s.copy_bars(bar_1_to(8, 2)).unwrap_err();

    assert_eq!(refused, CopyError::BeyondProject { to: "the stretch from 8.2.000 up to 9.2.000".to_string(), length_bars: 8 });
}

#[test]
fn a_copy_joining_a_proposal_off_the_bar_lines_keeps_what_it_proposes_before_the_stretch() {
    let (mut s, _) = eight_bars_with_c4_and_e4_in_bar_1();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 G4 1/4 v100\n3.3.000 G4 1/4 v100")).unwrap().id;

    let copied = s.copy_bars(BarsCopy { into: Some(id), ..bar_1_to(3, 3) }).unwrap();

    assert_eq!(copied.id, id);
    s.accept(id).unwrap();
    let after_bar_1: Vec<(u8, u64)> = summary(s.project()).into_iter().skip(2).map(|(pitch, start, _, _)| (pitch, start)).collect();
    assert_eq!(after_bar_1, [(G4, 2 * BAR), (C4, AT_3_3), (E4, AT_4_2)], "the proposed G4 on 3.1.000 stays, the one on 3.3.000 gives way");
}

#[test]
fn in_6_8_beats_are_eighths_and_a_bar_has_six() {
    const EIGHTH: u64 = QUARTER / 2;
    const BAR_OF_6_8: u64 = 6 * EIGHTH;
    let mut project = Project::new(120.0, TimeSignature::new(6, 8));
    project.apply(Command::SetLength { bars: 4 }).unwrap();
    let synth = project.add_track("Synth");
    let mut s = Session::new(project);
    add_a_quarter_by_hand(&mut s, synth, C4, 0);

    let copied = s.copy_bars(bar_1_to(2, 6)).unwrap();
    let refused = s.copy_bars(bar_1_to(2, 7)).unwrap_err().to_string();

    assert_eq!(copied.to, "the stretch from 2.6.000 up to 3.6.000");
    assert_eq!(s.proposal().unwrap().picked_ignoring_locks()[0].added[0].start_tick, BAR_OF_6_8 + 5 * EIGHTH);
    assert!(refused.starts_with("nothing was copied: a bar of 6/8 has 6 beats, each an eighth note, so to_beat is 1 to 6"), "{refused}");
}

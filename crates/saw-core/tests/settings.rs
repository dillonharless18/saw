mod common;

use common::{BAR, C4, EIGHTH, project_with};
use saw_core::{Command, CycleAsked, Note, NotesWrite, Project, ProjectSettings, Session, SettingsError, TimeSignature};

const QUARTER: u64 = 960;

fn four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3() -> Session {
    Session::new(project_with(vec![Note::new(C4, 0, QUARTER, 100)]).0)
}

fn length(bars: u32) -> ProjectSettings {
    ProjectSettings { length_bars: Some(bars), ..ProjectSettings::default() }
}

fn looping(first_bar: u32, last_bar: u32) -> ProjectSettings {
    ProjectSettings { cycle: Some(CycleAsked::bars(first_bar, last_bar)), ..ProjectSettings::default() }
}

fn beat_or_bar_line(beat: u32) -> Option<u32> {
    (beat != 0).then_some(beat)
}

fn cycling_beats(start_bar: u32, start_beat: u32, end_bar: u32, end_beat: u32) -> ProjectSettings {
    let cycle = CycleAsked {
        start_beat: beat_or_bar_line(start_beat),
        end_beat: beat_or_bar_line(end_beat),
        ..CycleAsked::bars(start_bar, end_bar)
    };
    ProjectSettings { cycle: Some(cycle), ..ProjectSettings::default() }
}

fn six_eight_bars(length_bars: u32) -> Session {
    let mut s = Session::new(Project::new(120.0, TimeSignature::new(6, 8)));
    s.set_project(length(length_bars)).unwrap();
    s
}

fn tempo(bpm: f64) -> ProjectSettings {
    ProjectSettings { tempo_bpm: Some(bpm), ..ProjectSettings::default() }
}

#[test]
fn each_setting_is_applied_and_described_as_before_and_after() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();

    assert_eq!(s.set_project(tempo(132.0)).unwrap().changes, ["Tempo 120 → 132 bpm"]);
    assert_eq!(s.project().tempo_bpm(), 132.0);

    assert_eq!(s.set_project(looping(3, 4)).unwrap().changes, ["Cycle bars 1 to 4 → bars 3 to 4"]);
    assert_eq!(s.project().loop_range(), (2 * BAR, 4 * BAR));

    assert_eq!(s.set_project(length(8)).unwrap().changes, ["Length 4 → 8 bars"]);
    assert_eq!(s.project().length_bars(), 8);
    assert_eq!(s.project().loop_range(), (2 * BAR, 4 * BAR), "a loop that was not the whole project stays where it is");
}

#[test]
fn a_cycle_that_follows_a_change_of_length_is_reported_too() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let change = s.set_project(length(1)).unwrap();
    assert_eq!(change.changes, ["Length 4 bars → 1 bar", "Cycle bars 1 to 4 → bar 1"]);
}

#[test]
fn several_settings_in_one_call_are_one_undo_step() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let settings = ProjectSettings { length_bars: Some(8), cycle: Some(CycleAsked::bars(7, 8)), tempo_bpm: Some(90.0), key: None };

    let change = s.set_project(settings).unwrap();

    assert_eq!(change.changes, ["Length 4 → 8 bars", "Cycle bars 1 to 4 → bars 7 to 8", "Tempo 120 → 90 bpm"]);
    s.undo().unwrap();
    let p = s.project();
    assert_eq!((p.length_bars(), p.loop_range(), p.tempo_bpm()), (4, (0, 4 * BAR), 120.0));
    assert_eq!(s.undo().unwrap(), None, "it was a single step");
}

#[test]
fn a_bad_value_changes_nothing_at_all_and_says_what_is_allowed() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let cases = [
        (
            ProjectSettings { length_bars: Some(8), tempo_bpm: Some(900.0), ..ProjectSettings::default() },
            "nothing was changed: the tempo must be 20 to 300 bpm",
        ),
        (length(0), "nothing was changed: a project must be 1 to 999 bars long (got 0)"),
        (
            looping(3, 6),
            "nothing was changed: the cycle must run from one bar to the same or a later bar, within bars 1 to 4 \
             (got 3 to 6). Make the project longer in the same call if the cycle should reach further.",
        ),
        (looping(3, 2), "nothing was changed: the cycle must run from one bar to the same or a later bar, within bars 1 to 4 (got 3 to 2). Make the project longer in the same call if the cycle should reach further."),
        (looping(0, 2), "nothing was changed: the cycle must run from one bar to the same or a later bar, within bars 1 to 4 (got 0 to 2). Make the project longer in the same call if the cycle should reach further."),
        (
            ProjectSettings::default(),
            "nothing was changed: give at least one of the length, the cycle, the tempo and the key",
        ),
    ];
    for (settings, message) in cases {
        let error = s.set_project(settings).unwrap_err();
        assert_eq!(error.to_string(), message);
        let p = s.project();
        assert_eq!((p.length_bars(), p.loop_range(), p.tempo_bpm()), (4, (0, 4 * BAR), 120.0));
    }
    assert_eq!(s.undo().unwrap(), None, "no step was recorded");
}

#[test]
fn settings_the_project_already_has_are_not_a_change() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let same = ProjectSettings { length_bars: Some(4), cycle: Some(CycleAsked::bars(1, 4)), tempo_bpm: Some(120.0), key: None };
    assert_eq!(s.set_project(same).unwrap_err(), SettingsError::AlreadySo);
    assert_eq!(
        SettingsError::AlreadySo.to_string(),
        "nothing was changed: the project already has those settings"
    );
    assert_eq!(s.undo().unwrap(), None);
}

#[test]
fn a_cycle_off_the_bar_lines_is_described_by_its_positions() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    s.edit(vec![Command::SetLoop { start_tick: QUARTER, end_tick: BAR }]).unwrap();
    let change = s.set_project(looping(2, 2)).unwrap();
    assert_eq!(change.changes, ["Cycle 1.2.000 up to 2.1.000 → bar 2"]);
}

#[test]
fn a_change_can_be_undone_by_name_while_it_is_the_latest_step() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let change = s.set_project(tempo(90.0)).unwrap();
    assert_eq!(s.done_step_ids(), [change.step]);

    assert!(s.undo_step(change.step).unwrap());

    assert_eq!(s.project().tempo_bpm(), 120.0);
    assert_eq!(
        (s.done_step_ids(), s.redo_step_id()),
        (vec![], Some(change.step)),
        "the undone step is the one a redo brings back, under the same name"
    );
    s.redo().unwrap();
    assert_eq!(s.done_step_ids(), [change.step]);
}

#[test]
fn undoing_by_name_does_nothing_once_another_step_has_been_made() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let change = s.set_project(tempo(90.0)).unwrap();
    s.edit(vec![Command::SetLength { bars: 6 }]).unwrap();

    assert!(!s.undo_step(change.step).unwrap());

    assert_eq!((s.project().tempo_bpm(), s.project().length_bars()), (90.0, 6));
    s.undo().unwrap();
    s.undo().unwrap();
    assert!(!s.undo_step(change.step).unwrap(), "nor once the step has already been undone");
}

#[test]
fn every_step_has_its_own_name() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let first = s.set_project(tempo(90.0)).unwrap().step;
    let second = s.set_project(tempo(100.0)).unwrap().step;
    assert_ne!(first, second);
    s.edit(vec![Command::SetLength { bars: 6 }]).unwrap();
    let steps_in_effect_oldest_first = s.done_step_ids();
    assert_eq!(steps_in_effect_oldest_first[..2], [first, second]);
    assert!(![first, second].contains(&steps_in_effect_oldest_first[2]));
}

const BAR_3: &str = "3.1.000 C4 1/4 v100\n3.2.000 E4 1/4 v100";

#[test]
fn a_change_of_loop_or_tempo_keeps_an_open_proposal() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap().id;
    let settings = ProjectSettings { cycle: Some(CycleAsked::bars(3, 3)), tempo_bpm: Some(90.0), ..ProjectSettings::default() };

    let change = s.set_project(settings).unwrap();

    assert_eq!(change.proposal_set_aside, None);
    assert_eq!(s.proposal().map(|p| p.id), Some(id));
}

#[test]
fn a_change_of_length_keeps_an_open_proposal_that_still_fits() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap().id;

    assert_eq!(s.set_project(length(8)).unwrap().proposal_set_aside, None, "longer");
    assert_eq!(s.set_project(length(3)).unwrap().proposal_set_aside, None, "shorter but still covering bar 3");

    assert_eq!(s.proposal().map(|p| p.id), Some(id));
    assert!(s.accept(id).unwrap().is_some(), "and it can still be accepted");
}

#[test]
fn a_change_of_length_sets_aside_an_open_proposal_that_reaches_past_the_new_end_and_names_it() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap().id;

    let change = s.set_project(length(2)).unwrap();

    assert_eq!(change.proposal_set_aside, Some(id));
    assert!(s.proposal().is_none());
}

#[test]
fn a_refused_change_leaves_an_open_proposal_alone() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap().id;
    s.set_project(length(0)).unwrap_err();
    assert_eq!(s.proposal().map(|p| p.id), Some(id));
}

#[test]
fn undoing_and_redoing_a_change_of_length_keeps_a_proposal_that_still_fits() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap().id;
    let change = s.set_project(length(8)).unwrap();

    assert!(s.undo_step(change.step).unwrap());
    assert_eq!(s.proposal().map(|p| p.id), Some(id));
    s.redo().unwrap();
    assert_eq!(s.proposal().map(|p| p.id), Some(id));
}

#[test]
fn undoing_a_change_of_length_discards_a_proposal_written_in_the_bars_that_go() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let change = s.set_project(length(8)).unwrap();
    let track = s.project().tracks()[0].id;
    let (start_tick, end_tick) = (6 * BAR, 6 * BAR + QUARTER);
    s.edit(vec![
        Command::FillGaps { track, start_tick, end_tick },
        Command::AddNote { track, pitch: C4, start_tick, duration_ticks: QUARTER, velocity: 100 },
    ])
    .unwrap();
    s.undo().unwrap();
    s.write_notes(NotesWrite::new("Synth", 7, 7, "7.1.000 C4 1/4 v100")).unwrap();

    assert!(s.undo_step(change.step).unwrap());

    assert!(s.proposal().is_none());
}

#[test]
fn a_change_of_length_by_hand_treats_an_open_proposal_the_same_way() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap().id;
    s.edit(vec![Command::SetLength { bars: 6 }]).unwrap();
    assert_eq!(s.proposal().map(|p| p.id), Some(id), "it still fits");
    s.edit(vec![Command::SetLength { bars: 2 }]).unwrap();
    assert!(s.proposal().is_none(), "bar 3 is gone");
}

#[test]
fn the_length_the_project_has_is_already_so_and_a_last_clip_short_of_the_end_stays_short() {
    let (mut project, _) = project_with(Vec::new());
    let one_bar_clip = project.add_clip(saw_core::Clip::midi(BAR, Vec::new()));
    let bass_shorter_than_the_project = project.add_track("Bass");
    project.place_clip(bass_shorter_than_the_project, one_bar_clip, 0);
    let mut s = Session::new(project);
    let the_length_it_already_has = length(4);

    let refused = s.set_project(the_length_it_already_has).unwrap_err();

    assert_eq!(refused, SettingsError::AlreadySo);
    assert_eq!(s.project().clip(one_bar_clip).map(|clip| clip.length_ticks), Some(BAR));
}

#[test]
fn a_length_out_of_range_is_refused_as_a_length_even_beside_a_loop() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let refused = s.set_project(ProjectSettings { length_bars: Some(0), cycle: Some(CycleAsked::bars(1, 2)), ..ProjectSettings::default() }).unwrap_err();
    assert_eq!(refused.to_string(), "nothing was changed: a project must be 1 to 999 bars long (got 0)");
}

#[test]
fn a_bad_loop_is_said_before_a_bad_tempo() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let refused = s.set_project(ProjectSettings { tempo_bpm: Some(900.0), ..looping(3, 6) }).unwrap_err();
    assert_eq!(refused, SettingsError::BadLoopBars { first: 3, last: 6, length_bars: 4 });
}

#[test]
fn a_value_the_project_refuses_is_said_before_settings_it_already_has() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let refused = s.set_project(ProjectSettings { tempo_bpm: Some(900.0), ..length(4) }).unwrap_err();
    assert_eq!(refused.to_string(), "nothing was changed: the tempo must be 20 to 300 bpm");
}

#[test]
fn a_loop_is_judged_against_the_length_set_in_the_same_call() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let lengthened = ProjectSettings { length_bars: Some(8), ..looping(7, 8) };

    s.set_project(lengthened).unwrap();

    assert_eq!(s.project().loop_range(), (6 * BAR, 8 * BAR));
}

#[test]
fn a_cycle_of_the_last_two_beats_of_a_bar_runs_from_its_third_beat_to_the_next_bar_line() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();

    let change = s.set_project(cycling_beats(4, 3, 4, 4)).unwrap();

    assert_eq!(s.project().loop_range(), (3 * BAR + 2 * QUARTER, 4 * BAR));
    assert_eq!(change.changes, ["Cycle bars 1 to 4 → 4.3.000 up to 5.1.000"]);
}

#[test]
fn a_cycle_in_beats_is_one_step_to_undo() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    s.set_project(cycling_beats(2, 3, 3, 1)).unwrap();
    assert_eq!(s.project().loop_range(), (BAR + 2 * QUARTER, 2 * BAR + QUARTER));

    s.undo().unwrap();

    assert_eq!(s.project().loop_range(), (0, 4 * BAR));
    assert_eq!(s.undo().unwrap(), None, "it was a single step");
}

#[test]
fn a_beat_of_0_is_the_bar_line_at_the_start_and_the_whole_bar_at_the_end() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    s.set_project(cycling_beats(2, 0, 3, 2)).unwrap();
    assert_eq!(s.project().loop_range(), (BAR, 2 * BAR + 2 * QUARTER));
    s.set_project(cycling_beats(2, 4, 3, 0)).unwrap();
    assert_eq!(s.project().loop_range(), (BAR + 3 * QUARTER, 3 * BAR));
}

#[test]
fn a_cycle_off_the_bar_lines_is_described_by_its_positions_on_the_card_both_ways() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    assert_eq!(s.set_project(cycling_beats(2, 2, 2, 3)).unwrap().changes, ["Cycle bars 1 to 4 → 2.2.000 up to 2.4.000"]);
    assert_eq!(s.set_project(cycling_beats(1, 3, 4, 2)).unwrap().changes, ["Cycle 2.2.000 up to 2.4.000 → 1.3.000 up to 4.3.000"]);
    assert_eq!(s.set_project(cycling_beats(1, 1, 2, 4)).unwrap().changes, ["Cycle 1.3.000 up to 4.3.000 → bars 1 to 2"]);
}

#[test]
fn beats_are_counted_as_the_meter_counts_them() {
    let mut s = six_eight_bars(8);
    let bar = TimeSignature::new(6, 8).ticks_per_bar();

    s.set_project(cycling_beats(2, 6, 3, 1)).unwrap();

    assert_eq!(s.project().loop_range(), (bar + 5 * EIGHTH, 2 * bar + EIGHTH));
}

#[test]
fn a_cycle_in_beats_of_another_meter_reads_by_its_positions_on_the_card() {
    let mut s = six_eight_bars(8);
    let change = s.set_project(cycling_beats(2, 4, 2, 6)).unwrap();
    assert_eq!(change.changes, ["Cycle bars 1 to 8 → 2.4.000 up to 3.1.000"]);
}

#[test]
fn a_beat_past_the_meter_is_refused_in_words() {
    let mut s = six_eight_bars(8);
    for asked in [cycling_beats(1, 7, 2, 0), cycling_beats(1, 0, 2, 7)] {
        let refused = s.set_project(asked).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "nothing was changed: a bar of 6/8 has 6 beats, each an eighth note, so a cycle beat is 1 to 6, \
             or 0 for the bar line at the start or the whole bar at the end (got beat 7)."
        );
    }
    assert!(s.undo().unwrap().is_some(), "only the length was ever a step");
    assert_eq!(s.undo().unwrap(), None);
}

#[test]
fn a_cycle_in_beats_past_the_projects_end_is_refused_as_any_cycle_is() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let refused = s.set_project(cycling_beats(4, 3, 5, 1)).unwrap_err();
    assert_eq!(refused, SettingsError::BadLoopBars { first: 4, last: 5, length_bars: 4 });
    assert_eq!(s.project().loop_range(), (0, 4 * BAR));
}

#[test]
fn a_cycle_in_beats_is_judged_against_the_length_set_in_the_same_call() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    s.set_project(ProjectSettings { length_bars: Some(8), ..cycling_beats(7, 2, 8, 3) }).unwrap();
    assert_eq!(s.project().loop_range(), (6 * BAR + QUARTER, 7 * BAR + 3 * QUARTER));
}

#[test]
fn a_start_after_the_end_within_one_bar_is_refused_in_words() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    let refused = s.set_project(cycling_beats(4, 4, 4, 3)).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "nothing was changed: the cycle must start before it ends, but in bar 4 it would start on beat 4 and end \
         after beat 3. Give an end beat the same as the start beat or later."
    );
    assert_eq!(s.project().loop_range(), (0, 4 * BAR));
}

#[test]
fn a_cycles_bars_are_judged_before_its_beats_its_start_beat_before_its_end_and_its_beats_before_their_order() {
    let mut s = six_eight_bars(8);
    let past_the_end_on_beats_past_the_meter = s.set_project(cycling_beats(8, 8, 9, 7)).unwrap_err();
    assert_eq!(past_the_end_on_beats_past_the_meter, SettingsError::BadLoopBars { first: 8, last: 9, length_bars: 8 });
    let both_beats_past_the_meter = s.set_project(cycling_beats(1, 8, 2, 7)).unwrap_err();
    assert!(matches!(both_beats_past_the_meter, SettingsError::BeatPastTheMeter { beat: 8, .. }), "{both_beats_past_the_meter:?}");
    let a_start_past_the_meter_after_the_end = s.set_project(cycling_beats(1, 7, 1, 2)).unwrap_err();
    assert!(matches!(a_start_past_the_meter_after_the_end, SettingsError::BeatPastTheMeter { beat: 7, .. }), "{a_start_past_the_meter_after_the_end:?}");
}

#[test]
fn a_cycle_of_one_beat_starts_and_ends_on_the_same_beat() {
    let mut s = four_bars_at_120_bpm_looping_whole_with_c4_in_bar_3();
    s.set_project(cycling_beats(3, 2, 3, 2)).unwrap();
    assert_eq!(s.project().loop_range(), (2 * BAR + QUARTER, 2 * BAR + 2 * QUARTER));
}

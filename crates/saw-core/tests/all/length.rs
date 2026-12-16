use crate::common;

use common::{BAR, C4, E4, G4, QUARTER, OneClip, one_clip_project, placed, project_with, refs, refs_of, summary};
use saw_core::{Clip, ClipId, Command, CommandError, History, Lyric, MAX_BARS, Note, NoteRef, NotesWrite, Project, ProjectSettings, Session, TimeSignature, TrackId, WriteError};

fn set_length(bars: u32) -> Command {
    Command::SetLength { bars }
}

fn add_g4_quarter(track: TrackId, start_tick: u64) -> Command {
    Command::AddNote { track, pitch: G4, start_tick, duration_ticks: QUARTER, velocity: 100, lyric: Lyric::NONE }
}

fn two_notes_in_bars_3_and_4() -> Project {
    project_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(E4, BAR, QUARTER, 100)]).0
}

#[test]
fn a_new_project_is_four_bars_of_its_own_meter_long() {
    let p = Project::new(120.0, TimeSignature::new(4, 4));
    assert_eq!(p.length_bars(), 4);
    assert_eq!(p.length_ticks(), 4 * BAR);
    assert_eq!(Project::new(120.0, TimeSignature::new(6, 8)).length_ticks(), 4 * 2_880);
}

fn clips_of(p: &Project) -> Vec<(ClipId, u64, u64)> {
    p.tracks().iter().flat_map(|t| placed(p, t.id)).collect()
}

fn a_clip_over_the_whole_of_an_8_bar_project() -> (Project, TrackId, ClipId) {
    let OneClip { project: mut p, track, clip } = one_clip_project(Clip::midi(8 * BAR, vec![Note::new(C4, 0, QUARTER, 100)]), 0);
    p.apply(set_length(8)).unwrap();
    (p, track, clip)
}

#[test]
fn lengthening_from_8_to_12_bars_changes_no_clip() {
    let (mut p, track, clip) = a_clip_over_the_whole_of_an_8_bar_project();
    let mut history = History::new();
    let before = clips_of(&p);
    assert_eq!(before, [(clip, 0, 8 * BAR)]);

    history.apply(&mut p, vec![set_length(12)]).unwrap();

    assert_eq!(p.length_bars(), 12);
    assert_eq!(clips_of(&p), before);
    let in_bar_10 = add_g4_quarter(track, 9 * BAR);
    assert!(matches!(p.clone().apply(in_bar_10), Err(CommandError::NoClipAt { .. })));
    history.undo(&mut p).unwrap();
    assert_eq!((p.length_bars(), clips_of(&p)), (8, before));
}

#[test]
fn a_restore_extent_with_clip_lengths_as_a_lengthening_once_recorded_undoes_and_redoes_them_exactly() {
    let (mut p, _, clip) = a_clip_over_the_whole_of_an_8_bar_project();
    let mut history = History::new();
    let a_lengthening_to_12_bars_as_it_was_recorded_before =
        Command::RestoreExtent { bars: 12, loop_range: (0, 12 * BAR), clip_lengths: vec![(clip, 12 * BAR)] };

    history.apply(&mut p, vec![a_lengthening_to_12_bars_as_it_was_recorded_before]).unwrap();
    assert_eq!(clips_of(&p), [(clip, 0, 12 * BAR)]);

    history.undo(&mut p).unwrap();
    assert_eq!((p.length_bars(), p.loop_range(), clips_of(&p)), (8, (0, 8 * BAR), vec![(clip, 0, 8 * BAR)]));

    history.redo(&mut p).unwrap();
    assert_eq!((p.length_bars(), clips_of(&p)), (12, vec![(clip, 0, 12 * BAR)]));
}

#[test]
fn shortening_hides_notes_beyond_the_end_and_lengthening_brings_the_same_ones_back() {
    let mut p = two_notes_in_bars_3_and_4();
    let before = refs(&p);

    p.apply(set_length(3)).unwrap();
    assert_eq!(summary(&p), [(C4, 2 * BAR, QUARTER, 100)]);

    p.apply(set_length(4)).unwrap();
    assert_eq!(summary(&p), [(C4, 2 * BAR, QUARTER, 100), (E4, 3 * BAR, QUARTER, 100)]);
    assert_eq!(refs(&p), before);
}

#[test]
fn a_note_that_starts_inside_and_rings_past_the_end_stays() {
    let (mut p, _) = project_with(vec![Note::new(C4, BAR - QUARTER, 2 * BAR, 100)]);
    p.apply(set_length(3)).unwrap();
    assert_eq!(summary(&p), [(C4, 3 * BAR - QUARTER, 2 * BAR, 100)]);
}

#[test]
fn only_the_notes_that_start_inside_their_clip_are_heard() {
    let last_tick_inside = Note::new(C4, BAR - 1, QUARTER, 100);
    let at_the_clips_end = Note::new(E4, BAR, QUARTER, 100);
    let past_the_clips_end = Note::new(G4, 2 * BAR, QUARTER, 100);
    let one_bar_long_at_bar_2 = Clip::midi(BAR, vec![last_tick_inside, at_the_clips_end, past_the_clips_end]);
    let OneClip { project: p, clip, .. } = one_clip_project(one_bar_long_at_bar_2, BAR);

    let heard_with_its_whole_length_though_it_rings_past_the_clips_end = [(C4, 2 * BAR - 1, QUARTER, 100)];
    assert_eq!(summary(&p), heard_with_its_whole_length_though_it_rings_past_the_clips_end);
    let all_three_kept_the_others_hidden_not_gone = 3;
    assert_eq!(p.clip(clip).unwrap().notes().len(), all_three_kept_the_others_hidden_not_gone);
}

struct OneNoteInBar3 {
    project: Project,
    track: TrackId,
    note: NoteRef,
}

fn one_note_in_bar_3_of_a_project_cut_to_3_bars() -> OneNoteInBar3 {
    let (mut project, track) = project_with(vec![Note::new(C4, 0, QUARTER, 100)]);
    project.apply(set_length(3)).unwrap();
    let note = refs(&project)[0];
    OneNoteInBar3 { project, track, note }
}

#[test]
fn notes_cannot_be_added_or_moved_to_beyond_the_end() {
    let OneNoteInBar3 { project: mut p, track, note } = one_note_in_bar_3_of_a_project_cut_to_3_bars();

    let bar_4_inside_the_clip_but_past_the_project = 3 * BAR;
    let add = add_g4_quarter(track, bar_4_inside_the_clip_but_past_the_project);
    assert_eq!(p.apply(add), Err(CommandError::OutOfRange(None)));
    let push_out = Command::MoveNotes { notes: vec![note], delta_ticks: BAR as i64, delta_pitch: 0 };
    assert_eq!(p.apply(push_out), Err(CommandError::OutOfRange(Some(note))));
    assert_eq!(summary(&p), [(C4, 2 * BAR, QUARTER, 100)]);
}

#[test]
fn a_note_may_be_moved_up_to_the_projects_last_tick() {
    let OneNoteInBar3 { project: mut p, note, .. } = one_note_in_bar_3_of_a_project_cut_to_3_bars();

    let to_the_edge = Command::MoveNotes { notes: vec![note], delta_ticks: BAR as i64 - 1, delta_pitch: 0 };
    p.apply(to_the_edge).unwrap();
}

#[test]
fn a_note_hidden_beyond_the_end_of_the_project_can_still_be_moved_and_stays_hidden() {
    let mut p = two_notes_in_bars_3_and_4();
    let [_, hidden] = refs_of(&p);
    p.apply(set_length(3)).unwrap();

    let further = Command::MoveNotes { notes: vec![hidden], delta_ticks: QUARTER as i64, delta_pitch: 0 };
    p.apply(further).unwrap();
    assert_eq!(summary(&p), [(C4, 2 * BAR, QUARTER, 100)]);

    p.apply(set_length(4)).unwrap();
    assert_eq!(summary(&p), [(C4, 2 * BAR, QUARTER, 100), (E4, 3 * BAR + QUARTER, QUARTER, 100)]);
}

#[test]
fn a_loop_over_the_whole_project_follows_its_length() {
    let mut p = two_notes_in_bars_3_and_4();
    assert_eq!(p.loop_range(), (0, 4 * BAR));

    p.apply(set_length(8)).unwrap();
    assert_eq!(p.loop_range(), (0, 8 * BAR));

    p.apply(set_length(2)).unwrap();
    assert_eq!(p.loop_range(), (0, 2 * BAR));
}

fn loop_over_bars(p: &mut Project, first: u64, last: u64) {
    p.set_loop((first - 1) * BAR, last * BAR);
}

fn loop_over_bars_2_to_3_of_a_project_grown_to_8_bars() -> Project {
    let mut p = two_notes_in_bars_3_and_4();
    loop_over_bars(&mut p, 2, 3);
    p.apply(set_length(8)).unwrap();
    p
}

#[test]
fn a_loop_over_part_of_the_project_stays_put_when_it_grows() {
    let p = loop_over_bars_2_to_3_of_a_project_grown_to_8_bars();
    assert_eq!(p.loop_range(), (BAR, 3 * BAR));
}

#[test]
fn a_new_end_inside_a_partial_loop_pulls_the_loops_end_back_to_it() {
    let mut p = loop_over_bars_2_to_3_of_a_project_grown_to_8_bars();

    p.apply(set_length(2)).unwrap();
    assert_eq!(p.loop_range(), (BAR, 2 * BAR));
}

#[test]
fn a_new_end_before_a_partial_loop_makes_the_loop_the_whole_project() {
    let mut p = loop_over_bars_2_to_3_of_a_project_grown_to_8_bars();
    p.apply(set_length(2)).unwrap();

    p.apply(set_length(1)).unwrap();
    assert_eq!(p.loop_range(), (0, BAR));
}

#[test]
fn a_length_that_makes_no_sense_is_refused_and_changes_nothing() {
    let mut p = two_notes_in_bars_3_and_4();
    for bars in [0, 1_000, u32::MAX] {
        assert_eq!(p.apply(set_length(bars)), Err(CommandError::BadLength { bars }));
    }
    assert_eq!(p.length_bars(), 4);
    assert_eq!(p.loop_range(), (0, 4 * BAR));
}

#[test]
fn the_refusal_of_a_bad_length_names_1_to_999() {
    let message = CommandError::BadLength { bars: 0 }.to_string();
    assert!(message.contains("1 to 999"), "{message}");
}

#[test]
fn lengths_of_1_and_999_bars_are_accepted() {
    let mut p = two_notes_in_bars_3_and_4();
    p.apply(set_length(1)).unwrap();
    p.apply(set_length(999)).unwrap();
}

#[test]
fn a_change_of_length_is_one_undo_step_that_restores_the_loop_and_the_notes() {
    let mut p = two_notes_in_bars_3_and_4();
    loop_over_bars(&mut p, 3, 4);
    let mut history = History::new();

    history.apply(&mut p, vec![set_length(3)]).unwrap();
    assert_eq!((p.length_bars(), p.loop_range()), (3, (2 * BAR, 3 * BAR)));
    assert_eq!(summary(&p).len(), 1);

    history.undo(&mut p).unwrap();
    assert_eq!((p.length_bars(), p.loop_range()), (4, (2 * BAR, 4 * BAR)));
    assert_eq!(summary(&p).len(), 2);
    assert_eq!(history.undo(&mut p).unwrap(), None);

    history.redo(&mut p).unwrap();
    assert_eq!((p.length_bars(), p.loop_range()), (3, (2 * BAR, 3 * BAR)));
    assert_eq!(summary(&p).len(), 1);
}

#[test]
fn setting_the_length_it_already_has_records_nothing() {
    let mut p = two_notes_in_bars_3_and_4();
    let mut history = History::new();
    history.apply(&mut p, vec![set_length(4)]).unwrap();
    assert_eq!(history.undo(&mut p).unwrap(), None);
}

#[test]
fn claude_is_told_the_length_and_shown_only_what_is_inside_it() {
    let mut p = two_notes_in_bars_3_and_4();
    p.apply(set_length(3)).unwrap();

    let text = p.read_region(1, 9).unwrap();

    assert!(text.contains("The project is 3 bars long."), "{text}");
    assert!(text.contains("3.1.000 C4") && !text.contains("4.1.000 E4"), "{text}");
    assert!(text.contains("Notes sound in bar 3."), "{text}");

    p.apply(set_length(1)).unwrap();
    let text = p.read_region(1, 1).unwrap();
    assert!(text.contains("The project is 1 bar long."), "{text}");
    assert!(text.contains("The project has no notes."), "{text}");
}

#[test]
fn claude_cannot_write_beyond_the_end_and_is_told_how_long_the_project_is() {
    let mut s = Session::new(two_notes_in_bars_3_and_4());
    s.edit(vec![set_length(3)]).unwrap();

    let beyond = s.write_notes(NotesWrite::new("Synth", 3, 4, "3.1.000 C4 1/4 v100")).unwrap_err();

    assert!(matches!(beyond, WriteError::BeyondProject { .. }));
    let message = beyond.to_string();
    assert!(message.contains("3 bars long"), "{message}");
    assert_eq!(s.proposal(), None);
    s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/4 v100")).unwrap();
}

#[test]
fn claude_lengthens_then_writes_in_a_new_bar_and_accepting_makes_one_clip_over_that_bar() {
    let mut s = Session::new(project_with(Vec::new()).0);
    let before = clips_of(s.project());
    s.set_project(ProjectSettings { length_bars: Some(8), ..ProjectSettings::default() }).unwrap();
    assert_eq!(clips_of(s.project()), before);

    let id = s.write_notes(NotesWrite::new("Synth", 7, 7, "7.1.000 C4 1/4 v100")).unwrap().id;
    s.accept(id).unwrap();

    let clips = clips_of(s.project());
    assert_eq!(clips[..1], before[..]);
    assert_eq!(clips.iter().map(|&(_, start, length)| (start, length)).collect::<Vec<_>>()[1..], [(6 * BAR, BAR)]);
    assert_eq!(summary(s.project()), [(C4, 6 * BAR, QUARTER, 100)]);
}

#[test]
fn changing_the_length_by_hand_discards_an_open_proposal_only_if_it_cuts_it_off() {
    let mut s = Session::new(two_notes_in_bars_3_and_4());
    s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 G4 1/4 v100")).unwrap();
    s.edit(vec![set_length(8)]).unwrap();
    assert!(s.proposal().is_some(), "bar 3 is still there");
    s.edit(vec![set_length(2)]).unwrap();
    assert_eq!(s.proposal(), None);
}

fn a_clip_over_bar_1_only() -> (Project, TrackId) {
    let OneClip { project: p, track, .. } = one_clip_project(Clip::midi(BAR, vec![Note::new(C4, 0, QUARTER, 100)]), 0);
    (p, track)
}

fn add_in_bar_3(track: TrackId) -> Command {
    add_g4_quarter(track, 2 * BAR)
}

#[test]
fn setting_the_same_length_after_a_lengthening_is_no_step() {
    let (mut p, track) = a_clip_over_bar_1_only();
    let mut history = History::new();

    history.apply(&mut p, vec![set_length(4)]).unwrap();
    history.apply(&mut p, vec![set_length(8)]).unwrap();

    assert!(matches!(p.apply(add_in_bar_3(track)), Err(CommandError::NoClipAt { .. })));
    history.undo(&mut p).unwrap();
    assert_eq!(history.undo(&mut p).unwrap(), None, "only the lengthening to 8 bars was a step");
}

#[test]
fn setting_the_same_length_again_records_nothing_alone_or_in_a_batch() {
    let (mut p, _) = a_clip_over_bar_1_only();
    let mut history = History::new();
    history.apply(&mut p, vec![set_length(4)]).unwrap();
    history.apply(&mut p, vec![set_length(4)]).unwrap();
    history.apply(&mut p, vec![set_length(4), set_length(4)]).unwrap();
    history.undo(&mut p).unwrap();
    assert_eq!(history.undo(&mut p).unwrap(), None);
}

#[test]
fn a_loop_set_past_the_end_is_trimmed_to_it() {
    let mut p = two_notes_in_bars_3_and_4();
    p.set_loop(BAR, 9 * BAR);
    assert_eq!(p.loop_range(), (BAR, 4 * BAR));
}

#[test]
fn a_loop_wholly_past_the_end_is_ignored() {
    let mut p = two_notes_in_bars_3_and_4();
    p.set_loop(BAR, 9 * BAR);
    p.set_loop(5 * BAR, 6 * BAR);
    assert_eq!(p.loop_range(), (BAR, 4 * BAR));
}

#[test]
fn a_new_end_that_would_leave_less_than_a_beat_of_the_loop_makes_the_loop_the_whole_project() {
    let mut p = two_notes_in_bars_3_and_4();
    let just_before_bar_3 = 2 * BAR - 1;
    p.apply(Command::SetLoop { start_tick: just_before_bar_3, end_tick: 3 * BAR }).unwrap();

    p.apply(set_length(2)).unwrap();

    assert_eq!(p.loop_range(), (0, 2 * BAR));
}

fn restore_extent(bars: u32, loop_range: (u64, u64), clip_lengths: Vec<(ClipId, u64)>) -> Command {
    Command::RestoreExtent { bars, loop_range, clip_lengths }
}

fn refused_leaving_it_as_it_was(p: &Project, command: Command) -> CommandError {
    let mut tried = p.clone();
    let refusal = tried.apply(command).expect_err("a restore that does not hold is refused");
    assert_eq!(&tried, p, "a refused restore changes nothing");
    refusal
}

#[test]
fn a_restored_extent_of_no_bars_or_past_the_most_bars_is_refused_as_a_length_would_be() {
    let (p, _, _) = a_clip_over_the_whole_of_an_8_bar_project();

    for bars in [0, MAX_BARS + 1] {
        assert_eq!(refused_leaving_it_as_it_was(&p, restore_extent(bars, (0, BAR), Vec::new())), CommandError::BadLength { bars });
    }
}

#[test]
fn a_restored_cycle_outside_the_restored_length_is_refused_as_a_cycle_would_be() {
    let (p, _, _) = a_clip_over_the_whole_of_an_8_bar_project();

    for (start_tick, end_tick) in [(0, 5 * BAR), (2 * BAR, 2 * BAR), (3 * BAR, BAR)] {
        assert_eq!(
            refused_leaving_it_as_it_was(&p, restore_extent(4, (start_tick, end_tick), Vec::new())),
            CommandError::BadLoop { start_tick, end_tick, length_ticks: 4 * BAR }
        );
    }
}

#[test]
fn a_restored_cycle_shorter_than_a_beat_is_refused_as_a_cycle_would_be() {
    let (p, _, _) = a_clip_over_the_whole_of_an_8_bar_project();

    assert_eq!(
        refused_leaving_it_as_it_was(&p, restore_extent(8, (0, QUARTER - 1), Vec::new())),
        CommandError::CycleShorterThanABeat { start_tick: 0, end_tick: QUARTER - 1, ticks_per_beat: QUARTER }
    );
}

#[test]
fn a_restored_length_for_a_clip_that_is_not_there_is_refused() {
    let (p, _, _) = a_clip_over_the_whole_of_an_8_bar_project();
    let gone = ClipId(9_999);

    assert_eq!(refused_leaving_it_as_it_was(&p, restore_extent(8, (0, 8 * BAR), vec![(gone, BAR)])), CommandError::UnknownClip(gone));
}

#[test]
fn a_restored_clip_length_of_nothing_or_past_what_a_project_can_hold_is_refused() {
    let (p, _, clip) = a_clip_over_the_whole_of_an_8_bar_project();
    let name = p.clip(clip).unwrap().name().to_string();

    assert_eq!(
        refused_leaving_it_as_it_was(&p, restore_extent(8, (0, 8 * BAR), vec![(clip, 0)])),
        CommandError::NoClipLength { clip: name.clone() }
    );
    assert_eq!(
        refused_leaving_it_as_it_was(&p, restore_extent(8, (0, 8 * BAR), vec![(clip, u64::MAX)])),
        CommandError::BeyondReach { clip: name }
    );
}

#[test]
fn a_restored_clip_length_that_runs_into_the_next_clip_on_its_track_is_refused() {
    let (mut p, track, clip) = a_clip_over_the_whole_of_an_8_bar_project();
    p.apply(set_length(12)).unwrap();
    p.apply(Command::CreateClip { track, start_tick: 8 * BAR, end_tick: 12 * BAR, name: String::new() }).unwrap();
    let track_name = p.tracks()[0].name.clone();

    assert_eq!(
        refused_leaving_it_as_it_was(&p, restore_extent(12, (0, 12 * BAR), vec![(clip, 8 * BAR + 1)])),
        CommandError::ClipsWouldOverlap { track: track_name }
    );
}

#[test]
fn a_restored_clip_length_shorter_than_its_notes_is_kept() {
    let (mut p, _, clip) = a_clip_over_the_whole_of_an_8_bar_project();

    p.apply(restore_extent(8, (0, 8 * BAR), vec![(clip, QUARTER / 2)])).unwrap();

    assert_eq!(clips_of(&p), [(clip, 0, QUARTER / 2)]);
}

#[test]
fn a_corrupt_restore_in_a_step_is_refused_with_the_project_and_the_history_as_they_were() {
    let (mut p, _, _) = a_clip_over_the_whole_of_an_8_bar_project();
    let mut history = History::new();
    history.apply(&mut p, vec![set_length(12)]).unwrap();
    let (before, undo_before) = (p.clone(), history.undo_step_id());

    let refused = history.apply(&mut p, vec![set_length(10), restore_extent(0, (0, BAR), Vec::new())]);

    assert_eq!(refused, Err(CommandError::BadLength { bars: 0 }));
    assert_eq!((&p, history.undo_step_id()), (&before, undo_before));
    history.undo(&mut p).unwrap();
    assert_eq!(p.length_bars(), 8);
}

#[test]
fn a_restore_in_a_step_that_leaves_a_looped_clip_shorter_than_a_beat_is_refused() {
    let OneClip { project: mut p, clip, .. } = one_clip_project(Clip::midi(BAR, vec![Note::new(C4, 0, QUARTER, 100)]), 0);
    p.apply(set_length(8)).unwrap();
    p.apply(Command::LoopClip { clip, end_tick: 4 * BAR }).unwrap();
    let before = p.clone();
    let mut history = History::new();

    let refused = history.apply(&mut p, vec![restore_extent(8, (0, 8 * BAR), vec![(clip, QUARTER - 1)])]);

    assert!(matches!(refused, Err(CommandError::LoopShorterThanABeat { .. })), "{refused:?}");
    assert_eq!(p, before);
}

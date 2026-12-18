use crate::common;

use common::timing::fastest_of_each;
use common::{a_note_not_in_the_clip_of, add_sixteenth, clip_ids_in_list_order, four_four, one_clip_project, quarter_note, OneClip, project_with, refs, refs_of, set_clip_length, summary, BAR, C4, E4, FIXTURE_CLIP_END, FIXTURE_CLIP_LENGTH, FIXTURE_CLIP_START, QUARTER, SIXTEENTH};
use saw_core::{Clip, Command, CommandError, History, Lyric, Note, NoteRef, NotesStartingInError, Project, TrackId};

const LAST_QUARTER: u64 = 3 * QUARTER;

#[test]
fn adding_a_note_puts_it_in_the_clip_under_that_tick() {
    let (mut p, track) = project_with(vec![]);

    let bar_3_beat_2 = 2 * BAR + 960;
    let added = p.apply(add_sixteenth(track, C4, bar_3_beat_2)).expect("add should succeed");

    assert_eq!(summary(&p), vec![(C4, 2 * BAR + 960, 240, 100)]);
    let on_timeline: Vec<NoteRef> = p.timeline_notes().iter().map(|n| n.id).collect();
    assert_eq!(added, on_timeline, "apply returns the new note's reference");
}

#[test]
fn adding_a_note_where_no_clip_is_placed_is_rejected() {
    let (mut p, track) = project_with(vec![]);

    let in_bar_1_before_the_clip = 0;
    for start_tick in [in_bar_1_before_the_clip, FIXTURE_CLIP_END] {
        let result = p.apply(add_sixteenth(track, C4, start_tick));
        assert!(
            matches!(result, Err(CommandError::NoClipAt { .. })),
            "add at {start_tick} should find no clip, got {result:?}"
        );
    }
    assert!(summary(&p).is_empty());
}

fn refusal_for_a_note_at(p: &mut Project, track: saw_core::TrackId, tick: u64) -> String {
    p.apply(add_sixteenth(track, C4, tick)).expect_err("a note outside every clip is refused").to_string()
}

#[test]
fn a_note_in_the_gap_between_two_clips_names_the_bars_and_the_tracks_clips() {
    let mut p = four_four();
    let track = p.add_track("Bass");
    let first = p.add_clip(Clip::midi(2 * BAR, vec![]));
    let second = p.add_clip(Clip::midi(BAR, vec![]));
    p.place_clip(track, first, 0);
    p.place_clip(track, second, 8 * BAR);
    set_clip_length(&mut p, first, BAR);

    assert_eq!(
        refusal_for_a_note_at(&mut p, track, 2 * BAR),
        "\"Bass\" has no clip at bars 2 to 8. Its clips are bars 1 and 9."
    );
}

#[test]
fn a_note_after_the_only_clip_names_the_one_bar_and_that_clip() {
    let OneClip { mut project, track, clip } = one_clip_project(Clip::midi(FIXTURE_CLIP_LENGTH, vec![]), FIXTURE_CLIP_START);
    set_clip_length(&mut project, clip, BAR);

    assert_eq!(refusal_for_a_note_at(&mut project, track, 3 * BAR), "\"Synth\" has no clip at bar 4. Its clip is bar 3.");
}

#[test]
fn a_note_after_the_last_clip_names_the_gap_up_to_the_project_end() {
    let OneClip { mut project, track, .. } = one_clip_project(Clip::midi(BAR, vec![]), 0);

    assert_eq!(refusal_for_a_note_at(&mut project, track, 2 * BAR), "\"Synth\" has no clip at bars 2 to 4. Its clip is bar 1.");
}

#[test]
fn a_note_before_the_first_clip_names_the_gap_from_the_start() {
    let OneClip { mut project, track, .. } = one_clip_project(Clip::midi(BAR, vec![]), 2 * BAR);

    assert_eq!(refusal_for_a_note_at(&mut project, track, 0), "\"Synth\" has no clip at bars 1 to 2. Its clip is bar 3.");
}

#[test]
fn a_note_beyond_the_project_end_names_the_gap_up_to_that_bar() {
    let OneClip { mut project, track, .. } = one_clip_project(Clip::midi(BAR, vec![]), 0);

    assert_eq!(refusal_for_a_note_at(&mut project, track, 4 * BAR), "\"Synth\" has no clip at bars 2 to 5. Its clip is bar 1.");
}

#[test]
fn a_note_on_a_track_with_no_clips_says_it_has_none() {
    let mut p = four_four();
    let track = p.add_track("Bass");

    assert_eq!(refusal_for_a_note_at(&mut p, track, BAR), "\"Bass\" has no clips.");
}

#[test]
fn a_note_beside_three_clips_lists_them_in_bar_order_with_commas_and_and() {
    let mut p = four_four();
    let track = p.add_track("Bass");
    for start in [3 * BAR, 0, 2 * BAR] {
        let clip = p.add_clip(Clip::midi(BAR, vec![]));
        p.place_clip(track, clip, start);
    }

    assert_eq!(refusal_for_a_note_at(&mut p, track, BAR), "\"Bass\" has no clip at bar 2. Its clips are bars 1, 3 and 4.");
}

#[test]
fn a_note_on_a_track_that_is_not_there_is_refused_as_an_unknown_track() {
    let mut p = four_four();
    let ghost = saw_core::TrackId(99);

    assert_eq!(p.apply(add_sixteenth(ghost, C4, 0)), Err(CommandError::UnknownTrack(ghost)));
}

#[test]
fn moving_notes_shifts_each_by_the_same_time_and_pitch() {
    let (mut p, _) = project_with(vec![
        Note::new(C4, 0, SIXTEENTH, 100),
        Note::new(E4, 480, SIXTEENTH, 90),
        Note::new(C4, 960, SIXTEENTH, 80),
    ]);
    let [first, second, third] = refs_of(&p);

    let moved = p
        .apply(Command::MoveNotes {
            notes: vec![first, second],
            delta_ticks: 240,
            delta_pitch: 2,
        })
        .expect("move should succeed");

    assert_eq!(
        summary(&p),
        vec![
            (C4 + 2, 7_920, 240, 100),
            (E4 + 2, 8_400, 240, 90),
            (C4, 8_640, 240, 80)
        ]
    );
    assert_eq!(moved, vec![first, second]);
    assert_eq!(
        refs(&p),
        vec![first, second, third],
        "moving keeps identity"
    );
}

#[test]
fn a_move_that_would_leave_the_clip_or_midi_range_moves_nothing() {
    let top_of_the_midi_range = 127;
    let (mut p, _) = project_with(vec![
        Note::new(C4, 480, SIXTEENTH, 100),
        Note::new(top_of_the_midi_range, 960, SIXTEENTH, 100),
    ]);
    let both = refs(&p);
    let before = summary(&p);

    let too_early = Command::MoveNotes {
        notes: both.clone(),
        delta_ticks: -481,
        delta_pitch: 0,
    };
    let too_high = Command::MoveNotes {
        notes: both.clone(),
        delta_ticks: 0,
        delta_pitch: 1,
    };
    let too_low = Command::MoveNotes {
        notes: both.clone(),
        delta_ticks: 0,
        delta_pitch: -61,
    };

    for command in [too_early, too_high, too_low] {
        let result = p.apply(command.clone());
        assert!(matches!(result, Err(CommandError::OutOfRange(_))), "{command:?} gave {result:?}");
        assert_eq!(
            summary(&p),
            before,
            "{command:?} must leave every note in place"
        );
    }
}

#[test]
fn editing_a_note_that_does_not_exist_is_rejected() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100)]);
    let real = refs(&p)[0];
    let missing = a_note_not_in_the_clip_of(real);

    let result = p.apply(Command::MoveNotes {
        notes: vec![real, missing],
        delta_ticks: 240,
        delta_pitch: 0,
    });

    assert_eq!(result, Err(CommandError::UnknownNote(missing)));
    assert_eq!(
        summary(&p),
        vec![(C4, 2 * BAR, 240, 100)],
        "the real note must not move either"
    );
}

#[test]
fn resizing_notes_changes_each_length_by_the_same_amount() {
    let (mut p, _) = project_with(vec![
        Note::new(C4, 0, SIXTEENTH, 100),
        Note::new(E4, 480, 480, 100),
    ]);
    let both = refs(&p);

    let resized = p
        .apply(Command::ResizeNotes {
            notes: both.clone(),
            delta_ticks: 240,
        })
        .expect("resize should succeed");

    assert_eq!(
        summary(&p),
        vec![(C4, 2 * BAR, 480, 100), (E4, 2 * BAR + 480, 720, 100)]
    );
    assert_eq!(resized, both);
}

#[test]
fn a_resize_that_would_leave_a_note_with_no_length_resizes_nothing() {
    let (mut p, _) = project_with(vec![
        Note::new(C4, 0, SIXTEENTH, 100),
        Note::new(E4, 480, 480, 100),
    ]);
    let before = summary(&p);

    let empties_the_shorter_note = -240;
    let result = p.apply(Command::ResizeNotes {
        notes: refs(&p),
        delta_ticks: empties_the_shorter_note,
    });

    assert!(matches!(result, Err(CommandError::TooShort(_))), "got {result:?}");
    assert_eq!(summary(&p), before);
}

#[test]
fn deleting_notes_removes_only_those_notes() {
    let (mut p, _) = project_with(vec![
        Note::new(C4, 0, SIXTEENTH, 100),
        Note::new(E4, 480, SIXTEENTH, 100),
        Note::new(C4, 960, SIXTEENTH, 100),
    ]);
    let [first, second, third] = refs_of(&p);

    let result = p
        .apply(Command::DeleteNotes {
            notes: vec![first, third],
        })
        .expect("delete should succeed");

    assert_eq!(summary(&p), vec![(E4, 2 * BAR + 480, 240, 100)]);
    assert_eq!(refs(&p), vec![second]);
    assert!(result.is_empty(), "a delete leaves no notes to select");
}

#[test]
fn a_note_added_after_a_delete_gets_a_fresh_reference() {
    let (mut p, track) = project_with(vec![
        Note::new(C4, 0, SIXTEENTH, 100),
        Note::new(E4, 480, SIXTEENTH, 100),
    ]);
    let deleted = refs(&p)[1];
    p.apply(Command::DeleteNotes {
        notes: vec![deleted],
    })
    .unwrap();

    let added = p.apply(add_sixteenth(track, E4, 2 * BAR)).unwrap();

    let stale_selection = vec![deleted];
    assert_ne!(added, stale_selection);
}

#[test]
fn adding_a_note_outside_midi_range_or_with_no_length_is_rejected() {
    let (mut p, track) = project_with(vec![]);
    let add = |pitch, duration_ticks, velocity| Command::AddNote {
        track,
        pitch,
        start_tick: 2 * BAR,
        duration_ticks,
        velocity,
        lyric: Lyric::NONE,
    };

    assert!(matches!(p.apply(add(128, 240, 100)), Err(CommandError::OutOfRange(_))));
    assert!(matches!(p.apply(add(C4, 240, 128)), Err(CommandError::OutOfRange(_))));
    assert!(matches!(p.apply(add(C4, 0, 100)), Err(CommandError::TooShort(_))));
    assert!(summary(&p).is_empty());
}

#[test]
fn a_move_past_the_end_of_the_clip_moves_nothing() {
    let (mut p, _) = project_with(vec![Note::new(C4, FIXTURE_CLIP_LENGTH - SIXTEENTH, SIXTEENTH, 100)]);
    let before = summary(&p);

    let result = p.apply(Command::MoveNotes { notes: refs(&p), delta_ticks: 240, delta_pitch: 0 });

    assert!(matches!(result, Err(CommandError::OutOfRange(_))));
    assert_eq!(summary(&p), before);
}

#[test]
fn deleting_a_note_that_does_not_exist_deletes_nothing() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100)]);
    let real = refs(&p)[0];
    let missing = a_note_not_in_the_clip_of(real);

    let result = p.apply(Command::DeleteNotes { notes: vec![real, missing] });

    assert_eq!(result, Err(CommandError::UnknownNote(missing)));
    assert_eq!(refs(&p), vec![real], "the real note must survive");
}

#[test]
fn restoring_a_note_that_is_still_there_or_breaks_the_note_rules_restores_nothing() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100), Note::new(E4, 480, SIXTEENTH, 100)]);
    let [kept, deleted] = refs_of(&p);
    p.apply(Command::DeleteNotes { notes: vec![deleted] }).unwrap();
    let before = summary(&p);
    let restore = |notes| Command::RestoreNotes { notes };
    let e4 = Note::new(E4, 480, SIXTEENTH, 100);

    let also_names_a_note_never_deleted = restore(vec![(deleted, e4), (kept, e4)]);
    let names_the_deleted_note_twice = restore(vec![(deleted, e4), (deleted, e4)]);

    assert_eq!(p.apply(also_names_a_note_never_deleted), Err(CommandError::NoteExists(kept)));
    assert_eq!(p.apply(names_the_deleted_note_twice), Err(CommandError::NoteExists(deleted)));
    let too_high = Note::new(128, 480, SIXTEENTH, 100);
    assert_eq!(p.apply(restore(vec![(deleted, too_high)])), Err(CommandError::OutOfRange(Some(deleted))));
    assert_eq!(summary(&p), before);

    assert_eq!(p.apply(restore(vec![(deleted, e4)])), Ok(vec![deleted]));
    assert_eq!(refs(&p), vec![kept, deleted]);
}

const SOFT: u8 = 40;
const HARD: u8 = 120;

#[test]
fn setting_velocities_gives_each_note_its_own_and_leaves_the_rest_of_it_alone() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100), Note::new(E4, 480, SIXTEENTH, 100)]);
    let notes = refs(&p);

    let touched = p
        .apply(Command::SetVelocities {
            notes: vec![(notes[0], SOFT), (notes[1], HARD)],
        })
        .expect("both velocities are in range");

    assert_eq!(summary(&p), vec![(C4, 2 * BAR, 240, SOFT), (E4, 2 * BAR + 480, 240, HARD)]);
    assert_eq!(touched, notes, "the notes it was given are returned, changed or not");
}

#[test]
fn a_velocity_above_127_changes_nothing() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100), Note::new(E4, 480, SIXTEENTH, 100)]);
    let notes = refs(&p);
    let before = summary(&p);

    let result = p.apply(Command::SetVelocities {
        notes: vec![(notes[0], SOFT), (notes[1], 128)],
    });

    assert_eq!(result, Err(CommandError::OutOfRange(Some(notes[1]))));
    assert_eq!(summary(&p), before);
}

#[test]
fn a_note_listed_twice_ends_with_the_velocity_given_last() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100)]);
    let note = refs(&p)[0];

    let touched = p.apply(Command::SetVelocities {
        notes: vec![(note, SOFT), (note, HARD)],
    });

    assert_eq!(touched, Ok(vec![note]), "it is returned once");
    assert_eq!(summary(&p), vec![(C4, 2 * BAR, 240, HARD)]);
}

#[test]
fn setting_the_velocity_of_a_note_that_does_not_exist_changes_nothing() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100)]);
    let note = refs(&p)[0];
    let missing = a_note_not_in_the_clip_of(note);
    let before = summary(&p);

    let result = p.apply(Command::SetVelocities {
        notes: vec![(note, SOFT), (missing, SOFT)],
    });

    assert_eq!(result, Err(CommandError::UnknownNote(missing)));
    assert_eq!(summary(&p), before);
}

fn starts_after_quantising(starts: &[u64], step: u64) -> Vec<u64> {
    let (mut p, _) = project_with(starts.iter().map(|s| Note::new(C4, *s, SIXTEENTH, 100)).collect());
    let notes = refs(&p);
    p.apply(Command::QuantiseNotes { notes, step_ticks: step })
        .expect("quantising should succeed");
    summary(&p).iter().map(|(_, start, _, _)| start - FIXTURE_CLIP_START).collect()
}

#[test]
fn quantising_moves_each_start_to_the_nearest_step() {
    let [a_little_late, a_little_early, on_the_step, well_into_the_next_half] = [10, 230, 480, 850];
    let starts = [a_little_late, a_little_early, on_the_step, well_into_the_next_half];
    assert_eq!(starts_after_quantising(&starts, SIXTEENTH), vec![0, 240, 480, 960]);
}

#[test]
fn a_start_exactly_between_two_steps_goes_to_the_later_one() {
    assert_eq!(starts_after_quantising(&[119, 120, 121], SIXTEENTH), vec![0, 240, 240]);
}

#[test]
fn quantising_keeps_length_pitch_and_velocity_and_returns_the_notes() {
    let (mut p, _) = project_with(vec![Note::new(E4, 250, 700, 77)]);
    let notes = refs(&p);

    let touched = p.apply(Command::QuantiseNotes {
        notes: notes.clone(),
        step_ticks: SIXTEENTH,
    });

    assert_eq!(touched, Ok(notes));
    assert_eq!(summary(&p), vec![(E4, 2 * BAR + 240, 700, 77)]);
}

#[test]
fn quantising_follows_the_step_it_is_given() {
    assert_eq!(starts_after_quantising(&[500], SIXTEENTH), vec![480]);
    assert_eq!(starts_after_quantising(&[500], 960), vec![960]);
}

#[test]
fn a_note_in_the_last_half_step_of_its_clip_goes_back_a_step_not_out() {
    let last_step = FIXTURE_CLIP_LENGTH - SIXTEENTH;
    assert_eq!(starts_after_quantising(&[FIXTURE_CLIP_LENGTH - 10], SIXTEENTH), vec![last_step]);
}

#[test]
fn quantising_with_no_step_or_a_note_that_is_not_there_changes_nothing() {
    let (mut p, _) = project_with(vec![Note::new(C4, 10, SIXTEENTH, 100)]);
    let note = refs(&p)[0];
    let missing = a_note_not_in_the_clip_of(note);
    let before = summary(&p);

    let no_step = p.apply(Command::QuantiseNotes {
        notes: vec![note],
        step_ticks: 0,
    });
    let unknown = p.apply(Command::QuantiseNotes {
        notes: vec![note, missing],
        step_ticks: SIXTEENTH,
    });

    assert_eq!(no_step, Err(CommandError::NoStep));
    assert_eq!(unknown, Err(CommandError::UnknownNote(missing)));
    assert_eq!(summary(&p), before);
}

#[test]
fn quantising_measures_on_the_timeline_not_inside_the_clip_and_never_moves_a_note_before_its_clip() {
    let a_hundred_ticks_into_the_project = 100;
    let OneClip { project: mut p, .. } = one_clip_project(Clip::midi(BAR, vec![Note::new(C4, 10, SIXTEENTH, 100)]), a_hundred_ticks_into_the_project);
    let notes = refs(&p);

    p.apply(Command::QuantiseNotes { notes, step_ticks: SIXTEENTH })
        .expect("quantising should succeed");

    assert_eq!(summary(&p), vec![(C4, 240, SIXTEENTH, 100)]);
}

#[test]
fn a_note_in_the_last_half_step_of_the_project_goes_back_a_step_and_a_hidden_one_stays_hidden() {
    let ten_ticks_before_the_end_of_bar_3 = Note::new(C4, BAR - 10, SIXTEENTH, 100);
    let in_bar_4 = Note::new(E4, BAR + 10, SIXTEENTH, 100);
    let (mut p, _) = project_with(vec![ten_ticks_before_the_end_of_bar_3, in_bar_4]);
    let notes = refs(&p);
    let ends_with_bar_3_hiding_the_note_in_bar_4 = Command::SetLength { bars: 3 };
    p.apply(ends_with_bar_3_hiding_the_note_in_bar_4).expect("3 bars is a length");

    p.apply(Command::QuantiseNotes { notes: notes.clone(), step_ticks: SIXTEENTH })
        .expect("quantising should succeed");
    p.apply(Command::SetLength { bars: 4 }).expect("4 bars is a length");

    assert_eq!(
        summary(&p),
        vec![(C4, 3 * BAR - SIXTEENTH, SIXTEENTH, 100), (E4, 3 * BAR, SIXTEENTH, 100)],
        "the first stays inside the project; the hidden one goes to its nearest step, still beyond the end"
    );
}

#[test]
fn a_note_with_no_step_to_go_to_stays_where_it_is() {
    let longer_than_the_whole_project = 100 * BAR;
    assert_eq!(starts_after_quantising(&[10], longer_than_the_whole_project), vec![10]);
}

#[test]
fn a_note_listed_twice_is_quantised_once() {
    let (mut p, _) = project_with(vec![Note::new(C4, 130, SIXTEENTH, 100)]);
    let note = refs(&p)[0];

    p.apply(Command::QuantiseNotes {
        notes: vec![note, note],
        step_ticks: SIXTEENTH,
    })
    .expect("quantising should succeed");

    assert_eq!(summary(&p), vec![(C4, 2 * BAR + 240, SIXTEENTH, 100)]);
}

fn undone_after(p: &mut Project, command: Command) {
    let mut history = History::new();
    history.apply(p, vec![command]).expect("the command applies");
    history.undo(p).expect("the undo applies").expect("there was a step to undo");
}

#[test]
fn undoing_velocities_for_a_note_listed_twice_puts_back_the_velocity_it_had_before_the_first() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100)]);
    let note = refs(&p)[0];
    let before = p.clone();

    undone_after(&mut p, Command::SetVelocities { notes: vec![(note, SOFT), (note, HARD)] });

    assert_eq!(summary(&p), vec![(C4, 2 * BAR, SIXTEENTH, 100)]);
    assert_eq!(p, before);
}

#[test]
fn undoing_a_quantise_of_a_note_listed_twice_puts_back_the_start_it_had_before() {
    let (mut p, _) = project_with(vec![Note::new(C4, 130, SIXTEENTH, 100)]);
    let note = refs(&p)[0];
    let before = p.clone();

    undone_after(&mut p, Command::QuantiseNotes { notes: vec![note, note], step_ticks: SIXTEENTH });

    assert_eq!(summary(&p), vec![(C4, 2 * BAR + 130, SIXTEENTH, 100)]);
    assert_eq!(p, before);
}

#[test]
fn undoing_starts_restored_for_a_note_listed_twice_puts_back_the_start_it_had_before_the_first() {
    let (mut p, _) = project_with(vec![Note::new(C4, 130, SIXTEENTH, 100)]);
    let note = refs(&p)[0];
    let before = p.clone();

    undone_after(&mut p, Command::RestoreStarts { notes: vec![(note, SIXTEENTH), (note, 2 * SIXTEENTH)] });

    assert_eq!(summary(&p), vec![(C4, 2 * BAR + 130, SIXTEENTH, 100)]);
    assert_eq!(p, before);
}

#[test]
fn deleting_a_note_listed_twice_deletes_it_once() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100)]);
    let note = refs(&p)[0];

    assert_eq!(p.apply(Command::DeleteNotes { notes: vec![note, note] }), Ok(Vec::new()));

    assert!(summary(&p).is_empty());
}

#[test]
fn undoing_a_delete_of_a_note_listed_twice_puts_the_note_back_once() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100)]);
    let note = refs(&p)[0];
    let before = p.clone();

    undone_after(&mut p, Command::DeleteNotes { notes: vec![note, note] });

    assert_eq!(refs(&p), [note]);
    assert_eq!(p, before);
}

#[test]
fn the_fixtures_clip_and_track_ids_come_in_the_order_they_are_added() {
    let OneClip { track, clip, .. } = one_clip_project(Clip::midi(BAR, Vec::new()), 0);
    assert!(clip.0 < track.0, "clip {clip:?} is added before track {track:?}");
}

#[test]
fn adding_or_lengthening_a_note_past_the_longest_length_a_project_holds_is_rejected() {
    let longest = 1 << 40;
    let (mut p, track) = project_with(vec![Note::new(C4, 0, longest, 100)]);
    let before = summary(&p);
    let add = Command::AddNote { track, pitch: E4, start_tick: 2 * BAR, duration_ticks: longest + 1, velocity: 100, lyric: Lyric::NONE };

    assert!(matches!(p.apply(add), Err(CommandError::TooLong(None))));
    let lengthen = Command::ResizeNotes { notes: refs(&p), delta_ticks: 1 };
    assert!(matches!(p.apply(lengthen), Err(CommandError::TooLong(Some(_)))));
    assert_eq!(summary(&p), before);
}

#[test]
fn an_edit_in_a_saved_project_of_many_clips_does_not_stall() {
    let mut many = Project::new(120.0, saw_core::TimeSignature::new(4, 4));
    let track = many.add_track("Synth");
    for n in 1..100_000 {
        let clip = many.add_clip(Clip::midi(960, Vec::new()));
        many.place_clip(track, clip, n * 960);
    }
    let first = many.add_clip(Clip::midi(960, Vec::new()));
    many.place_clip(track, first, 0);
    let mut opened = Project::from_file_text(&many.to_file_text()).unwrap();

    let started = std::time::Instant::now();
    opened.apply(add_sixteenth(track, C4, 0)).unwrap();
    let took = started.elapsed();

    assert!(took < std::time::Duration::from_secs(5), "took {took:?}");
}

#[test]
fn putting_back_half_the_clips_of_a_project_of_many_clips_does_not_stall() {
    let mut many = four_four();
    let track = many.add_track("Synth");
    let ids: Vec<_> = (0..100_000).map(|n| {
        let clip = many.add_clip(Clip::midi(BAR, Vec::new()));
        many.place_clip(track, clip, n * BAR);
        clip
    }).collect();
    let mut p = Project::from_file_text(&many.to_file_text()).unwrap();
    let before = p.clone();
    let every_other = ids.iter().enumerate().step_by(2).map(|(place, id)| (place, *id, Some(Clip::midi(2 * BAR, Vec::new()))));
    let two_moved_to_the_front = [(0, ids[1], Some(Clip::midi(BAR, Vec::new()))), (0, ids[3], Some(Clip::midi(BAR, Vec::new())))];
    let clips = every_other.chain(two_moved_to_the_front).collect();
    let mut history = History::new();

    let started = std::time::Instant::now();
    history.apply(&mut p, vec![Command::RestoreClips { tracks: Vec::new(), clips }]).unwrap();
    let after = p.clone();
    history.undo(&mut p).unwrap();
    let took = started.elapsed();

    assert_eq!(p, before);
    let moved_first: Vec<_> = [ids[3], ids[1]].into_iter().chain(ids.iter().copied().filter(|id| *id != ids[1] && *id != ids[3])).collect();
    assert_eq!(clip_ids_in_list_order(&after), moved_first);
    assert!(ids.iter().enumerate().all(|(place, id)| after.clip(*id).unwrap().length_ticks == if place % 2 == 0 { 2 * BAR } else { BAR }));
    assert!(took < std::time::Duration::from_secs(5), "took {took:?}");
}

fn a_saved_clip_of(notes: u64) -> (Project, Vec<NoteRef>) {
    let crowded = (0..notes).map(|i| Note::new(C4, i % BAR, 1, 100)).collect();
    let (many, _) = project_with(crowded);
    let opened = Project::from_file_text(&many.to_file_text()).unwrap();
    let every = refs(&opened);
    (opened, every)
}

fn edit_delete_and_put_back(p: &mut Project, history: &mut History, every: &[NoteRef]) {
    history.apply(p, vec![Command::MoveNotes { notes: every.to_vec(), delta_ticks: 0, delta_pitch: 1 }]).unwrap();
    history.apply(p, vec![Command::SetVelocities { notes: every.iter().map(|r| (*r, 90)).collect() }]).unwrap();
    history.apply(p, vec![Command::QuantiseNotes { notes: every.to_vec(), step_ticks: SIXTEENTH }]).unwrap();
    history.apply(p, vec![Command::DeleteNotes { notes: every.to_vec() }]).unwrap();
    assert!(summary(p).is_empty());
    while history.undo(p).unwrap().is_some() {}
    history.redo(p).unwrap();
}

#[test]
fn every_note_of_a_saved_clip_of_many_notes_is_edited_deleted_and_put_back() {
    let (mut p, every) = a_saved_clip_of(50_000);
    let before = summary(&p);
    let mut history = History::new();

    edit_delete_and_put_back(&mut p, &mut history, &every);
    history.undo(&mut p).unwrap();

    assert_eq!(summary(&p), before);
}

#[test]
fn editing_deleting_and_putting_back_ten_times_the_notes_takes_less_than_forty_times_as_long() {
    let (few, many) = (10_000, 100_000);
    let [few_took, many_took] = fastest_of_each(3, [few, many], a_saved_clip_of, |(p, every)| edit_delete_and_put_back(p, &mut History::new(), every));

    let ratio = many_took.as_secs_f64() / few_took.as_secs_f64();
    assert!(ratio < 40.0, "{few} notes took {few_took:?} and {many} took {many_took:?}, {ratio:.0} times as long");
}

#[test]
fn undoing_many_notes_added_one_by_one_to_a_crowded_clip_does_not_stall() {
    let (mut p, _) = a_saved_clip_of(50_000);
    let track = p.tracks()[0].id;
    let before = summary(&p);
    let mut history = History::new();
    let adds = (0..20_000).map(|i| add_sixteenth(track, E4, FIXTURE_CLIP_START + i % BAR)).collect();
    history.apply(&mut p, adds).unwrap();

    let started = std::time::Instant::now();
    history.undo(&mut p).unwrap();
    history.redo(&mut p).unwrap();
    history.undo(&mut p).unwrap();
    let took = started.elapsed();

    assert_eq!(summary(&p), before);
    assert!(took < std::time::Duration::from_secs(5), "took {took:?}");
}

fn a_saved_bar_of_keys_beside_clicks_of_one_tick(clicks: u64) -> (Project, TrackId) {
    let mut many = four_four();
    let click_track = many.add_track("Clicks");
    for n in 0..clicks {
        let click = many.add_clip(Clip::midi(1, Vec::new()));
        many.place_clip(click_track, click, BAR + n);
    }
    let keys = many.add_track("Keys");
    let bar = many.add_clip(Clip::midi(BAR, Vec::new()));
    many.place_clip(keys, bar, 0);
    (Project::from_file_text(&many.to_file_text()).unwrap(), keys)
}

#[test]
fn many_notes_in_a_saved_project_of_many_clips_are_added_moved_quantised_resized_undone_and_redone_without_stalling() {
    let (mut p, keys) = a_saved_bar_of_keys_beside_clicks_of_one_tick(200_000);
    let mut history = History::new();
    let adds = (0..20_000).map(|i| add_sixteenth(keys, C4, i % (BAR - SIXTEENTH))).collect();

    let started = std::time::Instant::now();
    history.apply(&mut p, adds).unwrap();
    let adding_took = started.elapsed();
    let every = refs(&p);
    let started = std::time::Instant::now();
    history.apply(&mut p, vec![Command::MoveNotes { notes: every.clone(), delta_ticks: 0, delta_pitch: 1 }]).unwrap();
    history.apply(&mut p, vec![Command::QuantiseNotes { notes: every.clone(), step_ticks: SIXTEENTH }]).unwrap();
    history.apply(&mut p, vec![Command::ResizeNotes { notes: every.clone(), delta_ticks: -1 }]).unwrap();
    let editing_took = started.elapsed();
    let edited = summary(&p);
    let started = std::time::Instant::now();
    while history.undo(&mut p).unwrap().is_some() {}
    let undoing_took = started.elapsed();
    assert!(summary(&p).is_empty());
    let started = std::time::Instant::now();
    while history.redo(&mut p).unwrap().is_some() {}
    let redoing_took = started.elapsed();

    assert_eq!(every.len(), 20_000);
    assert_eq!(summary(&p), edited);
    let budget = std::time::Duration::from_secs(5);
    let took = [adding_took, editing_took, undoing_took, redoing_took];
    assert!(took.iter().all(|step| *step < budget), "adding, editing, undoing and redoing took {took:?}");
}

#[test]
fn clip_at_finds_the_clip_playing_at_a_tick_of_a_track() {
    let mut p = four_four();
    let track = p.add_track("Bass");
    let first = p.add_clip(Clip::midi(BAR, vec![]));
    let second = p.add_clip(Clip::midi(2 * BAR, vec![]));
    p.place_clip(track, first, 0);
    p.place_clip(track, second, 2 * BAR);

    let in_bar_4 = 3 * BAR + SIXTEENTH;
    assert_eq!(p.clip_at(track, in_bar_4).map(|placement| placement.clip), Ok(second));
    assert_eq!(p.clip_at(track, BAR).map_err(|refusal| refusal.to_string()), Err("\"Bass\" has no clip at bar 2. Its clips are bars 1 and 3 to 4.".to_string()));
}

#[test]
fn the_notes_starting_in_a_range_keep_to_the_track_and_the_ticks_asked_for() {
    let mut p = four_four();
    let keys = p.add_track("Keys");
    let bass = p.add_track("Bass");
    let riff = p.add_clip(Clip::midi(BAR, vec![quarter_note(C4, 0), quarter_note(E4, LAST_QUARTER)]).named("Riff"));
    let below = p.add_clip(Clip::midi(BAR, vec![quarter_note(C4, 0)]).named("Below"));
    p.place_clip(keys, riff, BAR);
    p.place_clip(bass, below, BAR);
    let on = |track: TrackId| p.timeline_notes().into_iter().filter(|n| n.track == track).map(|n| n.id).collect::<Vec<_>>();
    let [keys_first, keys_last] = on(keys).try_into().expect("two notes on the keys");

    assert_eq!(p.notes_starting_in(keys, BAR..BAR + LAST_QUARTER, ""), Ok(vec![keys_first]));
    assert_eq!(p.notes_starting_in(keys, BAR + LAST_QUARTER..2 * BAR, ""), Ok(vec![keys_last]));
    assert_eq!(p.notes_starting_in(bass, BAR..2 * BAR, ""), Ok(on(bass)));
}

#[test]
fn the_notes_starting_in_a_range_of_a_track_that_is_not_there_are_refused() {
    let mut p = four_four();
    let track = p.add_track("Keys");
    let not_a_track = TrackId(track.0 + 100);

    assert_eq!(p.notes_starting_in(not_a_track, 0..BAR, ""), Err(NotesStartingInError::Track(CommandError::UnknownTrack(not_a_track))));
}

#[test]
fn a_track_setting_reverses_to_the_value_it_replaced_and_setting_the_same_value_changes_nothing() {
    use saw_core::{REST_VOLUME, TrackSetting};
    let (mut p, track) = project_with(vec![]);
    let mut history = History::new();

    history.apply(&mut p, vec![Command::SetTrackSetting { track, setting: TrackSetting::Volume(0.5) }]).unwrap();
    assert_eq!(p.tracks()[0].strip.volume, 0.5);
    history.undo(&mut p).unwrap();
    assert_eq!(p.tracks()[0].strip.volume, REST_VOLUME);

    let steps = history.done_step_ids();
    history.apply(&mut p, vec![Command::SetTrackSetting { track, setting: TrackSetting::Muted(false) }]).unwrap();
    assert_eq!(history.done_step_ids(), steps, "an unmuted track unmuted again is no step");
}

#[test]
fn a_track_setting_off_the_fader_or_on_a_track_that_is_not_there_is_refused() {
    use saw_core::TrackSetting;
    let (mut p, track) = project_with(vec![]);

    assert_eq!(p.apply(Command::SetTrackSetting { track, setting: TrackSetting::Volume(1.5) }), Err(CommandError::BadVolume));
    assert_eq!(p.apply(Command::SetTrackSetting { track: TrackId(99), setting: TrackSetting::Soloed(true) }), Err(CommandError::UnknownTrack(TrackId(99))));
}

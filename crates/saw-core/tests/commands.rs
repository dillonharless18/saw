//! Seam: the core command API — the only way the UI (and later the AI) edits notes.
//!
//! Every test drives `Project::apply` and observes the result through
//! `timeline_notes()`, the same view the engine and the UI read.

mod common;

use common::{project_with, refs, summary, BAR, C4, E4, SIXTEENTH};
use saw_core::{Clip, Command, CommandError, Note, NoteRef, Project, TimeSignature};

#[test]
fn adding_a_note_puts_it_in_the_clip_under_that_tick() {
    let (mut p, track) = project_with(vec![]);

    // Bar 3 beat 2 is absolute tick 7_680 + 960.
    let added = p
        .apply(Command::AddNote {
            track,
            pitch: C4,
            start_tick: 2 * BAR + 960,
            duration_ticks: SIXTEENTH,
            velocity: 100,
        })
        .expect("add should succeed");

    assert_eq!(summary(&p), vec![(C4, 2 * BAR + 960, 240, 100)]);
    let on_timeline: Vec<NoteRef> = p.timeline_notes().iter().map(|n| n.id).collect();
    assert_eq!(added, on_timeline, "apply returns the new note's reference");
}

#[test]
fn adding_a_note_where_no_clip_is_placed_is_rejected() {
    let (mut p, track) = project_with(vec![]);

    // Bar 1 is before the clip; tick 4 × BAR is the clip's exclusive end.
    for start_tick in [0, 4 * BAR] {
        let result = p.apply(Command::AddNote {
            track,
            pitch: C4,
            start_tick,
            duration_ticks: SIXTEENTH,
            velocity: 100,
        });
        assert!(
            matches!(result, Err(CommandError::NoClipAt { .. })),
            "add at {start_tick} should find no clip, got {result:?}"
        );
    }
    assert!(summary(&p).is_empty());
}

#[test]
fn moving_notes_shifts_each_by_the_same_time_and_pitch() {
    // Clip-relative ticks 0, 480 and 960 → absolute 7_680, 8_160, 8_640.
    let (mut p, _) = project_with(vec![
        Note::new(C4, 0, SIXTEENTH, 100),
        Note::new(E4, 480, SIXTEENTH, 90),
        Note::new(C4, 960, SIXTEENTH, 80),
    ]);
    let [first, second, third] = refs(&p)[..] else {
        panic!()
    };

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
    // One note at the clip start, one at the top of the MIDI range.
    let (mut p, _) = project_with(vec![
        Note::new(C4, 480, SIXTEENTH, 100),
        Note::new(127, 960, SIXTEENTH, 100),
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
    let missing = NoteRef {
        note: saw_core::NoteId(99),
        ..real
    };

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

    // Shrinking by 240 empties the shorter note.
    let result = p.apply(Command::ResizeNotes {
        notes: refs(&p),
        delta_ticks: -240,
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
    let [first, second, third] = refs(&p)[..] else {
        panic!()
    };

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

    let added = p
        .apply(Command::AddNote {
            track,
            pitch: E4,
            start_tick: 2 * BAR,
            duration_ticks: SIXTEENTH,
            velocity: 100,
        })
        .unwrap();

    // A stale selection holding `deleted` must not pick up the new note.
    assert_ne!(added, vec![deleted]);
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
    };

    assert!(matches!(p.apply(add(128, 240, 100)), Err(CommandError::OutOfRange(_))));
    assert!(matches!(p.apply(add(C4, 240, 128)), Err(CommandError::OutOfRange(_))));
    assert!(matches!(p.apply(add(C4, 0, 100)), Err(CommandError::TooShort(_))));
    assert!(summary(&p).is_empty());
}

#[test]
fn a_move_past_the_end_of_the_clip_moves_nothing() {
    // The 2-bar clip is 7_680 ticks long; this note starts 240 before its end.
    let (mut p, _) = project_with(vec![Note::new(C4, 7_440, SIXTEENTH, 100)]);
    let before = summary(&p);

    let result = p.apply(Command::MoveNotes { notes: refs(&p), delta_ticks: 240, delta_pitch: 0 });

    assert!(matches!(result, Err(CommandError::OutOfRange(_))));
    assert_eq!(summary(&p), before);
}

#[test]
fn deleting_a_note_that_does_not_exist_deletes_nothing() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100)]);
    let real = refs(&p)[0];
    let missing = NoteRef { note: saw_core::NoteId(99), ..real };

    let result = p.apply(Command::DeleteNotes { notes: vec![real, missing] });

    assert_eq!(result, Err(CommandError::UnknownNote(missing)));
    assert_eq!(refs(&p), vec![real], "the real note must survive");
}

#[test]
fn restoring_a_note_that_is_still_there_or_breaks_the_note_rules_restores_nothing() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100), Note::new(E4, 480, SIXTEENTH, 100)]);
    let [kept, deleted] = refs(&p)[..] else { panic!() };
    p.apply(Command::DeleteNotes { notes: vec![deleted] }).unwrap();
    let before = summary(&p);
    let restore = |notes| Command::RestoreNotes { notes };
    let e4 = Note::new(E4, 480, SIXTEENTH, 100);

    // `kept` was never deleted; the second batch names `deleted` twice.
    assert_eq!(p.apply(restore(vec![(deleted, e4), (kept, e4)])), Err(CommandError::NoteExists(kept)));
    assert_eq!(p.apply(restore(vec![(deleted, e4), (deleted, e4)])), Err(CommandError::NoteExists(deleted)));
    // A note may be put back hidden past its clip's end, but not out of MIDI's range.
    let too_high = Note::new(128, 480, SIXTEENTH, 100);
    assert_eq!(p.apply(restore(vec![(deleted, too_high)])), Err(CommandError::OutOfRange(Some(deleted))));
    assert_eq!(summary(&p), before);

    assert_eq!(p.apply(restore(vec![(deleted, e4)])), Ok(vec![deleted]));
    assert_eq!(refs(&p), vec![kept, deleted]);
}

/// Velocities used by the velocity tests: how hard the fixture's notes are hit, and what they are changed to.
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

    // The first note's velocity is fine; the second's is not.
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
    let gone = NoteRef { note: saw_core::NoteId(99), ..note };
    let before = summary(&p);

    let result = p.apply(Command::SetVelocities {
        notes: vec![(note, SOFT), (gone, SOFT)],
    });

    assert_eq!(result, Err(CommandError::UnknownNote(gone)));
    assert_eq!(summary(&p), before);
}

/// The starts (clip-relative) of the fixture's notes after quantising them all to `step`.
fn starts_after_quantising(starts: &[u64], step: u64) -> Vec<u64> {
    let (mut p, _) = project_with(starts.iter().map(|s| Note::new(C4, *s, SIXTEENTH, 100)).collect());
    let notes = refs(&p);
    p.apply(Command::QuantiseNotes { notes, step_ticks: step })
        .expect("quantising should succeed");
    // The fixture's clip starts at bar 3.
    summary(&p).iter().map(|(_, start, _, _)| start - 2 * BAR).collect()
}

#[test]
fn quantising_moves_each_start_to_the_nearest_step() {
    // A little late, a little early, on the step already, and well into the next half.
    assert_eq!(starts_after_quantising(&[10, 230, 480, 850], SIXTEENTH), vec![0, 240, 480, 960]);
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
    // 500 is nearer 480 on a 1/16 grid and nearer 960 on a 1/4 grid.
    assert_eq!(starts_after_quantising(&[500], SIXTEENTH), vec![480]);
    assert_eq!(starts_after_quantising(&[500], 960), vec![960]);
}

#[test]
fn a_note_in_the_last_half_step_of_its_clip_goes_back_a_step_not_out() {
    // The clip is 2 bars long: its last 1/16 step starts 240 before its end.
    let last_step = 2 * BAR - SIXTEENTH;
    assert_eq!(starts_after_quantising(&[2 * BAR - 10], SIXTEENTH), vec![last_step]);
}

#[test]
fn quantising_with_no_step_or_a_note_that_is_not_there_changes_nothing() {
    let (mut p, _) = project_with(vec![Note::new(C4, 10, SIXTEENTH, 100)]);
    let note = refs(&p)[0];
    let gone = NoteRef { note: saw_core::NoteId(99), ..note };
    let before = summary(&p);

    let no_step = p.apply(Command::QuantiseNotes {
        notes: vec![note],
        step_ticks: 0,
    });
    let unknown = p.apply(Command::QuantiseNotes {
        notes: vec![note, gone],
        step_ticks: SIXTEENTH,
    });

    assert_eq!(no_step, Err(CommandError::NoStep));
    assert_eq!(unknown, Err(CommandError::UnknownNote(gone)));
    assert_eq!(summary(&p), before);
}

#[test]
fn quantising_measures_on_the_timeline_not_inside_the_clip() {
    // A clip that starts 100 ticks into the project: its own tick 10 is tick 110 of the project.
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    let clip = p.add_clip(Clip::midi(BAR, vec![Note::new(C4, 10, SIXTEENTH, 100)]));
    let track = p.add_track("Synth");
    p.place_clip(track, clip, 100);
    let notes = refs(&p);

    p.apply(Command::QuantiseNotes { notes, step_ticks: SIXTEENTH })
        .expect("quantising should succeed");

    // The step before (tick 0) is before the clip, so it goes to the project's tick 240.
    assert_eq!(summary(&p), vec![(C4, 240, SIXTEENTH, 100)]);
}

#[test]
fn a_note_in_the_last_half_step_of_the_project_goes_back_a_step_and_a_hidden_one_stays_hidden() {
    // One note 10 ticks before the end of bar 3, one already in bar 4.
    let (mut p, _) = project_with(vec![
        Note::new(C4, BAR - 10, SIXTEENTH, 100),
        Note::new(E4, BAR + 10, SIXTEENTH, 100),
    ]);
    let notes = refs(&p);
    // The project now ends with bar 3, in the middle of the clip: the second note is hidden beyond it.
    p.apply(Command::SetLength { bars: 3 }).expect("3 bars is a length");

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
    // A step longer than the whole project: no multiple of it falls inside the clip.
    assert_eq!(starts_after_quantising(&[10], 100 * BAR), vec![10]);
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

//! Seam: the undo history — every hand edit (and later every accepted AI
//! proposal) goes through `History`, one step per batch of commands.
//!
//! Every test drives `History::apply`/`undo`/`redo` and observes the project
//! through `timeline_notes()`, the same view the engine and the UI read.

mod common;

use common::{add_sixteenth, four_four, project_with, refs, refs_of, summary, BAR, C4, C5, E4, FIXTURE_CLIP_END, G4, SIXTEENTH};
use saw_core::{Clip, ClipId, ClipPlacement, Command, CommandError, History, Note, Project, TimelineNote, TrackId};

/// The whole observable state of the notes: identity, position and order.
fn timeline(p: &Project) -> Vec<TimelineNote> {
    p.timeline_notes()
}

#[test]
fn undoing_a_move_puts_the_notes_back_and_redo_moves_them_again() {
    let (mut p, _) = project_with(vec![
        Note::new(C4, 0, SIXTEENTH, 100),
        Note::new(E4, 480, SIXTEENTH, 90),
    ]);
    let mut history = History::new();
    let before = timeline(&p);
    let both = refs(&p);

    history
        .apply(
            &mut p,
            vec![Command::MoveNotes {
                notes: both.clone(),
                delta_ticks: 240,
                delta_pitch: -2,
            }],
        )
        .expect("move should succeed");
    let after = timeline(&p);
    assert_ne!(after, before);

    assert_eq!(history.undo(&mut p), Ok(Some(both.clone())));
    assert_eq!(timeline(&p), before);

    assert_eq!(history.redo(&mut p), Ok(Some(both)));
    assert_eq!(timeline(&p), after);
}

#[test]
fn undoing_a_resize_restores_each_length() {
    let (mut p, _) = project_with(vec![
        Note::new(C4, 0, SIXTEENTH, 100),
        Note::new(E4, 480, 480, 90),
    ]);
    let mut history = History::new();
    let before = timeline(&p);
    let both = refs(&p);

    history
        .apply(
            &mut p,
            vec![Command::ResizeNotes {
                notes: both.clone(),
                delta_ticks: 120,
            }],
        )
        .expect("resize should succeed");
    let after = timeline(&p);
    assert_ne!(after, before);

    assert_eq!(history.undo(&mut p), Ok(Some(both.clone())));
    assert_eq!(timeline(&p), before);
    assert_eq!(history.redo(&mut p), Ok(Some(both)));
    assert_eq!(timeline(&p), after);
}

#[test]
fn undoing_an_add_removes_the_note_and_redo_brings_the_same_note_back() {
    let (mut p, track) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100)]);
    let mut history = History::new();
    let before = timeline(&p);

    let added = history
        .apply(&mut p, vec![add_sixteenth(track, E4, 2 * BAR + 960)])
        .expect("add should succeed");
    let after = timeline(&p);
    assert_eq!(after.len(), 2);

    assert_eq!(
        history.undo(&mut p),
        Ok(Some(vec![])),
        "nothing is left to select"
    );
    assert_eq!(timeline(&p), before);

    // Same reference as before the undo, so later steps that name it still apply.
    assert_eq!(history.redo(&mut p), Ok(Some(added)));
    assert_eq!(timeline(&p), after);
}

#[test]
fn undoing_a_delete_restores_the_notes_with_their_identity_and_order() {
    // The first two notes are twins (same start and pitch): only their order
    // in the clip tells them apart on the timeline.
    let (mut p, _) = project_with(vec![
        Note::new(C4, 0, SIXTEENTH, 100),
        Note::new(C4, 0, SIXTEENTH, 100),
        Note::new(E4, 480, SIXTEENTH, 90),
    ]);
    let mut history = History::new();
    let before = timeline(&p);
    let [first_twin, _, last] = refs_of(&p);

    history
        .apply(
            &mut p,
            vec![Command::DeleteNotes {
                notes: vec![last, first_twin],
            }],
        )
        .expect("delete should succeed");
    let after = timeline(&p);
    assert_eq!(after.len(), 1);

    let restored = history
        .undo(&mut p)
        .expect("undo should succeed")
        .expect("there is a step");
    assert_eq!(timeline(&p), before);
    assert_eq!(
        restored,
        vec![last, first_twin],
        "the restored notes come back to be selected"
    );

    assert_eq!(history.redo(&mut p), Ok(Some(vec![])));
    assert_eq!(timeline(&p), after);
}

#[test]
fn a_batch_of_commands_is_one_undo_step() {
    let (mut p, track) = project_with(vec![
        Note::new(C4, 0, SIXTEENTH, 100),
        Note::new(E4, 480, SIXTEENTH, 90),
    ]);
    let mut history = History::new();
    let before = timeline(&p);
    let [c, e] = refs_of(&p);

    let touched = history
        .apply(
            &mut p,
            vec![
                Command::MoveNotes {
                    notes: vec![c],
                    delta_ticks: 240,
                    delta_pitch: 0,
                },
                Command::ResizeNotes {
                    notes: vec![c, e],
                    delta_ticks: 240,
                },
                Command::DeleteNotes { notes: vec![e] },
                add_sixteenth(track, C5, 2 * BAR + 1_920),
            ],
        )
        .expect("batch should succeed");
    let after = timeline(&p);
    // C4 moved to 7_920 and grew to 480; E4 is gone; the new note is there.
    assert_eq!(
        summary(&p),
        vec![(C4, 7_920, 480, 100), (C5, 2 * BAR + 1_920, 240, 100)]
    );
    assert_eq!(
        touched,
        refs(&p),
        "touched notes that still exist, each once"
    );

    assert!(history.undo(&mut p).unwrap().is_some());
    assert_eq!(timeline(&p), before, "one undo reverses the whole batch");
    assert_eq!(
        history.undo(&mut p),
        Ok(None),
        "the batch was a single step"
    );

    assert!(history.redo(&mut p).unwrap().is_some());
    assert_eq!(timeline(&p), after, "one redo reapplies the whole batch");
}

#[test]
fn several_notes_added_in_one_batch_are_one_undo_step() {
    let (mut p, track) = project_with(vec![]);
    let mut history = History::new();

    let added = history
        .apply(&mut p, vec![add_sixteenth(track, C4, 2 * BAR), add_sixteenth(track, E4, 2 * BAR + 240)])
        .expect("both notes fit");

    let on_timeline: Vec<_> = timeline(&p).iter().map(|n| n.id).collect();
    assert_eq!(added, on_timeline, "every note made is returned, in order");
    history.undo(&mut p).expect("undo should succeed");
    assert!(timeline(&p).is_empty(), "one undo removes them all");
    assert_eq!(history.undo(&mut p), Ok(None));
}

#[test]
fn a_batch_of_notes_with_one_that_does_not_fit_adds_none() {
    let (mut p, track) = project_with(vec![]);
    let mut history = History::new();

    // The clip ends at 4 × BAR, so the last of the three has nowhere to go.
    let result = history.apply(
        &mut p,
        vec![add_sixteenth(track, C4, 2 * BAR), add_sixteenth(track, E4, 3 * BAR), add_sixteenth(track, C4, FIXTURE_CLIP_END)],
    );

    assert!(matches!(result, Err(CommandError::NoClipAt { .. })), "got {result:?}");
    assert!(timeline(&p).is_empty());
    assert_eq!(history.undo(&mut p), Ok(None));
}

#[test]
fn a_batch_with_a_failing_command_changes_nothing_and_is_not_a_step() {
    let (mut p, track) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100)]);
    let mut history = History::new();
    let before = timeline(&p);
    let note = refs(&p);

    let result = history.apply(
        &mut p,
        vec![
            Command::MoveNotes {
                notes: note.clone(),
                delta_ticks: 480,
                delta_pitch: 3,
            },
            add_sixteenth(track, E4, 2 * BAR),
            Command::DeleteNotes {
                notes: note.clone(),
            },
            Command::ResizeNotes {
                notes: note.clone(),
                delta_ticks: 240,
            },
        ],
    );

    // The first three succeed; the delete leaves the resize without its note.
    assert_eq!(result, Err(CommandError::UnknownNote(note[0])));
    assert_eq!(timeline(&p), before);
    assert_eq!(history.undo(&mut p), Ok(None));
}

#[test]
fn a_new_edit_after_an_undo_clears_the_redo_stack() {
    let (mut p, track) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100)]);
    let mut history = History::new();
    let note = refs(&p);

    history
        .apply(
            &mut p,
            vec![Command::MoveNotes {
                notes: note.clone(),
                delta_ticks: 480,
                delta_pitch: 0,
            }],
        )
        .unwrap();
    history.undo(&mut p).unwrap();
    history
        .apply(&mut p, vec![add_sixteenth(track, E4, 2 * BAR + 960)])
        .unwrap();
    let after_new_edit = timeline(&p);

    assert_eq!(
        history.redo(&mut p),
        Ok(None),
        "the undone move can no longer be redone"
    );
    assert_eq!(timeline(&p), after_new_edit);
}

#[test]
fn undo_and_redo_with_nothing_to_do_leave_the_project_alone() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100)]);
    let mut history = History::new();
    let before = timeline(&p);

    assert_eq!(history.undo(&mut p), Ok(None));
    assert_eq!(history.redo(&mut p), Ok(None));
    assert_eq!(history.apply(&mut p, vec![]), Ok(vec![]));
    assert_eq!(
        history.undo(&mut p),
        Ok(None),
        "an empty batch is not a step"
    );
    assert_eq!(timeline(&p), before);
}

struct MixedSequence {
    project: Project,
    history: History,
    state_after_steps: Vec<Vec<TimelineNote>>,
}

fn five_mixed_steps() -> MixedSequence {
    let (mut p, track) = project_with(vec![
        Note::new(C4, 0, SIXTEENTH, 100),
        Note::new(E4, 480, SIXTEENTH, 90),
    ]);
    let mut history = History::new();
    let [c, e] = refs_of(&p);
    // The project after 0, 1, 2… steps.
    let mut states = vec![timeline(&p)];
    let mut step = |p: &mut Project, history: &mut History, command: Command| {
        let touched = history
            .apply(p, vec![command])
            .expect("step should succeed");
        states.push(timeline(p));
        touched
    };

    let added = step(&mut p, &mut history, add_sixteenth(track, G4, 2 * BAR + 960));
    step(&mut p, &mut history, Command::MoveNotes { notes: vec![c, added[0]], delta_ticks: 240, delta_pitch: 12 });
    step(&mut p, &mut history, Command::ResizeNotes { notes: vec![added[0], e], delta_ticks: 480 });
    step(&mut p, &mut history, Command::DeleteNotes { notes: vec![c, added[0]] });
    step(&mut p, &mut history, Command::MoveNotes { notes: vec![e], delta_ticks: -480, delta_pitch: -4 });

    MixedSequence { project: p, history, state_after_steps: states }
}

#[test]
fn a_mixed_sequence_undoes_and_redoes_step_by_step() {
    let MixedSequence { project: mut p, mut history, state_after_steps: states } = five_mixed_steps();

    // Worked by hand: only E4 is left; it grew to 720 and moved to the clip start as C4.
    assert_eq!(summary(&p), vec![(C4, 2 * BAR, 720, 90)]);

    for expected in states.iter().rev().skip(1) {
        assert!(history.undo(&mut p).expect("undo should succeed").is_some());
        assert_eq!(&timeline(&p), expected);
    }
    assert_eq!(history.undo(&mut p), Ok(None));

    for expected in states.iter().skip(1) {
        assert!(history.redo(&mut p).expect("redo should succeed").is_some());
        assert_eq!(&timeline(&p), expected);
    }
    assert_eq!(history.redo(&mut p), Ok(None));
}

fn undo_everything_then_redo_everything(p: &mut Project, history: &mut History) {
    while history.undo(p).unwrap().is_some() {}
    while history.redo(p).unwrap().is_some() {}
}

#[test]
fn undoing_twice_after_redoing_a_mixed_sequence_leaves_the_state_after_its_third_step() {
    let MixedSequence { project: mut p, mut history, .. } = five_mixed_steps();
    undo_everything_then_redo_everything(&mut p, &mut history);

    // Back in the middle: undo twice, then check the hand-worked state after step 3.
    history.undo(&mut p).unwrap();
    history.undo(&mut p).unwrap();
    assert_eq!(
        summary(&p),
        vec![
            (C5, 2 * BAR + 240, 240, 100),
            (E4, 2 * BAR + 480, 720, 90),
            (G4 + 12, 2 * BAR + 1_200, 720, 100)
        ]
    );
}

#[test]
fn undoing_a_change_of_velocity_gives_every_note_back_its_own() {
    // Two notes hit differently, both set to the same velocity.
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 30), Note::new(E4, 480, SIXTEENTH, 90)]);
    let mut history = History::new();
    let notes = refs(&p);
    let before = timeline(&p);

    history
        .apply(
            &mut p,
            vec![Command::SetVelocities {
                notes: vec![(notes[0], 64), (notes[1], 64)],
            }],
        )
        .expect("64 is in range");
    let after = timeline(&p);
    assert!(after.iter().all(|n| n.velocity == 64));

    assert_eq!(history.undo(&mut p), Ok(Some(notes.clone())), "the notes come back to be selected");
    assert_eq!(timeline(&p), before);
    history.redo(&mut p).expect("redo should succeed");
    assert_eq!(timeline(&p), after);
}

#[test]
fn setting_velocities_to_what_they_already_are_is_not_a_step() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100)]);
    let mut history = History::new();
    let notes = refs(&p);

    let touched = history.apply(
        &mut p,
        vec![Command::SetVelocities {
            notes: vec![(notes[0], 100)],
        }],
    );

    assert_eq!(touched, Ok(vec![]));
    assert_eq!(history.undo(&mut p), Ok(None), "there is nothing to undo");
}

#[test]
fn a_silent_note_made_to_sound_can_be_made_silent_again_by_undo() {
    // A file, or an AI, may hold a note with velocity 0. Whatever a note had, undo gives it back.
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 0)]);
    let mut history = History::new();
    let notes = refs(&p);
    let before = timeline(&p);

    history
        .apply(&mut p, vec![Command::SetVelocities { notes: vec![(notes[0], 64)] }])
        .expect("64 is in range");

    assert_eq!(history.undo(&mut p), Ok(Some(notes)));
    assert_eq!(timeline(&p), before);
}

#[test]
fn undoing_a_quantise_puts_every_note_back_where_it_was() {
    // Each off the grid by a different amount, so no single shift undoes it.
    let (mut p, _) = project_with(vec![
        Note::new(C4, 10, SIXTEENTH, 100),
        Note::new(E4, 230, SIXTEENTH, 100),
        Note::new(C4, 600, SIXTEENTH, 100),
    ]);
    let mut history = History::new();
    let notes = refs(&p);
    let before = timeline(&p);

    history
        .apply(
            &mut p,
            vec![Command::QuantiseNotes {
                notes: notes.clone(),
                step_ticks: SIXTEENTH,
            }],
        )
        .expect("quantising should succeed");
    let after = timeline(&p);
    assert_ne!(after, before);

    assert_eq!(history.undo(&mut p), Ok(Some(notes)), "the notes come back to be selected");
    assert_eq!(timeline(&p), before);
    history.redo(&mut p).expect("redo should succeed");
    assert_eq!(timeline(&p), after);
}

#[test]
fn quantising_notes_that_are_all_on_the_grid_is_not_a_step() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100), Note::new(E4, 480, SIXTEENTH, 100)]);
    let mut history = History::new();
    let notes = refs(&p);

    let touched = history.apply(&mut p, vec![Command::QuantiseNotes { notes, step_ticks: SIXTEENTH }]);

    assert_eq!(touched, Ok(vec![]));
    assert_eq!(history.undo(&mut p), Ok(None), "there is nothing to undo");
}

struct BassLeadAndPad {
    project: Project,
    bass: TrackId,
    lead: TrackId,
    pad: TrackId,
    bass_clip_x: ClipId,
    pad_clip_z: ClipId,
}

/// Three tracks: `Bass` holds clip X (two notes) from bar 1, `Lead` holds
/// nothing, and `Pad` holds clip Z (one note) from bar 1.
fn bass_lead_and_pad() -> BassLeadAndPad {
    let mut p = four_four();
    let bass = p.add_track("Bass");
    let lead = p.add_track("Lead");
    let pad = p.add_track("Pad");
    let x = p.add_clip(Clip::midi(BAR, vec![Note::new(C4, 0, SIXTEENTH, 100), Note::new(E4, BAR / 4, SIXTEENTH, 100)]));
    let z = p.add_clip(Clip::midi(BAR, vec![Note::new(C4, 0, SIXTEENTH, 100)]));
    p.place_clip(bass, x, 0);
    p.place_clip(pad, z, 0);
    BassLeadAndPad { project: p, bass, lead, pad, bass_clip_x: x, pad_clip_z: z }
}

fn next_clip_id(p: &Project) -> ClipId {
    p.clone().add_clip(Clip::midi(BAR, Vec::new()))
}

fn next_track_id(p: &Project) -> TrackId {
    p.clone().add_track("Ghost")
}

fn leave_a_gap_after_the_last_note_id(p: &mut Project, track: TrackId) {
    let added = p.apply(add_sixteenth(track, G4, BAR / 2)).unwrap();
    p.apply(Command::DeleteNotes { notes: added }).unwrap();
}

#[test]
fn undoing_a_clip_change_across_tracks_puts_back_every_clip_id_and_note_id() {
    let BassLeadAndPad { project: mut p, bass, lead, pad, bass_clip_x: x, pad_clip_z: z } = bass_lead_and_pad();
    // A note added to X and taken away again, so X's next note id is past the
    // ids of the notes it holds. Undo must bring that back too.
    leave_a_gap_after_the_last_note_id(&mut p, bass);
    let before = p.clone();

    // The clip added on Lead gets the id the project would give it: taken from
    // a copy, since the change is made to `p`.
    let y_clip = Clip::midi(BAR, vec![Note::new(E4, 0, SIXTEENTH, 100)]);
    let y = next_clip_id(&p);
    let change = Command::RestoreClips {
        tracks: vec![
            (bass, vec![ClipPlacement { clip: x, start_tick: 0 }]),
            (lead, vec![ClipPlacement { clip: y, start_tick: BAR }]),
            (pad, Vec::new()),
        ],
        clips: vec![
            (1, z, None),
            (1, y, Some(y_clip)),
            (0, x, Some(Clip::midi(BAR, vec![Note::new(G4, 0, SIXTEENTH, 100)]))),
        ],
    };

    let mut history = History::new();
    history.apply(&mut p, vec![change]).unwrap();
    let after = p.clone();
    assert!(p.clip(z).is_none(), "Z is removed");
    assert!(p.clip(y).is_some(), "Y is added");

    history.undo(&mut p).unwrap().expect("there was a step to undo");
    assert_eq!(p, before, "every clip is back in its place, with its id, notes and next note id, on every track");

    history.redo(&mut p).unwrap().expect("there was a step to redo");
    assert_eq!(p, after, "redo gives the same clip and note ids again");
}

#[test]
fn a_clip_change_that_leaves_a_track_playing_a_missing_clip_changes_nothing() {
    let BassLeadAndPad { project: mut p, pad_clip_z: z, .. } = bass_lead_and_pad();
    let before = p.clone();
    let mut history = History::new();

    // Z is removed, but Pad still places it.
    let removes_z = Command::RestoreClips {
        tracks: Vec::new(),
        clips: vec![(1, z, None)],
    };
    assert_eq!(history.apply(&mut p, vec![removes_z]), Err(CommandError::ClipsDoNotFit));
    assert_eq!(p, before);
    assert_eq!(history.undo(&mut p), Ok(None), "a change that fails is not a step");
}

#[test]
fn a_track_listed_twice_ends_with_its_last_listing_and_undo_puts_back_its_first() {
    let BassLeadAndPad { project: mut p, bass, bass_clip_x: x, .. } = bass_lead_and_pad();
    let before = p.clone();
    let mut history = History::new();

    // Bass is first emptied, then given X again at bar 2: the later listing is what it ends with.
    let twice = Command::RestoreClips {
        tracks: vec![
            (bass, Vec::new()),
            (bass, vec![ClipPlacement { clip: x, start_tick: BAR }]),
        ],
        clips: Vec::new(),
    };
    history.apply(&mut p, vec![twice]).unwrap();
    assert_eq!(p.tracks()[0].placements, vec![ClipPlacement { clip: x, start_tick: BAR }]);

    history.undo(&mut p).unwrap().expect("there was a step to undo");
    assert_eq!(p, before, "bass has its first placements back, at bar 1");
}

#[test]
fn a_clip_put_past_the_end_of_the_clips_changes_nothing() {
    let BassLeadAndPad { project: mut p, .. } = bass_lead_and_pad();
    let before = p.clone();
    let spare = next_clip_id(&p);
    let mut history = History::new();

    // The clip list holds two clips, so index 5 is past its end.
    let too_far = Command::RestoreClips {
        tracks: Vec::new(),
        clips: vec![(5, spare, Some(Clip::midi(BAR, Vec::new())))],
    };
    assert_eq!(history.apply(&mut p, vec![too_far]), Err(CommandError::ClipsDoNotFit));
    assert_eq!(p, before);
}

#[test]
fn a_restore_naming_a_track_that_is_not_there_changes_nothing() {
    let BassLeadAndPad { project: mut p, .. } = bass_lead_and_pad();
    let before = p.clone();
    let ghost = next_track_id(&p);
    let mut history = History::new();

    let unknown = Command::RestoreClips {
        tracks: vec![(ghost, Vec::new())],
        clips: Vec::new(),
    };
    assert_eq!(history.apply(&mut p, vec![unknown]), Err(CommandError::UnknownTrack(ghost)));
    assert_eq!(p, before);
}

#[test]
fn quantising_to_a_step_of_no_length_is_refused_not_skipped_as_changing_nothing() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100)]);
    let before = p.clone();
    let mut history = History::new();

    for notes in [refs(&p), Vec::new()] {
        let touched = history.apply(&mut p, vec![Command::QuantiseNotes { notes, step_ticks: 0 }]);
        assert_eq!(touched, Err(CommandError::NoStep));
    }
    assert_eq!(p, before);
    assert_eq!(history.undo(&mut p), Ok(None));
}

#[test]
fn each_clip_entry_is_put_in_at_its_index_in_the_list_the_entries_before_it_left() {
    let BassLeadAndPad { project: mut p, pad, pad_clip_z: z, .. } = bass_lead_and_pad();
    let before = p.clone();
    let spare = next_clip_id(&p);
    let last_of_two = (2, spare, Some(Clip::midi(BAR, Vec::new())));

    let after_z_is_gone = Command::RestoreClips {
        tracks: vec![(pad, Vec::new())],
        clips: vec![(1, z, None), last_of_two.clone()],
    };
    assert_eq!(p.apply(after_z_is_gone), Err(CommandError::ClipsDoNotFit), "one clip is left, so 2 is past its end");
    assert_eq!(p, before);

    let beside_z = Command::RestoreClips {
        tracks: vec![(pad, Vec::new())],
        clips: vec![last_of_two],
    };
    p.apply(beside_z).expect("two clips are there, so 2 is their end");
    assert!(p.clip(spare).is_some());
}

#[test]
fn a_clip_entry_with_none_takes_the_clip_out_whatever_its_index_says() {
    let BassLeadAndPad { project: mut p, pad, pad_clip_z: z, .. } = bass_lead_and_pad();

    let far_off = Command::RestoreClips {
        tracks: vec![(pad, Vec::new())],
        clips: vec![(99, z, None)],
    };
    p.apply(far_off).unwrap();

    assert!(p.clip(z).is_none());
}

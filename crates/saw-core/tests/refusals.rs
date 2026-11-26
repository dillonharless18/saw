use saw_core::{ClipId, CommandError, NoteId, NoteRef, TrackId};

const NOTE_3_IN_CLIP_2: NoteRef = NoteRef { clip: ClipId(2), note: NoteId(3) };

fn said(error: CommandError) -> String {
    error.to_string()
}

#[test]
fn no_clip_at_names_the_track_and_the_tick() {
    assert_eq!(said(CommandError::NoClipAt { track: TrackId(1), tick: 7680 }), "no clip on track 1 at tick 7680");
}

#[test]
fn an_unknown_note_is_named_by_its_note_and_clip() {
    assert_eq!(said(CommandError::UnknownNote(NOTE_3_IN_CLIP_2)), "no note 3 in clip 2");
}

#[test]
fn a_note_to_restore_that_is_there_is_named_by_its_note_and_clip() {
    assert_eq!(said(CommandError::NoteExists(NOTE_3_IN_CLIP_2)), "note 3 already exists in clip 2");
}

#[test]
fn out_of_range_names_the_note_or_calls_it_the_new_note() {
    assert_eq!(
        said(CommandError::OutOfRange(Some(NOTE_3_IN_CLIP_2))),
        "note 3 in clip 2 would start outside its clip or the project, or leave MIDI's 0\u{2013}127 pitch/velocity range"
    );
    assert_eq!(
        said(CommandError::OutOfRange(None)),
        "the new note would start outside its clip or the project, or leave MIDI's 0\u{2013}127 pitch/velocity range"
    );
}

#[test]
fn too_short_names_the_note_or_calls_it_the_new_note() {
    assert_eq!(said(CommandError::TooShort(Some(NOTE_3_IN_CLIP_2))), "note 3 in clip 2 would be shorter than one tick");
    assert_eq!(said(CommandError::TooShort(None)), "the new note would be shorter than one tick");
}

#[test]
fn bad_length_states_the_range_and_what_was_given() {
    assert_eq!(said(CommandError::BadLength { bars: 0 }), "a project must be 1 to 999 bars long (got 0)");
}

#[test]
fn bad_tempo_states_the_range() {
    assert_eq!(said(CommandError::BadTempo), "the tempo must be 20 to 300 bpm");
}

#[test]
fn no_step_says_a_step_needs_a_length() {
    assert_eq!(said(CommandError::NoStep), "notes cannot be quantised to a step of no length");
}

#[test]
fn clips_that_do_not_fit_say_how() {
    assert_eq!(
        said(CommandError::ClipsDoNotFit),
        "the clips do not fit the project: a track would play a clip that is not there, or a clip would go past the end of the clips"
    );
}

#[test]
fn a_blank_track_name_is_refused_as_no_name() {
    assert_eq!(said(CommandError::BadTrackName { name: "  ".into() }), "a track needs a name");
    assert_eq!(said(CommandError::BadTrackName { name: String::new() }), "a track needs a name");
}

#[test]
fn a_taken_track_name_is_quoted_without_its_space() {
    assert_eq!(said(CommandError::BadTrackName { name: "  Bass ".into() }), "there is already a track called \"Bass\"");
}

#[test]
fn an_unknown_track_is_named_by_its_id() {
    assert_eq!(said(CommandError::UnknownTrack(TrackId(99))), "there is no track 99");
}

#[test]
fn a_track_to_restore_that_is_there_is_named_by_its_id() {
    assert_eq!(said(CommandError::TrackExists(TrackId(5))), "track 5 is already there");
}

#[test]
fn the_last_track_refusal_says_a_project_keeps_one() {
    assert_eq!(said(CommandError::LastTrack), "a project keeps at least one track");
}

#[test]
fn a_sound_change_with_notes_says_why_and_what_to_do_instead() {
    assert_eq!(
        said(CommandError::SoundChangeNeedsNoNotes { track: TrackId(1) }),
        "a track's sound can only be changed to or from the drum kit while the track has no notes: its notes would mean something else. Delete its notes first, or add a new track"
    );
}

#[test]
fn a_bad_volume_says_the_fader_runs_from_0_to_1() {
    assert_eq!(said(CommandError::BadVolume), "a track's volume is from 0 (silent) to 1");
}

#[test]
fn not_a_pad_names_the_note_and_lists_every_pad_with_its_pitch() {
    let pads = "kick C2, snare C#2, clap D2, low tom D#2, mid tom E2, high tom F2, closed hat F#2, open hat G2";
    assert_eq!(
        said(CommandError::NotAPad(None)),
        format!("the new note would be on a drum track, which takes only hits on its pads: {pads}")
    );
    assert_eq!(
        said(CommandError::NotAPad(Some(NOTE_3_IN_CLIP_2))),
        format!("note 3 in clip 2 would be on a drum track, which takes only hits on its pads: {pads}")
    );
}

#[test]
fn a_bad_loop_says_what_a_loop_must_be_and_what_was_given() {
    assert_eq!(
        said(CommandError::BadLoop { start_tick: 3840, end_tick: 0, length_ticks: 15360 }),
        "a loop must have its end after its start and lie inside the project (ticks 0 to 15360); got 3840 to 0"
    );
}

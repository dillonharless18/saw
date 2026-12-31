use crate::common;

use common::{BAR, C4, E4, FIXTURE_CLIP_START, SIXTEENTH, project_with, refs, summary, two_clips_with_a_gap};
use saw_core::{Clip, ClipEdge, Command, CommandError, Lyric, MAX_TRANSFORM_OPERATIONS, Note, NoteRef, NotesTransform, RegionError, Session, Transform, TransformError, TransformTarget};

const G4: u8 = 67;
const QUARTER: u64 = 960;
const BAR_3: u64 = FIXTURE_CLIP_START;
const A_FIFTH_IN_SEMITONES: i32 = 7;

fn synth_with_c4_e4_in_bar_3_and_g4_in_bar_4() -> Session {
    session_with(vec![
        Note::new(C4, 0, QUARTER, 100),
        Note::new(E4, QUARTER, QUARTER, 80),
        Note::new(G4, BAR, QUARTER, 60),
    ])
}

fn session_with(notes: Vec<Note>) -> Session {
    Session::new(project_with(notes).0)
}

fn bar(n: u32) -> TransformTarget<'static> {
    TransformTarget::Bars { track: "Synth", start_bar: n, end_bar: n, pitches: "" }
}

fn as_if_accepted(s: &Session) -> Vec<(u8, u64, u64, u8)> {
    summary(&s.audible())
}

fn velocities_if_accepted(s: &Session) -> Vec<u8> {
    as_if_accepted(s).iter().map(|n| n.3).collect()
}

#[test]
fn transposing_the_notes_of_a_bar_proposes_them_moved_and_changes_nothing_yet() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let before = summary(s.project());

    let proposal = s.transform_notes(bar(3), Transform::Transpose { semitones: A_FIFTH_IN_SEMITONES }).unwrap();

    let variation = &proposal.variations[0];
    assert_eq!((variation.parts[0].removed.len(), variation.parts[0].added.len()), (2, 2), "the two notes of bar 3");
    assert_eq!(summary(s.project()), before, "the project is as it was");
    assert_eq!(
        as_if_accepted(&s),
        vec![(G4, BAR_3, QUARTER, 100), (E4 + 7, BAR_3 + QUARTER, QUARTER, 80), (G4, BAR_3 + BAR, QUARTER, 60)],
        "bar 3 is a fifth up; bar 4 is untouched"
    );
}

#[test]
fn accepting_a_transform_is_one_undo_step() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let before = summary(s.project());
    let id = s.transform_notes(bar(3), Transform::Transpose { semitones: -12 }).unwrap().id;

    s.accept(id).unwrap().expect("the proposal was the open one");
    assert_eq!(summary(s.project())[0], (C4 - 12, BAR_3, QUARTER, 100));

    s.undo().unwrap();
    assert_eq!(summary(s.project()), before);
}

#[test]
fn the_notes_given_are_the_only_ones_transformed_and_the_rest_keep_their_identity() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let all = refs(s.project());
    let just_e4 = [all[1]];

    let id = s.transform_notes(TransformTarget::Notes(&just_e4), Transform::Transpose { semitones: 1 }).unwrap().id;
    s.accept(id).unwrap();

    let after = refs(s.project());
    assert!(after.contains(&all[0]) && after.contains(&all[2]), "C4 and G4 are the same notes as before");
    assert_eq!(summary(s.project())[1].0, E4 + 1);
}

#[test]
fn quantising_moves_the_notes_that_are_off_the_grid_by_the_rule_of_the_q_key() {
    let on_the_grid = Note::new(C4, 0, SIXTEENTH, 100);
    let a_little_late = Note::new(E4, 250, SIXTEENTH, 100);
    let exactly_halfway_goes_later = Note::new(G4, 600, SIXTEENTH, 100);
    let in_the_clips_last_half_step_goes_back = Note::new(C4, 2 * BAR - 10, SIXTEENTH, 100);
    let mut s = session_with(vec![on_the_grid, a_little_late, exactly_halfway_goes_later, in_the_clips_last_half_step_goes_back]);

    s.transform_notes(TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 4, pitches: "" }, Transform::Quantise { step_ticks: SIXTEENTH })
        .unwrap();

    let starts: Vec<u64> = as_if_accepted(&s).iter().map(|n| n.1 - BAR_3).collect();
    assert_eq!(starts, [0, 240, 720, 2 * BAR - SIXTEENTH]);
}

#[test]
fn every_note_asked_for_is_in_the_proposal_so_accepting_hands_them_all_back() {
    let only_the_e4_off_the_grid = vec![
        Note::new(C4, 0, SIXTEENTH, 100),
        Note::new(E4, 250, SIXTEENTH, 100),
        Note::new(G4, 480, SIXTEENTH, 100),
    ];
    let mut s = session_with(only_the_e4_off_the_grid);

    let proposal = s.transform_notes(bar(3), Transform::Quantise { step_ticks: SIXTEENTH }).unwrap();
    assert_eq!((proposal.picked_ignoring_locks()[0].removed.len(), proposal.picked_ignoring_locks()[0].added.len()), (3, 3));
    let id = proposal.id;

    let accepted = s.accept(id).unwrap().expect("the proposal was the open one");
    assert_eq!(accepted.len(), 3, "the app selects what accepting returns, so \"now down an octave\" still means all three");
    assert_eq!(accepted, refs(s.project()));
}

#[test]
fn a_note_that_plays_in_two_places_is_transformed_once() {
    let mut p = saw_core::Project::new(120.0, saw_core::TimeSignature::new(4, 4));
    let clip = p.add_clip(Clip::midi(BAR, vec![Note::new(C4, 0, QUARTER, 100)]));
    let track = p.add_track("Synth");
    p.place_clip(track, clip, 0);
    p.place_clip(track, clip, BAR);
    let mut s = Session::new(p);
    assert_eq!(summary(s.project()).len(), 2, "one clip of one note, placed at bars 1 and 2, is heard twice");

    let target = TransformTarget::Bars { track: "Synth", start_bar: 1, end_bar: 2, pitches: "" };
    let id = s.transform_notes(target, Transform::Transpose { semitones: 2 }).unwrap().id;
    s.accept(id).unwrap();

    assert_eq!(
        summary(s.project()),
        vec![(C4 + 2, 0, QUARTER, 100), (C4 + 2, BAR, QUARTER, 100)],
        "still one note, heard twice, a tone up"
    );
}

#[test]
fn a_silent_note_stays_silent_when_velocities_are_scaled() {
    let mut s = session_with(vec![Note::new(C4, 0, QUARTER, 0), Note::new(E4, QUARTER, QUARTER, 80)]);

    s.transform_notes(bar(3), Transform::ScaleVelocity { percent: 200 }).unwrap();

    let velocities = velocities_if_accepted(&s);
    assert_eq!(velocities, [0, 127]);
}

#[test]
fn a_bad_value_is_what_is_reported_even_where_there_are_no_notes() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let (empty_bar_1, a_velocity_no_note_can_have) = (bar(1), 200);
    let refusal = s.transform_notes(empty_bar_1, Transform::SetVelocity { velocity: a_velocity_no_note_can_have }).unwrap_err();
    assert_eq!(refusal, TransformError::BadVelocity { velocity: 200 });
}

#[test]
fn setting_the_velocity_gives_every_note_that_number() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();

    s.transform_notes(bar(3), Transform::SetVelocity { velocity: 64 }).unwrap();

    let velocities = velocities_if_accepted(&s);
    assert_eq!(velocities, [64, 64, 60], "bar 3 at 64; bar 4 as it was");
}

#[test]
fn scaling_the_velocity_keeps_the_notes_in_proportion_and_within_what_a_note_can_have() {
    let loud = Note::new(C4, 0, QUARTER, 120);
    let middling = Note::new(E4, QUARTER, QUARTER, 80);
    let nearly_silent = Note::new(G4, 2 * QUARTER, QUARTER, 1);
    let mut s = session_with(vec![loud, middling, nearly_silent]);

    s.transform_notes(bar(3), Transform::ScaleVelocity { percent: 50 }).unwrap();
    let halved = velocities_if_accepted(&s);
    assert_eq!(halved, [60, 40, 1], "half as loud, and never silent");

    s.transform_notes(bar(3), Transform::ScaleVelocity { percent: 150 }).unwrap();
    let louder = velocities_if_accepted(&s);
    assert_eq!(louder, [127, 120, 2], "half as loud again, and never past the loudest (1 and a half rounds to 2)");
}

#[test]
fn changing_the_velocity_by_an_amount_keeps_the_differences_and_stops_each_note_at_the_loudest() {
    let mut s = session_with(vec![Note::new(C4, 0, QUARTER, 60), Note::new(E4, QUARTER, QUARTER, 122)]);

    s.transform_notes(bar(3), Transform::ChangeVelocity { amount: 10 }).unwrap();

    assert_eq!(velocities_if_accepted(&s), [70, 127]);
}

#[test]
fn changing_the_velocity_down_stops_a_note_at_the_quietest_that_still_sounds() {
    let mut s = session_with(vec![Note::new(C4, 0, QUARTER, 5)]);

    s.transform_notes(bar(3), Transform::ChangeVelocity { amount: -10 }).unwrap();

    assert_eq!(velocities_if_accepted(&s), [1]);
}

#[test]
fn changing_the_velocity_of_notes_all_at_the_loudest_up_is_refused_as_changing_nothing() {
    let mut s = session_with(vec![Note::new(C4, 0, QUARTER, 127), Note::new(E4, QUARTER, QUARTER, 127)]);

    let refusal = s.transform_notes(bar(3), Transform::ChangeVelocity { amount: 10 }).unwrap_err();

    assert_eq!(refusal, TransformError::NothingToChange);
    assert!(s.proposal().is_none());
}

#[test]
fn changing_the_velocity_of_notes_all_at_the_quietest_down_is_refused_as_changing_nothing() {
    let mut s = session_with(vec![Note::new(C4, 0, QUARTER, 1), Note::new(E4, QUARTER, QUARTER, 1)]);

    let refusal = s.transform_notes(bar(3), Transform::ChangeVelocity { amount: -10 }).unwrap_err();

    assert_eq!(refusal, TransformError::NothingToChange);
    assert!(s.proposal().is_none());
}

#[test]
fn a_transform_replaces_an_open_proposal_with_one_of_its_own() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let first = s.transform_notes(bar(3), Transform::Transpose { semitones: 2 }).unwrap().id;

    let second = s.transform_notes(bar(4), Transform::SetVelocity { velocity: 90 }).unwrap();

    assert_ne!(second.id, first);
    assert_eq!(second.variations.len(), 1);
    assert_eq!(as_if_accepted(&s)[0].0, C4, "the first proposal's transpose is gone");
}

#[test]
fn a_transform_that_cannot_be_made_explains_itself_and_changes_nothing() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let open = s.transform_notes(bar(3), Transform::Transpose { semitones: 2 }).unwrap().id;
    let state = (summary(s.project()), as_if_accepted(&s));
    let e4 = [refs(s.project())[1]];
    let gone = [NoteRef { note: saw_core::NoteId(99), ..e4[0] }];

    let refusals: Vec<(TransformTarget, Transform, &str)> = vec![
        (bar(3), Transform::Transpose { semitones: 80 }, "above the highest note"),
        (bar(3), Transform::Transpose { semitones: -80 }, "below the lowest note"),
        (bar(3), Transform::Transpose { semitones: 0 }, "nothing would change"),
        (bar(3), Transform::Quantise { step_ticks: 0 }, "step"),
        (bar(3), Transform::Quantise { step_ticks: QUARTER }, "nothing would change"),
        (bar(3), Transform::SetVelocity { velocity: 0 }, "1 to 127"),
        (bar(3), Transform::SetVelocity { velocity: 128 }, "1 to 127"),
        (bar(3), Transform::ScaleVelocity { percent: 0 }, "percent"),
        (bar(1), Transform::Transpose { semitones: 2 }, "no notes"),
        (TransformTarget::Notes(&[]), Transform::Transpose { semitones: 2 }, "no notes"),
        (TransformTarget::Notes(&gone), Transform::Transpose { semitones: 2 }, "no longer"),
        (TransformTarget::Bars { track: "Bass", start_bar: 3, end_bar: 3, pitches: "" }, Transform::Transpose { semitones: 2 }, "\"Synth\""),
        (TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 9, pitches: "" }, Transform::Transpose { semitones: 2 }, "4 bars"),
        (TransformTarget::Bars { track: "Synth", start_bar: 4, end_bar: 3, pitches: "" }, Transform::Transpose { semitones: 2 }, "bar"),
    ];
    for (target, transform, says) in refusals {
        let refusal = s.transform_notes(target, transform).unwrap_err().to_string();
        assert!(refusal.contains(says), "{transform:?}: \"{refusal}\" should say \"{says}\"");
        assert_eq!((summary(s.project()), as_if_accepted(&s)), state, "{transform:?} changed something");
        assert_eq!(s.proposal().map(|p| p.id), Some(open), "{transform:?} closed the open proposal");
    }
}

#[test]
fn a_transpose_off_the_top_names_the_note_that_would_not_fit() {
    let mut s = session_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(120, QUARTER, QUARTER, 100)]);

    let refusal = s.transform_notes(bar(3), Transform::Transpose { semitones: 12 }).unwrap_err();

    assert!(matches!(refusal, TransformError::OutOfRange { .. }), "{refusal:?}");
    let said = refusal.to_string();
    assert!(said.contains("C9") && said.contains("3.2.000"), "names the C9 at beat 2 of bar 3: {said}");
}

#[test]
fn notes_on_two_tracks_cannot_be_transformed_together() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100)]);
    let bass = p.add_track("Bass");
    let clip = p.add_clip(Clip::midi(BAR, vec![Note::new(36, 0, QUARTER, 100)]));
    p.place_clip(bass, clip, 0);
    let both = refs(&p);
    let mut s = Session::new(p);

    let refusal = s.transform_notes(TransformTarget::Notes(&both), Transform::Transpose { semitones: 2 }).unwrap_err();

    assert_eq!(refusal, TransformError::SeveralTracks);
}

#[test]
fn a_hand_edit_discards_a_proposed_transform_like_any_other_proposal() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    s.transform_notes(bar(3), Transform::Transpose { semitones: 2 }).unwrap();
    let c4 = refs(s.project())[0];

    s.edit(vec![Command::DeleteNotes { notes: vec![c4] }]).unwrap();

    assert!(s.proposal().is_none());
}

const EIGHTH: i64 = 480;

#[test]
fn notes_are_moved_later_or_earlier_together_and_keep_everything_else() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();

    s.transform_notes(bar(3), Transform::Move { ticks: EIGHTH }).unwrap();
    assert_eq!(
        as_if_accepted(&s),
        vec![
            (C4, BAR_3 + 480, QUARTER, 100),
            (E4, BAR_3 + QUARTER + 480, QUARTER, 80),
            (G4, BAR_3 + BAR, QUARTER, 60)
        ],
        "bar 3's two notes an eighth later; bar 4's is untouched"
    );

    s.transform_notes(bar(4), Transform::Move { ticks: -EIGHTH }).unwrap();
    assert_eq!(as_if_accepted(&s)[2], (G4, BAR_3 + BAR - 480, QUARTER, 60), "and a move earlier can cross into the bar before");
}

#[test]
fn a_move_that_would_take_a_note_out_of_the_project_is_refused_with_where_and_what_to_do() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();

    let too_early = s.transform_notes(bar(3), Transform::Move { ticks: -(BAR_3 as i64) - 1 }).unwrap_err();
    assert_eq!(too_early, TransformError::BeforeTheStart { position: "3.1.000".to_string() });
    assert!(too_early.to_string().contains("before the start of the project"), "{too_early}");

    let too_late = s.transform_notes(bar(4), Transform::Move { ticks: 100 * BAR as i64 }).unwrap_err();
    assert!(matches!(too_late, TransformError::PastTheEnd { .. }), "{too_late}");
    assert!(too_late.to_string().contains("Move by less, or make the project longer with set_project first"), "{too_late}");
    assert!(s.proposal().is_none());
}

#[test]
fn a_move_of_nothing_is_nothing_to_change() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    assert_eq!(s.transform_notes(bar(3), Transform::Move { ticks: 0 }), Err(TransformError::NothingToChange));
}

#[test]
fn notes_are_all_given_one_length_or_made_a_share_of_their_own() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();

    s.transform_notes(bar(3), Transform::SetLength { ticks: SIXTEENTH }).unwrap();
    assert_eq!(as_if_accepted(&s)[..2], [(C4, BAR_3, SIXTEENTH, 100), (E4, BAR_3 + QUARTER, SIXTEENTH, 80)]);

    s.transform_notes(bar(3), Transform::ScaleLength { percent: 50 }).unwrap();
    assert_eq!(as_if_accepted(&s)[..2], [(C4, BAR_3, QUARTER / 2, 100), (E4, BAR_3 + QUARTER, QUARTER / 2, 80)]);
    assert_eq!(as_if_accepted(&s)[2], (G4, BAR_3 + BAR, QUARTER, 60), "bar 4 is untouched");
}

#[test]
fn a_note_is_never_scaled_to_nothing_and_a_length_of_nothing_is_refused() {
    let mut s = session_with(vec![Note::new(C4, 0, 1, 100)]);

    s.transform_notes(bar(3), Transform::ScaleLength { percent: 200 }).unwrap();
    assert_eq!(as_if_accepted(&s), vec![(C4, BAR_3, 2, 100)]);
    assert_eq!(
        s.transform_notes(bar(3), Transform::ScaleLength { percent: 50 }),
        Err(TransformError::NothingToChange),
        "half of one tick is still one tick"
    );

    let no_length = s.transform_notes(bar(3), Transform::SetLength { ticks: 0 }).unwrap_err();
    assert_eq!(no_length, TransformError::NoLength);
    let no_percent = s.transform_notes(bar(3), Transform::ScaleLength { percent: 0 }).unwrap_err();
    assert!(no_percent.to_string().contains("must be above 0"), "{no_percent}");
}

#[test]
fn a_move_or_a_change_of_length_is_one_undo_step_once_accepted() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let before = summary(s.project());
    let id = s.transform_notes(bar(3), Transform::Move { ticks: EIGHTH }).unwrap().id;

    s.accept(id).unwrap();
    assert_ne!(summary(s.project()), before);
    s.undo().unwrap();

    assert_eq!(summary(s.project()), before);
}

#[test]
fn a_move_that_would_take_a_note_out_of_its_clip_is_refused_in_words_the_model_can_act_on() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let a_quarter_before_the_clip_at_bar_3_still_in_the_project = -(QUARTER as i64);

    let refused = s
        .transform_notes(bar(3), Transform::Move { ticks: a_quarter_before_the_clip_at_bar_3_still_in_the_project })
        .unwrap_err();

    assert_eq!(
        refused,
        TransformError::OutOfItsClip { position: at_3_1(), clip: String::new(), edge: ClipEdge::Start { bar: 3 } }
    );
    assert!(refused.to_string().contains("the note at 3.1.000 would leave its clip, which starts at bar 3. Move by less"), "{refused}");
}

fn verse_in_bars_3_and_4_and_chorus_in_bars_7_and_8() -> Session {
    let (project, _) = two_clips_with_a_gap(vec![Note::new(C4, BAR, QUARTER, 100)], vec![Note::new(E4, 0, QUARTER, 80)]);
    Session::new(project)
}

#[test]
fn a_move_past_the_end_of_its_clip_is_refused_naming_the_clip_and_its_last_bar() {
    let mut s = verse_in_bars_3_and_4_and_chorus_in_bars_7_and_8();
    let a_bar_later_into_the_gap = BAR as i64;

    let refused = s.transform_notes(bar(4), Transform::Move { ticks: a_bar_later_into_the_gap }).unwrap_err();

    assert_eq!(
        refused,
        TransformError::OutOfItsClip { position: "4.1.000".into(), clip: "Verse".into(), edge: ClipEdge::End { bar: 4 } }
    );
    assert_eq!(
        refused.to_string(),
        "nothing was proposed: the note at 4.1.000 would leave the clip \"Verse\", which ends at bar 4. Move by less, or \
         write the notes where they should go with write_notes."
    );
}

#[test]
fn a_move_before_the_start_of_its_clip_is_refused_naming_the_clip_and_its_first_bar() {
    let mut s = verse_in_bars_3_and_4_and_chorus_in_bars_7_and_8();
    let a_sixteenth_earlier_into_the_gap = -(SIXTEENTH as i64);

    let refused = s.transform_notes(bar(7), Transform::Move { ticks: a_sixteenth_earlier_into_the_gap }).unwrap_err();

    assert_eq!(
        refused,
        TransformError::OutOfItsClip { position: "7.1.000".into(), clip: "Chorus".into(), edge: ClipEdge::Start { bar: 7 } }
    );
}

#[test]
fn the_selected_notes_are_moved_as_the_notes_of_a_bar_are() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let selected = [refs(s.project())[1]];

    s.transform_notes(TransformTarget::Notes(&selected), Transform::Move { ticks: EIGHTH }).unwrap();

    assert_eq!(as_if_accepted(&s)[..2], [(C4, BAR_3, QUARTER, 100), (E4, BAR_3 + QUARTER + 480, QUARTER, 80)]);
}

#[test]
fn notes_are_made_longer_or_shorter_by_an_amount_each_from_its_own_length() {
    let mut s = session_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(E4, QUARTER, 2 * QUARTER, 100)]);

    s.transform_notes(bar(3), Transform::ChangeLength { ticks: SIXTEENTH as i64 }).unwrap();
    assert_eq!(
        as_if_accepted(&s),
        vec![(C4, BAR_3, QUARTER + SIXTEENTH, 100), (E4, BAR_3 + QUARTER, 2 * QUARTER + SIXTEENTH, 100)]
    );

    s.transform_notes(bar(3), Transform::ChangeLength { ticks: -(SIXTEENTH as i64) }).unwrap();
    assert_eq!(as_if_accepted(&s)[0], (C4, BAR_3, QUARTER - SIXTEENTH, 100));

    let too_short = s.transform_notes(bar(3), Transform::ChangeLength { ticks: -(QUARTER as i64) }).unwrap_err();
    assert_eq!(too_short, TransformError::TooShort { position: "3.1.000".to_string() });
    assert!(too_short.to_string().contains("Shorten by less"), "{too_short}");
}

#[test]
fn a_change_of_length_is_refused_on_a_drum_track_where_it_would_change_nothing() {
    let mut s = Session::new(saw_core::Project::empty_with_track_named("Synth", saw_core::TimeSignature::new(4, 4)));
    s.edit(vec![Command::AddTrack { name: "Drums".to_string(), kind: saw_core::TrackKind::Instrument(saw_core::Sound::DrumKit) }]).unwrap();
    let drums = s.project().tracks()[1].id;
    let kick = saw_core::Pad::Kick.pitch();
    s.edit(vec![Command::AddNote { track: drums, pitch: kick, start_tick: 0, duration_ticks: SIXTEENTH, velocity: 100, lyric: Lyric::NONE }]).unwrap();
    let hits = TransformTarget::Bars { track: "Drums", start_bar: 1, end_bar: 1, pitches: "" };

    for of_length in [
        Transform::SetLength { ticks: QUARTER },
        Transform::ScaleLength { percent: 50 },
        Transform::ChangeLength { ticks: SIXTEENTH as i64 },
        Transform::SnapEnds { step_ticks: SIXTEENTH },
    ] {
        let refused = s.transform_notes(hits, of_length).unwrap_err();
        assert_eq!(refused, TransformError::LengthOnDrums, "{of_length:?}");
    }
    s.transform_notes(hits, Transform::Move { ticks: SIXTEENTH as i64 }).expect("a move is still a move");
}

#[test]
fn a_change_of_length_is_one_undo_step_once_accepted() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let before = summary(s.project());
    let id = s.transform_notes(bar(3), Transform::ScaleLength { percent: 50 }).unwrap().id;

    s.accept(id).unwrap();
    s.undo().unwrap();

    assert_eq!(summary(s.project()), before);
}

fn session_from_bar_1_with(notes: Vec<Note>) -> Session {
    Session::new(common::one_clip_project(Clip::midi(BAR, notes), 0).project)
}

fn ends_if_accepted(s: &Session) -> Vec<(u64, u64)> {
    as_if_accepted(s).iter().map(|n| (n.1, n.1 + n.2)).collect()
}

const AT_1_2_100: u64 = QUARTER + 100;

#[test]
fn snapping_the_ends_moves_each_end_to_the_nearest_line_of_the_step_and_keeps_the_start() {
    let mut s = session_from_bar_1_with(vec![Note::new(C4, 0, AT_1_2_100, 100)]);

    s.transform_notes(bar(1), Transform::SnapEnds { step_ticks: SIXTEENTH }).unwrap();

    assert_eq!(ends_if_accepted(&s), [(0, QUARTER)], "from 1.1.000 to 1.2.000");
}

#[test]
fn an_end_that_would_land_on_or_before_its_start_goes_to_the_first_line_after_the_start() {
    let mut s = session_from_bar_1_with(vec![Note::new(C4, 10, 90, 100)]);

    s.transform_notes(bar(1), Transform::SnapEnds { step_ticks: SIXTEENTH }).unwrap();

    assert_eq!(ends_if_accepted(&s), [(10, SIXTEENTH)], "from 1.1.010 to 1.1.240, not 1.1.000");
}

#[test]
fn snapping_ends_that_are_all_on_a_line_already_is_refused_as_changing_nothing() {
    let mut s = session_from_bar_1_with(vec![Note::new(C4, 0, common::EIGHTH, 100), Note::new(E4, 100, 3 * common::EIGHTH - 100, 100)]);

    let refusal = s.transform_notes(bar(1), Transform::SnapEnds { step_ticks: common::EIGHTH }).unwrap_err();

    assert_eq!(refusal, TransformError::NothingToChange);
    assert!(s.proposal().is_none());
}

#[test]
fn a_note_that_plays_in_two_places_has_its_end_snapped_where_it_is_first_heard_among_those_named() {
    let seven_eight = saw_core::TimeSignature::new(7, 8);
    let bar_of_7_8 = seven_eight.ticks_per_bar();
    let mut p = saw_core::Project::new(120.0, seven_eight);
    let clip = p.add_clip(Clip::midi(bar_of_7_8, vec![Note::new(C4, 0, 1_000, 100)]));
    let track = p.add_track("Synth");
    p.place_clip(track, clip, 0);
    p.place_clip(track, clip, bar_of_7_8);
    let mut s = Session::new(p);

    s.transform_notes(bar(2), Transform::SnapEnds { step_ticks: QUARTER }).unwrap();

    let length_the_bar_2_hearing_needs = 5 * QUARTER - bar_of_7_8;
    assert_eq!(
        ends_if_accepted(&s),
        [(0, length_the_bar_2_hearing_needs), (bar_of_7_8, 5 * QUARTER)],
        "the bar-2 hearing ends on the nearest quarter line, and the one note gets that length"
    );
}

#[test]
fn snapping_ends_to_a_step_of_nothing_is_refused_before_the_notes_are_looked_at() {
    let mut s = session_from_bar_1_with(vec![]);

    assert_eq!(s.transform_notes(bar(1), Transform::SnapEnds { step_ticks: 0 }), Err(TransformError::NoStep));
}

fn words(refusal: TransformError) -> String {
    refusal.to_string()
}

fn at_3_1() -> String {
    "3.1.000".to_string()
}

#[test]
fn every_refusal_of_the_notes_asked_about_is_worded_exactly() {
    assert_eq!(words(TransformError::NoNotes), "nothing was proposed: there are no notes there to change");
    assert_eq!(
        words(TransformError::NotThere),
        "nothing was proposed: one of those notes is no longer in the project. Read the bars again and name them by track and bars."
    );
    assert_eq!(
        words(TransformError::SeveralTracks),
        "nothing was proposed: those notes are on more than one track; change one track at a time"
    );
    assert_eq!(
        words(TransformError::UnknownTrack { name: "Keys".into(), known: vec!["Synth".into(), "Bass".into()] }),
        "nothing was proposed: there is no track named \"Keys\". The tracks are: \"Synth\", \"Bass\"."
    );
    assert_eq!(
        words(TransformError::UnknownTrack { name: "Keys".into(), known: vec![] }),
        "nothing was proposed: there is no track named \"Keys\". There are no tracks."
    );
    assert_eq!(
        words(TransformError::Region(RegionError::BadBarRange { start_bar: 4, end_bar: 3 })),
        "nothing was proposed: bad bar range: start_bar 4, end_bar 3. Bars count from 1 and end_bar must not be before start_bar."
    );
    assert_eq!(
        words(TransformError::BeyondProject { bars: "bars 3 to 9".into(), length_bars: 4 }),
        "nothing was proposed: bars 3 to 9 reaches beyond the end of the project, which is 4 bars long"
    );
    assert_eq!(
        words(TransformError::BeyondProject { bars: "bar 2".into(), length_bars: 1 }),
        "nothing was proposed: bar 2 reaches beyond the end of the project, which is 1 bar long"
    );
}

#[test]
fn every_refusal_of_a_value_is_worded_exactly() {
    assert_eq!(words(TransformError::NoStep), "nothing was proposed: the step to snap to has no length");
    assert_eq!(words(TransformError::BadVelocity { velocity: 0 }), "nothing was proposed: a velocity is 1 to 127 (got 0)");
    assert_eq!(
        words(TransformError::BadPercent),
        "nothing was proposed: the percent to scale velocities by must be above 0 (100 leaves them as they are)"
    );
    assert_eq!(words(TransformError::NoLength), "nothing was proposed: a note is at least one tick long");
    assert_eq!(
        words(TransformError::BadLengthPercent),
        "nothing was proposed: the percent to scale lengths by must be above 0 (100 leaves them as they are)"
    );
}

#[test]
fn every_refusal_of_a_note_that_would_not_fit_is_worded_exactly() {
    assert_eq!(
        words(TransformError::OutOfRange { note: "C9".into(), position: "3.2.000".into(), above: true }),
        "nothing was proposed: that would take C9 at 3.2.000 above the highest note there is (G9). Transpose by less, or leave \
         that note out."
    );
    assert_eq!(
        words(TransformError::OutOfRange { note: "C0".into(), position: at_3_1(), above: false }),
        "nothing was proposed: that would take C0 at 3.1.000 below the lowest note there is (C-1). Transpose by less, or leave \
         that note out."
    );
    assert_eq!(
        words(TransformError::BeforeTheStart { position: at_3_1() }),
        "nothing was proposed: that would move the note at 3.1.000 to before the start of the project. Move by less, or leave \
         that note out."
    );
    assert_eq!(
        words(TransformError::PastTheEnd { position: at_3_1(), length_bars: 4 }),
        "nothing was proposed: that would move the note at 3.1.000 past the end of the project, which is 4 bars long. Move by \
         less, or make the project longer with set_project first."
    );
    assert_eq!(
        words(TransformError::PastTheEnd { position: at_3_1(), length_bars: 1 }),
        "nothing was proposed: that would move the note at 3.1.000 past the end of the project, which is 1 bar long. Move by \
         less, or make the project longer with set_project first."
    );
    assert_eq!(
        words(TransformError::OutOfItsClip { position: at_3_1(), clip: "Verse".into(), edge: ClipEdge::End { bar: 8 } }),
        "nothing was proposed: the note at 3.1.000 would leave the clip \"Verse\", which ends at bar 8. Move by less, or \
         write the notes where they should go with write_notes."
    );
    assert_eq!(
        words(TransformError::OutOfItsClip { position: at_3_1(), clip: "Verse".into(), edge: ClipEdge::Start { bar: 5 } }),
        "nothing was proposed: the note at 3.1.000 would leave the clip \"Verse\", which starts at bar 5. Move by less, or \
         write the notes where they should go with write_notes."
    );
    assert_eq!(
        words(TransformError::OutOfItsClip { position: at_3_1(), clip: String::new(), edge: ClipEdge::End { bar: 4 } }),
        "nothing was proposed: the note at 3.1.000 would leave its clip, which ends at bar 4. Move by less, or write the \
         notes where they should go with write_notes."
    );
    assert_eq!(
        words(TransformError::PastTheLastPad {
            hit: "snare".into(),
            position: at_3_1(),
            above: false,
        }),
        "nothing was proposed: that would take the snare at 3.1.000 past the bottom pad, the kick. Shift by fewer pads, or \
         leave that hit out."
    );
    assert_eq!(
        words(TransformError::TooShort { position: at_3_1() }),
        "nothing was proposed: that would leave the note at 3.1.000 no length at all. Shorten by less, or leave that note out."
    );
    assert_eq!(
        words(TransformError::Refused { position: at_3_1(), reason: CommandError::BadTempo }),
        "nothing was proposed: the note at 3.1.000 was refused: the tempo must be 20 to 300 bpm"
    );
}

#[test]
fn every_refusal_of_a_change_that_is_no_change_is_worded_exactly() {
    assert_eq!(
        words(TransformError::DrumTrack),
        "nothing was proposed: those are hits on a drum track, and a hit is not transposed: each is a pad, not a pitch. To \
         move hits to other pads, use shift_pad, which moves each hit a number of pads up or down the kit."
    );
    assert_eq!(
        words(TransformError::PadsOnPitches),
        "nothing was proposed: those are notes on a track of pitches, not hits on a drum kit's pads, so there is no next \
         pad to move them to. To move them up or down, use transpose."
    );
    assert_eq!(
        words(TransformError::LengthOnDrums),
        "nothing was proposed: those are hits on a drum track, and a hit's length changes nothing: the pad sounds the same \
         however long the note. To make a beat tighter or looser, change which hits there are or how hard they are hit."
    );
    assert_eq!(
        words(TransformError::NothingToChange),
        "nothing was proposed: nothing would change: the notes are already as that would leave them"
    );
}

#[test]
fn too_many_notes_says_nothing_was_proposed_once() {
    assert_eq!(
        words(TransformError::TooManyNotes { gained: 24_900, max: 20_000 }),
        "nothing was proposed: a proposal adds at most 20000 notes more than it takes away, and this \
         one would add 24900. Propose fewer bars, or fewer copies, at a time."
    );
}

#[test]
fn many_notes_are_transformed_by_bar_or_by_reference_and_described_without_stalling() {
    let crowded = (0..50_000).map(|i| Note::new(C4, i % BAR, 1, 100)).collect();
    let saved = project_with(crowded).0;
    let mut s = Session::new(saw_core::Project::from_file_text(&saved.to_file_text()).unwrap());
    let every = refs(s.project());

    let started = std::time::Instant::now();
    s.transform_notes(bar(3), Transform::Transpose { semitones: A_FIFTH_IN_SEMITONES }).unwrap();
    s.transform_notes(TransformTarget::Notes(&every), Transform::Move { ticks: 1 }).unwrap();
    s.transform_notes(TransformTarget::Notes(&every), Transform::Quantise { step_ticks: SIXTEENTH }).unwrap();
    let described = s.chat_context(&every, None);
    let took = started.elapsed();

    assert!(!described.is_empty());
    assert!(took < std::time::Duration::from_secs(5), "took {took:?}");
}

#[test]
fn an_apps_transform_among_its_proposals_variations_is_refused_saying_what_to_do_instead() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let low = saw_core::NotesWrite { variation: Some("low"), ..saw_core::NotesWrite::new("Synth", 3, 3, "3.1.000 C3 1/4 v100") };
    s.outside_agent("Cursor").write_notes(low).unwrap();

    let refusal = s.outside_agent("Cursor").transform_notes(bar(4), &[Transform::Transpose { semitones: 2 }], "").unwrap_err();

    assert_eq!(
        refusal.to_string(),
        "nothing was proposed: your open proposal offers variations (\"low\"), and a transform changes the music as one \
         change, so it cannot join them. Write the changed notes into each variation, or finish the proposal and \
         transform again to start a new one, which sets this one aside (the user can bring it back)."
    );
}

fn transformed_by(s: &mut Session, target: TransformTarget, transforms: &[Transform], into: Option<u32>) -> Result<u32, TransformError> {
    s.transform_notes_with(NotesTransform { target, transforms, summary: "", into }).map(|proposed| proposed.id)
}

const UP_A_FIFTH_AND_SOFTER: [Transform; 2] = [Transform::Transpose { semitones: A_FIFTH_IN_SEMITONES }, Transform::ScaleVelocity { percent: 50 }];

#[test]
fn up_a_fifth_and_softer_is_one_proposal_whose_card_counts_each_note_once() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let before = summary(s.project());

    transformed_by(&mut s, bar(3), &UP_A_FIFTH_AND_SOFTER, None).unwrap();

    assert_eq!(s.proposal().unwrap().picked_in_words(&s.project().locks()), "\"Synth\": 2 note(s) (2 transposed, 2 softer)");
    assert_eq!(summary(s.project()), before, "the project is as it was");
    assert_eq!(
        as_if_accepted(&s),
        vec![(G4, BAR_3, QUARTER, 50), (E4 + 7, BAR_3 + QUARTER, QUARTER, 40), (G4, BAR_3 + BAR, QUARTER, 60)],
    );
}

#[test]
fn a_list_of_one_operation_proposes_what_the_single_transform_proposes() {
    let mut listed = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let mut single = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();

    transformed_by(&mut listed, bar(3), &UP_A_FIFTH_AND_SOFTER[..1], None).unwrap();
    single.transform_notes(bar(3), UP_A_FIFTH_AND_SOFTER[0]).unwrap();

    assert_eq!(listed.proposal(), single.proposal());
}

#[test]
fn quantise_with_snap_ends_moves_every_start_and_every_end_onto_the_grid_in_one_proposal() {
    let mut s = session_with(vec![Note::new(C4, 250, 500, 100), Note::new(E4, 470, 260, 100)]);

    transformed_by(&mut s, bar(3), &[Transform::Quantise { step_ticks: SIXTEENTH }, Transform::SnapEnds { step_ticks: SIXTEENTH }], None).unwrap();

    let starts_and_ends: Vec<(u64, u64)> = as_if_accepted(&s).iter().map(|n| (n.1 - BAR_3, n.1 - BAR_3 + n.2)).collect();
    assert_eq!(starts_and_ends, [(240, 720), (480, 720)]);
    assert_eq!(s.proposal().unwrap().picked_in_words(&s.project().locks()), "\"Synth\": 2 note(s) (2 moved, 2 longer or shorter)");
}

#[test]
fn a_swing_after_a_move_swings_the_notes_from_where_the_move_left_them() {
    let mut s = session_with(vec![Note::new(C4, 0, SIXTEENTH, 100)]);
    let a_sixteenth_later = Transform::Move { ticks: SIXTEENTH as i64 };

    transformed_by(&mut s, bar(3), &[a_sixteenth_later, Transform::Swing { step_ticks: SIXTEENTH, percent: 60 }], None).unwrap();

    assert_eq!(as_if_accepted(&s)[0].1 - BAR_3, 288, "the second sixteenth of the pair sits at 60% of an eighth");
}

#[test]
fn operations_that_undo_each_other_change_nothing_and_propose_nothing() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();

    let refusal = transformed_by(&mut s, bar(3), &[Transform::Transpose { semitones: 7 }, Transform::Transpose { semitones: -7 }], None).unwrap_err();

    assert_eq!(refusal, TransformError::NothingToChange);
    assert!(s.proposal().is_none());
}

#[test]
fn an_operation_refused_anywhere_in_the_list_refuses_the_call_and_says_why() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();

    let refusal = transformed_by(&mut s, bar(3), &[Transform::Transpose { semitones: 2 }, Transform::ShiftPad { pads: 1 }], None).unwrap_err();

    assert_eq!(refusal, TransformError::PadsOnPitches);
    assert!(refusal.to_string().contains("use transpose"), "{refusal}");
    assert!(s.proposal().is_none());
}

#[test]
fn an_operation_whose_value_is_refused_whatever_the_notes_refuses_the_call_before_the_notes_are_read() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let nowhere = TransformTarget::Bars { track: "Nowhere", start_bar: 1, end_bar: 1, pitches: "" };

    let refusal = transformed_by(&mut s, nowhere, &[Transform::Transpose { semitones: 2 }, Transform::SetLength { ticks: 0 }], None).unwrap_err();

    assert_eq!(refusal, TransformError::NoLength);
}

fn synth_and_bass() -> Session {
    let (mut project, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(E4, QUARTER, QUARTER, 80)]);
    let bass = project.add_track("Bass");
    let clip = project.add_clip(Clip::midi(BAR, vec![Note::new(C4 - 24, 0, QUARTER, 90)]));
    project.place_clip(bass, clip, BAR_3);
    Session::new(project)
}

fn bass_bar_3() -> TransformTarget<'static> {
    TransformTarget::Bars { track: "Bass", start_bar: 3, end_bar: 3, pitches: "" }
}

#[test]
fn a_transform_into_the_open_proposal_joins_it_so_two_tracks_change_two_ways_in_one_proposal() {
    let mut s = synth_and_bass();
    let before = summary(s.project());
    let softer = transformed_by(&mut s, bar(3), &[Transform::ScaleVelocity { percent: 50 }], None).unwrap();

    let joined = transformed_by(&mut s, bass_bar_3(), &[Transform::Transpose { semitones: 12 }], Some(softer)).unwrap();

    assert_eq!(joined, softer);
    assert_eq!(s.proposal().unwrap().picked_in_words(&s.project().locks()), "\"Synth\": 2 note(s) (2 softer); \"Bass\": 1 note(s) (1 transposed)");
    assert!(s.set_aside_now().is_empty(), "nothing was set aside");
    s.accept(joined).unwrap();
    let after = summary(s.project());
    assert!(after.contains(&(C4, BAR_3, QUARTER, 50)) && after.contains(&(C4 - 12, BAR_3, QUARTER, 90)), "{after:?}");
    s.undo().unwrap();
    assert_eq!(summary(s.project()), before, "one undo takes the whole proposal back");
}

#[test]
fn a_second_transform_of_the_same_notes_into_the_proposal_works_from_them_as_proposed_and_counts_each_once() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let up = transformed_by(&mut s, bar(3), &UP_A_FIFTH_AND_SOFTER[..1], None).unwrap();

    transformed_by(&mut s, bar(3), &UP_A_FIFTH_AND_SOFTER[1..], Some(up)).unwrap();

    assert_eq!(s.proposal().unwrap().picked_in_words(&s.project().locks()), "\"Synth\": 2 note(s) (2 transposed, 2 softer)");
    assert_eq!(as_if_accepted(&s)[..2], [(G4, BAR_3, QUARTER, 50), (E4 + 7, BAR_3 + QUARTER, QUARTER, 40)]);
}

#[test]
fn a_transform_not_into_the_open_proposal_sets_it_aside_as_before() {
    let mut s = synth_and_bass();
    let softer = transformed_by(&mut s, bar(3), &[Transform::ScaleVelocity { percent: 50 }], None).unwrap();

    let next = transformed_by(&mut s, bass_bar_3(), &[Transform::Transpose { semitones: 12 }], None).unwrap();

    assert_ne!(next, softer);
    assert_eq!(s.set_aside_now().len(), 1);
}

#[test]
fn a_second_transform_of_some_of_the_notes_into_the_proposal_keeps_what_was_proposed_for_the_rest() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let up = transformed_by(&mut s, bar(3), &UP_A_FIFTH_AND_SOFTER[..1], None).unwrap();
    let only_the_b4 = TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 3, pitches: "B4" };

    transformed_by(&mut s, only_the_b4, &UP_A_FIFTH_AND_SOFTER[1..], Some(up)).unwrap();

    assert_eq!(s.proposal().unwrap().picked_in_words(&s.project().locks()), "\"Synth\": 2 note(s) (2 transposed, 1 softer)");
    assert_eq!(as_if_accepted(&s)[..2], [(G4, BAR_3, QUARTER, 100), (E4 + 7, BAR_3 + QUARTER, QUARTER, 40)]);
}

#[test]
fn a_selection_transformed_into_a_proposal_that_already_changes_its_track_works_from_the_selected_notes_as_proposed() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let all = refs(s.project());
    let up = transformed_by(&mut s, bar(3), &UP_A_FIFTH_AND_SOFTER[..1], None).unwrap();

    let joined = transformed_by(&mut s, TransformTarget::Notes(&all[..1]), &UP_A_FIFTH_AND_SOFTER[1..], Some(up));

    assert_eq!(joined, Ok(up));
    assert_eq!(s.proposal().unwrap().picked_in_words(&s.project().locks()), "\"Synth\": 2 note(s) (2 transposed, 1 softer)");
    assert_eq!(as_if_accepted(&s)[..2], [(G4, BAR_3, QUARTER, 50), (E4 + 7, BAR_3 + QUARTER, QUARTER, 80)]);
}

fn softer_by_one(times: usize) -> Vec<Transform> {
    vec![Transform::ChangeVelocity { amount: -1 }; times]
}

#[test]
fn a_call_of_as_many_operations_as_the_cap_is_proposed() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();

    transformed_by(&mut s, bar(3), &softer_by_one(MAX_TRANSFORM_OPERATIONS), None).unwrap();

    let softer = u8::try_from(MAX_TRANSFORM_OPERATIONS).unwrap();
    assert_eq!(velocities_if_accepted(&s), vec![100 - softer, 80 - softer, 60]);
}

#[test]
fn a_call_of_more_operations_than_the_cap_is_refused_whole_and_proposes_nothing() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();

    let refused = transformed_by(&mut s, bar(3), &softer_by_one(MAX_TRANSFORM_OPERATIONS + 1), None);

    assert_eq!(refused, Err(TransformError::TooManyOperations { asked: MAX_TRANSFORM_OPERATIONS + 1 }));
    assert!(s.proposal().is_none());
}

#[test]
fn a_call_of_more_operations_than_the_cap_into_the_open_proposal_leaves_it_as_it_was() {
    let mut s = synth_and_bass();
    let softer = transformed_by(&mut s, bar(3), &[Transform::ScaleVelocity { percent: 50 }], None).unwrap();
    let open = s.proposal().cloned();

    let refused = transformed_by(&mut s, bass_bar_3(), &softer_by_one(MAX_TRANSFORM_OPERATIONS + 1), Some(softer));

    assert_eq!(refused, Err(TransformError::TooManyOperations { asked: MAX_TRANSFORM_OPERATIONS + 1 }));
    assert_eq!(s.proposal().cloned(), open);
}

#[test]
fn an_apps_call_of_more_operations_than_the_cap_is_refused_and_its_open_proposal_kept() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    s.outside_agent("Cursor").write_notes(saw_core::NotesWrite::new("Synth", 4, 4, "4.1.000 C3 1/4 v100")).unwrap();
    let open = s.proposal().cloned();

    let refused = s.outside_agent("Cursor").transform_notes(bar(3), &softer_by_one(MAX_TRANSFORM_OPERATIONS + 1), "").map(|proposed| proposed.id);

    assert_eq!(refused, Err(TransformError::TooManyOperations { asked: MAX_TRANSFORM_OPERATIONS + 1 }));
    assert_eq!(s.proposal().cloned(), open);
}

#[test]
fn too_many_operations_names_the_limit_and_how_to_send_the_rest() {
    let asked = MAX_TRANSFORM_OPERATIONS + 5;
    assert_eq!(
        words(TransformError::TooManyOperations { asked }),
        format!(
            "nothing was proposed: one transform_notes call does at most {MAX_TRANSFORM_OPERATIONS} operations, and this one \
             asks for {asked}. Send the first {MAX_TRANSFORM_OPERATIONS} now and the rest in another call, which joins the \
             open proposal."
        )
    );
}

use crate::common;

use common::{BAR, C4, E4, LOWEST_LOOPED_PITCH, QUARTER, TIMES_A_ONE_BEAT_CLIP_PLAYS_IN_MAX_BARS_OF_32_16, add_sixteenth, four_four_bars_long, one_beat_clip_of_32_16_looping_to_the_end_of, quarter_note, refs};
use saw_core::{BarSpan, BarsCopy, Clip, ClipId, ClipPlacement, Command, CommandError, CopyError, HeardNote, Lyric, MAX_BARS, MAX_HEARD_NOTES, NotesWrite, Project, ProjectSettings, RepeatsHeard, Session, TrackId, TransformError, WriteError};

const BARS: u32 = 16;
const BAR_3: u64 = 2 * BAR;
const BAR_5: u64 = 4 * BAR;
const BAR_6: u64 = 5 * BAR;
const BAR_11: u64 = 10 * BAR;
const PROJECT_END: u64 = BARS as u64 * BAR;
const EIGHT_BARS: u64 = 8 * BAR;
const LAST_QUARTER: u64 = 3 * QUARTER;

struct Looped {
    session: Session,
    track: TrackId,
    riff: ClipId,
}

fn place_looping(p: &mut Project, track: TrackId, clip: ClipId, start_tick: u64, loop_ticks: u64) {
    p.place(track, ClipPlacement::at(clip, start_tick).looping_over(loop_ticks));
}

fn a_one_bar_riff_on_bar_3_looping_over(loop_ticks: u64) -> Looped {
    let mut p = four_four_bars_long(BARS);
    let track = p.add_track("Keys");
    let riff = p.add_clip(Clip::midi(BAR, vec![quarter_note(C4, 0), quarter_note(E4, LAST_QUARTER)]).named("Riff"));
    place_looping(&mut p, track, riff, BAR_3, loop_ticks);
    Looped { session: Session::new(p), track, riff }
}

fn looping_over_eight_bars() -> Looped {
    a_one_bar_riff_on_bar_3_looping_over(EIGHT_BARS)
}

fn starts_heard(p: &Project) -> Vec<(u8, u64, bool)> {
    p.heard_notes().iter().map(|heard| (heard.note.pitch, heard.note.start_tick, heard.repeat)).collect()
}

fn each_time_through_from(first_bar_tick: u64, times: u64) -> Vec<(u8, u64, bool)> {
    (0..times)
        .flat_map(|time| {
            let start = first_bar_tick + time * BAR;
            [(C4, start, time > 0), (E4, start + LAST_QUARTER, time > 0)]
        })
        .collect()
}

fn the_bars_repeat_and_nothing_changes(looped: &Looped, before: &Project) {
    assert_eq!(looped.session.project(), before, "no clip and no note was made");
    assert!(looped.session.proposal().is_none(), "nothing was proposed");
}

fn riff_repeated_in_bars_4_to_10() -> RepeatsHeard {
    RepeatsHeard { track: "Keys".to_string(), clip: "Riff".to_string(), repeats: BarSpan { first: 4, last: 10 }, played: BarSpan { first: 3, last: 3 } }
}

fn in_repeats_on_bar(looped: &Looped, bar: u32) -> CommandError {
    CommandError::InRepeats { track: looped.track, name: "Keys".to_string(), bar }
}

#[test]
fn a_one_bar_loop_over_eight_bars_is_heard_eight_times_while_timeline_notes_hold_its_notes_once() {
    let looped = looping_over_eight_bars();
    let p = looped.session.project();

    assert_eq!(starts_heard(p), each_time_through_from(BAR_3, 8));
    assert_eq!(p.timeline_notes().iter().map(|n| (n.pitch, n.start_tick)).collect::<Vec<_>>(), [(C4, BAR_3), (E4, BAR_3 + LAST_QUARTER)]);
}

#[test]
fn every_repeat_of_a_note_is_that_note_of_the_clip_with_its_own_length_and_velocity() {
    let looped = looping_over_eight_bars();
    let p = looped.session.project();
    let source = refs(p);

    let repeats: Vec<HeardNote> = p.heard_notes().into_iter().filter(|heard| heard.repeat).collect();

    assert_eq!(repeats.len(), 14);
    assert!(repeats.iter().all(|heard| source.contains(&heard.note.id) && heard.note.id.clip == looped.riff));
    assert!(repeats.iter().all(|heard| heard.note.duration_ticks == QUARTER && heard.note.velocity == 100 && heard.note.track == looped.track));
}

#[test]
fn a_last_time_through_that_does_not_fit_is_heard_up_to_where_the_loop_ends() {
    let looped = a_one_bar_riff_on_bar_3_looping_over(BAR + 2 * QUARTER);

    assert_eq!(starts_heard(looped.session.project()), [(C4, BAR_3, false), (E4, BAR_3 + LAST_QUARTER, false), (C4, BAR_3 + BAR, true)]);
}

#[test]
fn repeats_stop_at_the_projects_end() {
    let looped = a_one_bar_riff_on_bar_3_looping_over(100 * BAR);

    let heard = starts_heard(looped.session.project());

    assert_eq!(heard, each_time_through_from(BAR_3, BARS as u64 - 2));
    assert!(heard.iter().all(|(_, start, _)| *start < PROJECT_END));
}

#[test]
fn a_loop_no_longer_than_its_clip_has_no_repeats() {
    for loop_ticks in [0, BAR / 2, BAR] {
        let looped = a_one_bar_riff_on_bar_3_looping_over(loop_ticks);

        assert_eq!(starts_heard(looped.session.project()), each_time_through_from(BAR_3, 1), "looping over {loop_ticks} ticks");
    }
}

#[test]
fn moving_the_looped_clip_moves_its_repeats_with_it() {
    let mut looped = looping_over_eight_bars();

    looped.session.edit(vec![Command::MoveClip { clip: looped.riff, start_tick: BAR_5, to_track: None }]).expect("the clip can move to bar 5");

    assert_eq!(starts_heard(looped.session.project()), each_time_through_from(BAR_5, 8));
}

#[test]
fn filling_the_bars_a_loop_repeats_in_makes_no_clip_there() {
    let mut looped = looping_over_eight_bars();
    let before = looped.session.project().clone();

    looped.session.edit(vec![Command::FillGaps { track: looped.track, start_tick: BAR_5, end_tick: BAR_11 }]).unwrap();

    the_bars_repeat_and_nothing_changes(&looped, &before);
}

#[test]
fn filling_bars_that_run_past_a_loops_end_makes_a_clip_only_after_it() {
    let mut looped = looping_over_eight_bars();

    looped.session.edit(vec![Command::FillGaps { track: looped.track, start_tick: BAR_5, end_tick: BAR_11 + BAR }]).unwrap();

    let p = looped.session.project();
    let starts: Vec<(u64, u64)> = p.clips_on(&p.tracks()[0]).iter().map(|on| (on.placement.start_tick, on.clip.length_ticks)).collect();
    assert_eq!(starts, [(BAR_3, BAR), (BAR_11, BAR)]);
}

#[test]
fn a_click_in_the_repeats_is_refused_and_makes_no_clip() {
    let mut looped = looping_over_eight_bars();
    let before = looped.session.project().clone();
    let click = vec![Command::FillGaps { track: looped.track, start_tick: BAR_5, end_tick: BAR_5 + QUARTER }, add_sixteenth(looped.track, C4, BAR_5)];

    assert_eq!(looped.session.edit(click), Err(in_repeats_on_bar(&looped, 5)));

    the_bars_repeat_and_nothing_changes(&looped, &before);
}

#[test]
fn a_paste_into_the_repeats_is_refused_and_makes_no_clip() {
    let mut looped = looping_over_eight_bars();
    let before = looped.session.project().clone();
    let paste = vec![
        Command::FillGaps { track: looped.track, start_tick: BAR_5, end_tick: BAR_6 + QUARTER },
        add_sixteenth(looped.track, C4, BAR_5),
        add_sixteenth(looped.track, E4, BAR_6),
    ];

    assert_eq!(looped.session.edit(paste), Err(in_repeats_on_bar(&looped, 5)));

    the_bars_repeat_and_nothing_changes(&looped, &before);
}

#[test]
fn a_write_into_the_repeats_is_refused_and_makes_no_clip() {
    let mut looped = looping_over_eight_bars();
    let before = looped.session.project().clone();

    let written = looped.session.write_notes(NotesWrite::new("Keys", 5, 6, "5.1.000 C4 1/4 v100\n6.1.000 E4 1/4 v100"));

    assert_eq!(written.map(|proposal| proposal.id), Err(WriteError::InRepeats(riff_repeated_in_bars_4_to_10())));
    the_bars_repeat_and_nothing_changes(&looped, &before);
}

#[test]
fn a_copy_into_the_repeats_is_refused_and_makes_no_clip() {
    let mut looped = looping_over_eight_bars();
    let before = looped.session.project().clone();
    let copy = BarsCopy { track: Some("Keys"), to_track: None, from_start_bar: 3, from_end_bar: 3, to_start_bar: 6, to_beat: 0, times: 1, variation: None, into: None, summary: "", on_top: false };

    let copied = looped.session.copy_bars(copy).map(|copied| copied.id);

    assert_eq!(copied, Err(CopyError::InRepeats(riff_repeated_in_bars_4_to_10())));
    the_bars_repeat_and_nothing_changes(&looped, &before);
}

#[test]
fn the_clip_at_a_bar_of_repeats_is_refused_naming_the_bar_and_that_a_repeat_cannot_be_written_into() {
    let looped = looping_over_eight_bars();

    let refused = looped.session.project().clip_at(looped.track, BAR_6 + QUARTER);

    assert_eq!(refused, Err(in_repeats_on_bar(&looped, 6)));
    assert_eq!(
        refused.unwrap_err().to_string(),
        "bar 6 of \"Keys\" is a repeat of a looped clip, and a repeat cannot be written into"
    );
}

#[test]
fn the_clip_at_a_bar_it_first_plays_is_the_looped_clip() {
    let looped = looping_over_eight_bars();

    let found = looped.session.project().clip_at(looped.track, BAR_3 + QUARTER).expect("bar 3 plays the clip");

    assert_eq!(found.clip, looped.riff);
}

#[test]
fn a_gap_after_a_loop_starts_where_its_repeats_end() {
    let looped = looping_over_eight_bars();

    let refused = looped.session.project().clip_at(looped.track, BAR_11 + BAR).expect_err("bar 12 has no clip");

    let CommandError::NoClipAt { gap, clips, .. } = refused else { panic!("{refused:?} is not a missing clip") };
    assert_eq!((gap.first, gap.last), (11, BARS));
    assert_eq!(clips.iter().map(|span| (span.first, span.last)).collect::<Vec<_>>(), [(3, 10)]);
}

#[test]
fn the_notes_starting_in_bars_of_a_loop_are_its_clips_notes_once_and_never_a_repeat() {
    let looped = looping_over_eight_bars();
    let p = looped.session.project();

    let over_the_whole_loop = p.notes_starting_in(looped.track, BAR_3..BAR_11, "");
    let over_its_repeats_only = p.notes_starting_in(looped.track, BAR_5..BAR_11, "");

    assert_eq!(over_the_whole_loop, Ok(refs(p)));
    assert_eq!(over_its_repeats_only, Ok(vec![]));
}

#[test]
fn pitches_named_in_bars_a_loop_only_repeats_are_refused_saying_the_notes_heard_there_are_repeats() {
    let looped = looping_over_eight_bars();
    let p = looped.session.project();

    let refused = p.notes_starting_in(looped.track, BAR_5..BAR_6, "C4").expect_err("bar 5 only repeats the riff");

    assert_eq!(
        refused.to_string(),
        "no C4 starts in bar 5 of \"Keys\", so there is nothing to select there; the notes heard there are a loop's repeats, \
         and a note can be selected only in the bars its clip itself plays. Name those bars"
    );
}

fn too_many_heard(notes_in_the_clip: u64) -> CommandError {
    CommandError::TooManyNotesHeard { heard: notes_in_the_clip * TIMES_A_ONE_BEAT_CLIP_PLAYS_IN_MAX_BARS_OF_32_16 }
}

fn pitch_name(pitch: u8) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", NAMES[usize::from(pitch % 12)], i32::from(pitch / 12) - 1)
}

#[test]
fn a_note_that_would_make_the_loops_play_more_notes_than_a_project_plays_is_refused_and_changes_nothing() {
    let (project, track) = one_beat_clip_of_32_16_looping_to_the_end_of(MAX_BARS, 31);
    let mut session = Session::new(project);
    let before = session.project().clone();

    let added = session.edit(vec![Command::AddNote { track, pitch: 90, start_tick: 0, duration_ticks: 60, velocity: 100, lyric: Lyric::NONE }]);

    assert_eq!(added, Err(too_many_heard(32)));
    assert_eq!(session.project().timeline_notes(), before.timeline_notes());
    assert!(session.project().notes_heard_at_most() <= MAX_HEARD_NOTES);
}

#[test]
fn lengthening_a_project_whose_loops_would_then_play_more_notes_than_a_project_plays_is_refused() {
    let (project, _) = one_beat_clip_of_32_16_looping_to_the_end_of(1, 32);
    let mut session = Session::new(project);
    let before = session.project().clone();

    let lengthened = session.edit(vec![Command::SetLength { bars: MAX_BARS }]);

    assert_eq!(lengthened, Err(too_many_heard(32)));
    assert_eq!(session.project(), &before);
}

const PITCHES_IN_A_FULL_BAR: u8 = 64;
const SIXTEENTHS_IN_A_BAR: u64 = 16;
const NOTES_IN_A_FULL_BAR: u64 = PITCHES_IN_A_FULL_BAR as u64 * SIXTEENTHS_IN_A_BAR;

fn an_empty_bar_looping_to_the_end_of_max_bars_in_a_project_of(bars: u32) -> Session {
    let mut p = four_four_bars_long(bars);
    let track = p.add_track("Keys");
    let riff = p.add_clip(Clip::midi(BAR, vec![]).named("Riff"));
    place_looping(&mut p, track, riff, 0, u64::from(MAX_BARS) * BAR);
    Session::new(p)
}

fn a_full_bar_1() -> String {
    let sixteenths = (1..=4).flat_map(|beat| [0, 240, 480, 720].map(|tick| format!("1.{beat}.{tick:03}")));
    let positions: Vec<String> = sixteenths.collect();
    (0..PITCHES_IN_A_FULL_BAR).flat_map(|i| positions.iter().map(move |at| format!("{at} {} 1/64 v100", pitch_name(LOWEST_LOOPED_PITCH + i)))).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_proposal_whose_loops_would_play_more_notes_than_a_project_plays_is_not_proposed() {
    let mut session = an_empty_bar_looping_to_the_end_of_max_bars_in_a_project_of(MAX_BARS);

    let written = session.write_notes(NotesWrite::new("Keys", 1, 1, &a_full_bar_1())).map(|proposal| proposal.id);

    let heard = NOTES_IN_A_FULL_BAR * u64::from(MAX_BARS);
    assert_eq!(written, Err(WriteError::Refused { position: String::new(), reason: CommandError::TooManyNotesHeard { heard } }));
    assert!(session.proposal().is_none());
}

#[test]
fn a_write_refused_for_playing_too_many_notes_says_so_without_naming_a_note() {
    let refused = WriteError::Refused { position: String::new(), reason: too_many_heard(32) };

    assert_eq!(
        refused.to_string(),
        format!("nothing was written: the project would play {} notes, counting every repeat of a looped clip, and a project plays at most {MAX_HEARD_NOTES}; remove notes from a looped clip, or shorten a loop or the project.", 32 * TIMES_A_ONE_BEAT_CLIP_PLAYS_IN_MAX_BARS_OF_32_16)
    );
}

#[test]
fn a_proposal_that_would_play_more_notes_than_a_project_plays_once_the_project_is_longer_is_not_heard() {
    let mut session = an_empty_bar_looping_to_the_end_of_max_bars_in_a_project_of(1);
    session.write_notes(NotesWrite::new("Keys", 1, 1, &a_full_bar_1())).unwrap();

    session.set_project(ProjectSettings { length_bars: Some(MAX_BARS), ..ProjectSettings::default() }).unwrap();

    assert!(session.audible().notes_heard_at_most() <= MAX_HEARD_NOTES);
}

#[test]
fn a_transform_refused_for_playing_too_many_notes_says_so_without_naming_a_note() {
    let refused = TransformError::Refused { position: String::new(), reason: too_many_heard(32) };

    assert_eq!(refused.to_string(), format!("nothing was proposed: {}", too_many_heard(32)));
}

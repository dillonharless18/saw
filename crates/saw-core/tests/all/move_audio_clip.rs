use crate::common;

use common::{BAR, clips_on_track, four_four_bars_long, open_proposal_on, placed, quarter_note, refused_changing_nothing, C4};
use saw_core::{AudioOnto, AudioSource, Clip, ClipChange, ClipId, Command, HandStep, Project, Session, Sound, TrackId, TrackKind};

const FOUR_BARS: u64 = 4 * BAR;
const BAR_3: u64 = 2 * BAR;
const BAR_5: u64 = 4 * BAR;
const BAR_7: u64 = 6 * BAR;
const BAR_9: u64 = 8 * BAR;
const BAR_14: u64 = 13 * BAR;

struct Takes {
    session: Session,
    riff: ClipId,
    vocals: TrackId,
    verse: ClipId,
    chorus: ClipId,
}

fn source(file: &str) -> AudioSource {
    AudioSource { file: file.to_string(), start_frame: 4_410, frames: 705_600, rate: 44_100 }
}

fn verse_take() -> Clip {
    Clip::audio(FOUR_BARS, source("audio/verse.wav")).named("Verse take")
}

fn chorus_take() -> Clip {
    Clip::audio(FOUR_BARS, source("audio/chorus.wav")).named("Chorus take")
}

fn a_synth_and_two_takes() -> Takes {
    takes_and(|_, _| ())
}

fn takes_and(more: impl FnOnce(&mut Project, TrackId)) -> Takes {
    let mut project = four_four_bars_long(16);
    let synth = project.add_track_playing("Synth", Sound::Synth);
    let riff = project.add_clip(Clip::midi(BAR, vec![quarter_note(C4, 0)]).named("Riff"));
    project.place_clip(synth, riff, 0);
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let verse = project.add_clip(verse_take());
    let chorus = project.add_clip(chorus_take());
    project.place_clip(vocals, verse, 0);
    project.place_clip(vocals, chorus, BAR_9);
    more(&mut project, vocals);
    Takes { session: Session::new(project), riff, vocals, verse, chorus }
}

fn moved(clip: ClipId, start_tick: u64) -> Vec<Command> {
    vec![Command::MoveClip { clip, start_tick, to_track: None }]
}

fn claude(takes: &mut Takes, change: ClipChange) -> Result<Vec<String>, String> {
    takes.session.change_clip(change).map(|made| made.changes).map_err(|refused| refused.to_string())
}

fn takes_and_a_hit_at_bar_14() -> (Takes, ClipId) {
    let mut hit = None;
    let takes = takes_and(|project, vocals| {
        let placed = project.add_clip(Clip::audio(BAR, source("audio/hit.wav")).named("Hit"));
        project.place_clip(vocals, placed, BAR_14);
        hit = Some(placed);
    });
    (takes, hit.expect("the hit is placed"))
}

fn source_of(p: &Project, clip: ClipId) -> AudioSource {
    p.clip(clip).and_then(Clip::audio_source).cloned().expect("an audio clip")
}

fn open_proposal_id(takes: &mut Takes) -> u32 {
    open_proposal_on(&mut takes.session, "Synth", 3).id
}

fn proposal_open(takes: &Takes) -> Option<u32> {
    takes.session.proposal().map(|open| open.id)
}

fn refused_landing_in(clip_and_bars: &str) -> String {
    format!("the audio clip {clip_and_bars} on \"Vocals\" cannot be split or trimmed yet, so no clip can land inside it or over its start; land over its end or all of it, or in bars with no clip")
}

fn refused_landing_in_the_verse() -> String {
    refused_landing_in("\"Verse take\" (bars 1 to 4)")
}

#[test]
fn an_audio_clip_moved_by_hand_starts_at_its_new_bar_as_one_step_and_undo_and_redo_take_it_back_and_forth() {
    let mut takes = a_synth_and_two_takes();
    let before = takes.session.project().clone();

    takes.session.edit(moved(takes.chorus, BAR_5)).unwrap();
    let after = takes.session.project().clone();

    assert_eq!(placed(&after, takes.vocals), vec![(takes.verse, 0, FOUR_BARS), (takes.chorus, BAR_5, FOUR_BARS)]);
    assert_eq!(source_of(&after, takes.chorus), source("audio/chorus.wav"));
    assert_eq!(takes.session.done_step_ids().len(), 1);
    takes.session.undo().unwrap();
    assert_eq!(takes.session.project(), &before);
    takes.session.redo().unwrap();
    assert_eq!(takes.session.project(), &after);
}

#[test]
fn an_audio_clip_deleted_by_hand_is_gone_and_undo_brings_it_back_exactly() {
    let mut takes = a_synth_and_two_takes();
    let before = takes.session.project().clone();

    takes.session.edit(vec![Command::DeleteClip { clip: takes.chorus }]).unwrap();

    assert_eq!(placed(takes.session.project(), takes.vocals), vec![(takes.verse, 0, FOUR_BARS)]);
    assert!(takes.session.project().clip(takes.chorus).is_none());
    takes.session.undo().unwrap();
    assert_eq!(takes.session.project(), &before);
}

#[test]
fn claudes_move_of_an_audio_clip_by_track_and_bar_says_audio_clip() {
    let mut takes = a_synth_and_two_takes();

    let lines = claude(&mut takes, ClipChange::Move { track: "Vocals", bar: 10, to_bar: 5, to_track: None });

    assert_eq!(lines, Ok(vec!["Moved the audio clip \"Chorus take\" on \"Vocals\" from bars 9 to 12 to bars 5 to 8".to_string()]));
    assert_eq!(placed(takes.session.project(), takes.vocals)[1], (takes.chorus, BAR_5, FOUR_BARS));
}

#[test]
fn claudes_delete_of_an_audio_clip_says_audio_clip_and_that_its_file_stays() {
    let mut takes = a_synth_and_two_takes();

    let lines = claude(&mut takes, ClipChange::Delete { track: "Vocals", bar: 12 });

    assert_eq!(lines, Ok(vec!["Deleted the audio clip \"Chorus take\" (bars 9 to 12) on \"Vocals\"; its file stays in the project folder".to_string()]));
    assert_eq!(placed(takes.session.project(), takes.vocals), vec![(takes.verse, 0, FOUR_BARS)]);
}

#[test]
fn a_clip_moved_over_an_audio_clips_end_shortens_it_so_less_of_its_file_plays_and_undo_restores_it() {
    let mut takes = a_synth_and_two_takes();
    let before = takes.session.project().clone();

    let lines = claude(&mut takes, ClipChange::Move { track: "Vocals", bar: 9, to_bar: 3, to_track: None });

    assert_eq!(
        lines,
        Ok(vec![
            "Moved the audio clip \"Chorus take\" on \"Vocals\" from bars 9 to 12 to bars 3 to 6".to_string(),
            "It cut the audio clip \"Verse take\" (bars 1 to 4) to bars 1 to 2; its audio in 3 to 4 is hidden, not deleted".to_string(),
        ])
    );
    let p = takes.session.project();
    assert_eq!(placed(p, takes.vocals), vec![(takes.verse, 0, 2 * BAR), (takes.chorus, BAR_3, FOUR_BARS)]);
    assert_eq!(source_of(p, takes.verse), source("audio/verse.wav"));
    takes.session.undo().unwrap();
    assert_eq!(takes.session.project(), &before);
}

#[test]
fn a_clip_moved_over_all_of_an_audio_clip_takes_it_out() {
    let mut takes = a_synth_and_two_takes();

    let lines = claude(&mut takes, ClipChange::Move { track: "Vocals", bar: 9, to_bar: 1, to_track: None });

    assert_eq!(
        lines,
        Ok(vec![
            "Moved the audio clip \"Chorus take\" on \"Vocals\" from bars 9 to 12 to bars 1 to 4".to_string(),
            "It took out the audio clip \"Verse take\" (bars 1 to 4); its file stays in the project folder".to_string(),
        ])
    );
    assert_eq!(placed(takes.session.project(), takes.vocals), vec![(takes.chorus, 0, FOUR_BARS)]);
}

#[test]
fn a_clip_landing_inside_an_audio_clip_is_refused_and_nothing_changes() {
    let (mut takes, hit) = takes_and_a_hit_at_bar_14();
    let before = takes.session.project().clone();

    let by_hand = refused_changing_nothing(&mut takes.session, moved(hit, BAR));
    let by_claude = claude(&mut takes, ClipChange::Move { track: "Vocals", bar: 14, to_bar: 2, to_track: None });

    assert_eq!(by_hand, refused_landing_in_the_verse());
    assert_eq!(by_claude, Err(format!("nothing was changed: {}", refused_landing_in_the_verse())));
    assert_eq!(takes.session.project(), &before);
}

#[test]
fn a_clip_landing_over_an_audio_clips_start_is_refused_and_nothing_changes() {
    let mut takes = a_synth_and_two_takes();

    let refused = refused_changing_nothing(&mut takes.session, moved(takes.verse, BAR_7));

    assert_eq!(refused, refused_landing_in("\"Chorus take\" (bars 9 to 12)"));
}

#[test]
fn audio_imported_inside_an_audio_clip_is_refused_too() {
    let mut takes = a_synth_and_two_takes();
    let import_at_bar_2 = Command::PlaceAudio { onto: AudioOnto::Track(takes.vocals), start_tick: BAR, clip: Clip::audio(BAR, source("audio/hit.wav")) };

    let refused = refused_changing_nothing(&mut takes.session, vec![import_at_bar_2]);

    assert_eq!(refused, refused_landing_in_the_verse());
}

#[test]
fn an_open_proposal_stays_open_through_an_audio_clips_move_and_delete_by_hand_and_their_undo() {
    let mut takes = a_synth_and_two_takes();
    let open = Some(open_proposal_id(&mut takes));
    let delete = vec![Command::DeleteClip { clip: takes.verse }];

    assert!(!takes.session.would_set_aside(&HandStep::Edit(moved(takes.chorus, BAR_5))));
    assert!(!takes.session.would_set_aside(&HandStep::Edit(delete.clone())));
    takes.session.edit(moved(takes.chorus, BAR_5)).unwrap();
    takes.session.edit(delete).unwrap();
    assert_eq!(proposal_open(&takes), open);
    assert!(!takes.session.would_set_aside(&HandStep::Undo));
    takes.session.undo().unwrap();
    takes.session.undo().unwrap();
    assert!(!takes.session.would_set_aside(&HandStep::Redo));
    takes.session.redo().unwrap();
    assert_eq!(proposal_open(&takes), open);
}

#[test]
fn claudes_move_and_delete_of_an_audio_clip_leave_an_open_proposal_open() {
    let mut takes = a_synth_and_two_takes();
    let open = Some(open_proposal_id(&mut takes));

    let moved = takes.session.change_clip(ClipChange::Move { track: "Vocals", bar: 9, to_bar: 5, to_track: None }).unwrap();
    let deleted = takes.session.change_clip(ClipChange::Delete { track: "Vocals", bar: 1 }).unwrap();

    assert_eq!((moved.proposal_set_aside, deleted.proposal_set_aside), (None, None));
    assert_eq!(proposal_open(&takes), open);
}

#[test]
fn moving_a_clip_of_notes_still_asks_with_a_proposal_open() {
    let mut takes = a_synth_and_two_takes();
    open_proposal_id(&mut takes);
    assert!(takes.session.would_set_aside(&HandStep::Edit(moved(takes.riff, BAR_5))));
}

#[test]
fn a_duplicate_landing_inside_an_audio_clip_is_refused_too() {
    let (mut takes, hit) = takes_and_a_hit_at_bar_14();
    let copy_at_bar_2 = Command::DuplicateClip { clip: hit, start_tick: BAR, to_track: None };

    let refused = refused_changing_nothing(&mut takes.session, vec![copy_at_bar_2]);

    assert_eq!(refused, refused_landing_in_the_verse());
}

#[test]
fn an_audio_clip_lengthened_over_another_audio_clips_start_is_refused_too() {
    let mut takes = a_synth_and_two_takes();
    let verse_to_bar_10 = Command::ResizeClip { clip: takes.verse, start_tick: 0, end_tick: BAR_9 + BAR };

    let refused = refused_changing_nothing(&mut takes.session, vec![verse_to_bar_10]);

    assert_eq!(refused, refused_landing_in("\"Chorus take\" (bars 9 to 12)"));
}

#[test]
fn undoing_or_redoing_a_clip_of_notes_move_or_delete_still_asks_with_a_proposal_open() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(moved(takes.riff, BAR_5)).unwrap();
    takes.session.edit(vec![Command::DeleteClip { clip: takes.riff }]).unwrap();
    takes.session.undo().unwrap();
    open_proposal_id(&mut takes);

    assert!(takes.session.would_set_aside(&HandStep::Undo));
    assert!(takes.session.would_set_aside(&HandStep::Redo));
}

fn refused_split_of_the_verse() -> String {
    "the audio clip \"Verse take\" (bars 1 to 4) on \"Vocals\" cannot be split or trimmed yet".to_string()
}

fn refused_earlier_start_of_the_chorus() -> String {
    "the audio clip \"Chorus take\" (bars 9 to 12) on \"Vocals\" cannot be split or trimmed yet, so it cannot start before its audio does".to_string()
}

fn chorus_from(chorus: ClipId, start_tick: u64) -> Command {
    Command::ResizeClip { clip: chorus, start_tick, end_tick: BAR_9 + FOUR_BARS }
}

#[test]
fn an_audio_clip_split_by_hand_or_by_claude_is_refused_and_nothing_changes() {
    let mut takes = a_synth_and_two_takes();
    let before = takes.session.project().clone();

    let by_hand = refused_changing_nothing(&mut takes.session, vec![Command::SplitClip { clip: takes.verse, bar: 3 }]);
    let by_claude = claude(&mut takes, ClipChange::Split { track: "Vocals", bar: 3 });

    assert_eq!(by_hand, refused_split_of_the_verse());
    assert_eq!(by_claude, Err(format!("nothing was changed: {}", refused_split_of_the_verse())));
    assert_eq!(takes.session.project(), &before);
}

#[test]
fn an_audio_clip_started_before_its_audio_by_hand_or_by_claude_is_refused_and_nothing_changes() {
    let mut takes = a_synth_and_two_takes();
    let before = takes.session.project().clone();

    let by_hand = refused_changing_nothing(&mut takes.session, vec![chorus_from(takes.chorus, BAR_7)]);
    let by_claude = claude(&mut takes, ClipChange::Resize { track: "Vocals", bar: 9, start_bar: Some(7), end_bar: None });

    assert_eq!(by_hand, refused_earlier_start_of_the_chorus());
    assert_eq!(by_claude, Err(format!("nothing was changed: {}", refused_earlier_start_of_the_chorus())));
    assert_eq!(takes.session.project(), &before);
}

#[test]
fn an_audio_clip_started_later_and_then_back_where_its_audio_starts_plays_its_audio_where_it_was() {
    let mut takes = a_synth_and_two_takes();

    takes.session.edit(vec![chorus_from(takes.chorus, BAR_9 + BAR)]).unwrap();
    let started_later = clips_on_track(takes.session.project(), takes.vocals)[1].placement;
    takes.session.edit(vec![chorus_from(takes.chorus, BAR_9)]).unwrap();
    let back = clips_on_track(takes.session.project(), takes.vocals)[1].placement;

    assert_eq!((started_later.start_tick, started_later.offset_ticks), (BAR_9 + BAR, BAR));
    assert_eq!((back.start_tick, back.offset_ticks), (BAR_9, 0));
    assert_eq!(source_of(takes.session.project(), takes.chorus), source("audio/chorus.wav"));
}

#[test]
fn an_audio_clip_started_later_may_start_earlier_again_as_far_as_its_audio_but_no_further() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(vec![chorus_from(takes.chorus, BAR_9 + 2 * BAR)]).unwrap();

    takes.session.edit(vec![chorus_from(takes.chorus, BAR_9 + BAR)]).unwrap();
    let a_bar_back = clips_on_track(takes.session.project(), takes.vocals)[1].placement;
    let past_its_audio = refused_changing_nothing(&mut takes.session, vec![chorus_from(takes.chorus, BAR_7)]);

    assert_eq!((a_bar_back.start_tick, a_bar_back.offset_ticks), (BAR_9 + BAR, BAR));
    assert_eq!(past_its_audio, "the audio clip \"Chorus take\" (bars 10 to 12) on \"Vocals\" cannot be split or trimmed yet, so it cannot start before its audio does");
}

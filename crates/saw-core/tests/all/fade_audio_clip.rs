use crate::common;

use common::audio_takes::{Takes, a_synth_and_two_takes, open_proposal_id, parts_on_vocals, proposal_open, source_of};
use common::{BAR, BAR_9, refused_changing_nothing, saved_json};
use saw_core::{ClipId, Command, Fades, HandStep, Project};
use serde_json::Value;

const SECOND: u64 = 44_100;
const BAR_10: u64 = 9 * BAR;
const BAR_11: u64 = 10 * BAR;
const BAR_13: u64 = 12 * BAR;
const BAR_17: u64 = 16 * BAR;

fn fades(in_seconds: f64, out_seconds: f64) -> Fades {
    let frames = |seconds: f64| (seconds * SECOND as f64) as u64;
    Fades { in_frames: frames(in_seconds), out_frames: frames(out_seconds) }
}

fn faded(clip: ClipId, fades: Fades) -> Vec<Command> {
    vec![Command::FadeClip { clip, fades }]
}

fn fades_of(p: &Project, clip: ClipId) -> Fades {
    source_of(p, clip).fades
}

fn chorus_faded(in_seconds: f64, out_seconds: f64) -> Takes {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(vec![Command::SetLength { bars: 24 }]).unwrap();
    takes.session.edit(faded(takes.chorus, fades(in_seconds, out_seconds))).unwrap();
    takes
}

fn edited_with_exact_undo(takes: &mut Takes, commands: impl FnOnce(ClipId) -> Vec<Command>) -> Project {
    let commands = commands(takes.chorus);
    let vocals = |takes: &Takes| parts_on_vocals(takes.session.project(), takes);
    let before = vocals(takes);
    takes.session.edit(commands).unwrap();
    let after = takes.session.project().clone();
    let parts_after = vocals(takes);
    takes.session.undo().unwrap();
    assert_eq!(vocals(takes), before);
    takes.session.redo().unwrap();
    assert_eq!(vocals(takes), parts_after);
    after
}

#[test]
fn an_audio_clip_has_no_fades_to_start_with() {
    let takes = a_synth_and_two_takes();

    assert_eq!(fades_of(takes.session.project(), takes.chorus), Fades::NONE);
}

#[test]
fn an_audio_clip_fades_in_and_out_and_one_undo_takes_both_away_exactly() {
    let mut takes = a_synth_and_two_takes();

    let after = edited_with_exact_undo(&mut takes, |chorus| faded(chorus, fades(1.0, 1.5)));

    assert_eq!(fades_of(&after, takes.chorus), fades(1.0, 1.5));
    assert_eq!(fades_of(&after, takes.verse), Fades::NONE);
}

#[test]
fn a_fade_is_taken_off_by_setting_it_to_nothing() {
    let mut takes = chorus_faded(1.0, 1.0);

    takes.session.edit(faded(takes.chorus, Fades { in_frames: 0, ..fades(1.0, 1.0) })).unwrap();

    assert_eq!(fades_of(takes.session.project(), takes.chorus), fades(0.0, 1.0));
}

#[test]
fn a_clip_of_notes_has_no_fades_and_says_so() {
    let mut takes = a_synth_and_two_takes();

    let refusal = refused_changing_nothing(&mut takes.session, faded(takes.riff, fades(1.0, 0.0)));

    assert_eq!(refusal, "the clip \"Riff\" on \"Synth\" holds notes, and only an audio clip fades in and out");
}

#[test]
fn fades_as_long_as_the_clip_fit_and_any_longer_are_refused() {
    let mut takes = a_synth_and_two_takes();
    let eight_seconds_long = 4 * BAR;
    assert_eq!(takes.session.project().clips_on(&takes.session.project().tracks()[1])[1].clip.length_ticks, eight_seconds_long);

    let refusal = refused_changing_nothing(&mut takes.session, faded(takes.chorus, fades(5.0, 3.5)));
    takes.session.edit(faded(takes.chorus, fades(5.0, 3.0))).unwrap();

    assert_eq!(
        refusal,
        "the fades on the audio clip \"Chorus take\" on \"Vocals\" come to 8.5 seconds, longer than the clip's 8 seconds; a fade in and a fade out cannot overlap"
    );
    assert_eq!(fades_of(takes.session.project(), takes.chorus), fades(5.0, 3.0));
}

#[test]
fn a_fade_on_a_clip_no_one_placed_is_refused_as_unknown() {
    let mut takes = a_synth_and_two_takes();

    let refusal = refused_changing_nothing(&mut takes.session, faded(ClipId(999), fades(1.0, 0.0)));

    assert_eq!(refusal, "there is no clip 999");
}

#[test]
fn an_open_proposal_stays_open_through_a_fade_and_its_undo_and_redo() {
    let mut takes = a_synth_and_two_takes();
    let open = Some(open_proposal_id(&mut takes));
    let fading = faded(takes.chorus, fades(1.0, 1.0));

    assert!(!takes.session.would_set_aside(&HandStep::Edit(fading.clone())));
    takes.session.edit(fading).unwrap();
    assert_eq!(proposal_open(&takes), open);
    assert!(!takes.session.would_set_aside(&HandStep::Undo));
    takes.session.undo().unwrap();
    assert!(!takes.session.would_set_aside(&HandStep::Redo));
    takes.session.redo().unwrap();
    assert_eq!(proposal_open(&takes), open);
}

#[test]
fn shortening_keeps_each_fade_at_its_edge_and_the_fade_out_gives_way_when_they_no_longer_fit() {
    let mut takes = chorus_faded(1.5, 1.5);

    let after = edited_with_exact_undo(&mut takes, |chorus| vec![Command::ResizeClip { clip: chorus, start_tick: BAR_9, end_tick: BAR_10 }]);

    assert_eq!(fades_of(&after, takes.chorus), fades(1.5, 0.5));
}

#[test]
fn trimming_the_start_keeps_the_fade_in_at_the_new_start() {
    let mut takes = chorus_faded(1.0, 1.0);

    let after = edited_with_exact_undo(&mut takes, |chorus| vec![Command::ResizeClip { clip: chorus, start_tick: BAR_11, end_tick: BAR_13 }]);

    assert_eq!(fades_of(&after, takes.chorus), fades(1.0, 1.0));
}

#[test]
fn a_fade_longer_than_what_is_left_after_a_trim_is_shortened_to_the_clip() {
    let mut takes = chorus_faded(6.0, 0.0);

    let after = edited_with_exact_undo(&mut takes, |chorus| vec![Command::ResizeClip { clip: chorus, start_tick: BAR_11, end_tick: BAR_13 }]);

    assert_eq!(fades_of(&after, takes.chorus), fades(4.0, 0.0));
}

#[test]
fn lengthening_and_moving_leave_the_fades_as_they_are() {
    let mut takes = chorus_faded(1.0, 2.0);

    let lengthened = edited_with_exact_undo(&mut takes, |chorus| vec![Command::ResizeClip { clip: chorus, start_tick: BAR_9, end_tick: BAR_17 }]);
    let moved = edited_with_exact_undo(&mut takes, |chorus| vec![Command::MoveClip { clip: chorus, start_tick: BAR_10, to_track: None }]);

    assert_eq!(fades_of(&lengthened, takes.chorus), fades(1.0, 2.0));
    assert_eq!(fades_of(&moved, takes.chorus), fades(1.0, 2.0));
}

#[test]
fn a_split_gives_the_fade_in_to_the_first_part_and_the_fade_out_to_the_second() {
    let mut takes = chorus_faded(1.0, 2.0);

    let after = edited_with_exact_undo(&mut takes, |chorus| vec![Command::SplitClip { clip: chorus, bar: 11 }]);

    let parts = parts_on_vocals(&after, &takes);
    assert_eq!(parts.iter().map(|part| (part.start_tick, part.source.fades)).collect::<Vec<_>>(), vec![
        (0, Fades::NONE),
        (BAR_9, fades(1.0, 0.0)),
        (BAR_11, fades(0.0, 2.0))
    ]);
}

#[test]
fn a_duplicate_keeps_both_fades() {
    let mut takes = chorus_faded(1.0, 2.0);

    let after = edited_with_exact_undo(&mut takes, |chorus| vec![Command::DuplicateClip { clip: chorus, start_tick: BAR_17, to_track: None }]);

    let parts = parts_on_vocals(&after, &takes);
    assert_eq!(parts.last().map(|copy| (copy.start_tick, copy.source.fades)), Some((BAR_17, fades(1.0, 2.0))));
}

#[test]
fn a_tempo_change_leaves_the_fades_in_frames_of_the_file() {
    let mut takes = chorus_faded(3.0, 3.0);

    takes.session.edit(vec![Command::SetTempo { bpm: 240.0 }]).unwrap();

    assert_eq!(fades_of(takes.session.project(), takes.chorus), fades(3.0, 3.0));
}

fn chorus_record(file: &mut Value, chorus: ClipId) -> &mut Value {
    let clips = file["clips"].as_array_mut().expect("a project file lists its clips");
    clips.iter_mut().find(|c| c["id"] == chorus.0).expect("the chorus is saved")
}

#[test]
fn fades_are_saved_in_frames_of_the_file_and_reopen_as_they_were() {
    let takes = chorus_faded(1.0, 2.0);
    let project = takes.session.project();
    let mut file = saved_json(project);

    let reopened = Project::from_file_text(&project.to_file_text()).unwrap();

    let record = chorus_record(&mut file, takes.chorus);
    assert_eq!((record["fade_in_frames"].clone(), record["fade_out_frames"].clone()), (SECOND.into(), (2 * SECOND).into()));
    assert_eq!(&reopened, project);
}

#[test]
fn a_clip_without_fades_saves_no_fade_fields_so_a_project_from_before_opens_unchanged() {
    let takes = a_synth_and_two_takes();
    let mut file = saved_json(takes.session.project());
    let record = chorus_record(&mut file, takes.chorus).as_object().unwrap().clone();

    let mut from_before = saved_json(takes.session.project());
    from_before["version"] = 16.into();
    let opened = Project::from_file_text(&from_before.to_string()).unwrap();

    assert!(!record.contains_key("fade_in_frames") && !record.contains_key("fade_out_frames"));
    assert_eq!(&opened, takes.session.project());
}

#[test]
fn a_fade_longer_than_any_clip_can_last_or_on_a_clip_of_notes_is_damaged() {
    let takes = a_synth_and_two_takes();
    let opened_with = |clip: ClipId, value: u64| {
        let mut file = saved_json(takes.session.project());
        chorus_record(&mut file, clip)["fade_out_frames"] = value.into();
        Project::from_file_text(&file.to_string()).map_err(|refused| refused.to_string())
    };

    assert_eq!(opened_with(takes.chorus, u64::MAX).unwrap_err(), format!("it is damaged: audio clip {} fades for longer than a clip can last", takes.chorus.0));
    assert_eq!(opened_with(takes.riff, 1).unwrap_err(), format!("it is damaged: clip {} holds notes and also says where its audio is", takes.riff.0));
}

#[test]
fn undoing_a_lengthen_after_a_faster_tempo_gives_the_fades_back_as_they_were() {
    let mut takes = chorus_faded(3.0, 3.0);
    takes.session.edit(vec![Command::SetTempo { bpm: 240.0 }]).unwrap();

    takes.session.edit(vec![Command::ResizeClip { clip: takes.chorus, start_tick: BAR_9, end_tick: BAR_17 }]).unwrap();
    takes.session.undo().unwrap();
    takes.session.undo().unwrap();

    assert_eq!(fades_of(takes.session.project(), takes.chorus), fades(3.0, 3.0));
}

#[test]
fn undoing_a_fade_after_a_faster_tempo_puts_the_fades_back_though_they_no_longer_fit() {
    let mut takes = chorus_faded(3.0, 3.0);
    takes.session.edit(vec![Command::SetTempo { bpm: 240.0 }]).unwrap();
    takes.session.edit(faded(takes.chorus, fades(1.0, 1.0))).unwrap();

    takes.session.undo().unwrap();

    assert_eq!(fades_of(takes.session.project(), takes.chorus), fades(3.0, 3.0));
    takes.session.redo().unwrap();
    assert_eq!(fades_of(takes.session.project(), takes.chorus), fades(1.0, 1.0));
}

#[test]
fn a_clip_landed_over_the_start_of_a_faded_clip_trims_it_and_its_fades_are_fitted_to_what_is_left() {
    let mut takes = chorus_faded(3.0, 3.0);
    let lands_over_bars_7_to_10 = 6 * BAR;
    let verse = takes.verse;

    let after = edited_with_exact_undo(&mut takes, |_| vec![Command::MoveClip { clip: verse, start_tick: lands_over_bars_7_to_10, to_track: None }]);

    let chorus = parts_on_vocals(&after, &takes).into_iter().find(|part| part.name == "Chorus take").expect("the chorus is still there");
    assert_eq!((chorus.start_tick, chorus.length_ticks, chorus.source.fades), (BAR_11, 2 * BAR, fades(3.0, 1.0)));
}

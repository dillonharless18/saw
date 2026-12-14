use crate::common;

use common::TIMES_A_ONE_BEAT_CLIP_PLAYS_IN_MAX_BARS_OF_32_16;
use saw_core::{AudioSource, Clip, ClipPlacement, Command, CommandError, MAX_AUDIO_TIMES_THROUGH, MAX_BARS, MAX_TRACKS, Project, Session, TimeSignature, TrackKind};

const TRACKS_AT_THE_LIMIT: usize = (MAX_AUDIO_TIMES_THROUGH / TIMES_A_ONE_BEAT_CLIP_PLAYS_IN_MAX_BARS_OF_32_16) as usize;

fn a_take() -> AudioSource {
    AudioSource { file: "audio/take.wav".to_string(), start_frame: 0, frames: 48_000, rate: 48_000, trimmed_frames: 0 }
}

fn one_beat_takes_looping_to_the_end_of(signature: TimeSignature, bars: u32, tracks: usize) -> Project {
    let mut project = Project::new(120.0, signature);
    project.apply(Command::SetLength { bars }).expect("a project can be this long");
    let beat = signature.ticks_per_beat();
    for number in 1..=tracks {
        let track = project.add_track_of_kind(&format!("Loop {number}"), TrackKind::Audio);
        let clip = project.add_clip(Clip::audio(beat, a_take()).named(&format!("Take {number}")));
        project.place(track, ClipPlacement::at(clip, 0).looping_over(u64::from(MAX_BARS) * signature.ticks_per_bar()));
    }
    project
}

fn one_beat_takes_of_32_16(bars: u32, tracks: usize) -> Project {
    one_beat_takes_looping_to_the_end_of(TimeSignature::new(32, 16), bars, tracks)
}

fn times_through_on(tracks: usize) -> u64 {
    tracks as u64 * TIMES_A_ONE_BEAT_CLIP_PLAYS_IN_MAX_BARS_OF_32_16
}

#[test]
fn every_time_a_looped_audio_clip_is_heard_through_counts_once() {
    assert_eq!(one_beat_takes_of_32_16(MAX_BARS, 3).audio_times_through(), times_through_on(3));
    assert_eq!(one_beat_takes_of_32_16(1, 3).audio_times_through(), 3 * 32);
}

#[test]
fn a_file_whose_looped_audio_clips_are_heard_through_more_times_than_a_project_plays_is_damaged_and_one_at_the_limit_opens() {
    let over = one_beat_takes_of_32_16(MAX_BARS, TRACKS_AT_THE_LIMIT + 1);
    let at_the_limit = one_beat_takes_of_32_16(MAX_BARS, TRACKS_AT_THE_LIMIT);

    let said = Project::from_file_text(&over.to_file_text()).unwrap_err().to_string();

    assert_eq!(
        said,
        format!(
            "it is damaged: its audio clips play through {} times, counting every repeat, and a project plays audio clips through at most {MAX_AUDIO_TIMES_THROUGH} times",
            times_through_on(TRACKS_AT_THE_LIMIT + 1)
        )
    );
    assert_eq!(Project::from_file_text(&at_the_limit.to_file_text()).unwrap(), at_the_limit);
}

#[test]
fn a_file_with_every_track_looping_a_one_beat_audio_clip_over_the_longest_project_is_damaged() {
    let every_track = one_beat_takes_looping_to_the_end_of(TimeSignature::new(32, 2), MAX_BARS, MAX_TRACKS);

    let opened = Project::from_file_text(&every_track.to_file_text());

    let times = MAX_TRACKS as u64 * u64::from(MAX_BARS) * 32;
    assert_eq!(
        opened.unwrap_err().to_string(),
        format!("it is damaged: its audio clips play through {times} times, counting every repeat, and a project plays audio clips through at most {MAX_AUDIO_TIMES_THROUGH} times")
    );
}

#[test]
fn lengthening_a_project_whose_looped_audio_clips_would_then_be_heard_through_more_times_than_a_project_plays_is_refused() {
    let mut session = Session::new(one_beat_takes_of_32_16(1, TRACKS_AT_THE_LIMIT + 1));
    let before = session.project().clone();

    let lengthened = session.edit(vec![Command::SetLength { bars: MAX_BARS }]);

    assert_eq!(lengthened, Err(CommandError::TooManyAudioTimesThrough { times: times_through_on(TRACKS_AT_THE_LIMIT + 1) }));
    assert_eq!(session.project(), &before);
}

#[test]
fn lengthening_a_project_to_the_limit_of_audio_times_through_is_allowed() {
    let mut session = Session::new(one_beat_takes_of_32_16(1, TRACKS_AT_THE_LIMIT));

    session.edit(vec![Command::SetLength { bars: MAX_BARS }]).unwrap();

    assert_eq!(session.project().audio_times_through(), times_through_on(TRACKS_AT_THE_LIMIT));
}

#[test]
fn a_step_refused_for_too_many_audio_times_through_says_how_to_bring_it_within_the_limit() {
    let refused = CommandError::TooManyAudioTimesThrough { times: times_through_on(TRACKS_AT_THE_LIMIT + 1) };

    assert_eq!(
        refused.to_string(),
        format!(
            "the project would play its audio clips through {} times, counting every repeat of a looped clip, and a project plays audio clips through at most {MAX_AUDIO_TIMES_THROUGH} times; shorten a loop or the project, or remove a looped audio clip",
            times_through_on(TRACKS_AT_THE_LIMIT + 1)
        )
    );
}

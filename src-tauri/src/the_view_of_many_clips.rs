use std::time::{Duration, Instant};

use saw_core::{AudioSource, Clip, Command, Project, Session, TimeSignature, TrackKind};

use crate::testing::page_json;
use crate::view::ProjectView;

const CLIPS: u64 = 20_000;
const CLIP_TICKS: u64 = 96;
const BARS: u32 = 500;
const TWO_SECONDS: Duration = Duration::from_secs(2);

fn a_track_of_clips_end_to_end(kind: TrackKind, clip: impl Fn() -> Clip) -> Session {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: BARS }).unwrap();
    let track = project.add_track_of_kind("Many", kind);
    for place in 0..CLIPS {
        let id = project.add_clip(clip());
        project.place_clip(track, id, place * CLIP_TICKS);
    }
    Session::new(project)
}

fn seen_within_two_seconds(session: &Session) -> serde_json::Value {
    let started = Instant::now();
    let view = ProjectView::of(session);
    assert!(started.elapsed() < TWO_SECONDS, "the view took {:?}", started.elapsed());
    page_json(view)
}

fn clips_of_the_last_track(view: &serde_json::Value) -> &Vec<serde_json::Value> {
    view["tracks"].as_array().unwrap().last().unwrap()["clips"].as_array().unwrap()
}

#[test]
fn a_track_of_twenty_thousand_note_clips_is_seen_within_two_seconds() {
    let session = a_track_of_clips_end_to_end(TrackKind::Instrument(saw_core::Sound::Synth), || Clip::midi(CLIP_TICKS, Vec::new()));

    let view = seen_within_two_seconds(&session);

    let clips = clips_of_the_last_track(&view);
    assert_eq!(clips.len() as u64, CLIPS);
    assert!(clips.iter().all(|clip| clip["crossfade"].is_null() && clip["fades"].is_null()));
}

#[test]
fn a_track_of_twenty_thousand_audio_clips_is_seen_within_two_seconds_each_joined_to_the_next() {
    let ten_seconds = 480_000;
    let session = a_track_of_clips_end_to_end(TrackKind::Audio, || Clip::audio(CLIP_TICKS, AudioSource::new("audio/a.wav", 0, ten_seconds, 48_000)));

    let view = seen_within_two_seconds(&session);

    let clips = clips_of_the_last_track(&view);
    assert_eq!(clips.len() as u64, CLIPS);
    let joined_to_the_next = |pair: &[serde_json::Value]| pair[0]["crossfade"]["nextClipId"] == pair[1]["id"] && pair[0]["crossfade"]["joinTick"] == pair[1]["startTick"];
    assert!(clips.windows(2).all(joined_to_the_next));
    assert!(clips.last().unwrap()["crossfade"].is_null());
}

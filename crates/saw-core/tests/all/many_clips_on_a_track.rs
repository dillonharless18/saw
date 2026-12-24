use std::time::{Duration, Instant};

use saw_core::{AudioSource, Clip, Command, Project, TimeSignature, TrackKind};

const CLIPS: u64 = 20_000;
const CLIP_TICKS: u64 = 96;
const TWO_SECONDS: Duration = Duration::from_secs(2);

fn a_track_of_audio_clips_end_to_end() -> Project {
    let ten_seconds = 480_000;
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 500 }).unwrap();
    let track = project.add_track_of_kind("Takes", TrackKind::Audio);
    for place in 0..CLIPS {
        let clip = project.add_clip(Clip::audio(CLIP_TICKS, AudioSource::new("audio/a.wav", 0, ten_seconds, 48_000)).named("Take"));
        project.place_clip(track, clip, place * CLIP_TICKS);
    }
    project
}

#[test]
fn a_track_of_twenty_thousand_audio_clips_is_put_in_words_within_two_seconds() {
    let project = a_track_of_audio_clips_end_to_end();

    let started = Instant::now();
    let words = project.overview();

    assert!(started.elapsed() < TWO_SECONDS, "the overview took {:?}", started.elapsed());
    assert!(words.contains("\"Takes\""), "{}", &words[..words.len().min(400)]);
}

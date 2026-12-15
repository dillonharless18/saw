use crate::common;

use common::{BAR, four_four_bars_long};
use saw_core::storage;
use saw_core::{AudioSource, Clip, Project, TrackKind};

const TAKE: &str = "audio/take 1.wav";
const SECOND_TAKE: &str = "audio/more/take 2.wav";
const RATE: u32 = 44_100;

fn source(file: &str) -> AudioSource {
    AudioSource { file: file.to_string(), start_frame: 0, frames: u64::from(RATE), rate: RATE, trimmed_frames: 0 }
}

fn two_takes_in_two_folders() -> Project {
    let mut project = four_four_bars_long(4);
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let first = project.add_clip(Clip::audio(BAR, source(TAKE)).named("Take 1"));
    project.place_clip(vocals, first, BAR);
    let second = project.add_clip(Clip::audio(BAR, source(SECOND_TAKE)).named("Take 2"));
    project.place_clip(vocals, second, 3 * BAR);
    project
}

#[test]
fn every_audio_file_named_is_listed_once() {
    let mut project = two_takes_in_two_folders();
    let vocals = project.tracks().iter().find(|track| track.kind == TrackKind::Audio).unwrap().id;
    let again = project.add_clip(Clip::audio(BAR, source(TAKE)).named("Take 1 again"));
    project.place_clip(vocals, again, 2 * BAR);

    assert_eq!(storage::audio_files_named(&project), vec![TAKE, SECOND_TAKE]);
}

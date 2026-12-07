use std::path::PathBuf;

use saw_core::{AudioSource, Clip, Command, Project, TimeSignature, TrackKind};
use saw_engine::{AudioId, AudioPool, RENDER_SAMPLE_RATE, Stereo, audio_files, audio_regions, render_to_the_end, wav_file};

const FILE_RATE: u32 = 44_100;
const TAKE: &str = "audio/click.wav";
const BAR: u64 = 3_840;
const FRAMES_A_TICK: u64 = 25;
const CLICK_AT_SECONDS: f64 = 0.5;
const SOURCE_START_SECONDS: f64 = 0.1;
const FILE_SECONDS: f64 = 1.0;
const CLICK: f32 = 0.9;
const WITHIN_FRAMES: u64 = 2;
const HEARD: f32 = 1e-4;

fn file_frames(seconds: f64) -> usize {
    (seconds * f64::from(FILE_RATE)) as usize
}

fn a_click_half_a_second_in() -> Vec<Stereo> {
    let mut frames = vec![Stereo::SILENCE; file_frames(FILE_SECONDS)];
    frames[file_frames(CLICK_AT_SECONDS)] = Stereo { left: CLICK, right: CLICK };
    frames
}

fn written_in_a_folder_of_its_own() -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("audio_clips_in_sync.saw");
    std::fs::create_dir_all(folder.join("audio")).unwrap();
    std::fs::write(folder.join(TAKE), wav_file(&a_click_half_a_second_in(), FILE_RATE)).unwrap();
    folder
}

fn a_take_from_bar_3() -> Project {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 8 }).unwrap();
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let source = AudioSource {
        file: TAKE.to_string(),
        start_frame: file_frames(SOURCE_START_SECONDS) as u64,
        frames: (file_frames(FILE_SECONDS) - file_frames(SOURCE_START_SECONDS)) as u64,
        rate: FILE_RATE,
    };
    let take = project.add_clip(Clip::audio(2 * BAR, source));
    project.place_clip(vocals, take, 2 * BAR);
    project
}

fn loudest_frame(frames: &[Stereo]) -> u64 {
    let loudness = |frame: &Stereo| frame.left.abs().max(frame.right.abs());
    frames.iter().enumerate().max_by(|a, b| loudness(a.1).total_cmp(&loudness(b.1))).map(|(at, _)| at as u64).unwrap()
}

#[test]
fn a_44_1_khz_wav_in_a_48_khz_session_plays_in_time_from_its_bar() {
    let folder = written_in_a_folder_of_its_own();
    let project = a_take_from_bar_3();
    let pool = AudioPool::new(RENDER_SAMPLE_RATE);
    assert_eq!(audio_files(&project), vec![TAKE]);
    pool.read(AudioId::new(TAKE), folder.join(TAKE)).finished().unwrap();

    let regions = audio_regions(&project, RENDER_SAMPLE_RATE, |id| pool.buffer(id));
    let render = render_to_the_end(&project, &regions);

    let bar_3 = 2 * BAR * FRAMES_A_TICK;
    let click_after_the_source_start = ((CLICK_AT_SECONDS - SOURCE_START_SECONDS) * f64::from(RENDER_SAMPLE_RATE)) as u64;
    assert!(loudest_frame(&render.frames).abs_diff(bar_3 + click_after_the_source_start) <= WITHIN_FRAMES);
    assert!(render.frames[..bar_3 as usize].iter().all(|frame| frame.left.abs() < HEARD && frame.right.abs() < HEARD));
}

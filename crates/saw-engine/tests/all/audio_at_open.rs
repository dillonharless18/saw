use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use saw_core::storage;
use saw_core::{AudioSource, Clip, Command, Project, TimeSignature, TrackKind};
use saw_engine::{AudioId, AudioPool, FileToRead, READERS_AT_ONCE, ReadError, Stereo, audio_files, grouped_by_file, wav_file};

const DEVICE_RATE: u32 = 48_000;
const BAR: u64 = 3_840;
const TAKE: &str = "audio/takesong.wav";

fn source(file: &str) -> AudioSource {
    AudioSource { file: file.to_string(), start_frame: 0, frames: 100, rate: DEVICE_RATE, trimmed_frames: 0 }
}

fn one_clip_a_bar_naming(files: &[&str]) -> Project {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: files.len() as u32 }).unwrap();
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    for (bar, file) in files.iter().enumerate() {
        let clip = project.add_clip(Clip::audio(BAR, source(file)));
        project.place_clip(vocals, clip, bar as u64 * BAR);
    }
    project
}

fn folder_with_one_take(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("audio-at-open-{test}.saw"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("audio")).unwrap();
    std::fs::write(folder.join(TAKE), wav_file(&vec![Stereo::SILENCE; 100], DEVICE_RATE)).unwrap();
    folder
}

fn to_read_in(folder: &Path, project: &Project) -> (Vec<FileToRead>, Vec<ReadError>) {
    grouped_by_file(audio_files(project).into_iter().map(|file| (file, storage::audio_file_to_read(folder, file))))
}

#[test]
fn every_name_that_reaches_one_file_is_read_once_and_holds_the_same_buffer() {
    let folder = folder_with_one_take("names-for-one-file");
    std::fs::hard_link(folder.join(TAKE), folder.join("audio/hard-linked.wav")).unwrap();
    let names = [TAKE, "audio/TAKESONG.wav", "audio/tAkEsOnG.wav", "audio/hard-linked.wav"];
    let project = one_clip_a_bar_naming(&names);
    let pool = AudioPool::new(DEVICE_RATE);

    let (to_read, refused) = to_read_in(&folder, &project);
    let refused_while_reading = pool.read_each(to_read.clone());

    assert!(refused.is_empty() && refused_while_reading.is_empty(), "{refused:?} {refused_while_reading:?}");
    assert_eq!(to_read.len(), 1);
    assert_eq!(to_read[0].names, names.map(AudioId::new).to_vec());
    let first = pool.buffer(&AudioId::new(TAKE)).unwrap();
    assert!(names.iter().all(|name| pool.buffer(&AudioId::new(*name)).is_some_and(|buffer| buffer.is(&first))));
}

#[test]
fn a_name_that_reaches_no_readable_file_is_refused_and_the_others_are_read() {
    let folder = folder_with_one_take("one-missing");
    let project = one_clip_a_bar_naming(&[TAKE, "audio/missing.wav"]);

    let (to_read, refused) = to_read_in(&folder, &project);

    assert_eq!(to_read.iter().map(|file| file.names.clone()).collect::<Vec<_>>(), vec![vec![AudioId::new(TAKE)]]);
    assert_eq!(refused.len(), 1);
}

#[test]
fn the_files_a_project_names_are_listed_in_a_time_that_grows_with_their_number_alone() {
    const NAMES: usize = 80_000;
    let names: Vec<String> = (0..NAMES).map(|n| format!("audio/{n}.wav")).collect();
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 999 }).unwrap();
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    for (at, name) in names.iter().enumerate() {
        let clip = project.add_clip(Clip::audio(1, source(name)));
        project.place_clip(vocals, clip, at as u64 * 2);
    }

    let started = Instant::now();
    let listed = audio_files(&project);

    assert_eq!(listed.len(), NAMES);
    assert!(started.elapsed() < Duration::from_secs(1), "{:?}", started.elapsed());
}

#[test]
fn files_are_read_a_few_at_a_time_and_every_one_is_read() {
    const FILES: usize = 4 * READERS_AT_ONCE + 1;
    let open = Arc::new(AtomicUsize::new(0));
    let most_open = Arc::new(AtomicUsize::new(0));
    let pool = AudioPool::new(DEVICE_RATE);
    let files = (0..FILES).map(|n| {
        let (open, most_open) = (open.clone(), most_open.clone());
        let read = move || {
            let now_open = open.fetch_add(1, Ordering::SeqCst) + 1;
            most_open.fetch_max(now_open, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(20));
            open.fetch_sub(1, Ordering::SeqCst);
            Ok(Cursor::new(wav_file(&[Stereo::SILENCE; 10], DEVICE_RATE)))
        };
        (vec![AudioId::new(format!("{n}"))], read)
    });

    let refused = pool.read_each_from(files);

    assert!(refused.is_empty(), "{refused:?}");
    assert!((0..FILES).all(|n| pool.buffer(&AudioId::new(format!("{n}"))).is_some()));
    assert!(most_open.load(Ordering::SeqCst) <= READERS_AT_ONCE, "{}", most_open.load(Ordering::SeqCst));
}

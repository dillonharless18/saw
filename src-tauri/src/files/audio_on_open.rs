use std::path::{Path, PathBuf};

use saw_core::storage;
use saw_core::{AudioSource, Clip, Command, MissingAudio, Note, Project, Session, Sound, TimeSignature, TrackId, TrackKind, TrackSetting};
use saw_engine::{AudioId, AudioProcessor, Stereo, wav_file};

use super::{audio_read_for, replace_with_opened, save_in};
use crate::testing::{app_state_on_an_engine, page_json};
use crate::{AppState, ProjectView, track_setting_set};

const DEVICE_RATE: u32 = 48_000;
const FILE_RATE: u32 = 44_100;
const STEREO: usize = 2;
const BAR: u64 = 3_840;
const BAR_FRAMES: usize = 96_000;
const SETTLED: usize = 4_800;
const LEVEL: f32 = 0.5;
const TAKE: &str = "audio/take.wav";
const HEARD: f32 = 1e-3;
const HALF: f32 = 0.5;
const NEAR: f32 = 0.02;

struct Opened {
    state: AppState,
    processor: AudioProcessor,
    synth: TrackId,
    vocals: TrackId,
}

fn a_steady_take(seconds: u32) -> Vec<Stereo> {
    vec![Stereo { left: LEVEL, right: LEVEL }; (seconds * FILE_RATE) as usize]
}

fn a_take_on_bar_2() -> Project {
    a_take_on_bar_2_after(Vec::new())
}

fn a_take_on_bar_2_after(synth_notes: Vec<Note>) -> Project {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 4 }).unwrap();
    let synth = project.add_track_playing("Synth", Sound::Synth);
    if !synth_notes.is_empty() {
        let notes = project.add_clip(Clip::midi(BAR, synth_notes));
        project.place_clip(synth, notes, 0);
    }
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let source = AudioSource { file: TAKE.to_string(), start_frame: 0, frames: u64::from(2 * FILE_RATE), rate: FILE_RATE, trimmed_frames: 0 };
    let take = project.add_clip(Clip::audio(BAR, source));
    project.place_clip(vocals, take, BAR);
    project
}

fn saved_with_its_take(test: &str) -> PathBuf {
    saved_as(test, &a_take_on_bar_2())
}

fn saved_as(test: &str, project: &Project) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-audio-{}-{test}", std::process::id())).join("Song.saw");
    let _ = std::fs::remove_dir_all(&folder);
    storage::save(&folder, project).unwrap();
    put_the_take_back(&folder);
    folder
}

fn put_the_take_back(folder: &Path) {
    let take = storage::audio_file_in(folder, TAKE);
    std::fs::create_dir_all(take.parent().unwrap()).unwrap();
    std::fs::write(take, wav_file(&a_steady_take(2), FILE_RATE)).unwrap();
}

fn take_removed(folder: PathBuf) -> PathBuf {
    std::fs::remove_file(storage::audio_file_in(&folder, TAKE)).unwrap();
    folder
}

fn track_named(state: &AppState, name: &str) -> TrackId {
    state.session.lock().unwrap().project().tracks().iter().find(|track| track.name == name).unwrap().id
}

impl Opened {
    fn from(folder: &Path) -> Opened {
        Self::told_from(folder).0
    }

    fn told_from(folder: &Path) -> (Opened, Option<String>) {
        let (state, processor) = app_state_on_an_engine(Session::new(Project::empty_with_track_named("Synth", TimeSignature::new(4, 4))), DEVICE_RATE);
        let notice = replace_with_opened(&state, storage::open(folder).unwrap(), folder).unwrap().notice;
        let (synth, vocals) = (track_named(&state, "Synth"), track_named(&state, "Vocals"));
        (Opened { state, processor, synth, vocals }, notice)
    }

    fn reopened(self, folder: &Path) -> Opened {
        replace_with_opened(&self.state, storage::open(folder).unwrap(), folder).unwrap();
        self
    }

    fn audio_missing(&self) -> MissingAudio {
        self.state.session.lock().unwrap().audio_missing().clone()
    }

    fn take_as_the_page_sees_it(&self) -> serde_json::Value {
        let view = page_json(ProjectView::of(&self.state.session.lock().unwrap()));
        view["tracks"][1]["clips"][0]["kind"].clone()
    }

    fn set(&self, track: TrackId, setting: TrackSetting) {
        track_setting_set(&self.state, track, setting).unwrap();
    }

    fn loudest_over(&mut self, frames: usize) -> f32 {
        let mut out = vec![0.0; frames * STEREO];
        self.processor.process(&mut out, STEREO);
        out.iter().fold(0.0, |loudest, sample| loudest.max(sample.abs()))
    }

    fn played_over_bars_1_and_2(&mut self) -> (f32, f32) {
        self.state.engine.lock().unwrap().toggle();
        let bar_1 = self.loudest_over(BAR_FRAMES);
        self.loudest_over(SETTLED);
        (bar_1, self.loudest_over(BAR_FRAMES / 2))
    }

    fn loudness_on_bar_2(&mut self) -> f32 {
        self.played_over_bars_1_and_2().1
    }
}

#[test]
fn opening_a_project_holding_an_audio_clip_plays_it_from_its_bar() {
    let mut opened = Opened::from(&saved_with_its_take("plays"));

    let (bar_1, bar_2) = opened.played_over_bars_1_and_2();

    assert!(bar_1 < HEARD, "silent before the clip: {bar_1}");
    assert!((bar_2 - LEVEL).abs() < NEAR, "the take at its own level on bar 2: {bar_2}");
}

#[test]
fn an_audio_clip_on_a_muted_track_is_silent() {
    let mut opened = Opened::from(&saved_with_its_take("muted"));

    opened.set(opened.vocals, TrackSetting::Muted(true));
    let heard = opened.loudness_on_bar_2();

    assert!(heard < HEARD, "{heard}");
}

#[test]
fn an_audio_clip_is_silent_while_another_track_is_soloed_and_heard_when_its_own_is() {
    let mut others = Opened::from(&saved_with_its_take("soloed-other"));
    let mut own = Opened::from(&saved_with_its_take("soloed-own"));

    others.set(others.synth, TrackSetting::Soloed(true));
    own.set(own.vocals, TrackSetting::Soloed(true));
    let with_another_soloed = others.loudness_on_bar_2();
    let with_its_own_soloed = own.loudness_on_bar_2();

    assert!(with_another_soloed < HEARD, "{with_another_soloed}");
    assert!((with_its_own_soloed - LEVEL).abs() < NEAR, "{with_its_own_soloed}");
}

#[test]
fn an_audio_clip_follows_its_tracks_volume_on_the_faders_square_law_as_every_track_does() {
    let mut opened = Opened::from(&saved_with_its_take("volume"));

    opened.set(opened.vocals, TrackSetting::Volume(HALF));
    let heard = opened.loudness_on_bar_2();

    let level_at_half_volume = HALF * HALF;
    assert!((heard - LEVEL * level_at_half_volume).abs() < NEAR, "{heard}");
}

#[test]
fn a_projects_audio_is_decoded_by_a_step_that_needs_no_lock_of_the_apps_so_it_runs_before_the_session_is_locked() {
    let folder = saved_with_its_take("off-the-lock");
    let (state, _processor) = app_state_on_an_engine(Session::new(Project::empty_with_track_named("Synth", TimeSignature::new(4, 4))), DEVICE_RATE);
    let project = storage::open(&folder).unwrap();

    let _held = state.session.lock().unwrap();
    let pool = audio_read_for(&project, &folder, DEVICE_RATE);

    assert_eq!(pool.buffer(&AudioId::new(TAKE)).map(|buffer| buffer.frames().len()), Some(2 * DEVICE_RATE as usize));
}

#[test]
fn a_project_whose_audio_cannot_be_read_still_opens_and_plays_nothing_for_it() {
    let folder = saved_with_its_take("missing");
    std::fs::remove_file(storage::audio_file_in(&folder, TAKE)).unwrap();
    let mut opened = Opened::from(&folder);

    let heard = opened.loudness_on_bar_2();

    assert!(heard < HEARD, "{heard}");
}

#[cfg(unix)]
fn read_without_waiting(folder: &Path) -> Option<saw_engine::AudioPool> {
    let (send, read) = std::sync::mpsc::channel();
    let reading = folder.to_path_buf();
    std::thread::spawn(move || {
        let project = storage::open(&reading).unwrap();
        let _ = send.send(audio_read_for(&project, &reading, DEVICE_RATE));
    });
    read.recv_timeout(std::time::Duration::from_secs(5)).ok()
}

#[cfg(unix)]
#[test]
fn a_take_that_is_a_pipe_is_not_read_and_the_project_opens_without_waiting() {
    let folder = saved_with_its_take("pipe");
    let take = storage::audio_file_in(&folder, TAKE);
    std::fs::remove_file(&take).unwrap();
    assert!(std::process::Command::new("mkfifo").arg(&take).status().unwrap().success());

    let pool = read_without_waiting(&folder);
    if pool.is_none() {
        let _ = std::fs::OpenOptions::new().write(true).open(&take);
    }

    assert!(pool.is_some_and(|pool| pool.buffer(&AudioId::new(TAKE)).is_none()));
}

#[cfg(unix)]
#[test]
fn a_take_that_links_outside_the_project_folder_is_not_read() {
    let folder = saved_with_its_take("links-outside");
    let take = storage::audio_file_in(&folder, TAKE);
    let outside = folder.parent().unwrap().join("outside.wav");
    std::fs::rename(&take, &outside).unwrap();
    std::os::unix::fs::symlink(&outside, &take).unwrap();

    let pool = read_without_waiting(&folder).unwrap();

    assert!(pool.buffer(&AudioId::new(TAKE)).is_none());
}

fn a_synth_beat_on_bar_1() -> Vec<Note> {
    vec![Note { pitch: 69, start_tick: 0, duration_ticks: 960, velocity: 100 }]
}

const TOLD: &str = "The audio clip “Vocals” is silent: its file audio/take.wav is missing or cannot be read. Put it back in the project folder and open the project again.";

#[test]
fn a_project_whose_audio_file_is_gone_opens_with_its_clip_marked_missing_and_told() {
    let folder = take_removed(saved_with_its_take("gone-marked"));

    let (opened, notice) = Opened::told_from(&folder);

    assert_eq!(opened.audio_missing(), MissingAudio::of([TAKE.to_string()]));
    assert_eq!(opened.take_as_the_page_sees_it(), "missingAudio");
    assert_eq!(notice.as_deref(), Some(TOLD));
}

#[test]
fn a_project_whose_audio_file_cannot_be_decoded_opens_with_its_clip_marked_missing() {
    let folder = saved_with_its_take("undecodable");
    std::fs::write(storage::audio_file_in(&folder, TAKE), b"not a wav file").unwrap();

    let (opened, notice) = Opened::told_from(&folder);

    assert_eq!(opened.take_as_the_page_sees_it(), "missingAudio");
    assert_eq!(notice.as_deref(), Some(TOLD));
}

#[test]
fn a_project_whose_audio_is_all_there_is_told_nothing_and_its_clip_is_audio() {
    let (opened, notice) = Opened::told_from(&saved_with_its_take("all-there"));

    assert_eq!((opened.audio_missing(), notice), (MissingAudio::none(), None));
    assert_eq!(opened.take_as_the_page_sees_it(), "audio");
}

#[test]
fn the_rest_of_a_project_whose_audio_is_missing_still_plays() {
    let folder = take_removed(saved_as("rest-plays", &a_take_on_bar_2_after(a_synth_beat_on_bar_1())));
    let mut opened = Opened::from(&folder);

    let (bar_1, bar_2) = opened.played_over_bars_1_and_2();

    assert!(bar_1 > HEARD, "the synth is heard on bar 1: {bar_1}");
    assert!(bar_2 < HEARD, "the missing take is silent on bar 2: {bar_2}");
}

#[test]
fn resaved_in_place_and_its_file_put_back_the_clip_plays_on_the_next_open() {
    let folder = take_removed(saved_with_its_take("put-back"));
    let opened = Opened::from(&folder);

    save_in(&opened.state, folder.clone()).unwrap();
    put_the_take_back(&folder);
    let mut opened = opened.reopened(&folder);

    assert_eq!(opened.audio_missing(), MissingAudio::none());
    assert_eq!(opened.take_as_the_page_sees_it(), "audio");
    assert!((opened.loudness_on_bar_2() - LEVEL).abs() < NEAR);
}

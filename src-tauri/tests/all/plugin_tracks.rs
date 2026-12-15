use std::path::PathBuf;
use std::time::Duration;

use saw_disk as disk;
use saw_core::{Command, Note, PluginRef, Project, Session, StripKey, TrackId};
use saw_engine::{AudioProcessor, EngineHandle, KeyEvent, LiveKeys, PlayingThrough, Sequence, Stereo, create_engine, render_to_the_end_through};
use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN, PluginHelpers};
use saw_plugin_host::Deadline;

use crate::common::{A4, BEAT, BLOCK_FRAMES, FAKE_TONE, FRAMES_A_BEAT, LOUD, SAMPLE_RATE, TWO_CHANNELS, first_sounding, played_back, project_playing, the_fake_helper};

const DLS_MUSIC_DEVICE: &str = "au:aumu:dls :appl";
const FAKE_DELAYED: &str = "fake:delayed";
const NO_SUCH_PLUGIN: &str = "fake:choir";
const NOT_INSTALLED: &str = "au:aumu:none:none";
const SAVED_STATE: &[u8] = b"the choir as it was left";
const TWO_BEATS_AND_A_BIT: usize = 2 * FRAMES_A_BEAT + 3 * BLOCK_FRAMES;
const A_SINE_STARTS_AT_ZERO: usize = 1;
const CLEARLY_HEARD: f32 = 0.01;
const LONG_ENOUGH_FOR_A_BUSY_MACHINE: Duration = Duration::from_secs(5);

fn helper_start() -> HelperStart {
    HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN }
}

fn plugin(id: &str) -> PluginRef {
    PluginRef { id: id.to_string(), state: Vec::new() }
}

fn a_note_on_the_second_beat() -> Vec<Note> {
    vec![Note::new(A4, BEAT, BEAT / 2, LOUD)]
}

fn session_playing(id: &str, notes: Vec<Note>) -> (Session, TrackId) {
    let (project, track) = project_playing(notes);
    let mut session = Session::new(project);
    session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(plugin(id)) }]).expect("the plugin is set");
    (session, track)
}

struct Playing {
    handle: EngineHandle,
    processor: AudioProcessor,
    helpers: PluginHelpers,
}

fn following(project: &Project) -> Playing {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    let mut helpers = PluginHelpers::new(helper_start());
    helpers.follow(project, &mut handle);
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    Playing { handle, processor, helpers }
}

impl Playing {
    fn next(&mut self, frames: usize) -> Vec<Stereo> {
        let mut out = vec![0.0; frames * TWO_CHANNELS];
        for block in out.chunks_mut(BLOCK_FRAMES * TWO_CHANNELS) {
            self.processor.process(block, TWO_CHANNELS);
        }
        out.chunks(TWO_CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }).collect()
    }

    fn played(mut self, frames: usize) -> Vec<Stereo> {
        self.handle.play();
        self.next(frames)
    }
}

fn peak(frames: &[Stereo]) -> f32 {
    frames.iter().fold(0.0, |peak, frame| peak.max(frame.left.abs()).max(frame.right.abs()))
}

fn assert_sounds_from_the_second_beat(frames: &[Stereo]) {
    assert_eq!(peak(&frames[..FRAMES_A_BEAT]), 0.0, "silent before its note");
    assert!(peak(&frames[FRAMES_A_BEAT..]) > CLEARLY_HEARD, "its note is heard");
}

#[test]
fn a_track_with_dls_music_device_sounds_its_notes_in_playback() {
    let (session, _) = session_playing(DLS_MUSIC_DEVICE, a_note_on_the_second_beat());

    assert_sounds_from_the_second_beat(&following(session.project()).played(TWO_BEATS_AND_A_BIT));
}

#[test]
fn a_track_with_dls_music_device_sounds_its_notes_in_an_offline_render() {
    let (session, track) = session_playing(DLS_MUSIC_DEVICE, a_note_on_the_second_beat());
    let (_helper, instrument) = helper_start().started(&plugin(DLS_MUSIC_DEVICE)).expect("DLSMusicDevice starts in a helper");

    let render = render_to_the_end_through(session.project(), &[], PlayingThrough::instruments(vec![(track, Box::new(instrument))]));

    assert_sounds_from_the_second_beat(&render.frames);
}

#[test]
fn a_plugins_reported_latency_is_made_up_for_so_its_notes_sound_on_the_frames_of_one_with_none() {
    let (late, _) = session_playing(FAKE_DELAYED, a_note_on_the_second_beat());
    let (on_time, _) = session_playing(FAKE_TONE, a_note_on_the_second_beat());

    let late = following(late.project()).played(TWO_BEATS_AND_A_BIT);

    assert_eq!(late, following(on_time.project()).played(TWO_BEATS_AND_A_BIT));
    let sounding = first_sounding(&late).expect("the note is heard");
    assert!((FRAMES_A_BEAT..=FRAMES_A_BEAT + A_SINE_STARTS_AT_ZERO).contains(&sounding), "first heard at {sounding}, the beat is at {FRAMES_A_BEAT}");
}

#[test]
fn an_offline_render_makes_up_for_a_plugins_reported_latency() {
    let (session, track) = session_playing(FAKE_DELAYED, a_note_on_the_second_beat());
    let (_late_helper, late) = helper_start().started(&plugin(FAKE_DELAYED)).expect("the delayed fake starts");
    let (_helper, on_time) = helper_start().started(&plugin(FAKE_TONE)).expect("the fake tone starts");

    let late = render_to_the_end_through(session.project(), &[], PlayingThrough::instruments(vec![(track, Box::new(late))]));
    let on_time = render_to_the_end_through(session.project(), &[], PlayingThrough::instruments(vec![(track, Box::new(on_time))]));

    assert_eq!(late, on_time);
}

fn live_keys_on(playing: &mut Playing) -> LiveKeys {
    playing.handle.take_live_keys().expect("the live keys")
}

#[test]
fn live_keys_on_a_plugin_track_play_the_plugin() {
    let (session, track) = session_playing(FAKE_TONE, Vec::new());
    let mut playing = following(session.project());
    let mut keys = live_keys_on(&mut playing);
    assert_eq!(peak(&playing.next(BLOCK_FRAMES)), 0.0);

    keys.key(track, KeyEvent::Down { pitch: A4, velocity: LOUD });
    let held = playing.next(FRAMES_A_BEAT);
    keys.key(track, KeyEvent::Up { pitch: A4 });
    let let_go = playing.next(BLOCK_FRAMES);

    assert!(peak(&held) > CLEARLY_HEARD, "the plugin plays the key");
    assert_eq!(peak(&let_go[1..]), 0.0, "and lets it go");
}

#[test]
fn a_track_whose_plugin_is_cleared_plays_its_built_in_sound_again() {
    let (mut session, track) = session_playing(FAKE_TONE, a_note_on_the_second_beat());
    let mut playing = following(session.project());
    session.edit(vec![Command::SetTrackInstrument { track, instrument: None }]).expect("the plugin is cleared");

    let Playing { helpers, handle, .. } = &mut playing;
    helpers.follow(session.project(), handle);
    handle.load(Sequence::from_project(session.project(), SAMPLE_RATE));

    assert_eq!(playing.played(TWO_BEATS_AND_A_BIT), played_back(session.project(), Vec::new(), TWO_BEATS_AND_A_BIT));
}

#[test]
fn a_plugin_that_cannot_start_is_told_of_once_and_leaves_its_track_missing_and_silent() {
    let (session, track) = session_playing(NO_SUCH_PLUGIN, a_note_on_the_second_beat());
    let mut playing = following(session.project());

    let notices = playing.helpers.newly_stopped(session.project(), &[]);

    assert_eq!(notices.len(), 1);
    assert!(notices[0].words.contains("is missing or could not start"), "{}", notices[0].words);
    assert_eq!(playing.helpers.newly_stopped(session.project(), &[]), Vec::new());
    assert_eq!(playing.helpers.missing(), vec![track]);
    assert_eq!(first_sounding(&playing.played(TWO_BEATS_AND_A_BIT)), None);
}

#[test]
fn a_track_whose_plugin_starts_is_not_missing() {
    let (session, _) = session_playing(FAKE_TONE, a_note_on_the_second_beat());
    assert_eq!(following(session.project()).helpers.missing(), Vec::new());
}

fn a_project_folder(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-missing-plugin-{}-{test}", std::process::id()));
    let _a_folder_left_by_an_earlier_run = std::fs::remove_dir_all(&folder);
    folder
}

fn instrument_of(project: &Project, track: TrackId) -> Option<PluginRef> {
    project.tracks().iter().find(|t| t.id == track).and_then(|t| t.instrument.clone())
}

#[test]
fn a_project_naming_a_plugin_that_is_not_installed_opens_with_its_track_missing_and_keeps_the_state_when_saved_again() {
    let (mut session, track) = session_playing(FAKE_TONE, a_note_on_the_second_beat());
    let not_installed = PluginRef { id: NOT_INSTALLED.to_string(), state: SAVED_STATE.to_vec() };
    session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(not_installed.clone()) }]).expect("the plugin is set");
    let (first, second) = (a_project_folder("first"), a_project_folder("second"));
    disk::save(&first, session.project()).expect("the project is saved");

    let opened = disk::open(&first).expect("the project opens");
    let mut playing = following(&opened);
    assert_eq!(playing.helpers.missing(), vec![track]);
    let notices = playing.helpers.newly_stopped(&opened, &[]);
    assert!(notices.iter().any(|notice| notice.strip == StripKey::Track(track) && notice.words.contains(NOT_INSTALLED)), "{notices:?}");
    assert_eq!(first_sounding(&playing.played(TWO_BEATS_AND_A_BIT)), None, "its track is silent");

    disk::save(&second, &opened).expect("the project is saved again");
    assert_eq!(instrument_of(&disk::open(&second).expect("it opens again"), track), Some(not_installed));
    let _ = (std::fs::remove_dir_all(&first), std::fs::remove_dir_all(&second));
}

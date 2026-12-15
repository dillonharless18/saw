use std::thread;
use std::time::{Duration, Instant};

use saw_core::{Clip, Command, Note, PluginRef, Project, Session, Sound, TimeSignature, StripKey, TrackId};
use saw_engine::{AudioProcessor, EngineHandle, Sequence, Stereo, create_engine};
use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN, PluginHelpers, PluginNotice};
use saw_plugin_host::{Deadline, Found, PluginKind};

use crate::common::{A4, BEAT, BLOCK_FRAMES, C5, FRAMES_A_BEAT, LOUD, SAMPLE_RATE, TWO_CHANNELS, played_back, the_fake_helper};

const E5: u8 = 76;
const FRAGILE: &str = "fake:fragile";
const THE_BREAKING_PITCH: u8 = 0;
const BAR: u64 = 4 * BEAT;
const LONG_ENOUGH_TO_STOP: Duration = Duration::from_secs(5);
const LONG_ENOUGH_FOR_A_BUSY_MACHINE: Duration = Duration::from_millis(250);
const A_WHILE: Duration = Duration::from_millis(10);

struct Band {
    project: Project,
    fragile: TrackId,
    built_in: TrackId,
}

fn fragile() -> PluginRef {
    PluginRef { id: FRAGILE.to_string(), state: Vec::new() }
}

fn a_fragile_plugin_beside_a_built_in_sound(fragile_notes: Vec<Note>) -> Band {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let fragile_clip = project.add_clip(Clip::midi(2 * BAR, fragile_notes));
    let fragile_track = project.add_track_playing("Strings", Sound::Synth);
    project.place_clip(fragile_track, fragile_clip, 0);
    let built_in_clip = project.add_clip(Clip::midi(2 * BAR, vec![Note::new(C5, 0, 2 * BAR, LOUD)]));
    let built_in = project.add_track_playing("Lead", Sound::Synth);
    project.place_clip(built_in, built_in_clip, 0);
    let mut session = Session::new(project);
    session.edit(vec![Command::SetTrackInstrument { track: fragile_track, instrument: Some(fragile()) }]).expect("the fragile plugin is set");
    Band { project: session.project().clone(), fragile: fragile_track, built_in }
}

fn a_held_tone_and_the_breaking_note() -> Vec<Note> {
    vec![Note::new(A4, 0, 2 * BAR, LOUD), Note::new(THE_BREAKING_PITCH, BEAT, BEAT, LOUD)]
}

fn helpers() -> PluginHelpers {
    PluginHelpers::new(HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN })
}

struct Playing {
    handle: EngineHandle,
    processor: AudioProcessor,
    helpers: PluginHelpers,
}

fn playing(project: &Project, fragile: TrackId) -> Playing {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    let mut helpers = helpers();
    helpers.play(project, fragile, &mut handle).expect("the fragile plugin starts");
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    handle.play();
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

    fn notices_once_stopped(&mut self, project: &Project) -> Vec<PluginNotice> {
        self.notices_once_stopped_naming(project, &[])
    }

    fn notices_once_stopped_naming(&mut self, project: &Project, found: &[Found]) -> Vec<PluginNotice> {
        let started = Instant::now();
        loop {
            let notices = self.helpers.newly_stopped(project, found);
            if !notices.is_empty() || started.elapsed() > LONG_ENOUGH_TO_STOP {
                return notices;
            }
            thread::sleep(A_WHILE);
        }
    }
}

fn the_built_in_track_alone(band: &Band, frames: usize) -> Vec<Stereo> {
    played_back(&band.project.track_alone(band.built_in), Vec::new(), frames)
}

#[test]
fn a_plugin_that_aborts_silences_only_its_track_and_the_others_play_on() {
    let band = a_fragile_plugin_beside_a_built_in_sound(a_held_tone_and_the_breaking_note());
    let mut playing = playing(&band.project, band.fragile);
    let first_beat = playing.next(FRAMES_A_BEAT);
    let built_in_alone = the_built_in_track_alone(&band, 4 * FRAMES_A_BEAT);
    assert_ne!(first_beat, built_in_alone[..FRAMES_A_BEAT], "the plugin sounds before it breaks");

    let broken_beat = playing.next(FRAMES_A_BEAT);
    assert_eq!(playing.notices_once_stopped(&band.project).len(), 1, "its helper has stopped");
    let after = playing.next(2 * FRAMES_A_BEAT);

    assert_eq!(after, built_in_alone[2 * FRAMES_A_BEAT..], "after the crash the built-in track plays on alone");
    assert_eq!(broken_beat, built_in_alone[FRAMES_A_BEAT..2 * FRAMES_A_BEAT], "the built-in track plays on through the slice the plugin broke in");
}

#[test]
fn the_notice_names_the_plugin_and_its_track_and_comes_once() {
    let band = a_fragile_plugin_beside_a_built_in_sound(a_held_tone_and_the_breaking_note());
    let mut playing = playing(&band.project, band.fragile);
    playing.next(2 * FRAMES_A_BEAT);

    let notices = playing.notices_once_stopped(&band.project);

    assert_eq!(notices.len(), 1);
    assert!(notices[0].words.contains("“fake:fragile”") && notices[0].words.contains("“Strings”"), "{}", notices[0].words);
    assert_eq!(notices[0].strip, StripKey::Track(band.fragile));
    assert_eq!(playing.helpers.newly_stopped(&band.project, &[]), Vec::<PluginNotice>::new(), "a stopped helper is told of once");
}

#[test]
fn the_notice_names_the_plugin_by_the_name_a_scan_found_it_under() {
    let band = a_fragile_plugin_beside_a_built_in_sound(a_held_tone_and_the_breaking_note());
    let mut playing = playing(&band.project, band.fragile);
    playing.next(2 * FRAMES_A_BEAT);
    let found = [Found { id: FRAGILE.to_string(), name: "Glass Harp".to_string(), maker: "Fakes".to_string(), kind: PluginKind::Instrument, declared: vec![] }];

    let notices = playing.notices_once_stopped_naming(&band.project, &found);

    assert_eq!(notices.len(), 1);
    assert!(notices[0].words.starts_with("The plugin “Glass Harp” on “Strings” stopped"), "{}", notices[0].words);
    assert!(!notices[0].words.contains(FRAGILE), "{}", notices[0].words);
}

fn the_fourth_beat_after_a_crash_and_a_restart(notes: Vec<Note>) -> (Vec<Stereo>, Vec<Stereo>) {
    let band = a_fragile_plugin_beside_a_built_in_sound(notes);
    let mut playing = playing(&band.project, band.fragile);
    playing.next(2 * FRAMES_A_BEAT);
    assert_eq!(playing.notices_once_stopped(&band.project).len(), 1, "the plugin crashed");
    let built_in_alone = the_built_in_track_alone(&band, 5 * FRAMES_A_BEAT);
    assert_eq!(playing.next(FRAMES_A_BEAT), built_in_alone[2 * FRAMES_A_BEAT..3 * FRAMES_A_BEAT], "silent until restarted");

    let Playing { handle, helpers, .. } = &mut playing;
    helpers.play(&band.project, band.fragile, handle).expect("the plugin restarts");
    playing.next(FRAMES_A_BEAT);
    let fourth_beat = playing.next(FRAMES_A_BEAT);
    assert_eq!(playing.helpers.newly_stopped(&band.project, &[]), Vec::<PluginNotice>::new(), "the new helper runs");
    (fourth_beat, built_in_alone[4 * FRAMES_A_BEAT..].to_vec())
}

#[test]
fn restarting_the_plugin_brings_its_sound_back_and_it_plays_new_notes() {
    let mut with_a_new_note = a_held_tone_and_the_breaking_note();
    with_a_new_note.push(Note::new(E5, BAR, BEAT, LOUD));

    let (with_it, built_in_alone) = the_fourth_beat_after_a_crash_and_a_restart(with_a_new_note);
    let (without_it, _) = the_fourth_beat_after_a_crash_and_a_restart(a_held_tone_and_the_breaking_note());

    assert_ne!(without_it, built_in_alone, "the held tone sounds again once restarted");
    assert_ne!(with_it, without_it, "the restarted plugin hears the notes that come after");
}

#[test]
fn a_crash_and_a_restart_leave_the_project_and_its_undo_history_unchanged() {
    let band = a_fragile_plugin_beside_a_built_in_sound(a_held_tone_and_the_breaking_note());
    let mut session = Session::new(band.project.clone());
    session.edit(vec![Command::RenameTrack { track: band.built_in, name: "Melody".to_string() }]).expect("renamed");
    session.undo().expect("undone");
    let (project, done, redo) = (session.project().clone(), session.done_step_ids(), session.redo_step_id());

    let mut playing = playing(session.project(), band.fragile);
    playing.next(2 * FRAMES_A_BEAT);
    assert_eq!(playing.notices_once_stopped(session.project()).len(), 1, "the plugin crashed");
    let Playing { handle, helpers, .. } = &mut playing;
    helpers.play(session.project(), band.fragile, handle).expect("the plugin restarts");

    assert_eq!((session.project(), session.done_step_ids(), session.redo_step_id()), (&project, done, redo));
}

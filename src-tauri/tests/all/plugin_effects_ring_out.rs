use std::process::Command as Shell;
use std::thread;
use std::time::Duration;

use saw_core::{Clip, Command, Note, Pad, PluginRef, Project, Session, Sound, StripKey, TimeSignature, TrackId};
use saw_engine::{AudioProcessor, EngineHandle, Sequence, create_engine};
use saw_lib::built_in_effects::SAWS_FILTER;
use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN, PluginHelpers};
use saw_plugin_host::Deadline;

use crate::common::{LONG_ENOUGH_FOR_A_BUSY_MACHINE, SAMPLE_RATE, TWO_CHANNELS, the_fake_helper};

const BAR: u64 = 3_840;
const A_CALL: usize = 700;
const CALLS: usize = 40;
const KICKED_SOFTLY: u8 = 40;
const KICKED_AT: u64 = 60;
const KICKED_AGAIN_AFTER_THE_UNDO_AT: u64 = 400;
const DELETED_AT_CALL: usize = 10;
const UNDONE_AT_CALL: usize = 11;
const CALLS_UNTIL_THE_TAIL_IS_LET_GO: usize = 3 * SAMPLE_RATE as usize / A_CALL;
const HEARD: f32 = 1e-3;
const ROUNDED_ON_ANOTHER_PATH: f32 = 1e-5;
const QUIETER: &str = "fake:quieter";
const BRITTLE: &str = "fake:brittle";
const KNOB: &str = "fake:knob";
const A_QUARTER: f32 = 0.25;
const A_SHORT_DEADLINE: Duration = Duration::from_millis(250);
const LONG_ENOUGH_FOR_ITS_WINDOW_TO_SPEAK: Duration = Duration::from_millis(500);

fn quieter_at(level: f32) -> PluginRef {
    PluginRef { id: QUIETER.to_string(), state: level.to_le_bytes().to_vec() }
}

fn plugin(id: &str) -> PluginRef {
    PluginRef { id: id.to_string(), state: Vec::new() }
}

fn helpers_running() -> usize {
    let children = Shell::new("pgrep").arg("-P").arg(std::process::id().to_string()).output().expect("pgrep lists this test's children");
    String::from_utf8_lossy(&children.stdout).lines().count()
}

struct Playing {
    session: Session,
    drums: TrackId,
    helpers: PluginHelpers,
    handle: EngineHandle,
    processor: AudioProcessor,
    heard: Vec<f32>,
}

fn drums_kicked_at(at_ticks: &[u64]) -> (Project, TrackId) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let kicks = at_ticks.iter().map(|tick| Note::new(Pad::Kick.pitch(), *tick, BAR / 4, KICKED_SOFTLY)).collect();
    let clip = project.add_clip(Clip::midi(BAR, kicks));
    let drums = project.add_track_playing("Drums", Sound::DrumKit);
    project.place_clip(drums, clip, 0);
    project.add_track_playing("Kept", Sound::Synth);
    (project, drums)
}

fn playing_with_deadline(effects: &[PluginRef], at_ticks: &[u64], deadline: Duration) -> Playing {
    let (project, drums) = drums_kicked_at(at_ticks);
    let mut session = Session::new(project);
    for effect in effects {
        session.edit(vec![Command::AddEffect { strip: StripKey::Track(drums), effect: effect.clone() }]).expect("the effect is added");
    }
    let (handle, processor) = create_engine(SAMPLE_RATE);
    let start = HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(deadline), starts_within: PLUGINS_START_WITHIN };
    let mut playing = Playing { session, drums, helpers: PluginHelpers::new(start), handle, processor, heard: Vec::new() };
    playing.edited(|_| {});
    playing.handle.play();
    playing
}

fn playing(effects: &[PluginRef], at_ticks: &[u64]) -> Playing {
    playing_with_deadline(effects, at_ticks, LONG_ENOUGH_FOR_A_BUSY_MACHINE)
}

impl Playing {
    fn edited(&mut self, edit: impl FnOnce(&mut Session)) {
        edit(&mut self.session);
        self.helpers.follow(self.session.project(), &mut self.handle);
        self.handle.load(Sequence::from_project(self.session.project(), SAMPLE_RATE));
    }

    fn drums_deleted(&mut self) {
        let drums = self.drums;
        self.edited(|session| {
            session.edit(vec![Command::RemoveTrack { track: drums }]).expect("the drums are deleted");
        });
    }

    fn undone(&mut self) {
        self.edited(|session| {
            session.undo().expect("the delete is undone");
        });
    }

    fn calls(&mut self, calls: usize) {
        for _ in 0..calls {
            let mut samples = vec![f32::NAN; A_CALL * TWO_CHANNELS];
            self.processor.process(&mut samples, TWO_CHANNELS);
            self.heard.extend(samples);
        }
    }

    fn watched(&mut self) {
        let _no_notice_is_looked_for = self.helpers.newly_stopped(self.session.project(), &[]);
    }

    fn handed_back_and_watched(&mut self) {
        self.handle.free_what_the_audio_thread_handed_back();
        self.watched();
    }
}

fn heard_kept_or_deleted(effects: &[PluginRef], deleted: bool) -> Vec<f32> {
    let mut playing = playing(effects, &[KICKED_AT]);
    playing.calls(DELETED_AT_CALL);
    if deleted {
        playing.drums_deleted();
    } else {
        playing.edited(|_| {});
    }
    playing.calls(CALLS - DELETED_AT_CALL);
    playing.heard
}

fn after_the_delete(samples: &[f32]) -> &[f32] {
    &samples[DELETED_AT_CALL * A_CALL * TWO_CHANNELS..]
}

fn sounds(samples: &[f32]) -> bool {
    samples.iter().any(|sample| sample.abs() > HEARD)
}

fn assert_close(heard: &[f32], expected: &[f32]) {
    assert_eq!(heard.len(), expected.len());
    for (at, (heard, expected)) in heard.iter().zip(expected).enumerate() {
        assert!((heard - expected).abs() <= ROUNDED_ON_ANOTHER_PATH, "frame {}: {heard} against {expected}", at / TWO_CHANNELS);
    }
}

#[test]
fn a_track_deleted_while_it_sounds_rings_out_through_its_plugin_effect_as_if_it_were_kept() {
    let effects = [quieter_at(A_QUARTER)];

    let kept = heard_kept_or_deleted(&effects, false);
    let deleted = heard_kept_or_deleted(&effects, true);

    assert!(sounds(after_the_delete(&kept)));
    assert_close(&deleted, &kept);
}

#[test]
fn a_track_deleted_while_it_sounds_rings_out_through_saws_own_effect_and_a_plugin_after_it_as_if_it_were_kept() {
    let effects = [plugin(SAWS_FILTER), quieter_at(A_QUARTER)];

    let kept = heard_kept_or_deleted(&effects, false);
    let deleted = heard_kept_or_deleted(&effects, true);

    assert!(sounds(after_the_delete(&kept)));
    assert_close(&deleted, &kept);
}

#[test]
fn a_deleted_tracks_plugin_helper_runs_until_the_engine_hands_its_chain_back_and_is_stopped_then() {
    let mut playing = playing(&[quieter_at(A_QUARTER)], &[KICKED_AT]);
    playing.calls(DELETED_AT_CALL);
    assert_eq!(helpers_running(), 1);

    playing.drums_deleted();
    playing.calls(1);
    playing.handed_back_and_watched();
    assert_eq!(helpers_running(), 1, "kept while its tail rings out");

    playing.calls(CALLS_UNTIL_THE_TAIL_IS_LET_GO);
    playing.watched();
    assert_eq!(helpers_running(), 1, "kept until the chain handed back is freed");
    playing.handed_back_and_watched();
    assert_eq!(helpers_running(), 0);
}

#[test]
fn a_deleted_tracks_plugin_helper_still_ringing_out_is_stopped_at_once_when_another_song_opens() {
    let mut playing = playing(&[quieter_at(A_QUARTER)], &[KICKED_AT]);
    playing.calls(DELETED_AT_CALL);
    playing.drums_deleted();
    playing.calls(1);
    assert_eq!(helpers_running(), 1);

    let (another, _) = drums_kicked_at(&[]);
    let _nothing_to_start = playing.helpers.planned_for_another_project(&another, &mut playing.handle);

    assert_eq!(helpers_running(), 0);
}

#[test]
fn a_deleted_tracks_plugin_helper_still_ringing_out_is_stopped_with_the_others_when_saw_lets_its_helpers_go() {
    let mut playing = playing(&[quieter_at(A_QUARTER)], &[KICKED_AT]);
    playing.calls(DELETED_AT_CALL);
    playing.drums_deleted();
    playing.calls(1);
    assert_eq!(helpers_running(), 1);

    drop(playing);

    assert_eq!(helpers_running(), 0);
}

#[test]
fn a_deleted_tracks_plugin_that_crashes_while_ringing_out_falls_silent_and_its_helper_is_let_go() {
    let mut playing = playing_with_deadline(&[plugin(BRITTLE)], &[KICKED_AT], A_SHORT_DEADLINE);
    playing.calls(DELETED_AT_CALL);
    playing.drums_deleted();
    assert!(sounds(&playing.heard[(DELETED_AT_CALL - 1) * A_CALL * TWO_CHANNELS..]), "it sounds as it is deleted");

    playing.calls(CALLS);
    playing.watched();

    assert!(playing.heard.iter().all(|sample| sample.is_finite()));
    assert!(!sounds(&playing.heard[(CALLS + DELETED_AT_CALL - 5) * A_CALL * TWO_CHANNELS..]), "silent once it has crashed");
    assert_eq!(helpers_running(), 0);
}

#[test]
fn undoing_a_delete_while_its_tail_rings_out_starts_its_plugin_again_with_the_state_it_had() {
    let effects = [quieter_at(A_QUARTER)];
    let kicks = [KICKED_AT, KICKED_AGAIN_AFTER_THE_UNDO_AT];
    let kept = {
        let mut kept = playing(&effects, &kicks);
        kept.calls(CALLS);
        kept.heard
    };
    let mut undone = playing(&effects, &kicks);
    undone.calls(DELETED_AT_CALL);
    undone.drums_deleted();
    undone.calls(UNDONE_AT_CALL - DELETED_AT_CALL);

    undone.undone();
    assert_eq!(helpers_running(), 2, "the old helper still rings out beside the new one");
    undone.calls(CALLS - UNDONE_AT_CALL);

    assert!(sounds(&kept[UNDONE_AT_CALL * A_CALL * TWO_CHANNELS..]));
    assert_close(&undone.heard, &kept);
}

#[test]
fn nothing_said_in_a_deleted_tracks_plugin_window_changes_the_song() {
    let mut kept = playing(&[plugin(KNOB)], &[KICKED_AT]);
    let mut deleted = playing(&[plugin(KNOB)], &[KICKED_AT]);
    for playing in [&mut kept, &mut deleted] {
        let drums = StripKey::Track(playing.drums);
        playing.helpers.open_effect_window(drums, 0, "Drums: Knob").expect("its window opens");
    }

    deleted.drums_deleted();
    thread::sleep(LONG_ENOUGH_FOR_ITS_WINDOW_TO_SPEAK);

    assert!(!kept.helpers.window_edits().is_empty(), "a kept track's window speaks by now");
    assert!(deleted.helpers.window_edits().is_empty());
}

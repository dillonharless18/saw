use saw_core::{Command, Note, PluginRef, Session, StripKey, TrackId};
use saw_engine::{AudioProcessor, EngineHandle, Sequence, Stereo, create_engine, render_to_the_end, render_to_the_end_through};
use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN, PluginHelpers, edits_into, playing_through};
use saw_plugin_host::Deadline;
use saw_plugin_host::fake::LAGGING_AT_FIRST_FRAMES;

use crate::common::{A4, BEAT, BLOCK_FRAMES, C5, FRAMES_A_BEAT, LONG_ENOUGH_FOR_A_BUSY_MACHINE, LOUD, SAMPLE_RATE, TWO_CHANNELS, project_playing, the_fake_helper};

const LAGGING: &str = "fake:lagging";
const TITLE: &str = "Track: Lagging";
const HEARD: f32 = 1e-3;

fn helper_start() -> HelperStart {
    HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN }
}

fn notes_on_the_second_and_sixth_beats() -> Vec<Note> {
    vec![Note::new(A4, BEAT, BEAT / 2, LOUD), Note::new(C5, 5 * BEAT, BEAT / 2, LOUD)]
}

fn a_track(lagging: bool) -> (Session, TrackId) {
    let (project, track) = project_playing(notes_on_the_second_and_sixth_beats());
    let mut session = Session::new(project);
    if lagging {
        let effect = PluginRef { id: LAGGING.to_string(), state: LAGGING_AT_FIRST_FRAMES.to_le_bytes().to_vec() };
        session.edit(vec![Command::AddEffect { strip: StripKey::Track(track), effect }]).expect("the effect is added");
    }
    (session, track)
}

struct Playing {
    session: Session,
    track: TrackId,
    handle: EngineHandle,
    processor: AudioProcessor,
    helpers: PluginHelpers,
}

fn playing(lagging: bool) -> Playing {
    let (session, track) = a_track(lagging);
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    let mut helpers = PluginHelpers::new(helper_start());
    helpers.follow(session.project(), &mut handle);
    handle.load(Sequence::from_project(session.project(), SAMPLE_RATE));
    handle.play();
    Playing { session, track, handle, processor, helpers }
}

impl Playing {
    fn next(&mut self, frames: usize) -> Vec<Stereo> {
        let mut out = vec![0.0; frames * TWO_CHANNELS];
        for block in out.chunks_mut(BLOCK_FRAMES * TWO_CHANNELS) {
            self.processor.process(block, TWO_CHANNELS);
        }
        out.chunks(TWO_CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }).collect()
    }

    fn its_window_turned_and_settled(&mut self) {
        self.helpers.open_effect_window(StripKey::Track(self.track), 0, TITLE).expect("the window opens");
        let edits = self.helpers.settle();
        assert!(edits_into(&mut self.session, edits), "the window's change is taken");
        self.helpers.follow(self.session.project(), &mut self.handle);
    }
}

fn sounds(frames: &[Stereo]) -> bool {
    frames.iter().any(|frame| frame.left.abs() > HEARD)
}

#[test]
fn a_track_through_an_effect_plugin_reporting_latency_plays_in_line_to_the_frame_with_it_dry() {
    let frames = 7 * FRAMES_A_BEAT;

    let dry = playing(false).next(frames);

    assert!(sounds(&dry));
    assert_eq!(playing(true).next(frames), dry);
}

#[test]
fn an_offline_render_through_an_effect_plugin_reporting_latency_lines_up_with_it_dry() {
    let (session, track) = a_track(true);
    let held = playing_through(session.project(), &[track], &helper_start()).expect("the effect starts in a helper");

    let through = render_to_the_end_through(session.project(), &[], held.through);

    assert_eq!(through, render_to_the_end(a_track(false).0.project(), &[]));
}

#[test]
fn when_an_effects_window_changes_its_latency_the_track_is_worked_ahead_by_the_new_one() {
    let mut dry = playing(false);
    let mut lagging = playing(true);
    let up_to_the_turn = 3 * FRAMES_A_BEAT;
    assert_eq!(lagging.next(up_to_the_turn), dry.next(up_to_the_turn));

    lagging.its_window_turned_and_settled();

    let after = 4 * FRAMES_A_BEAT;
    let dry_after = dry.next(after);
    assert!(sounds(&dry_after));
    assert_eq!(lagging.next(after), dry_after);
}

#[test]
fn when_undo_gives_an_effect_back_a_state_with_another_latency_the_track_is_worked_ahead_by_that_one() {
    let mut dry = playing(false);
    let mut lagging = playing(true);
    let up_to_the_turn = 3 * FRAMES_A_BEAT;
    dry.next(up_to_the_turn);
    lagging.next(up_to_the_turn);
    lagging.its_window_turned_and_settled();

    lagging.session.undo().expect("the window's change is undone");
    lagging.helpers.follow(lagging.session.project(), &mut lagging.handle);

    let after = 4 * FRAMES_A_BEAT;
    let dry_after = dry.next(after);
    assert!(sounds(&dry_after));
    assert_eq!(lagging.next(after), dry_after);
}

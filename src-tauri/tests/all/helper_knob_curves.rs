use std::convert::Infallible;
use std::time::Instant;

use saw_core::{Automated, AutomationPoint, Command, ControlId, Curve, CurveEdit, Note, PluginRef, Project, Session, StripKey, TimeSignature, TrackId};
use saw_engine::{AudioProcessor, Effect, EngineHandle, FrameCurve, KnobFrameCurve, Knobs, Placed, Sequence, Stereo, Transport, create_engine, render_stem_playing_through_into, render_to_the_end_through};
use saw_lib::curved_knob_grabs::the_curve_wins_notes;
use saw_lib::effect_knobs::effect_knobs_of;
use saw_lib::plugin_controls::{controls_for_the_core, told_unless_known};
use saw_lib::plugin_helpers::{HelperStart, KnobGrabbed, PLUGINS_START_WITHIN, PluginHelpers, playing_the_mix_through, playing_through};
use saw_plugin_host::Deadline;

use crate::common::{A4, BEAT, BLOCK_FRAMES, C5, FRAMES_A_BEAT, LONG_ENOUGH_FOR_A_BUSY_MACHINE, LOUD, SAMPLE_RATE, TWO_CHANNELS, project_playing, the_fake_helper};
use crate::counting::allocations_and_frees_while;

const SWEPT: &str = "fake:swept";
const SWEPT_WITH_A_HAND_ON_ITS_LEVEL: &str = "fake:swept-told-hand";
const HALFWAY: f32 = 0.5;
const LEVEL_THE_FAKES_HAND_TURNS_TO: f32 = 0.25;
const LONG_ENOUGH_TO_SETTLE: usize = 4 * BLOCK_FRAMES;
const BETWEEN_LOOKS_FOR_A_GRAB: std::time::Duration = std::time::Duration::from_millis(10);
const HERTZ_HALFWAY_THROUGH_THE_OCTAVES: f32 = 447.213_6;
const LAGGING: &str = "fake:lagging";
const LEVEL: u32 = 0;
const CUTOFF: u32 = 1;
const SAVED_LEVEL: f32 = 0.2;
const CURVED_LEVEL: f32 = 0.6;
const LATE_BEFORE: u32 = 96;
const LATE_AFTER: u32 = 200;
const THE_JUMP: usize = 2 * FRAMES_A_BEAT;
const SETTLED_BEFORE: usize = THE_JUMP - 8_000;
const SETTLED_AFTER: usize = THE_JUMP + 8_000;
const NEAR: f32 = 1e-4;

fn helper_start() -> HelperStart {
    HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN }
}

fn swept_at(level: f32) -> PluginRef {
    PluginRef { id: SWEPT.to_string(), state: [level.to_le_bytes(), 0.0_f32.to_le_bytes()].concat() }
}

fn lagging_by(frames: u32) -> PluginRef {
    PluginRef { id: LAGGING.to_string(), state: frames.to_le_bytes().to_vec() }
}

fn curve_on(session: &Session, track: TrackId, place: usize, control: u32) -> Automated {
    let strip = StripKey::Track(track);
    Automated::Control { strip, effect: session.project().strip(strip).expect("the track").effect_slots[place].id, control: ControlId(control) }
}

fn drawn(session: &mut Session, of: Automated, points: &[(u64, f32)]) {
    session.edit(points.iter().map(|&(tick, value)| Command::EditCurve { of, edit: CurveEdit::Add { tick, value } }).collect()).expect("the curve is drawn");
}

fn a_track_through(effects: &[PluginRef]) -> (Session, TrackId) {
    let (project, track) = project_playing(vec![Note::new(A4, BEAT, BEAT / 2, LOUD), Note::new(C5, 5 * BEAT, BEAT / 2, LOUD)]);
    let mut session = Session::new(project);
    let strip = StripKey::Track(track);
    session.edit(effects.iter().map(|effect| Command::AddEffect { strip, effect: effect.clone() }).collect()).expect("the effects go on");
    (session, track)
}

fn level_jumping_at_the_third_beat_between_late_effects() -> (Session, TrackId) {
    let (mut session, track) = a_track_through(&[lagging_by(LATE_BEFORE), swept_at(SAVED_LEVEL), lagging_by(LATE_AFTER)]);
    let level = curve_on(&session, track, 1, LEVEL);
    drawn(&mut session, level, &[(0, SAVED_LEVEL), (2 * BEAT - 1, SAVED_LEVEL), (2 * BEAT, CURVED_LEVEL)]);
    (session, track)
}

struct Playing {
    session: Session,
    handle: EngineHandle,
    processor: AudioProcessor,
    helpers: PluginHelpers,
}

impl Playing {
    fn of(session: Session) -> Playing {
        let (mut handle, processor) = create_engine(SAMPLE_RATE);
        let mut helpers = PluginHelpers::new(helper_start());
        helpers.follow(session.project(), &mut handle);
        handle.load(Sequence::from_project(session.project(), SAMPLE_RATE));
        handle.play();
        Playing { session, handle, processor, helpers }
    }

    fn next(&mut self, frames: usize) -> Vec<Stereo> {
        let mut out = vec![0.0; frames * TWO_CHANNELS];
        for block in out.chunks_mut(BLOCK_FRAMES * TWO_CHANNELS) {
            self.processor.process(block, TWO_CHANNELS);
        }
        out.chunks(TWO_CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }).collect()
    }

    fn edited(&mut self, commands: Vec<Command>) {
        self.session.edit(commands).expect("the edit is made");
        self.helpers.follow(self.session.project(), &mut self.handle);
        self.handle.load(Sequence::from_project(self.session.project(), SAMPLE_RATE));
    }
}

struct Jump {
    from: f32,
    to: f32,
    at: Option<usize>,
}

fn the_jump_in(frames: &[Stereo]) -> Jump {
    let (from, to) = (frames[SETTLED_BEFORE].left, frames[SETTLED_AFTER].left);
    let halfway = (from + to) / 2.0;
    let at = (SETTLED_BEFORE..SETTLED_AFTER).find(|&frame| frames[frame].left > halfway);
    Jump { from, to, at }
}

fn assert_the_level_jumps_on_its_frame(frames: &[Stereo], heard_as: &str) {
    let jump = the_jump_in(frames);
    assert!(jump.from > 0.0, "{heard_as}: the saved level is heard before the jump");
    assert!((jump.to / jump.from - CURVED_LEVEL / SAVED_LEVEL).abs() < NEAR, "{heard_as}: {} then {}", jump.from, jump.to);
    assert_eq!(jump.at, Some(THE_JUMP), "{heard_as}");
}

#[test]
fn a_curve_on_a_plugins_knob_is_heard_on_its_frame_with_latency_before_and_after_it_in_playback_a_stem_and_the_mix_file() {
    let (session, track) = level_jumping_at_the_third_beat_between_late_effects();
    let project = session.project().clone();

    let played = Playing::of(session).next(SETTLED_AFTER + 1);
    let mix = render_to_the_end_through(&project, &[], playing_the_mix_through(&project, &helper_start()).expect("the mix's effects start").through);
    let mut stem = Vec::new();
    let held = playing_through(&project, &[track], &helper_start()).expect("the stem's effects start");
    render_stem_playing_through_into(&project, track, &[], held.through, |block| {
        stem.extend_from_slice(block);
        Ok::<(), Infallible>(())
    })
    .expect("the stem renders");

    assert_the_level_jumps_on_its_frame(&played, "playback");
    assert_the_level_jumps_on_its_frame(&mix.frames, "the mix file");
    assert_the_level_jumps_on_its_frame(&stem, "the stem");
}

#[test]
fn a_curve_on_a_logarithmic_knob_reaches_the_plugin_in_hertz_through_the_octaves_one_step_every_64_frames() {
    let (_helper, mut effect) = helper_start().started_effect(&swept_at(SAVED_LEVEL)).expect("the swept fake starts");
    let rising = Curve::checked(vec![AutomationPoint::straight(0, 0.0), AutomationPoint::straight(2_048, 1.0)], Automated::Volume(TrackId(1))).expect("a curve");
    let curves = [KnobFrameCurve { control: CUTOFF, curve: FrameCurve::of(&rising, |frame| frame) }];
    let now = Transport { playing: true, frame: 0, tempo_bpm: 120.0, meter: TimeSignature::new(4, 4), looped: None };
    let mut audio = vec![Stereo::SILENCE; BLOCK_FRAMES];

    effect.told(now);
    effect.will_process_following(&audio, Knobs::following(&curves, now));
    effect.process(&mut audio);

    let hertz_at = |frame: usize| 10.0_f32 * 2_000.0_f32.powf((frame - frame % 64) as f32 / 2_048.0);
    for frame in [0, 63, 64, 127, 128, 511] {
        assert!((audio[frame].right - hertz_at(frame)).abs() < hertz_at(frame) * 1e-5, "frame {frame}: {} Hz", audio[frame].right);
    }
}

fn knobs_read(playing: &mut Playing) {
    let read = playing.helpers.controls_read();
    told_unless_known(&mut playing.session, controls_for_the_core(read, &[]));
}

#[test]
fn a_plugins_knobs_appear_in_the_lanes_list_and_a_point_at_a_lanes_middle_is_heard_at_the_hertz_the_lane_reads_there() {
    let (session, track) = a_track_through(&[swept_at(SAVED_LEVEL)]);
    let mut playing = Playing::of(session);
    knobs_read(&mut playing);

    let listed = serde_json::to_value(effect_knobs_of(&playing.session)).expect("the list as the page gets it");
    let cutoff = &listed[0]["knobs"][1];
    assert_eq!(listed[0]["state"], "read");
    assert_eq!((&listed[0]["knobs"][0]["name"], &cutoff["name"]), (&serde_json::json!("Level"), &serde_json::json!("Cutoff")));
    assert_eq!((&cutoff["least"], &cutoff["most"], &cutoff["logarithmic"]), (&serde_json::json!(10.0), &serde_json::json!(20_000.0), &serde_json::json!(true)));

    let slot = saw_core::EffectSlotId(listed[0]["slot"].as_u64().expect("the lane's slot") as u32);
    let control = ControlId(cutoff["id"].as_u64().expect("the lane's knob") as u32);
    let of_the_lane = Automated::Control { strip: StripKey::Track(track), effect: slot, control };
    playing.edited(vec![Command::EditCurve { of: of_the_lane, edit: CurveEdit::Add { tick: 0, value: HALFWAY } }]);

    let hertz = hertz_the_plugin_is_turned_to_by(&playing.session, track, control);
    assert!((hertz - HERTZ_HALFWAY_THROUGH_THE_OCTAVES).abs() < HERTZ_HALFWAY_THROUGH_THE_OCTAVES * NEAR, "{hertz} Hz");
}

fn hertz_the_plugin_is_turned_to_by(session: &Session, track: TrackId, control: ControlId) -> f32 {
    let drawn = session.project().strip(StripKey::Track(track)).expect("the track").effect_slots[0].curve_of(control);
    let curves = [KnobFrameCurve { control: control.0, curve: FrameCurve::of(drawn, |tick| tick) }];
    let now = Transport { playing: true, frame: 0, tempo_bpm: 120.0, meter: TimeSignature::new(4, 4), looped: None };
    let (_helper, mut effect) = helper_start().started_effect(&swept_at(SAVED_LEVEL)).expect("the swept fake starts");
    let mut audio = vec![Stereo::SILENCE; BLOCK_FRAMES];
    effect.told(now);
    effect.will_process_following(&audio, Knobs::following(&curves, now));
    effect.process(&mut audio);
    audio[BLOCK_FRAMES - 1].right
}

fn grabs_once_the_hand_has_turned_the_level(playing: &mut Playing, track: TrackId) -> Vec<KnobGrabbed> {
    let strip = StripKey::Track(track);
    playing.helpers.open_effect_window(strip, 0, "Track: Swept").expect("the window opens");
    playing.helpers.open_effect_window(strip, 0, "Track: Swept").expect("opened again, the fake's hand turns its Level");
    let until = Instant::now() + LONG_ENOUGH_FOR_A_BUSY_MACHINE;
    loop {
        let grabbed = playing.helpers.effect_knobs_grabbed();
        if !grabbed.is_empty() || Instant::now() > until {
            return grabbed;
        }
        std::thread::sleep(BETWEEN_LOOKS_FOR_A_GRAB);
    }
}

fn swept_with_a_hand_on_its_level() -> PluginRef {
    PluginRef { id: SWEPT_WITH_A_HAND_ON_ITS_LEVEL.to_string(), ..swept_at(SAVED_LEVEL) }
}

#[test]
fn a_hand_on_a_curve_driven_knob_in_the_plugins_window_reaches_saw_which_says_the_curve_wins() {
    let (mut session, track) = a_track_through(&[swept_with_a_hand_on_its_level()]);
    let level = curve_on(&session, track, 0, LEVEL);
    drawn(&mut session, level, &[(0, CURVED_LEVEL)]);
    let mut playing = Playing::of(session);
    knobs_read(&mut playing);

    let grabbed = grabs_once_the_hand_has_turned_the_level(&mut playing, track);

    assert_eq!(grabbed, vec![KnobGrabbed { strip: StripKey::Track(track), place: 0, control: LEVEL }]);
    assert_eq!(the_curve_wins_notes(&playing.session, &grabbed), vec!["Level follows its curve: edit or clear the curve to change it".to_string()]);
    let heard = *playing.next(LONG_ENOUGH_TO_SETTLE).last().expect("frames");
    let (curved, by_hand) = (heard.left / CURVED_LEVEL, LEVEL_THE_FAKES_HAND_TURNS_TO / CURVED_LEVEL);
    assert!(heard.left > 0.0 && (curved - by_hand).abs() > NEAR, "the curve still holds the level: {}", heard.left);
}

#[test]
fn a_hand_on_a_knob_with_no_curve_gets_no_note() {
    let (session, track) = a_track_through(&[swept_with_a_hand_on_its_level()]);
    let mut playing = Playing::of(session);
    knobs_read(&mut playing);

    let grabbed = grabs_once_the_hand_has_turned_the_level(&mut playing, track);

    assert_eq!(grabbed.len(), 1);
    assert_eq!(the_curve_wins_notes(&playing.session, &grabbed), Vec::<String>::new());
}

#[test]
fn clearing_a_curve_gives_the_plugin_its_saved_state_back() {
    let (mut session, track) = a_track_through(&[swept_at(SAVED_LEVEL)]);
    let level = curve_on(&session, track, 0, LEVEL);
    drawn(&mut session, level, &[(0, CURVED_LEVEL)]);
    let mut playing = Playing::of(session);
    let curved = *playing.next(LONG_ENOUGH_TO_SETTLE).last().expect("frames");

    playing.edited(vec![Command::EditCurve { of: level, edit: CurveEdit::Clear }]);
    let left_by_the_curve = *playing.next(LONG_ENOUGH_TO_SETTLE).last().expect("frames");
    playing.helpers.give_back_the_states_curves_let_go();
    let given_back = *playing.next(LONG_ENOUGH_TO_SETTLE).last().expect("frames");

    assert_eq!(left_by_the_curve, curved, "until the plugin is given its state, the knob stays where its curve left it");
    assert!((given_back.left / curved.left - SAVED_LEVEL / CURVED_LEVEL).abs() < NEAR, "{} after {}", given_back.left, curved.left);
    assert_eq!(playing.session.project().strip(StripKey::Track(track)).expect("the track").effects[0], swept_at(SAVED_LEVEL), "the saved state is unchanged");
}

#[test]
fn a_curve_let_go_while_its_plugin_is_out_being_asked_gives_the_plugin_its_saved_state_back_once_it_is_back() {
    let (mut session, track) = a_track_through(&[swept_at(SAVED_LEVEL)]);
    let level = curve_on(&session, track, 0, LEVEL);
    drawn(&mut session, level, &[(0, CURVED_LEVEL)]);
    let mut playing = Playing::of(session);
    let curved = *playing.next(LONG_ENOUGH_TO_SETTLE).last().expect("frames");
    let lent = playing.helpers.lent_to_settle().pop().expect("the effect's helper is lent out");

    playing.edited(vec![Command::EditCurve { of: level, edit: CurveEdit::Clear }]);
    playing.next(LONG_ENOUGH_TO_SETTLE);
    playing.helpers.give_back_the_states_curves_let_go();
    let _asked_of_a_helper_that_was_out = playing.helpers.controls_were_set(lent, Err(std::io::Error::other("asked nothing")));
    playing.helpers.give_back_the_states_curves_let_go();
    let given_back = *playing.next(LONG_ENOUGH_TO_SETTLE).last().expect("frames");

    assert!((given_back.left / curved.left - SAVED_LEVEL / CURVED_LEVEL).abs() < NEAR, "{} after {}", given_back.left, curved.left);
}

#[test]
fn a_project_whose_plugin_is_missing_opens_keeps_its_curve_plays_and_saves_it_again_unchanged() {
    let (mut session, track) = a_track_through(&[PluginRef { id: "fake:not-installed".to_string(), state: vec![1, 2, 3] }]);
    let knob = curve_on(&session, track, 0, 3);
    drawn(&mut session, knob, &[(0, 0.25), (BEAT, 0.75)]);
    let saved = Project::from_file_text(&session.project().to_file_text()).expect("the project opens").to_file_text();

    let opened = Project::from_file_text(&saved).expect("the project opens");
    let mut playing = Playing::of(Session::new(opened));
    let heard = playing.next(2 * FRAMES_A_BEAT);

    assert_eq!(playing.helpers.missing_effects(), vec![(StripKey::Track(track), 0)]);
    assert!(heard.iter().any(|frame| frame.left.abs() > 1e-3), "the track plays without it");
    assert_eq!(playing.session.project().curve(knob).map(|curve| curve.points().len()), Some(2));
    assert_eq!(playing.session.project().to_file_text(), saved);
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_while_a_plugin_follows_its_knobs_curves_through_play_load_seek_and_stop() {
    let (mut session, track) = a_track_through(&[swept_at(SAVED_LEVEL)]);
    let (level, cutoff) = (curve_on(&session, track, 0, LEVEL), curve_on(&session, track, 0, CUTOFF));
    drawn(&mut session, level, &[(0, 0.0), (4 * BEAT, 1.0)]);
    drawn(&mut session, cutoff, &[(0, 1.0), (4 * BEAT, 0.0)]);
    let (_helper, effect) = helper_start().started_effect(&swept_at(SAVED_LEVEL)).expect("the swept fake starts");
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = vec![0.0; BLOCK_FRAMES * TWO_CHANNELS];
    let mut processed = |processor: &mut AudioProcessor| allocations_and_frees_while(|| (0..40).for_each(|_| processor.process(&mut buffer, TWO_CHANNELS)));

    handle.put_effects_on(track, vec![Placed::boxed(0, SWEPT, Box::new(effect))]);
    assert_eq!(processed(&mut processor), 0, "the effect taken in");
    handle.load(Sequence::from_project(session.project(), SAMPLE_RATE));
    handle.play();
    assert_eq!(processed(&mut processor), 0, "play");
    session.edit(vec![Command::EditCurve { of: level, edit: CurveEdit::Clear }]).expect("the curve is cleared");
    handle.load(Sequence::from_project(session.project(), SAMPLE_RATE));
    assert_eq!(processed(&mut processor), 0, "load, a curve let go");
    handle.seek(SAMPLE_RATE as u64);
    assert_eq!(processed(&mut processor), 0, "seek");
    handle.stop();
    assert_eq!(processed(&mut processor), 0, "stop");
}

fn nanoseconds_a_frame_through_the_swept_fake(curved: &[u32]) -> f64 {
    const RUNS: usize = 2_000;
    let (mut session, track) = a_track_through(&[swept_at(SAVED_LEVEL)]);
    for &control in curved {
        let knob = curve_on(&session, track, 0, control);
        drawn(&mut session, knob, &[(0, 0.0), (8 * BEAT, 1.0)]);
    }
    let mut playing = Playing::of(session);
    playing.next(LONG_ENOUGH_TO_SETTLE);
    let started = Instant::now();
    playing.next(RUNS * BLOCK_FRAMES);
    started.elapsed().as_nanos() as f64 / (RUNS * BLOCK_FRAMES) as f64
}

#[test]
#[ignore = "a timing, printed not asserted: run with --run-ignored only --no-capture"]
fn what_following_a_plugins_curves_costs_a_frame() {
    for round in 0..2 {
        let none = nanoseconds_a_frame_through_the_swept_fake(&[]);
        let one = nanoseconds_a_frame_through_the_swept_fake(&[LEVEL]);
        let both = nanoseconds_a_frame_through_the_swept_fake(&[LEVEL, CUTOFF]);
        println!("round {round}: a track through the swept fake, ns a frame: no curve {none:.0}, one {one:.0}, both knobs {both:.0}");
    }
}

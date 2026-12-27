use saw_core::{BusId, Clip, Command, Note, Output, Pad, Project, Sound, StripKey, TimeSignature, TrackId};
use saw_engine::{Effect, EngineHandle, HeardLater, ScaledAndRaised, Sequence, Stereo, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BAR: u64 = 3_840;
const A_CALL: usize = 700;
const CALLS: usize = 40;
const HEARD: f32 = 1e-3;
const ROUNDED_ON_ANOTHER_PATH: f32 = 1e-5;
const KICKED_SOFTLY: u8 = 40;
const PAST_THE_LATENCY_AND_THE_FADE_IN: u64 = 40;
const WHILE_THE_FIRST_RINGS: u64 = PAST_THE_LATENCY_AND_THE_FADE_IN + 60;
const LATENCY: usize = 300;
const ALL: u8 = 100;
const HALF: u8 = 50;
const HALVED: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 };
const DELETED_AT_CALL: usize = 10;
const LOADED_AGAIN_AT_CALL: usize = 11;

struct Kicks {
    project: Project,
    before_it: TrackId,
    drums: TrackId,
}

fn kicks_at(at_ticks: &[u64]) -> Kicks {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let before_it = project.add_track_playing("Before", Sound::Synth);
    let kicks = at_ticks.iter().map(|tick| Note::new(Pad::Kick.pitch(), *tick, BAR / 4, KICKED_SOFTLY)).collect();
    let clip = project.add_clip(Clip::midi(BAR, kicks));
    let drums = project.add_track_playing("Drums", Sound::DrumKit);
    project.place_clip(drums, clip, 0);
    project.add_track_playing("Kept", Sound::Synth);
    Kicks { project, before_it, drums }
}

fn a_bus(project: &mut Project, name: &str) -> BusId {
    project.apply(Command::AddBus { name: name.into() }).unwrap();
    project.buses().last().unwrap().id
}

fn routed_to_a_new_bus(kicks: &mut Kicks) -> BusId {
    let bus = a_bus(&mut kicks.project, "Group");
    kicks.project.apply(Command::RouteTrack { track: kicks.drums, output: Output::Bus(bus) }).unwrap();
    bus
}

fn sending_to_a_new_bus(kicks: &mut Kicks, amount: u8) -> BusId {
    let bus = a_bus(&mut kicks.project, "Room");
    kicks.project.apply(Command::AddSend { strip: StripKey::Track(kicks.drums), place: 0, bus, amount }).unwrap();
    bus
}

fn in_the_engine(bus: BusId) -> saw_engine::BusId {
    saw_engine::BusId(bus.0)
}

fn halved() -> Vec<Box<dyn Effect>> {
    vec![Box::new(HALVED)]
}

fn later_by(frames: usize) -> Vec<Box<dyn Effect>> {
    vec![Box::new(HeardLater::by(frames))]
}

fn nothing_put_on(_: &mut EngineHandle) {}

fn heard(project: &Project, put_on: impl Fn(&mut EngineHandle), loads: &[(usize, Project)]) -> Vec<f32> {
    let load_at = |call: usize, handle: &mut EngineHandle| {
        for (_, loaded) in loads.iter().filter(|(at, _)| *at == call) {
            handle.load(Sequence::from_project(loaded, SAMPLE_RATE));
        }
    };
    heard_edited(project, put_on, load_at, CALLS)
}

fn at_call(call: usize, edit: impl Fn(&mut EngineHandle)) -> impl Fn(usize, &mut EngineHandle) {
    move |now, handle| {
        if now == call {
            edit(handle);
        }
    }
}

fn heard_edited(project: &Project, put_on: impl Fn(&mut EngineHandle), edit_at: impl Fn(usize, &mut EngineHandle), calls: usize) -> Vec<f32> {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    put_on(&mut handle);
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    handle.play();
    let mut heard = vec![f32::NAN; calls * A_CALL * CHANNELS];
    for (call, samples) in heard.chunks_mut(A_CALL * CHANNELS).enumerate() {
        edit_at(call, &mut handle);
        processor.process(samples, CHANNELS);
    }
    heard
}

fn sounds(samples: &[f32]) -> bool {
    samples.iter().any(|sample| sample.abs() > HEARD)
}

fn scaled(samples: &[f32], by: f32) -> Vec<f32> {
    samples.iter().map(|sample| sample * by).collect()
}

fn assert_close(heard: &[f32], expected: &[f32]) {
    assert_eq!(heard.len(), expected.len());
    for (at, (heard, expected)) in heard.iter().zip(expected).enumerate() {
        assert!((heard - expected).abs() <= ROUNDED_ON_ANOTHER_PATH, "frame {}: {heard} against {expected}", at / CHANNELS);
    }
}

fn struck_again_while_it_rings() -> Kicks {
    kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN, WHILE_THE_FIRST_RINGS])
}

#[test]
fn a_kick_struck_again_while_it_rings_on_a_bus_is_heard_fading_through_the_buss_effects() {
    let plain = heard(&struck_again_while_it_rings().project, nothing_put_on, &[]);
    let mut kicks = struck_again_while_it_rings();
    let bus = routed_to_a_new_bus(&mut kicks);

    let through_the_bus = heard(&kicks.project, |handle| handle.put_switched_effects_on_bus(in_the_engine(bus), halved(), &[]), &[]);

    assert!(sounds(&plain));
    assert_close(&through_the_bus, &scaled(&plain, 0.5));
}

#[test]
fn a_kick_struck_again_while_it_rings_is_heard_fading_through_its_tracks_effects() {
    let kicks = struck_again_while_it_rings();
    let plain = heard(&kicks.project, nothing_put_on, &[]);

    let through_its_effects = heard(&kicks.project, |handle| handle.put_effects_on(kicks.drums, halved()), &[]);

    assert_close(&through_its_effects, &scaled(&plain, 0.5));
}

#[test]
fn a_kick_struck_again_while_it_rings_through_latent_effects_fades_in_line_with_itself() {
    let kicks = struck_again_while_it_rings();
    let plain = heard(&kicks.project, nothing_put_on, &[]);

    let through_latent_effects = heard(&kicks.project, |handle| handle.put_effects_on(kicks.drums, later_by(LATENCY)), &[]);

    assert_close(&through_latent_effects, &plain);
}

#[test]
fn a_kick_struck_again_while_it_rings_through_a_latent_bus_fades_in_line_with_itself() {
    let plain = heard(&struck_again_while_it_rings().project, nothing_put_on, &[]);
    let mut kicks = struck_again_while_it_rings();
    let bus = routed_to_a_new_bus(&mut kicks);

    let through_the_bus = heard(&kicks.project, |handle| handle.put_switched_effects_on_bus(in_the_engine(bus), later_by(LATENCY), &[]), &[]);

    assert_close(&through_the_bus, &plain);
}

const STOPPED_WHILE_THE_SECOND_RINGS_AT_CALL: usize = 7;

fn stopped_while_the_second_rings(call: usize, handle: &mut EngineHandle) {
    if call == STOPPED_WHILE_THE_SECOND_RINGS_AT_CALL {
        handle.stop();
    }
}

#[test]
fn stopped_while_a_kick_rings_a_latent_track_fades_out_in_line_with_a_plain_one() {
    let kicks = struck_again_while_it_rings();
    let leading = |handle: &mut EngineHandle| handle.put_effects_on(kicks.before_it, later_by(LATENCY));
    let plain = heard_edited(&kicks.project, leading, stopped_while_the_second_rings, CALLS);

    let latent = heard_edited(&kicks.project, |handle| {
        leading(handle);
        handle.put_effects_on(kicks.drums, later_by(LATENCY));
    }, stopped_while_the_second_rings, CALLS);

    let stopped = STOPPED_WHILE_THE_SECOND_RINGS_AT_CALL * A_CALL * CHANNELS;
    assert!(sounds(&plain[stopped..stopped + A_CALL * CHANNELS]), "the kick rings as Stop is pressed");
    assert!(!sounds(&plain[stopped + 3 * A_CALL * CHANNELS..]), "and is faded out after it");
    assert_close(&latent, &plain);
}

#[test]
fn a_kick_struck_again_while_it_rings_and_sent_into_a_latent_bus_fades_out_of_it_in_line_with_itself() {
    let mut kicks = struck_again_while_it_rings();
    let bus = sending_to_a_new_bus(&mut kicks, 0);
    let late = |handle: &mut EngineHandle| handle.put_switched_effects_on_bus(in_the_engine(bus), later_by(LATENCY), &[]);
    let alone = heard(&kicks.project, late, &[]);
    kicks.project.apply(Command::SetSend { strip: StripKey::Track(kicks.drums), bus, amount: ALL }).unwrap();

    let sending = heard(&kicks.project, late, &[]);

    assert!(sounds(&alone));
    assert_close(&sending, &scaled(&alone, 2.0));
}

const STRUCK_AGAIN_JUST_BEFORE_A_CALL: u64 = 139;
const THE_CALL_STRUCK_AGAIN_IN: usize = 5;

#[test]
fn a_kick_struck_again_on_a_bus_fades_through_it_unbroken_when_a_load_moves_its_track_during_the_fade() {
    let mut kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN, STRUCK_AGAIN_JUST_BEFORE_A_CALL]);
    let bus = routed_to_a_new_bus(&mut kicks);
    let put_on = |handle: &mut EngineHandle| handle.put_switched_effects_on_bus(in_the_engine(bus), halved(), &[]);
    let mut moved = kicks.project.clone();
    moved.apply(Command::RemoveTrack { track: kicks.before_it }).unwrap();
    let struck_again_at = STRUCK_AGAIN_JUST_BEFORE_A_CALL as usize * 25;
    assert!(struck_again_at < THE_CALL_STRUCK_AGAIN_IN * A_CALL && THE_CALL_STRUCK_AGAIN_IN * A_CALL < struck_again_at + 100, "the load lands inside the fade");

    let unloaded = heard(&kicks.project, put_on, &[]);
    let loaded_during_the_fade = heard(&kicks.project, put_on, &[(THE_CALL_STRUCK_AGAIN_IN, moved)]);

    assert_close(&loaded_during_the_fade, &unloaded);
}

fn deleted_then_loaded_again(kicks: &Kicks) -> [(usize, Project); 2] {
    let deleted = without_the_drums(kicks);
    let mut and_another = deleted.clone();
    and_another.apply(Command::RemoveTrack { track: kicks.before_it }).unwrap();
    [(DELETED_AT_CALL, deleted), (LOADED_AGAIN_AT_CALL, and_another)]
}

fn kept_then_loaded_again(kicks: &Kicks) -> [(usize, Project); 2] {
    let mut and_another = kicks.project.clone();
    and_another.apply(Command::RemoveTrack { track: kicks.before_it }).unwrap();
    [(DELETED_AT_CALL, kicks.project.clone()), (LOADED_AGAIN_AT_CALL, and_another)]
}

#[test]
fn a_sending_track_deleted_while_it_sounds_keeps_sending_its_tail_when_another_edit_loads_the_project_again() {
    let at = |amount: u8| {
        let mut kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN]);
        sending_to_a_new_bus(&mut kicks, amount);
        heard(&kicks.project, nothing_put_on, &deleted_then_loaded_again(&kicks))
    };
    let dry = at(0);
    let through_the_bus: Vec<f32> = at(ALL).iter().zip(&dry).map(|(both, dry)| both - dry).collect();

    let loaded_again = LOADED_AGAIN_AT_CALL * A_CALL * CHANNELS;
    assert!(sounds(&dry[loaded_again..]), "the kick still rings after the second load");
    assert_close(&through_the_bus, &dry);
}

#[test]
fn a_track_on_a_bus_and_sending_to_another_deleted_while_it_sounds_rings_out_through_both_as_if_it_were_kept() {
    let mut kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN]);
    let group = routed_to_a_new_bus(&mut kicks);
    sending_to_a_new_bus(&mut kicks, HALF);
    let put_on = |handle: &mut EngineHandle| handle.put_switched_effects_on_bus(in_the_engine(group), halved(), &[]);

    let kept = heard(&kicks.project, put_on, &kept_then_loaded_again(&kicks));
    let deleted = heard(&kicks.project, put_on, &deleted_then_loaded_again(&kicks));

    assert!(sounds(&kept[LOADED_AGAIN_AT_CALL * A_CALL * CHANNELS..]));
    assert_close(&deleted, &kept);
}

struct Echo {
    line: Vec<Stereo>,
    next: usize,
}

const ECHOED_AFTER: usize = 2_400;
const ECHO_FED_BACK: f32 = 0.6;

impl Echo {
    fn new() -> Echo {
        Echo { line: vec![Stereo::SILENCE; ECHOED_AFTER], next: 0 }
    }
}

impl Effect for Echo {
    fn process(&mut self, audio: &mut [Stereo]) {
        for frame in audio {
            let echoed = self.line[self.next];
            *frame = *frame + echoed;
            self.line[self.next] = *frame * ECHO_FED_BACK;
            self.next = (self.next + 1) % ECHOED_AFTER;
        }
    }

    fn reset(&mut self) {
        self.line.fill(Stereo::SILENCE);
    }

    fn latency_frames(&self) -> u32 {
        0
    }
}

fn without_the_drums(kicks: &Kicks) -> Project {
    let mut deleted = kicks.project.clone();
    deleted.apply(Command::RemoveTrack { track: kicks.drums }).unwrap();
    deleted
}

fn as_the_app_deletes<'a>(kicks: &'a Kicks, deleted: &'a Project) -> impl Fn(&mut EngineHandle) + Copy + 'a {
    move |handle| {
        handle.put_effects_on(kicks.drums, Vec::new());
        handle.load(Sequence::from_project(deleted, SAMPLE_RATE));
    }
}

fn after_the_delete(samples: &[f32]) -> &[f32] {
    &samples[DELETED_AT_CALL * A_CALL * CHANNELS..]
}

fn kept_and_deleted(kicks: &Kicks, put_on: impl Fn(&mut EngineHandle) + Copy) -> (Vec<f32>, Vec<f32>) {
    (heard(&kicks.project, put_on, &kept_then_loaded_again(kicks)), heard(&kicks.project, put_on, &deleted_then_loaded_again(kicks)))
}

#[test]
fn a_track_deleted_while_it_sounds_through_its_own_effects_rings_out_through_them_as_if_it_were_kept() {
    let kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN]);

    let (kept, deleted) = kept_and_deleted(&kicks, |handle| handle.put_effects_on(kicks.drums, halved()));

    assert!(sounds(after_the_delete(&kept)));
    assert_close(&deleted, &kept);
}

#[test]
fn a_track_whose_effects_are_taken_off_just_before_the_load_that_deletes_it_still_rings_out_through_them() {
    let kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN]);
    let put_on = |handle: &mut EngineHandle| handle.put_effects_on(kicks.drums, halved());
    let kept = heard(&kicks.project, put_on, &[]);
    let deleted = without_the_drums(&kicks);
    let as_the_app_deletes = as_the_app_deletes(&kicks, &deleted);

    let taken_off_then_deleted = heard_edited(&kicks.project, put_on, at_call(DELETED_AT_CALL, as_the_app_deletes), CALLS);

    assert!(sounds(after_the_delete(&kept)));
    assert_close(&taken_off_then_deleted, &kept);
}

#[test]
fn a_track_whose_effects_are_taken_off_while_it_is_kept_is_heard_dry_from_then_on() {
    let kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN]);
    let put_on = |handle: &mut EngineHandle| handle.put_effects_on(kicks.drums, halved());
    let plain = heard(&kicks.project, nothing_put_on, &[]);
    let taken_off = |handle: &mut EngineHandle| {
        handle.put_effects_on(kicks.drums, Vec::new());
        handle.load(Sequence::from_project(&kicks.project, SAMPLE_RATE));
    };

    let heard_after = heard_edited(&kicks.project, put_on, at_call(DELETED_AT_CALL, taken_off), CALLS);

    assert!(sounds(after_the_delete(&plain)));
    assert_close(after_the_delete(&heard_after), after_the_delete(&plain));
}

#[test]
fn a_track_deleted_while_it_sounds_through_latent_effects_rings_out_through_them_in_line() {
    let kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN]);

    let (kept, deleted) = kept_and_deleted(&kicks, |handle| handle.put_effects_on(kicks.drums, later_by(LATENCY)));

    assert!(sounds(after_the_delete(&kept)));
    assert_close(&deleted, &kept);
}

#[test]
fn a_track_on_a_latent_bus_deleted_while_it_sounds_rings_out_into_the_bus_in_line() {
    let mut kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN]);
    let bus = routed_to_a_new_bus(&mut kicks);

    let (kept, deleted) = kept_and_deleted(&kicks, |handle| handle.put_switched_effects_on_bus(in_the_engine(bus), later_by(LATENCY), &[]));

    assert!(sounds(after_the_delete(&kept)));
    assert_close(&deleted, &kept);
}

#[test]
fn a_track_deleted_while_its_effects_echo_rings_out_their_echoes_and_sends_them_as_if_it_were_kept() {
    let mut kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN]);
    let room = sending_to_a_new_bus(&mut kicks, HALF);
    let put_on = |handle: &mut EngineHandle| {
        handle.put_effects_on(kicks.drums, vec![Box::new(Echo::new())]);
        handle.put_switched_effects_on_bus(in_the_engine(room), halved(), &[]);
    };
    let unechoed = heard(&kicks.project, |handle| handle.put_switched_effects_on_bus(in_the_engine(room), halved(), &[]), &[]);

    let (kept, deleted) = kept_and_deleted(&kicks, put_on);

    let echoes: Vec<f32> = kept.iter().zip(&unechoed).map(|(kept, unechoed)| kept - unechoed).collect();
    assert!(sounds(&echoes[(CALLS - 5) * A_CALL * CHANNELS..]), "the echoes ring on to the end");
    assert_close(&deleted, &kept);
}

const STOPPED_AT_CALL: usize = 8;

fn echoing_into(room: BusId, drums: TrackId) -> impl Fn(&mut EngineHandle) + Copy {
    move |handle: &mut EngineHandle| {
        handle.put_effects_on(drums, vec![Box::new(Echo::new())]);
        handle.put_switched_effects_on_bus(in_the_engine(room), halved(), &[]);
    }
}

fn load_what_is_due(loads: &[(usize, Project)], call: usize, handle: &mut EngineHandle) {
    for (_, loaded) in loads.iter().filter(|(at, _)| *at == call) {
        handle.load(Sequence::from_project(loaded, SAMPLE_RATE));
    }
}

fn stopped_then(loads: [(usize, Project); 2]) -> impl Fn(usize, &mut EngineHandle) {
    move |call, handle| {
        if call == STOPPED_AT_CALL {
            handle.stop();
        }
        load_what_is_due(&loads, call, handle);
    }
}

const EDITED_ONCE_THE_STOP_HAS_FADED_AT_CALL: usize = DELETED_AT_CALL + 3;

fn edited_once_the_stop_has_faded([first, (_, edited)]: [(usize, Project); 2]) -> [(usize, Project); 2] {
    [first, (EDITED_ONCE_THE_STOP_HAS_FADED_AT_CALL, edited)]
}

fn stopped_just_after_the_first(loads: [(usize, Project); 2]) -> impl Fn(usize, &mut EngineHandle) {
    move |call, handle| {
        load_what_is_due(&loads, call, handle);
        if call == DELETED_AT_CALL {
            handle.stop();
        }
    }
}

#[test]
fn a_track_deleted_just_after_stop_while_its_effects_echo_rings_out_their_echoes_and_sends_them_as_if_it_were_kept() {
    let mut kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN]);
    let put_on = echoing_into(sending_to_a_new_bus(&mut kicks, HALF), kicks.drums);

    let kept = heard_edited(&kicks.project, put_on, stopped_then(kept_then_loaded_again(&kicks)), CALLS);
    let deleted = heard_edited(&kicks.project, put_on, stopped_then(deleted_then_loaded_again(&kicks)), CALLS);

    assert!(sounds(after_the_delete(&kept)), "the echoes ring on after Stop");
    assert_close(&deleted, &kept);
}

#[test]
fn a_track_deleted_while_its_effects_echo_then_stopped_keeps_sending_its_echoes_when_an_edit_loads_the_project_again() {
    let mut kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN]);
    let put_on = echoing_into(sending_to_a_new_bus(&mut kicks, HALF), kicks.drums);

    let kept = heard_edited(&kicks.project, put_on, stopped_just_after_the_first(edited_once_the_stop_has_faded(kept_then_loaded_again(&kicks))), CALLS);
    let deleted = heard_edited(&kicks.project, put_on, stopped_just_after_the_first(edited_once_the_stop_has_faded(deleted_then_loaded_again(&kicks))), CALLS);

    assert!(sounds(&kept[EDITED_ONCE_THE_STOP_HAS_FADED_AT_CALL * A_CALL * CHANNELS..]), "the echoes ring on after the edit");
    assert_close(&deleted, &kept);
}

#[test]
fn a_delete_undone_while_the_tail_rings_out_gives_the_track_back_through_new_effects_and_the_tail_through_the_old() {
    let kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN, WHILE_THE_FIRST_RINGS + BAR / 2]);
    let put_on = |handle: &mut EngineHandle| handle.put_effects_on(kicks.drums, later_by(LATENCY));
    let kept = heard(&kicks.project, put_on, &[]);
    let deleted = without_the_drums(&kicks);
    let delete = as_the_app_deletes(&kicks, &deleted);
    let undo = |handle: &mut EngineHandle| {
        handle.put_effects_on(kicks.drums, later_by(LATENCY));
        handle.load(Sequence::from_project(&kicks.project, SAMPLE_RATE));
    };

    let undone = heard_edited(&kicks.project, put_on, |call, handle| {
        at_call(DELETED_AT_CALL, delete)(call, handle);
        at_call(LOADED_AGAIN_AT_CALL, undo)(call, handle);
    }, CALLS);

    assert!(sounds(&kept[LOADED_AGAIN_AT_CALL * A_CALL * CHANNELS..]));
    assert_close(&undone, &kept);
}

const SECONDS_A_TAIL_IS_HEARD_AT_MOST: usize = 30;
const AFTER_THE_KICK_SECONDS: usize = 2;

#[test]
fn a_deleted_tracks_effect_that_never_falls_silent_is_let_go_once_its_tail_has_been_heard_for_long_enough() {
    let kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN]);
    let humming = ScaledAndRaised { scaled_by: 1.0, then_raised_by: 0.01 };
    let deleted = without_the_drums(&kicks);
    let delete = |handle: &mut EngineHandle| handle.load(Sequence::from_project(&deleted, SAMPLE_RATE));
    let calls = (SECONDS_A_TAIL_IS_HEARD_AT_MOST + 4) * SAMPLE_RATE as usize / A_CALL;

    let heard = heard_edited(&kicks.project, |handle| handle.put_effects_on(kicks.drums, vec![Box::new(humming)]), at_call(DELETED_AT_CALL, delete), calls);

    let second = |at: usize| &heard[at * SAMPLE_RATE as usize * CHANNELS..(at + 1) * SAMPLE_RATE as usize * CHANNELS];
    assert!(sounds(second(SECONDS_A_TAIL_IS_HEARD_AT_MOST - 1)), "still heard well into its tail");
    assert!(!sounds(second(SECONDS_A_TAIL_IS_HEARD_AT_MOST + 2)), "let go in the end");
    let frames = heard.chunks(CHANNELS).skip(AFTER_THE_KICK_SECONDS * SAMPLE_RATE as usize).map(|frame| frame[0]).collect::<Vec<_>>();
    let steps = frames.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
    assert!(steps < 1e-3, "faded out, not cut: a step of {steps}");
}

#[test]
fn a_stand_in_left_to_leave_by_one_load_while_a_later_load_in_the_same_call_deletes_its_track_rings_out() {
    let mut kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN]);
    let bus = routed_to_a_new_bus(&mut kicks);
    let mut to_the_master = kicks.project.clone();
    to_the_master.apply(Command::RouteTrack { track: kicks.drums, output: Output::Master }).unwrap();
    let mut then_deleted = to_the_master.clone();
    then_deleted.apply(Command::RemoveTrack { track: kicks.drums }).unwrap();
    let routed_away_then_deleted = |handle: &mut EngineHandle| {
        handle.load(Sequence::from_project(&to_the_master, SAMPLE_RATE));
        handle.load(Sequence::from_project(&then_deleted, SAMPLE_RATE));
    };

    let heard = heard_edited(&kicks.project, |handle| handle.put_switched_effects_on_bus(in_the_engine(bus), later_by(LATENCY), &[]), at_call(DELETED_AT_CALL, routed_away_then_deleted), CALLS);

    assert!(heard.iter().all(|sample| sample.is_finite()));
    assert!(sounds(after_the_delete(&heard)), "the tail rings on after both loads");
}

#[test]
fn a_track_with_its_own_effects_on_a_latent_bus_deleted_as_the_app_deletes_rings_out_through_both_in_line() {
    let mut kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN]);
    let bus = routed_to_a_new_bus(&mut kicks);
    let put_on = |handle: &mut EngineHandle| {
        handle.put_switched_effects_on_bus(in_the_engine(bus), later_by(LATENCY), &[]);
        handle.put_effects_on(kicks.drums, halved());
    };
    let kept = heard(&kicks.project, put_on, &[]);
    let deleted = without_the_drums(&kicks);

    let heard_after = heard_edited(&kicks.project, put_on, at_call(DELETED_AT_CALL, as_the_app_deletes(&kicks, &deleted)), CALLS);

    assert!(sounds(after_the_delete(&kept)));
    assert_close(&heard_after, &kept);
}

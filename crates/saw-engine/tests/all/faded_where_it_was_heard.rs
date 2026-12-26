use saw_core::{BusId, Clip, Command, Note, Output, Pad, Project, Sound, StripKey, TimeSignature, TrackId};
use saw_engine::{Effect, EngineHandle, HeardLater, ScaledAndRaised, Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BAR: u64 = 3_840;
const A_CALL: usize = 700;
const CALLS: usize = 40;
const HEARD: f32 = 1e-3;
const ROUNDED_ON_ANOTHER_PATH: f32 = 1e-5;
const KICKED_SOFTLY: u8 = 40;
const PAST_THE_LATENCY_AND_THE_FADE_IN: u64 = 60;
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
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    put_on(&mut handle);
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    handle.play();
    let mut heard = vec![f32::NAN; CALLS * A_CALL * CHANNELS];
    for (call, samples) in heard.chunks_mut(A_CALL * CHANNELS).enumerate() {
        for (_, loaded) in loads.iter().filter(|(at, _)| *at == call) {
            handle.load(Sequence::from_project(loaded, SAMPLE_RATE));
        }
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
    let mut deleted = kicks.project.clone();
    deleted.apply(Command::RemoveTrack { track: kicks.drums }).unwrap();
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

#[test]
fn known_bug_631_a_track_deleted_while_it_sounds_through_its_own_effects_rings_out_beside_them() {
    let kicks = kicks_at(&[PAST_THE_LATENCY_AND_THE_FADE_IN]);
    let put_on = |handle: &mut EngineHandle| handle.put_effects_on(kicks.drums, halved());

    let kept = heard(&kicks.project, put_on, &kept_then_loaded_again(&kicks));
    let deleted = heard(&kicks.project, put_on, &deleted_then_loaded_again(&kicks));

    let after_the_delete = DELETED_AT_CALL * A_CALL * CHANNELS;
    assert!(sounds(&kept[after_the_delete..]));
    assert_close(&deleted[..after_the_delete], &kept[..after_the_delete]);
    assert_close(&deleted[after_the_delete..], &scaled(&kept[after_the_delete..], 2.0));
}

use saw_core::{Automated, AutomationPoint, BusId, Clip, Command, CurveEdit, Note, Output, Project, Sound, StripKey, StripSetting, TimeSignature, TrackId, TrackSetting};
use saw_engine::{
    AudioProcessor, Effect, EngineHandle, HeardLater, Instrument, NoteEvent, PlayingThrough, Render, ScaledAndRaised, Sequence, SinePerNote, Stereo, create_engine, render_stem_playing_through_into,
    render_to_the_end_through,
};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BAR: u64 = 3_840;
const SOFT: u8 = 60;
const A3: u8 = 57;
const E4: u8 = 64;
const A_CALL: usize = 700;
const CALLS: usize = 40;
const HEARD: f32 = 1e-3;
const ROUNDED_ON_ANOTHER_PATH: f32 = 1e-5;
const HALVED: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 };
const HALF: u8 = 50;
const A_QUARTER: u8 = 25;
const ALL: u8 = 100;
const LATENCY: usize = 300;

struct Band {
    project: Project,
    first: TrackId,
    second: TrackId,
}

fn a_bar_of_two() -> Band {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let first = track_playing(&mut project, Sound::Synth, A3);
    let second = track_playing(&mut project, Sound::Strings, E4);
    Band { project, first, second }
}

fn track_playing(project: &mut Project, sound: Sound, pitch: u8) -> TrackId {
    let clip = project.add_clip(Clip::midi(BAR, vec![Note::new(pitch, BAR / 8, BAR, SOFT)]));
    let track = project.add_track_playing("Track", sound);
    project.place_clip(track, clip, 0);
    track
}

fn a_bus(project: &mut Project, name: &str) -> BusId {
    project.apply(Command::AddBus { name: name.into() }).unwrap();
    project.buses().last().unwrap().id
}

fn send(project: &mut Project, strip: StripKey, bus: BusId, amount: u8) {
    let place = 0;
    project.apply(Command::AddSend { strip, place, bus, amount }).unwrap();
}

fn route(project: &mut Project, track: TrackId, bus: BusId) {
    project.apply(Command::RouteTrack { track, output: Output::Bus(bus) }).unwrap();
}

fn engine_playing(project: &Project, track_effects: Vec<(TrackId, Vec<Box<dyn Effect>>)>, bus_effects: Vec<(BusId, Vec<Box<dyn Effect>>)>) -> (EngineHandle, AudioProcessor) {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    for (track, effects) in track_effects {
        handle.put_effects_on(track, effects);
    }
    for (bus, effects) in bus_effects {
        handle.put_switched_effects_on_bus(saw_engine::BusId(bus.0), effects, &[]);
    }
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    handle.play();
    (handle, processor)
}

fn next(processor: &mut AudioProcessor) -> Vec<f32> {
    let mut heard = vec![f32::NAN; CALLS * A_CALL * CHANNELS];
    for call in heard.chunks_mut(A_CALL * CHANNELS) {
        processor.process(call, CHANNELS);
    }
    heard
}

fn played_with(project: &Project, track_effects: Vec<(TrackId, Vec<Box<dyn Effect>>)>, bus_effects: Vec<(BusId, Vec<Box<dyn Effect>>)>) -> Vec<f32> {
    next(&mut engine_playing(project, track_effects, bus_effects).1)
}

fn played(project: &Project) -> Vec<f32> {
    played_with(project, Vec::new(), Vec::new())
}

fn halved() -> Vec<Box<dyn Effect>> {
    vec![Box::new(HALVED)]
}

fn scaled(samples: &[f32], by: f32) -> Vec<f32> {
    samples.iter().map(|sample| sample * by).collect()
}

fn sounds(samples: &[f32]) -> bool {
    samples.iter().any(|sample| sample.abs() > HEARD)
}

fn assert_close(heard: &[f32], expected: &[f32]) {
    assert_eq!(heard.len(), expected.len());
    for (at, (heard, expected)) in heard.iter().zip(expected).enumerate() {
        assert!((heard - expected).abs() <= ROUNDED_ON_ANOTHER_PATH, "sample {at}: {heard} against {expected}");
    }
}

fn first_alone(band: &Band) -> Vec<f32> {
    played(&band.project.track_alone(band.first))
}

fn send_curve(project: &mut Project, from: StripKey, to: BusId, points: &[(u64, f32)]) {
    let points = points.iter().map(|&(tick, value)| AutomationPoint::straight(tick, value)).collect();
    project.apply(Command::EditCurve { of: Automated::Send { from, to }, edit: CurveEdit::Write { points } }).unwrap();
}

const FRAMES_A_TICK: usize = 25;
const NOTE_STARTS: usize = (BAR as usize / 8) * FRAMES_A_TICK * CHANNELS;
const SETTLED: f32 = 1e-4;

fn assert_near(heard: &[f32], expected: &[f32]) {
    assert_eq!(heard.len(), expected.len());
    for (at, (heard, expected)) in heard.iter().zip(expected).enumerate() {
        assert!((heard - expected).abs() <= SETTLED, "sample {at}: {heard} against {expected}");
    }
}

#[test]
fn a_send_with_a_curve_follows_the_curve_and_not_its_amount() {
    let band = a_bar_of_two();
    let mut project = band.project.track_alone(band.first);
    let bus = a_bus(&mut project, "Plain");
    send(&mut project, StripKey::Track(band.first), bus, ALL);
    send_curve(&mut project, StripKey::Track(band.first), bus, &[(0, 50.0)]);

    assert_close(&played(&project), &scaled(&first_alone(&band), 1.5));
}

#[test]
fn a_buss_send_follows_its_curve_and_not_its_amount() {
    let band = a_bar_of_two();
    let mut project = band.project.track_alone(band.first);
    let fed = a_bus(&mut project, "Fed");
    let feeding = a_bus(&mut project, "Feeding");
    route(&mut project, band.first, feeding);
    send(&mut project, StripKey::Bus(feeding), fed, ALL);
    send_curve(&mut project, StripKey::Bus(feeding), fed, &[(0, 25.0)]);

    assert_close(&played(&project), &scaled(&first_alone(&band), 1.25));
}

#[test]
fn a_send_follows_its_curve_up_while_playing() {
    let band = a_bar_of_two();
    let mut project = band.project.track_alone(band.first);
    let bus = a_bus(&mut project, "Plain");
    send(&mut project, StripKey::Track(band.first), bus, HALF);
    let rises_at = 720;
    send_curve(&mut project, StripKey::Track(band.first), bus, &[(0, 0.0), (rises_at, 0.0), (rises_at + 1, 100.0)]);
    let rises = rises_at as usize * FRAMES_A_TICK * CHANNELS;
    let settled = rises + 4_000 * CHANNELS;

    let (heard, alone) = (played(&project), first_alone(&band));

    assert!(NOTE_STARTS < rises && settled < heard.len());
    assert!(sounds(&heard[..rises]));
    assert_near(&heard[..rises], &alone[..rises]);
    assert_near(&heard[settled..], &scaled(&alone[settled..], 2.0));
}

#[test]
fn removing_a_send_with_a_curve_and_putting_it_back_sounds_as_before() {
    let band = a_bar_of_two();
    let mut project = band.project.track_alone(band.first);
    let bus = a_bus(&mut project, "Plain");
    send(&mut project, StripKey::Track(band.first), bus, ALL);
    send_curve(&mut project, StripKey::Track(band.first), bus, &[(0, 25.0)]);
    let before = played(&project);

    let strip = StripKey::Track(band.first);
    let taken = project.strip(strip).unwrap().sends[0].clone();
    project.apply(Command::RemoveSend { strip, bus }).unwrap();
    assert_close(&played(&project), &first_alone(&band));
    project.apply(Command::RestoreSend { strip, place: 0, send: taken }).unwrap();

    assert_close(&played(&project), &before);
    assert_close(&before, &scaled(&first_alone(&band), 1.25));
}

#[test]
fn a_track_sending_to_two_buses_at_once_is_heard_through_both_after_its_fader_and_each_buses_own_effects() {
    let band = a_bar_of_two();
    let mut project = band.project.track_alone(band.first);
    let (halving, plain) = (a_bus(&mut project, "Halving"), a_bus(&mut project, "Plain"));
    send(&mut project, StripKey::Track(band.first), halving, HALF);
    send(&mut project, StripKey::Track(band.first), plain, A_QUARTER);

    let heard = played_with(&project, Vec::new(), vec![(halving, halved())]);

    assert!(sounds(&heard));
    assert_close(&heard, &scaled(&first_alone(&band), 1.0 + 0.5 * 0.5 + 0.25));
}

#[test]
fn a_track_turned_down_sends_from_where_its_fader_leaves_it() {
    let band = a_bar_of_two();
    let mut project = band.project.track_alone(band.first);
    let bus = a_bus(&mut project, "Plain");
    send(&mut project, StripKey::Track(band.first), bus, ALL);
    project.set_track_setting(band.first, TrackSetting::Volume(0.5)).unwrap();
    let mut at_half = band.project.track_alone(band.first);
    at_half.set_track_setting(band.first, TrackSetting::Volume(0.5)).unwrap();

    assert_close(&played(&project), &scaled(&played(&at_half), 2.0));
}

#[test]
fn a_send_into_a_muted_bus_is_silent_and_a_muted_track_sends_nothing() {
    let band = a_bar_of_two();
    let mut project = band.project.track_alone(band.first);
    let bus = a_bus(&mut project, "Muted");
    send(&mut project, StripKey::Track(band.first), bus, ALL);
    project.set_bus_setting(bus, StripSetting::Muted(true)).unwrap();

    assert_close(&played(&project), &first_alone(&band));

    project.set_bus_setting(bus, StripSetting::Muted(false)).unwrap();
    project.set_track_setting(band.first, TrackSetting::Muted(true)).unwrap();
    assert!(!sounds(&played(&project)));
}

#[test]
fn a_bus_fed_by_another_bus_hears_it_after_its_effects_whatever_order_the_buses_were_made_in() {
    let band = a_bar_of_two();
    let mut project = band.project.track_alone(band.first);
    let fed = a_bus(&mut project, "Fed");
    let feeding = a_bus(&mut project, "Feeding");
    route(&mut project, band.first, feeding);
    send(&mut project, StripKey::Bus(feeding), fed, ALL);

    let heard = played_with(&project, Vec::new(), vec![(feeding, halved()), (fed, halved())]);

    assert_close(&heard, &scaled(&first_alone(&band), 0.5 + 0.5 * 0.5));
}

#[test]
fn a_track_through_its_own_effects_sends_what_they_give() {
    let band = a_bar_of_two();
    let mut project = band.project.track_alone(band.first);
    let bus = a_bus(&mut project, "Plain");
    send(&mut project, StripKey::Track(band.first), bus, ALL);

    let heard = played_with(&project, vec![(band.first, halved())], Vec::new());

    assert_close(&heard, &scaled(&first_alone(&band), 0.5 * 2.0));
}

#[test]
fn a_track_played_through_an_instrument_sends_what_it_plays() {
    let band = a_bar_of_two();
    let alone = band.project.track_alone(band.first);
    let mut project = alone.clone();
    let bus = a_bus(&mut project, "Plain");
    send(&mut project, StripKey::Track(band.first), bus, HALF);
    let through_the_instrument = |project: &Project| {
        let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
        handle.play_through(band.first, Box::new(SinePerNote::new(SAMPLE_RATE)));
        handle.load(Sequence::from_project(project, SAMPLE_RATE));
        handle.play();
        next(&mut processor)
    };

    let dry = through_the_instrument(&alone);

    assert!(sounds(&dry));
    assert_close(&through_the_instrument(&project), &scaled(&dry, 1.5));
}

#[test]
fn soloing_a_track_keeps_heard_the_buses_its_sends_reach_and_they_are_reported_kept_heard() {
    let mut band = a_bar_of_two();
    let room = a_bus(&mut band.project, "Room");
    let after = a_bus(&mut band.project, "After");
    let other = a_bus(&mut band.project, "Other");
    send(&mut band.project, StripKey::Track(band.first), room, HALF);
    send(&mut band.project, StripKey::Bus(room), after, HALF);
    send(&mut band.project, StripKey::Track(band.second), other, HALF);
    band.project.set_track_setting(band.first, TrackSetting::Soloed(true)).unwrap();
    let sequence = Sequence::from_project(&band.project, SAMPLE_RATE);

    let kept: Vec<u32> = sequence.buses_kept_heard_by_a_solo().iter().map(|bus| bus.0).collect();
    assert_eq!(kept, vec![room.0, after.0]);
    assert_eq!(band.project.buses_kept_heard_by_a_solo(), vec![room, after]);
    assert_close(&played(&band.project), &scaled(&first_alone(&band), 1.0 + 0.5 + 0.5 * 0.5));
}

#[test]
fn a_bus_with_latency_sends_in_line_with_what_it_plays_itself() {
    let band = a_bar_of_two();
    let mut alone = band.project.track_alone(band.first);
    let latent = a_bus(&mut alone, "Latent");
    let plain = a_bus(&mut alone, "Plain");
    route(&mut alone, band.first, latent);
    let mut sending = alone.clone();
    send(&mut sending, StripKey::Bus(latent), plain, ALL);
    let late = || -> Vec<(BusId, Vec<Box<dyn Effect>>)> { vec![(latent, vec![Box::new(HeardLater::by(LATENCY))])] };

    let itself = played_with(&alone, Vec::new(), late());

    assert!(sounds(&itself));
    assert_close(&played_with(&sending, Vec::new(), late()), &scaled(&itself, 2.0));
}

const A_SHORTER_LATENCY: usize = 120;

fn later_by(frames: usize) -> Vec<Box<dyn Effect>> {
    vec![Box::new(HeardLater::by(frames))]
}

#[test]
fn a_track_on_a_latent_bus_is_heard_through_its_send_in_line_with_itself() {
    let band = a_bar_of_two();
    let mut alone = band.project.track_alone(band.first);
    let latent = a_bus(&mut alone, "Latent");
    let plain = a_bus(&mut alone, "Plain");
    route(&mut alone, band.first, latent);
    let mut sending = alone.clone();
    send(&mut sending, StripKey::Track(band.first), plain, ALL);
    let late = || vec![(latent, later_by(LATENCY))];

    let itself = played_with(&alone, Vec::new(), late());

    assert!(sounds(&itself));
    assert_close(&played_with(&sending, Vec::new(), late()), &scaled(&itself, 2.0));
}

#[test]
fn a_track_on_the_master_is_heard_through_its_send_into_a_latent_bus_in_line_with_itself() {
    let band = a_bar_of_two();
    let mut alone = band.project.track_alone(band.first);
    let latent = a_bus(&mut alone, "Latent");
    let mut sending = alone.clone();
    send(&mut sending, StripKey::Track(band.first), latent, ALL);

    let itself = played(&alone);

    assert!(sounds(&itself));
    assert_close(&played_with(&sending, Vec::new(), vec![(latent, later_by(LATENCY))]), &scaled(&itself, 2.0));
}

struct ThreeBuses {
    alone: Project,
    sending: Project,
    routed: BusId,
    later: BusId,
}

fn routed_to_one_latent_bus_and_sending_to_a_later_one_and_a_plain_one(band: &Band) -> ThreeBuses {
    let mut alone = band.project.track_alone(band.first);
    let routed = a_bus(&mut alone, "Routed");
    let later = a_bus(&mut alone, "Later");
    let plain = a_bus(&mut alone, "Plain");
    route(&mut alone, band.first, later);
    let mut sending = alone.clone();
    route(&mut sending, band.first, routed);
    send(&mut sending, StripKey::Track(band.first), later, ALL);
    send(&mut sending, StripKey::Track(band.first), plain, ALL);
    ThreeBuses { alone, sending, routed, later }
}

#[test]
fn a_latent_track_routed_to_one_latent_bus_and_sending_to_a_later_one_and_a_plain_one_is_heard_through_all_three_in_line() {
    let band = a_bar_of_two();
    let three = routed_to_one_latent_bus_and_sending_to_a_later_one_and_a_plain_one(&band);
    let own = || vec![(band.first, later_by(A_SHORTER_LATENCY))];
    let buses = || vec![(three.routed, later_by(A_SHORTER_LATENCY)), (three.later, later_by(LATENCY))];

    let itself = played_with(&three.alone, own(), buses());

    assert!(sounds(&itself));
    assert_close(&played_with(&three.sending, own(), buses()), &scaled(&itself, 3.0));
}

fn a_group_alone_and_sending_into_a_latent_bus(band: &Band) -> (Project, Project, BusId) {
    let mut alone = band.project.track_alone(band.first);
    let group = a_bus(&mut alone, "Group");
    let latent = a_bus(&mut alone, "Latent");
    route(&mut alone, band.first, group);
    let mut sending = alone.clone();
    send(&mut sending, StripKey::Bus(group), latent, ALL);
    (alone, sending, latent)
}

#[test]
fn a_bus_sending_into_a_latent_bus_is_heard_through_it_in_line_with_itself_played_in_the_mixdown_and_leaves_the_stem_as_it_was() {
    let band = a_bar_of_two();
    let (alone, sending, latent) = a_group_alone_and_sending_into_a_latent_bus(&band);

    let itself = played(&alone);
    assert!(sounds(&itself));
    assert_close(&played_with(&sending, Vec::new(), vec![(latent, later_by(LATENCY))]), &scaled(&itself, 2.0));

    let itself = render_to_the_end_through(&alone, &[], a_latent_bus_in_the_mixdown(latent));
    let mixdown = render_to_the_end_through(&sending, &[], a_latent_bus_in_the_mixdown(latent));
    let heard = itself.frames.len().min(mixdown.frames.len());
    assert!(sounds(&sides(&itself.frames)));
    assert_close(&sides(&mixdown.frames[..heard]), &scaled(&sides(&itself.frames[..heard]), 2.0));
    assert_eq!(rendered_stem(&sending, band.first, a_latent_bus_in_the_mixdown(latent)), rendered_stem(&alone, band.first, a_latent_bus_in_the_mixdown(latent)));
}

#[test]
fn a_track_on_the_first_of_three_buses_each_sending_into_the_next_is_heard_through_all_three_in_line_when_the_last_two_are_latent() {
    let band = a_bar_of_two();
    let mut alone = band.project.track_alone(band.first);
    let first = a_bus(&mut alone, "First");
    let second = a_bus(&mut alone, "Second");
    let third = a_bus(&mut alone, "Third");
    route(&mut alone, band.first, first);
    let mut sending = alone.clone();
    send(&mut sending, StripKey::Bus(first), second, ALL);
    send(&mut sending, StripKey::Bus(second), third, ALL);
    let buses = || vec![(second, later_by(A_SHORTER_LATENCY)), (third, later_by(LATENCY))];

    let itself = played_with(&alone, Vec::new(), buses());

    assert!(sounds(&itself));
    assert_close(&played_with(&sending, Vec::new(), buses()), &scaled(&itself, 3.0));
}

#[test]
fn a_track_reaching_one_latent_bus_by_two_routes_one_of_them_latent_is_heard_through_every_bus_in_line() {
    let band = a_bar_of_two();
    let mut alone = band.project.track_alone(band.first);
    let plain = a_bus(&mut alone, "Plain");
    let latent_on_the_way = a_bus(&mut alone, "On the way");
    let meeting = a_bus(&mut alone, "Meeting");
    route(&mut alone, band.first, plain);
    let mut sending = alone.clone();
    send(&mut sending, StripKey::Track(band.first), latent_on_the_way, ALL);
    send(&mut sending, StripKey::Bus(plain), meeting, ALL);
    send(&mut sending, StripKey::Bus(latent_on_the_way), meeting, ALL);
    let buses = || vec![(latent_on_the_way, later_by(A_SHORTER_LATENCY)), (meeting, later_by(LATENCY))];

    let itself = played_with(&alone, Vec::new(), buses());

    assert!(sounds(&itself));
    assert_close(&played_with(&sending, Vec::new(), buses()), &scaled(&itself, 4.0));
}

fn a_latent_bus_in_the_mixdown(bus: BusId) -> PlayingThrough {
    PlayingThrough { bus_effects: vec![(saw_engine::BusId(bus.0), later_by(LATENCY))], ..PlayingThrough::default() }
}

fn rendered_stem(project: &Project, track: TrackId, through: PlayingThrough) -> Render {
    let mut frames = Vec::new();
    render_stem_playing_through_into(project, track, &[], through, |block: &[Stereo]| -> Result<(), ()> {
        frames.extend_from_slice(block);
        Ok(())
    })
    .unwrap();
    Render { sample_rate: SAMPLE_RATE, frames }
}

fn sides(frames: &[Stereo]) -> Vec<f32> {
    frames.iter().flat_map(|frame| [frame.left, frame.right]).collect()
}

#[test]
fn a_send_into_a_latent_bus_is_in_line_in_the_mixdown_and_leaves_the_stem_as_it_was() {
    let band = a_bar_of_two();
    let mut alone = band.project.track_alone(band.first);
    let latent = a_bus(&mut alone, "Latent");
    let mut sending = alone.clone();
    send(&mut sending, StripKey::Track(band.first), latent, ALL);

    let itself = render_to_the_end_through(&alone, &[], a_latent_bus_in_the_mixdown(latent));
    let mixdown = render_to_the_end_through(&sending, &[], a_latent_bus_in_the_mixdown(latent));
    let heard = itself.frames.len().min(mixdown.frames.len());

    assert!(sounds(&sides(&itself.frames)));
    assert_close(&sides(&mixdown.frames[..heard]), &scaled(&sides(&itself.frames[..heard]), 2.0));
    assert_eq!(rendered_stem(&sending, band.first, a_latent_bus_in_the_mixdown(latent)), rendered_stem(&alone, band.first, a_latent_bus_in_the_mixdown(latent)));
}

fn on_a_bus_sending_all_to_another(band: &Band) -> (Project, BusId) {
    let mut project = band.project.track_alone(band.first);
    let group = a_bus(&mut project, "Group");
    let other = a_bus(&mut project, "Other");
    route(&mut project, band.first, group);
    send(&mut project, StripKey::Track(band.first), other, ALL);
    (project, group)
}

#[test]
fn a_track_on_a_muted_bus_sends_nothing_to_another_bus_and_it_comes_back_on_unmute() {
    let band = a_bar_of_two();
    let (mut project, group) = on_a_bus_sending_all_to_another(&band);
    let unmuted = played(&project);
    assert!(sounds(&unmuted));

    project.set_bus_setting(group, StripSetting::Muted(true)).unwrap();
    assert!(!sounds(&played(&project)), "the bus and the send to another bus are both silent");

    project.set_bus_setting(group, StripSetting::Muted(false)).unwrap();
    assert_close(&played(&project), &unmuted);
}

fn a_steady_note_on_a_bus_heard_only_through_its_send() -> (Project, TrackId, BusId) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let clip = project.add_clip(Clip::midi(4 * BAR, vec![Note::new(A3, 0, 4 * BAR, SOFT)]));
    let track = project.add_track_playing("Track", Sound::Synth);
    project.place_clip(track, clip, 0);
    let group = a_bus(&mut project, "Group");
    let other = a_bus(&mut project, "Other");
    route(&mut project, track, group);
    project.set_bus_setting(group, StripSetting::Volume(0.0)).unwrap();
    send(&mut project, StripKey::Track(track), other, ALL);
    (project, track, group)
}

fn largest_step(samples: &[f32]) -> f32 {
    let left: Vec<f32> = samples.iter().step_by(CHANNELS).copied().collect();
    left.windows(2).map(|two| (two[1] - two[0]).abs()).fold(0.0, f32::max)
}

fn the_step_on_loading(from: &Project, to: &Project, track: TrackId) -> (f32, f32, Vec<f32>) {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.play_through(track, Box::new(SinePerNote::new(SAMPLE_RATE)));
    handle.load(Sequence::from_project(from, SAMPLE_RATE));
    handle.play();
    let before = next(&mut processor);
    handle.load(Sequence::from_project(to, SAMPLE_RATE));
    let after = next(&mut processor);
    let mut across = before[before.len() - CHANNELS..].to_vec();
    across.extend_from_slice(&after);
    (largest_step(&before[before.len() / 2..]), largest_step(&across), after)
}

#[test]
fn muting_and_unmuting_a_bus_while_its_track_sounds_through_a_send_glides_the_send_without_a_click() {
    let (unmuted, track, group) = a_steady_note_on_a_bus_heard_only_through_its_send();
    let mut muted = unmuted.clone();
    muted.set_bus_setting(group, StripSetting::Muted(true)).unwrap();

    let (steady, across, after) = the_step_on_loading(&unmuted, &muted, track);
    assert!(across <= steady * 1.5, "muting: {across} against a steady {steady}");
    assert!(!sounds(&after[after.len() / 2..]), "silent once muted");

    let (steady, across, after) = the_step_on_loading(&muted, &unmuted, track);
    assert_eq!(steady, 0.0);
    let (heard_steady, _, _) = the_step_on_loading(&unmuted, &unmuted, track);
    assert!(across <= heard_steady * 1.5, "unmuting: {across} against a steady {heard_steady}");
    assert!(sounds(&after[after.len() / 2..]), "heard again once unmuted");
}

#[test]
fn a_soloed_track_on_a_muted_bus_keeps_heard_the_buses_its_sends_reach_as_before() {
    let band = a_bar_of_two();
    let (mut project, group) = on_a_bus_sending_all_to_another(&band);
    project.set_bus_setting(group, StripSetting::Muted(true)).unwrap();
    project.set_track_setting(band.first, TrackSetting::Soloed(true)).unwrap();

    let kept: Vec<BusId> = Sequence::from_project(&project, SAMPLE_RATE).buses_kept_heard_by_a_solo().iter().map(|bus| BusId(bus.0)).collect();

    assert_eq!(kept, project.buses_kept_heard_by_a_solo());
    assert_eq!(kept.len(), 2);
}

#[test]
fn a_track_on_a_muted_bus_sends_nothing_where_its_sends_follow_curves() {
    let band = a_bar_of_two();
    let (mut project, group) = on_a_bus_sending_all_to_another(&band);
    let other = project.buses()[1].id;
    send_curve(&mut project, StripKey::Track(band.first), other, &[(0, 100.0)]);
    assert!(sounds(&played(&project)));

    project.set_bus_setting(group, StripSetting::Muted(true)).unwrap();

    assert!(!sounds(&played(&project)));
}

#[test]
fn a_muted_bus_sends_nothing_of_its_own_to_another_bus() {
    let band = a_bar_of_two();
    let mut project = band.project.track_alone(band.first);
    let group = a_bus(&mut project, "Group");
    let other = a_bus(&mut project, "Other");
    route(&mut project, band.first, group);
    send(&mut project, StripKey::Bus(group), other, ALL);
    assert!(sounds(&played(&project)));

    project.set_bus_setting(group, StripSetting::Muted(true)).unwrap();

    assert!(!sounds(&played(&project)));
}

const KICKED_SOFTLY: u8 = 40;
const WHILE_THE_FIRST_RINGS: u64 = 60;

fn kicks_sent_to_a_bus(project: &mut Project, at_ticks: &[u64], amount: u8) -> TrackId {
    let kicks = at_ticks.iter().map(|tick| Note::new(saw_core::Pad::Kick.pitch(), *tick, BAR / 4, KICKED_SOFTLY)).collect();
    let clip = project.add_clip(Clip::midi(BAR, kicks));
    let track = project.add_track_playing("Drums", Sound::DrumKit);
    project.place_clip(track, clip, 0);
    let bus = a_bus(project, "Room");
    send(project, StripKey::Track(track), bus, amount);
    track
}

fn through_the_bus_and_dry(play_sending: impl Fn(u8) -> Vec<f32>) -> (Vec<f32>, Vec<f32>) {
    let dry = play_sending(0);
    let through_the_bus = play_sending(ALL).iter().zip(&dry).map(|(both, dry)| both - dry).collect();
    (through_the_bus, dry)
}

#[test]
fn a_sending_kick_struck_again_while_it_rings_fades_out_of_the_bus_as_it_fades_out_of_the_mix() {
    let (through_the_bus, dry) = through_the_bus_and_dry(|amount| {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        kicks_sent_to_a_bus(&mut project, &[0, WHILE_THE_FIRST_RINGS], amount);
        played(&project)
    });

    assert!(sounds(&dry));
    assert_close(&through_the_bus, &dry);
}

fn deleted_while_it_kicks(amount: u8, a_track_before_it_deleted_a_load_earlier: bool) -> Vec<f32> {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let before_it = project.add_track_playing("Before", Sound::Synth);
    let drums = kicks_sent_to_a_bus(&mut project, &[0], amount);
    project.add_track_playing("Kept", Sound::Synth);
    let (mut handle, mut processor) = engine_playing(&project, Vec::new(), Vec::new());
    let mut heard = next(&mut processor);
    if a_track_before_it_deleted_a_load_earlier {
        project.apply(Command::RemoveTrack { track: before_it }).unwrap();
        handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    }
    project.apply(Command::RemoveTrack { track: drums }).unwrap();
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    heard.extend(next(&mut processor));
    heard
}

fn assert_the_bus_hears_the_tail_as_the_mix_does(a_track_before_it_deleted_a_load_earlier: bool) {
    let (through_the_bus, dry) = through_the_bus_and_dry(|amount| deleted_while_it_kicks(amount, a_track_before_it_deleted_a_load_earlier));

    let after_the_delete = CALLS * A_CALL * CHANNELS;
    assert!(sounds(&dry[after_the_delete..]), "the kick still rings once its track is deleted");
    assert_close(&through_the_bus, &dry);
}

#[test]
fn a_sending_track_deleted_while_it_sounds_fades_out_of_the_bus_as_it_fades_out_of_the_mix() {
    assert_the_bus_hears_the_tail_as_the_mix_does(false);
}

#[test]
fn a_sending_track_moved_by_a_load_and_deleted_before_the_next_callback_fades_out_of_the_bus_as_it_fades_out_of_the_mix() {
    assert_the_bus_hears_the_tail_as_the_mix_does(true);
}

struct RingsOn(SinePerNote);

impl Instrument for RingsOn {
    fn hear(&mut self, at: usize, event: NoteEvent) {
        if let NoteEvent::On { .. } = event {
            self.0.hear(at, event);
        }
    }

    fn process(&mut self, out: &mut [Stereo]) {
        self.0.process(out);
    }

    fn reset(&mut self) {
        self.0.reset();
    }

    fn latency_frames(&self) -> u32 {
        self.0.latency_frames()
    }
}

#[test]
fn a_track_played_through_an_instrument_and_deleted_while_it_sounds_fades_out_of_the_bus_as_it_fades_out_of_the_mix() {
    let deleted_while_it_plays = |amount: u8| {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let played_through = track_playing(&mut project, Sound::Synth, A3);
        project.add_track_playing("Kept", Sound::Synth);
        let bus = a_bus(&mut project, "Room");
        send(&mut project, StripKey::Track(played_through), bus, amount);
        let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
        handle.play_through(played_through, Box::new(RingsOn(SinePerNote::new(SAMPLE_RATE))));
        handle.load(Sequence::from_project(&project, SAMPLE_RATE));
        handle.play();
        let mut heard = next(&mut processor);
        project.apply(Command::RemoveTrack { track: played_through }).unwrap();
        handle.load(Sequence::from_project(&project, SAMPLE_RATE));
        heard.extend(next(&mut processor));
        heard
    };
    let (through_the_bus, dry) = through_the_bus_and_dry(deleted_while_it_plays);

    let after_the_delete = CALLS * A_CALL * CHANNELS;
    assert!(sounds(&dry[after_the_delete..]), "the instrument still sounds once its track is deleted");
    assert_close(&through_the_bus, &dry);
}

const CALLS_BEFORE_THE_EDIT: usize = 25;
const THE_SEND_FADING: usize = 3_000 * CHANNELS;

fn played_then_reloaded(project: &Project, edited: &Project, bus_effects: impl Fn() -> Vec<(BusId, Vec<Box<dyn Effect>>)>) -> Vec<f32> {
    let (mut handle, mut processor) = engine_playing(project, Vec::new(), bus_effects());
    let mut heard = vec![f32::NAN; CALLS * A_CALL * CHANNELS];
    let (before, after) = heard.split_at_mut(CALLS_BEFORE_THE_EDIT * A_CALL * CHANNELS);
    before.chunks_mut(A_CALL * CHANNELS).for_each(|call| processor.process(call, CHANNELS));
    handle.load(Sequence::from_project(edited, SAMPLE_RATE));
    after.chunks_mut(A_CALL * CHANNELS).for_each(|call| processor.process(call, CHANNELS));
    heard
}

fn removed_and_turned_to_nothing(project: &Project, strip: StripKey, bus: BusId) -> (Project, Project) {
    let mut removed = project.clone();
    removed.apply(Command::RemoveSend { strip, bus }).unwrap();
    let mut turned_down = project.clone();
    turned_down.apply(Command::SetSend { strip, bus, amount: 0 }).unwrap();
    (removed, turned_down)
}

fn assert_removing_the_send_fades_it_out_as_turning_it_to_nothing_does(sending: &Project, strip: StripKey, latent: BusId) {
    let (removed, turned_down) = removed_and_turned_to_nothing(sending, strip, latent);
    let late = || vec![(latent, later_by(LATENCY))];
    let edited_at = CALLS_BEFORE_THE_EDIT * A_CALL * CHANNELS;
    assert!(NOTE_STARTS + LATENCY * CHANNELS < edited_at);

    let fading_out = played_then_reloaded(sending, &removed, late);
    let turned_to_nothing = played_then_reloaded(sending, &turned_down, late);

    let fade = edited_at..edited_at + THE_SEND_FADING;
    assert!(sounds(&turned_to_nothing[fade.clone()]));
    assert_close(&fading_out[..fade.end], &turned_to_nothing[..fade.end]);
}

#[test]
fn a_tracks_send_into_a_latent_bus_removed_while_playing_fades_out_in_line_as_one_turned_to_nothing_does() {
    let band = a_bar_of_two();
    let mut sending = band.project.track_alone(band.first);
    let latent = a_bus(&mut sending, "Latent");
    send(&mut sending, StripKey::Track(band.first), latent, ALL);

    assert_removing_the_send_fades_it_out_as_turning_it_to_nothing_does(&sending, StripKey::Track(band.first), latent);
}

#[test]
fn a_buss_send_into_a_latent_bus_removed_while_playing_fades_out_in_line_as_one_turned_to_nothing_does() {
    let band = a_bar_of_two();
    let (_, sending, latent) = a_group_alone_and_sending_into_a_latent_bus(&band);
    let group = sending.buses()[0].id;

    assert_removing_the_send_fades_it_out_as_turning_it_to_nothing_does(&sending, StripKey::Bus(group), latent);
}

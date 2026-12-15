use saw_core::{Clip, Command, Note, Output, Project, Sound, StripSetting, TimeSignature, TrackId, TrackSetting};
use saw_engine::{AudioProcessor, Bus, BusId, Effect, EngineHandle, HeardLater, ScaledAndRaised, Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BAR: u64 = 3_840;
const SOFT: u8 = 60;
const A3: u8 = 57;
const E4: u8 = 64;
const A_CALL: usize = 700;
const CALLS: usize = 40;
const HEARD: f32 = 1e-3;
const ROUNDING: f32 = 1e-6;
const ROUNDED_ON_ANOTHER_PATH: f32 = 1e-5;
const DRUMS: BusId = BusId(5);
const KEYS: BusId = BusId(9);
const HALVED: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 };
const HALF_ON_THE_FADER: f32 = 0.5;
const A_QUARTER: f32 = 0.25;
const LATENCY: usize = 300;
const A_FADE: usize = 960;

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

fn alone(band: &Band, track: TrackId) -> Project {
    band.project.track_alone(track)
}

fn sequence(project: &Project, buses: &[Bus], outputs: &[(TrackId, BusId)]) -> Sequence {
    Sequence::from_project(project, SAMPLE_RATE).through_buses(buses, outputs)
}

fn engine_playing(sequence: Sequence, bus_effects: Vec<(BusId, Vec<Box<dyn Effect>>)>) -> (EngineHandle, AudioProcessor) {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    for (bus, effects) in bus_effects {
        handle.put_switched_effects_on_bus(bus, effects, &[]);
    }
    handle.load(sequence);
    handle.play();
    (handle, processor)
}

fn next(processor: &mut AudioProcessor, frames: usize) -> Vec<f32> {
    let mut heard = vec![f32::NAN; frames * CHANNELS];
    for call in heard.chunks_mut(A_CALL * CHANNELS) {
        processor.process(call, CHANNELS);
    }
    heard
}

fn played(sequence: Sequence, bus_effects: Vec<(BusId, Vec<Box<dyn Effect>>)>) -> Vec<f32> {
    next(&mut engine_playing(sequence, bus_effects).1, CALLS * A_CALL)
}

fn played_plain(project: &Project) -> Vec<f32> {
    played(Sequence::from_project(project, SAMPLE_RATE), Vec::new())
}

fn halved() -> Vec<Box<dyn Effect>> {
    vec![Box::new(HALVED)]
}

fn latent() -> Vec<Box<dyn Effect>> {
    vec![Box::new(HeardLater::by(LATENCY))]
}

fn scaled(samples: &[f32], by: f32) -> Vec<f32> {
    samples.iter().map(|sample| sample * by).collect()
}

fn summed(first: &[f32], second: &[f32]) -> Vec<f32> {
    first.iter().zip(second).map(|(a, b)| a + b).collect()
}

fn assert_close(heard: &[f32], expected: &[f32]) {
    assert_eq!(heard.len(), expected.len());
    for (at, (heard, expected)) in heard.iter().zip(expected).enumerate() {
        assert!((heard - expected).abs() <= ROUNDING, "sample {at}: {heard} against {expected}");
    }
}

fn sounds(samples: &[f32]) -> bool {
    samples.iter().any(|sample| sample.abs() > HEARD)
}

fn side(samples: &[f32], which: usize) -> Vec<f32> {
    samples.iter().skip(which).step_by(CHANNELS).copied().collect()
}

fn first_heard(samples: &[f32]) -> Option<usize> {
    samples.iter().position(|sample| sample.abs() > HEARD).map(|at| at / CHANNELS)
}

fn bus(id: BusId) -> Bus {
    Bus::new(id)
}

#[test]
fn a_track_on_a_bus_at_rest_is_heard_as_it_is_on_the_master() {
    let band = a_bar_of_two();
    let on_the_master = played_plain(&band.project);

    let through_the_bus = played(sequence(&band.project, &[bus(DRUMS)], &[(band.first, DRUMS)]), Vec::new());

    assert!(sounds(&on_the_master));
    assert_close(&through_the_bus, &on_the_master);
}

#[test]
fn a_bus_carries_each_track_sent_to_it_and_only_those() {
    let band = a_bar_of_two();
    let first = played_plain(&alone(&band, band.first));
    let second = played_plain(&alone(&band, band.second));

    let first_on_a_bus_at_half = Bus { volume: HALF_ON_THE_FADER, ..bus(DRUMS) };
    let heard = played(sequence(&band.project, &[first_on_a_bus_at_half, bus(KEYS)], &[(band.first, DRUMS), (band.second, KEYS)]), Vec::new());

    assert_close(&heard, &summed(&scaled(&first, A_QUARTER), &second));
}

#[test]
fn a_track_named_to_a_bus_that_is_not_there_is_heard_on_the_master() {
    let band = a_bar_of_two();
    let heard = played(sequence(&band.project, &[Bus { volume: 0.0, ..bus(KEYS) }], &[(band.first, DRUMS)]), Vec::new());

    assert_close(&heard, &played_plain(&band.project));
}

#[test]
fn a_bus_is_heard_through_its_effects_before_its_fader() {
    let band = a_bar_of_two();
    let first = played_plain(&alone(&band, band.first));
    let second = played_plain(&alone(&band, band.second));

    let at_half = Bus { volume: HALF_ON_THE_FADER, ..bus(DRUMS) };
    let heard = played(sequence(&band.project, &[at_half], &[(band.first, DRUMS)]), vec![(DRUMS, halved())]);

    assert_close(&heard, &summed(&scaled(&first, 0.5 * A_QUARTER), &second));
}

#[test]
fn a_buses_effect_switched_off_fades_out_and_leaves_the_bus_as_it_was() {
    let band = a_bar_of_two();
    let alone = alone(&band, band.first);
    let dry = played_plain(&alone);
    let (mut handle, mut processor) = engine_playing(sequence(&alone, &[bus(DRUMS)], &[(band.first, DRUMS)]), vec![(DRUMS, halved())]);
    let before = next(&mut processor, 10 * A_CALL);
    assert_close(&before, &scaled(&dry[..before.len()], 0.5));

    handle.switch_bus_effect(DRUMS, 0, false);
    let after = next(&mut processor, 30 * A_CALL);

    let settled = (before.len() + 2 * A_FADE * CHANNELS)..dry.len();
    assert_close(&after[2 * A_FADE * CHANNELS..], &dry[settled]);
}

#[test]
fn a_bus_panned_hard_left_is_heard_only_on_the_left() {
    let band = a_bar_of_two();
    let hard_left = Bus { pan: saw_core::Pan::of(-saw_core::HARD_SIDE).unwrap(), ..bus(DRUMS) };
    let heard = played(sequence(&alone(&band, band.first), &[hard_left], &[(band.first, DRUMS)]), Vec::new());

    assert!(sounds(&side(&heard, 0)));
    assert!(!sounds(&side(&heard, 1)));
}

#[test]
fn a_muted_bus_silences_its_tracks_and_leaves_the_rest_heard() {
    let band = a_bar_of_two();
    let second = played_plain(&alone(&band, band.second));

    let muted = Bus { muted: true, ..bus(DRUMS) };
    let heard = played(sequence(&band.project, &[muted], &[(band.first, DRUMS)]), Vec::new());

    assert_close(&heard, &second);
}

#[test]
fn soloing_a_bus_plays_its_tracks_and_silences_every_other() {
    let band = a_bar_of_two();
    let first = played_plain(&alone(&band, band.first));

    let soloed = Bus { soloed: true, ..bus(DRUMS) };
    let heard = played(sequence(&band.project, &[soloed, bus(KEYS)], &[(band.first, DRUMS), (band.second, KEYS)]), Vec::new());

    assert_close(&heard, &first);
}

#[test]
fn soloing_a_track_on_a_bus_keeps_the_bus_heard_and_the_bus_is_reported_kept_heard() {
    let mut band = a_bar_of_two();
    band.project.set_track_setting(band.first, TrackSetting::Soloed(true)).unwrap();
    let at_half = Bus { volume: HALF_ON_THE_FADER, ..bus(DRUMS) };
    let routed = sequence(&band.project, &[at_half, bus(KEYS)], &[(band.first, DRUMS), (band.second, KEYS)]);

    assert_eq!(routed.buses_kept_heard_by_a_solo(), vec![DRUMS]);
    assert_close(&played(routed, Vec::new()), &scaled(&played_plain(&alone(&band, band.first)), A_QUARTER));
}

#[test]
fn no_bus_is_reported_kept_heard_while_no_track_on_one_is_soloed() {
    let mut band = a_bar_of_two();
    band.project.set_track_setting(band.second, TrackSetting::Soloed(true)).unwrap();
    let routed = sequence(&band.project, &[Bus { soloed: true, ..bus(DRUMS) }], &[(band.first, DRUMS)]);

    assert_eq!(routed.buses_kept_heard_by_a_solo(), Vec::<BusId>::new());
}

#[test]
fn a_bus_sends_its_own_signal_to_the_reverb_and_a_track_on_it_sends_its_own_whatever_the_bus_fader() {
    let band = a_bar_of_two();
    let mut sending = alone(&band, band.first);
    sending.apply(Command::SetTrackSend { track: band.first, send: 100 }).unwrap();
    let quiet_bus = Bus { volume: 0.0, ..bus(DRUMS) };

    let only_the_reverb = played(sequence(&sending, &[quiet_bus], &[(band.first, DRUMS)]), Vec::new());
    assert!(sounds(&only_the_reverb), "the track's send is taken from the track");

    let bus_sending = Bus { reverb_send: saw_core::ReverbSend::of(100).unwrap(), ..bus(DRUMS) };
    let dry_track = alone(&band, band.first);
    let with_the_bus_send = played(sequence(&dry_track, &[bus_sending], &[(band.first, DRUMS)]), Vec::new());
    let without = played(sequence(&dry_track, &[bus(DRUMS)], &[(band.first, DRUMS)]), Vec::new());
    assert!(with_the_bus_send.iter().zip(&without).any(|(a, b)| (a - b).abs() > HEARD), "the bus's send reaches the reverb");
    assert!(!sounds(&played(sequence(&dry_track, &[Bus { muted: true, ..bus_sending }], &[(band.first, DRUMS)]), Vec::new())));
}

#[test]
fn a_buses_meter_reads_what_the_bus_is_heard_at() {
    let band = a_bar_of_two();
    let at_half = Bus { volume: HALF_ON_THE_FADER, ..bus(DRUMS) };
    let (handle, mut processor) = engine_playing(sequence(&band.project, &[at_half, bus(KEYS)], &[(band.first, DRUMS)]), Vec::new());
    next(&mut processor, 20 * A_CALL);
    let tracks = handle.take_levels();
    let buses = handle.take_bus_levels();

    let track_peak = tracks.iter().find(|level| level.track == band.first).unwrap().peak;
    let bus_peak = buses.iter().find(|level| level.bus == DRUMS).unwrap().peak;
    assert!((bus_peak - track_peak * A_QUARTER).abs() <= ROUNDING, "{bus_peak} against {track_peak}");
    assert!(buses.iter().all(|level| level.bus != KEYS), "an empty bus reads nothing");
}

#[test]
fn a_buses_meter_reads_it_after_its_effects() {
    let band = a_bar_of_two();
    let (handle, mut processor) = engine_playing(sequence(&alone(&band, band.first), &[bus(DRUMS)], &[(band.first, DRUMS)]), vec![(DRUMS, halved())]);
    next(&mut processor, 20 * A_CALL);

    let track_peak = handle.take_levels()[0].peak;
    let bus_peak = handle.take_bus_levels()[0].peak;
    assert!((bus_peak - track_peak * 0.5).abs() <= ROUNDING, "{bus_peak} against {track_peak}");
}

#[test]
fn a_track_on_a_latent_bus_plays_in_line_with_one_on_the_master() {
    let band = a_bar_of_two();
    let alone = alone(&band, band.first);
    let on_the_master = played_plain(&alone);

    let through_a_latent_bus = played(sequence(&alone, &[bus(DRUMS)], &[(band.first, DRUMS)]), vec![(DRUMS, latent())]);

    assert_eq!(first_heard(&through_a_latent_bus), first_heard(&on_the_master));
    assert_close(&through_a_latent_bus, &on_the_master);
}

#[test]
fn a_latent_track_on_a_latent_bus_plays_in_line_beside_a_track_on_the_master() {
    let band = a_bar_of_two();
    let as_written = played_plain(&band.project);
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    handle.put_effects_on(band.first, latent());
    handle.put_switched_effects_on_bus(DRUMS, latent(), &[]);
    handle.load(sequence(&band.project, &[bus(DRUMS)], &[(band.first, DRUMS)]));
    handle.play();
    let mut processor = processor;

    assert_close(&next(&mut processor, CALLS * A_CALL), &as_written);
}

#[test]
fn a_tracks_send_on_a_latent_bus_reaches_the_reverb_in_line_with_one_on_the_master() {
    let band = a_bar_of_two();
    let mut sending = alone(&band, band.first);
    sending.apply(Command::SetTrackSend { track: band.first, send: 100 }).unwrap();
    let only_the_reverb = [Bus { volume: 0.0, ..bus(DRUMS) }];

    let through_a_latent_bus = played(sequence(&sending, &only_the_reverb, &[(band.first, DRUMS)]), vec![(DRUMS, latent())]);
    let through_a_bus = played(sequence(&sending, &only_the_reverb, &[(band.first, DRUMS)]), Vec::new());

    assert!(sounds(&through_a_bus));
    assert_eq!(first_heard(&through_a_latent_bus), first_heard(&through_a_bus));
    assert_close(&through_a_latent_bus, &through_a_bus);
}

#[test]
fn a_track_moved_off_a_latent_bus_before_playing_plays_in_line_on_the_master() {
    let band = a_bar_of_two();
    let alone = alone(&band, band.first);
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    let mut processor = processor;
    handle.put_switched_effects_on_bus(DRUMS, latent(), &[]);
    handle.load(sequence(&alone, &[bus(DRUMS)], &[(band.first, DRUMS)]));
    handle.load(sequence(&alone, &[bus(DRUMS)], &[]));
    handle.play();

    assert_close(&next(&mut processor, CALLS * A_CALL), &played_plain(&alone));
}

#[test]
fn a_track_whose_effects_come_off_while_on_a_latent_bus_stays_in_line() {
    let band = a_bar_of_two();
    let alone = alone(&band, band.first);
    let (mut handle, mut processor) = engine_playing(sequence(&alone, &[bus(DRUMS)], &[(band.first, DRUMS)]), vec![(DRUMS, latent())]);
    handle.put_effects_on(band.first, halved());
    handle.put_effects_on(band.first, Vec::new());

    assert_close(&next(&mut processor, CALLS * A_CALL), &played_plain(&alone));
}

fn largest_step(samples: &[f32]) -> f32 {
    let left = side(samples, 0);
    left.windows(2).map(|two| (two[1] - two[0]).abs()).fold(0.0, f32::max)
}

fn a_steady_note() -> (Project, TrackId) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let clip = project.add_clip(Clip::midi(4 * BAR, vec![Note::new(A3, 0, 4 * BAR, SOFT)]));
    let track = project.add_track_playing("Track", Sound::Synth);
    project.place_clip(track, clip, 0);
    (project, track)
}

fn the_step_on_switching(from: Sequence, to: Sequence, bus_effects: Vec<(BusId, Vec<Box<dyn Effect>>)>) -> (f32, f32, Vec<f32>) {
    let (mut handle, mut processor) = engine_playing(from, bus_effects);
    let before = next(&mut processor, 20 * A_CALL);
    handle.load(to);
    let after = next(&mut processor, 20 * A_CALL);
    let mut across = before[before.len() - CHANNELS..].to_vec();
    across.extend_from_slice(&after);
    (largest_step(&before[before.len() / 2..]), largest_step(&across), after)
}

#[test]
fn switching_a_tracks_output_to_a_bus_while_it_sounds_crosses_over_without_a_click() {
    let (project, track) = a_steady_note();
    let routed = |outputs: &[(TrackId, BusId)]| sequence(&project, &[bus(DRUMS)], outputs);

    let (steady, across, after) = the_step_on_switching(routed(&[]), routed(&[(track, DRUMS)]), vec![(DRUMS, vec![Box::new(ScaledAndRaised { scaled_by: -1.0, then_raised_by: 0.0 })])]);

    assert!(across <= steady * 1.5, "{across} against a steady {steady}");
    assert!(sounds(&after[after.len() / 2..]), "it is heard through the bus after");
}

#[test]
fn switching_a_tracks_output_back_to_the_master_crosses_over_without_a_click() {
    let (project, track) = a_steady_note();
    let routed = |outputs: &[(TrackId, BusId)]| sequence(&project, &[bus(DRUMS)], outputs);
    let inverted: Vec<Box<dyn Effect>> = vec![Box::new(ScaledAndRaised { scaled_by: -1.0, then_raised_by: 0.0 })];

    let (steady, across, after) = the_step_on_switching(routed(&[(track, DRUMS)]), routed(&[]), vec![(DRUMS, inverted)]);

    assert!(across <= steady * 1.5, "{across} against a steady {steady}");
    assert!(sounds(&after[after.len() / 2..]));
}

#[test]
fn adding_a_bus_while_playing_changes_nothing_heard() {
    let (project, _) = a_steady_note();
    let (steady, across, _) = the_step_on_switching(sequence(&project, &[], &[]), sequence(&project, &[bus(DRUMS)], &[]), Vec::new());

    assert!(across <= steady * 1.5, "{across} against a steady {steady}");
}

#[test]
fn removing_a_bus_while_its_track_sounds_through_it_crosses_the_track_to_the_master_without_a_click() {
    let (project, track) = a_steady_note();
    let inverted: Vec<Box<dyn Effect>> = vec![Box::new(ScaledAndRaised { scaled_by: -1.0, then_raised_by: 0.0 })];

    let (steady, across, after) = the_step_on_switching(sequence(&project, &[bus(DRUMS)], &[(track, DRUMS)]), sequence(&project, &[], &[]), vec![(DRUMS, inverted)]);

    assert!(across <= steady * 1.5, "{across} against a steady {steady}");
    let (_, _, reloaded_on_the_master) = the_step_on_switching(sequence(&project, &[], &[]), sequence(&project, &[], &[]), Vec::new());
    let settled = 10 * A_CALL * CHANNELS;
    let most_apart = after[settled..].iter().zip(&reloaded_on_the_master[settled..]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(most_apart <= ROUNDED_ON_ANOTHER_PATH, "{most_apart}");
}

fn loudest(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |loudest, sample| loudest.max(sample.abs()))
}

#[test]
fn a_track_switched_onto_a_latent_bus_while_its_note_sounds_is_heard_once() {
    let (project, track) = a_steady_note();
    let latent_bus = |outputs: &[(TrackId, BusId)]| sequence(&project, &[bus(DRUMS)], outputs);
    let (_, _, switched) = the_step_on_switching(latent_bus(&[]), latent_bus(&[(track, DRUMS)]), vec![(DRUMS, latent())]);
    let (_, _, reloaded) = the_step_on_switching(sequence(&project, &[], &[]), sequence(&project, &[], &[]), Vec::new());

    let settled = 10 * A_CALL * CHANNELS;
    assert!(loudest(&switched[settled..]) < 1.1 * loudest(&reloaded[settled..]), "the held note plays only worked ahead");
    assert!(sounds(&switched[settled..]));
}

#[test]
fn a_track_switched_off_a_latent_bus_while_its_note_sounds_lets_it_go_without_a_click_and_is_heard_once() {
    let (project, track) = a_steady_note();
    let latent_bus = |outputs: &[(TrackId, BusId)]| sequence(&project, &[bus(DRUMS)], outputs);
    let (steady, across, switched) = the_step_on_switching(latent_bus(&[(track, DRUMS)]), latent_bus(&[]), vec![(DRUMS, latent())]);
    let (_, _, reloaded) = the_step_on_switching(sequence(&project, &[], &[]), sequence(&project, &[], &[]), Vec::new());

    let settled = 10 * A_CALL * CHANNELS;
    assert!(across <= steady * 1.5, "{across} against a steady {steady}");
    assert!(loudest(&switched[settled..]) < 1.1 * loudest(&reloaded[settled..]));
    assert!(sounds(&switched[settled..]));
}

fn with_a_bus_in_the_project(band: &mut Band, setting: StripSetting) -> saw_core::BusId {
    band.project.apply(Command::AddBus { name: "Drums".into() }).unwrap();
    let made = band.project.buses()[0].id;
    band.project.apply(Command::RouteTrack { track: band.first, output: Output::Bus(made) }).unwrap();
    band.project.set_bus_setting(made, setting).unwrap();
    made
}

#[test]
fn a_track_routed_to_a_bus_in_the_project_is_heard_through_that_bus() {
    let mut band = a_bar_of_two();
    let made = with_a_bus_in_the_project(&mut band, StripSetting::Volume(HALF_ON_THE_FADER));
    let by_hand = sequence(&band.project, &[Bus { volume: HALF_ON_THE_FADER, ..bus(BusId(made.0)) }], &[(band.first, BusId(made.0))]);

    let from_the_project = Sequence::from_project(&band.project, SAMPLE_RATE);

    assert_eq!(from_the_project, by_hand);
    assert_close(&played(from_the_project, Vec::new()), &summed(&scaled(&played_plain(&alone(&band, band.first)), A_QUARTER), &played_plain(&alone(&band, band.second))));
}

#[test]
fn a_bus_muted_in_the_project_silences_its_tracks() {
    let mut band = a_bar_of_two();
    with_a_bus_in_the_project(&mut band, StripSetting::Muted(true));

    assert_close(&played_plain(&band.project), &played_plain(&alone(&band, band.second)));
}

#[test]
fn a_stem_is_the_track_alone_whatever_bus_it_goes_to() {
    let mut band = a_bar_of_two();
    with_a_bus_in_the_project(&mut band, StripSetting::Muted(true));

    assert!(sounds(&played_plain(&alone(&band, band.first))));
}

fn a_note_dying_away_on_a_latent_bus_then(change: impl FnOnce(&mut EngineHandle, &Project)) -> Vec<f32> {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let clip = project.add_clip(Clip::midi(BAR, vec![Note::new(A3, 0, BAR / 4, SOFT)]));
    let track = project.add_track_playing("Track", Sound::Synth);
    project.place_clip(track, clip, 0);
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.put_effects_on(track, halved());
    handle.put_switched_effects_on_bus(DRUMS, latent(), &[]);
    handle.load(sequence(&project, &[bus(DRUMS)], &[(track, DRUMS)]));
    handle.play();
    next(&mut processor, JUST_AFTER_THE_NOTE_ENDS);
    change(&mut handle, &project);
    next(&mut processor, A_TAIL)
}

const JUST_AFTER_THE_NOTE_ENDS: usize = 35 * A_CALL;
const A_TAIL: usize = 6 * LATENCY;

#[test]
fn a_track_moved_off_a_latent_bus_as_its_note_dies_away_lets_it_die_away() {
    let tail = a_note_dying_away_on_a_latent_bus_then(|handle, project| handle.load(sequence(project, &[bus(DRUMS)], &[])));

    assert!(sounds(&tail[2 * LATENCY * CHANNELS..]), "the note is cut");
}

#[test]
fn a_latent_bus_given_a_new_latency_as_its_tracks_note_dies_away_lets_it_die_away() {
    let tail = a_note_dying_away_on_a_latent_bus_then(|handle, _| handle.put_switched_effects_on_bus(DRUMS, vec![Box::new(HeardLater::by(2 * LATENCY))], &[]));

    assert!(sounds(&tail[2 * LATENCY * CHANNELS..]), "the note is cut");
}

#[test]
fn a_load_while_playing_that_leads_a_track_anew_and_has_fewer_notes_keeps_playing() {
    let mut many = Project::new(120.0, TimeSignature::new(4, 4));
    let notes = (0..8u64).map(|n| Note::new(A3, n * BAR / 8, BAR / 16, SOFT)).collect();
    let clip = many.add_clip(Clip::midi(BAR, notes));
    let track = many.add_track_playing("Track", Sound::Synth);
    many.place_clip(track, clip, 0);
    let mut few = Project::new(120.0, TimeSignature::new(4, 4));
    let clip = few.add_clip(Clip::midi(BAR, vec![Note::new(A3, 0, BAR / 16, SOFT)]));
    let same = few.add_track_playing("Track", Sound::Synth);
    few.place_clip(same, clip, 0);
    assert_eq!(same, track);
    let few_seq = Sequence::from_project(&few, SAMPLE_RATE);
    let (mut handle, mut processor) = engine_playing(sequence(&many, &[bus(DRUMS)], &[]), vec![(DRUMS, latent())]);
    next(&mut processor, 60 * A_CALL);
    handle.load(few_seq.through_buses(&[bus(DRUMS)], &[(track, DRUMS)]));
    next(&mut processor, 10 * A_CALL);
    handle.seek(0);

    assert!(sounds(&next(&mut processor, 60 * A_CALL)), "the track went silent");
}

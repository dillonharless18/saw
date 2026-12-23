use saw_core::{BusId, Clip, Command, Note, Output, Project, Sound, StripKey, TimeSignature, TrackId};
use saw_engine::{AudioProcessor, Effect, EngineHandle, HeardLater, PlayingThrough, Render, ScaledAndRaised, Sequence, Stereo, create_engine, render_stem_playing_through_into, render_to_the_end_through};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const A_CALL: usize = 700;
const CALLS: usize = 14;
const TEMPO: f64 = 300.0;
const BAR: u64 = 3_840;
const NOTE_STARTS: u64 = BAR / 8;
const NOTE_LASTS: u64 = BAR / 16;
const CLIP_LASTS: u64 = BAR / 4;
const SOFT: u8 = 60;
const LOWEST_PITCH: u8 = 45;
const HEARD: f32 = 1e-6;
const ROUNDED_ON_ANOTHER_PATH: f32 = 2e-5;
const BUS_LIMIT: usize = saw_core::MAX_BUSES;
const MOST_BUS_LATENCY: u64 = 60;
const MOST_TRACK_LATENCY: u64 = 400;
const SEED: u64 = 0x0397_5EED;
const ALL: u8 = 100;
const HALVED: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 };
const QUIET_ENOUGH_NEVER_TO_CLIP: u8 = 5;
const ROUTINGS: usize = 400;

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    fn index_below(&mut self, bound: usize) -> usize {
        usize::try_from(self.below(bound as u64)).unwrap()
    }

    fn one_in(&mut self, odds: u64) -> bool {
        self.below(odds) == 0
    }

    fn amount(&mut self) -> u8 {
        u8::try_from(10 + self.below(91)).unwrap()
    }

    fn latency(&mut self, most: u64, quarters_latent: u64) -> usize {
        if self.below(4) < quarters_latent { usize::try_from(1 + self.below(most)).unwrap() } else { 0 }
    }

    fn shuffled(&mut self, len: usize) -> Vec<usize> {
        let mut each: Vec<usize> = (0..len).collect();
        for last in (1..len).rev() {
            each.swap(last, self.index_below(last + 1));
        }
        each
    }
}

#[derive(Debug, Clone, Default)]
struct Strip {
    latency: usize,
    sends: Vec<(usize, u8)>,
}

#[derive(Debug, Clone)]
struct TrackRouting {
    strip: Strip,
    on: Option<usize>,
}

#[derive(Debug, Clone)]
struct Routing {
    tracks: Vec<TrackRouting>,
    buses: Vec<Strip>,
}

fn sends_from(random: &mut Random, to_any_of: &[usize], most: usize) -> Vec<(usize, u8)> {
    let mut sends: Vec<(usize, u8)> = Vec::new();
    for _ in 0..random.index_below(most + 1) {
        if to_any_of.is_empty() {
            break;
        }
        let to = to_any_of[random.index_below(to_any_of.len())];
        if !sends.iter().any(|(already, _)| *already == to) {
            sends.push((to, random.amount()));
        }
    }
    at_most_all_in_all(sends)
}

fn at_most_all_in_all(sends: Vec<(usize, u8)>) -> Vec<(usize, u8)> {
    let all_in_all: u32 = sends.iter().map(|(_, amount)| u32::from(*amount)).sum();
    let share = |amount: u8| u8::try_from((u32::from(amount) * u32::from(ALL) / all_in_all.max(u32::from(ALL))).max(1)).unwrap();
    sends.into_iter().map(|(to, amount)| (to, share(amount))).collect()
}

fn how_many_buses(random: &mut Random) -> usize {
    match random.below(16) {
        0 => BUS_LIMIT,
        1..=3 => 1 + random.index_below(BUS_LIMIT),
        _ => 1 + random.index_below(8),
    }
}

fn generated(random: &mut Random) -> Routing {
    let count = how_many_buses(random);
    let order = random.shuffled(count);
    let later_than = |place: usize| order[place + 1..].to_vec();
    let mut buses: Vec<Strip> = (0..count).map(|_| Strip::default()).collect();
    let chained = random.one_in(3);
    let quarters_latent = if count == BUS_LIMIT { 2 + random.below(3) } else { random.below(5) };
    for place in 0..count {
        let from = order[place];
        let mut sends = sends_from(random, &later_than(place), 3);
        if chained && place + 1 < count && !sends.iter().any(|(to, _)| *to == order[place + 1]) {
            sends.push((order[place + 1], random.amount()));
        }
        buses[from] = Strip { latency: random.latency(MOST_BUS_LATENCY, quarters_latent), sends: at_most_all_in_all(sends) };
    }
    let every_bus: Vec<usize> = (0..count).collect();
    let quarters_of_tracks_latent = random.below(5);
    let tracks = (0..1 + random.index_below(4))
        .map(|_| {
            let on = (!random.one_in(3)).then(|| random.index_below(count));
            let strip = Strip { latency: random.latency(MOST_TRACK_LATENCY, quarters_of_tracks_latent), sends: sends_from(random, &every_bus, 3) };
            TrackRouting { strip, on }
        })
        .collect();
    Routing { tracks, buses }
}

struct Made {
    project: Project,
    tracks: Vec<TrackId>,
    buses: Vec<BusId>,
}

fn track_playing(project: &mut Project, pitch: u8) -> TrackId {
    let clip = project.add_clip(Clip::midi(CLIP_LASTS, vec![Note::new(pitch, NOTE_STARTS, NOTE_LASTS, SOFT)]));
    let track = project.add_track_playing("Track", Sound::Synth);
    project.place_clip(track, clip, 0);
    track
}

fn made(routing: &Routing) -> Made {
    let mut project = Project::new(TEMPO, TimeSignature::new(4, 4));
    project.apply(Command::SetMasterVolume { percent: QUIET_ENOUGH_NEVER_TO_CLIP }).unwrap();
    project.apply(Command::SetLength { bars: 1 }).unwrap();
    let pitches = (LOWEST_PITCH..).step_by(5);
    let tracks: Vec<TrackId> = routing.tracks.iter().zip(pitches).map(|(_, pitch)| track_playing(&mut project, pitch)).collect();
    let buses: Vec<BusId> = (0..routing.buses.len())
        .map(|place| {
            project.apply(Command::AddBus { name: format!("Bus {place}") }).unwrap();
            project.buses().last().unwrap().id
        })
        .collect();
    let mut send = |strip: StripKey, sends: &[(usize, u8)]| {
        for &(to, amount) in sends {
            project.apply(Command::AddSend { strip, place: 0, bus: buses[to], amount }).unwrap();
        }
    };
    for (routed, &track) in routing.tracks.iter().zip(&tracks) {
        send(StripKey::Track(track), &routed.strip.sends);
    }
    for (bus, &id) in routing.buses.iter().zip(&buses) {
        send(StripKey::Bus(id), &bus.sends);
    }
    for (routed, &track) in routing.tracks.iter().zip(&tracks) {
        if let Some(on) = routed.on {
            project.apply(Command::RouteTrack { track, output: Output::Bus(buses[on]) }).unwrap();
        }
    }
    Made { project, tracks, buses }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Latency {
    AsGenerated,
    None,
}

impl Latency {
    fn of(self, strip: &Strip) -> Vec<Box<dyn Effect>> {
        let frames = match self {
            Latency::AsGenerated => strip.latency,
            Latency::None => 0,
        };
        vec![Box::new(HeardLater::by(frames)), Box::new(HALVED)]
    }
}

fn through(routing: &Routing, made: &Made, latency: Latency) -> PlayingThrough {
    let effects = routing.tracks.iter().zip(&made.tracks).filter(|(routed, _)| routed.strip.latency > 0).map(|(routed, &track)| (track, latency.of(&routed.strip))).collect();
    let bus_effects = routing.buses.iter().zip(&made.buses).filter(|(bus, _)| bus.latency > 0).map(|(bus, id)| (saw_engine::BusId(id.0), latency.of(bus))).collect();
    PlayingThrough { effects, bus_effects, ..PlayingThrough::default() }
}

fn engine_playing(project: &Project, through: PlayingThrough) -> (EngineHandle, AudioProcessor) {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    for (track, effects) in through.effects {
        handle.put_effects_on(track, effects);
    }
    for (bus, effects) in through.bus_effects {
        handle.put_switched_effects_on_bus(bus, effects, &[]);
    }
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    handle.play();
    (handle, processor)
}

fn next(processor: &mut AudioProcessor, calls: usize) -> Vec<f32> {
    let mut heard = vec![f32::NAN; calls * A_CALL * CHANNELS];
    for call in heard.chunks_mut(A_CALL * CHANNELS) {
        processor.process(call, CHANNELS);
    }
    heard
}

fn played(project: &Project, through: PlayingThrough) -> Vec<f32> {
    next(&mut engine_playing(project, through).1, CALLS)
}

fn sides(frames: &[Stereo]) -> Vec<f32> {
    frames.iter().flat_map(|frame| [frame.left, frame.right]).collect()
}

fn mixed_down(made: &Made, through: PlayingThrough) -> Vec<f32> {
    sides(&render_to_the_end_through(&made.project, &[], through).frames)
}

fn stem(made: &Made, track: TrackId, through: PlayingThrough) -> Vec<f32> {
    let mut frames = Vec::new();
    render_stem_playing_through_into(&made.project, track, &[], through, |block: &[Stereo]| -> Result<(), ()> {
        frames.extend_from_slice(block);
        Ok(())
    })
    .unwrap();
    sides(&Render { sample_rate: SAMPLE_RATE, frames }.frames)
}

fn loudest(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |most: f32, sample| most.max(sample.abs()))
}

fn first_out_of_line(heard: &[f32], in_line: &[f32]) -> Option<(usize, f32, f32)> {
    let allowed = ROUNDED_ON_ANOTHER_PATH * loudest(in_line);
    let longer = heard.len().max(in_line.len());
    (0..longer).map(|at| (at, heard.get(at).copied().unwrap_or(0.0), in_line.get(at).copied().unwrap_or(0.0))).find(|(_, heard, in_line)| (heard - in_line).abs() > allowed)
}

fn out_of_line(what: &str, heard: &[f32], in_line: &[f32]) -> Option<String> {
    if loudest(in_line) <= HEARD || loudest(in_line) >= 1.0 {
        return Some(format!("{what}: loudest {} in line, too quiet to tell or clipped", loudest(in_line)));
    }
    first_out_of_line(heard, in_line).map(|(at, heard, in_line)| format!("{what}: frame {} heard {heard} where {in_line} is in line", at / CHANNELS))
}

fn out_of_line_in_playback(routing: &Routing, made: &Made) -> Option<String> {
    let latent = played(&made.project, through(routing, made, Latency::AsGenerated));
    let in_line = played(&made.project, through(routing, made, Latency::None));
    out_of_line("playback", &latent, &in_line)
}

fn out_of_line_in_the_files(routing: &Routing, made: &Made, stem_of: TrackId) -> Option<String> {
    let mix = || out_of_line("mixdown", &mixed_down(made, through(routing, made, Latency::AsGenerated)), &mixed_down(made, through(routing, made, Latency::None)));
    let its_stem = || out_of_line(&format!("stem of track {}", stem_of.0), &stem(made, stem_of, through(routing, made, Latency::AsGenerated)), &stem(made, stem_of, through(routing, made, Latency::None)));
    mix().or_else(its_stem)
}

fn routing_from(seed: u64) -> Routing {
    generated(&mut Random(seed))
}

fn depth_of(routing: &Routing) -> usize {
    let count = routing.buses.len();
    let mut depth = vec![1; count];
    for _ in 0..count {
        for from in 0..count {
            for &(to, _) in &routing.buses[from].sends {
                depth[from] = depth[from].max(depth[to] + 1);
            }
        }
    }
    depth.into_iter().max().unwrap_or(0)
}

const FILES_EVERY: usize = 8;
const SHARDS: usize = 8;

fn routings_of_the_shard(shard: usize) {
    let mut seeds = Random(SEED);
    for routed in 0..ROUTINGS {
        let seed = seeds.next();
        if routed % SHARDS != shard {
            continue;
        }
        let routing = routing_from(seed);
        let made = made(&routing);
        let stem_of = made.tracks[routed / SHARDS % made.tracks.len()];
        let in_the_files = || (routed / SHARDS % FILES_EVERY == 0).then(|| out_of_line_in_the_files(&routing, &made, stem_of)).flatten();
        let found = out_of_line_in_playback(&routing, &made).or_else(in_the_files);
        if let Some(found) = found {
            panic!("routing {routed} (seed {seed:#x}, {} buses, {} deep) is out of line: {found}\n{routing:#?}", routing.buses.len(), depth_of(&routing));
        }
    }
}

#[test]
fn the_generated_routings_reach_every_depth_up_to_the_bus_limit_and_every_share_of_latent_strips() {
    let mut seeds = Random(SEED);
    let routings: Vec<Routing> = (0..ROUTINGS).map(|_| routing_from(seeds.next())).collect();
    let deepest = routings.iter().map(depth_of).max().unwrap();
    let at_the_limit = routings.iter().filter(|routing| routing.buses.len() == BUS_LIMIT).count();
    let every_bus_latent = routings.iter().filter(|routing| routing.buses.len() > 1 && routing.buses.iter().all(|bus| bus.latency > 0)).count();
    let a_plain_track_on_one_of_every_bus_latent_at_the_limit = |routing: &&Routing| routing.tracks.iter().any(|track| track.strip.latency == 0 && track.on.is_some());
    let every_bus_latent_at_the_limit =
        routings.iter().filter(|routing| routing.buses.len() == BUS_LIMIT && routing.buses.iter().all(|bus| bus.latency > 0)).filter(a_plain_track_on_one_of_every_bus_latent_at_the_limit).count();
    let none_latent = routings.iter().filter(|routing| routing.buses.iter().all(|bus| bus.latency == 0) && routing.tracks.iter().all(|track| track.strip.latency == 0)).count();
    let routes_meeting = routings.iter().filter(|routing| meeting_somewhere(routing)).count();
    let found = [deepest == BUS_LIMIT, at_the_limit > 0, every_bus_latent > 0, every_bus_latent_at_the_limit > 0, none_latent > 0, routes_meeting > 0];
    assert!(found.iter().all(|found| *found), "deepest {deepest}, at the limit {at_the_limit}, every bus latent {every_bus_latent} ({every_bus_latent_at_the_limit} at the limit), none latent {none_latent}, routes meeting {routes_meeting}");
}

fn meeting_somewhere(routing: &Routing) -> bool {
    let mut fed = vec![0; routing.buses.len()];
    routing.buses.iter().flat_map(|bus| &bus.sends).chain(routing.tracks.iter().flat_map(|track| &track.strip.sends)).for_each(|(to, _)| fed[*to] += 1);
    routing.tracks.iter().filter_map(|track| track.on).for_each(|on| fed[on] += 1);
    fed.into_iter().any(|feeds| feeds > 1)
}

#[test]
fn every_route_of_the_first_eighth_of_hundreds_of_generated_loop_free_routings_is_in_line_in_playback_the_mixdown_and_the_stems() {
    routings_of_the_shard(0);
}

#[test]
fn every_route_of_the_second_eighth_of_the_generated_routings_is_in_line() {
    routings_of_the_shard(1);
}

#[test]
fn every_route_of_the_third_eighth_of_the_generated_routings_is_in_line() {
    routings_of_the_shard(2);
}

#[test]
fn every_route_of_the_fourth_eighth_of_the_generated_routings_is_in_line() {
    routings_of_the_shard(3);
}

#[test]
fn every_route_of_the_fifth_eighth_of_the_generated_routings_is_in_line() {
    routings_of_the_shard(4);
}

#[test]
fn every_route_of_the_sixth_eighth_of_the_generated_routings_is_in_line() {
    routings_of_the_shard(5);
}

#[test]
fn every_route_of_the_seventh_eighth_of_the_generated_routings_is_in_line() {
    routings_of_the_shard(6);
}

#[test]
fn every_route_of_the_last_eighth_of_the_generated_routings_is_in_line() {
    routings_of_the_shard(7);
}

fn the_longest_chain() -> Routing {
    let buses = (0..BUS_LIMIT).map(|place| Strip { latency: MOST_BUS_LATENCY as usize, sends: if place + 1 < BUS_LIMIT { vec![(place + 1, ALL)] } else { Vec::new() } }).collect();
    Routing { tracks: vec![TrackRouting { strip: Strip { latency: 0, sends: Vec::new() }, on: Some(0) }], buses }
}

#[test]
fn a_chain_as_long_as_the_bus_limit_with_every_bus_latent_is_heard_through_every_bus_in_line() {
    let routing = the_longest_chain();
    let made = made(&routing);
    assert_eq!(depth_of(&routing), BUS_LIMIT);

    assert_eq!(out_of_line_in_playback(&routing, &made), None);
    assert_eq!(out_of_line_in_the_files(&routing, &made, made.tracks[0]), None);
}



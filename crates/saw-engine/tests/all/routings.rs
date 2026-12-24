use saw_core::{BusId, Clip, Command, Note, Output, Project, Sound, StripKey, TimeSignature, TrackId, TrackSetting};
use saw_engine::{AudioProcessor, Effect, EngineHandle, HeardLater, PlayingThrough, Render, ScaledAndRaised, Sequence, Stereo, create_engine, render_stem_playing_through_into, render_to_the_end_through};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const A_CALL: usize = 700;
const CALLS: usize = 14;
const TEMPO: f64 = 300.0;
const BAR: u64 = 3_840;
const NOTE_STARTS: u64 = BAR / 8;
const NOTE_LASTS: u64 = BAR / 16;
const SECOND_NOTE_STARTS: u64 = BAR * 3 / 4;
const SOFT: u8 = 60;
const LOWEST_PITCH: u8 = 45;
const HEARD: f32 = 1e-6;
const ROUNDED_ON_ANOTHER_PATH: f32 = 2e-5;
const BUS_LIMIT: usize = saw_core::MAX_BUSES;
const MOST_BUS_LATENCY: u64 = 60;
const MOST_TRACK_LATENCY: u64 = 400;
const SEED: u64 = 0x0397_5EED;
const ALL: u8 = 100;
const LOUDER: ScaledAndRaised = ScaledAndRaised { scaled_by: 1.25, then_raised_by: 0.0 };
const QUIETER: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.8, then_raised_by: 0.0 };
const HALVED: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 };
const QUIET_ENOUGH_NEVER_TO_CLIP: u8 = 5;
const ROUTINGS: usize = 400;
const TRACKS_PLAYING_TOGETHER: usize = 4;
const IN_TURN_FROM: u64 = NOTE_STARTS;
const IN_TURN_APART: u64 = 40;
const IN_TURN_LASTS: u64 = 24;
const PITCHES_IN_TURN: usize = 48;
const RINGS_ON_FOR: usize = 6_000;
const MORE_TRACKS_THAN_STRIPS_ONCE_HAD: usize = 65;
const MOST_TRACKS_TRIED: usize = 200;
const ROUTINGS_OF_MANY_TRACKS: usize = 24;
const MORE_CHAINS_THAN_THE_QUEUE_HOLDS: usize = 257;
const TRACKS_PAST_THE_QUEUE: usize = 300;
const MOST_TRACKS_PAST_THE_QUEUE: usize = 450;
const ROUTINGS_PAST_THE_QUEUE: usize = 4;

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
    let chained = random.one_in(3);
    generated_with(random, count, chained)
}

fn generated_with(random: &mut Random, count: usize, chained: bool) -> Routing {
    let buses = generated_buses(random, count, chained);
    Routing { tracks: generated_tracks(random, count, |random| 1 + random.index_below(TRACKS_PLAYING_TOGETHER)), buses }
}

fn generated_with_many_tracks(random: &mut Random, fewest: usize, most: usize) -> Routing {
    let count = 1 + random.index_below(8);
    let chained = random.one_in(3);
    let mut buses = generated_buses(random, count, chained);
    if buses.iter().all(|bus| bus.latency == 0) {
        buses[random.index_below(count)].latency = random.latency(MOST_BUS_LATENCY, 4);
    }
    let how_many = |random: &mut Random| fewest + random.index_below(most - fewest + 1);
    Routing { tracks: generated_tracks(random, count, how_many), buses }
}

fn generated_buses(random: &mut Random, count: usize, chained: bool) -> Vec<Strip> {
    let order = random.shuffled(count);
    let later_than = |place: usize| order[place + 1..].to_vec();
    let mut buses: Vec<Strip> = (0..count).map(|_| Strip::default()).collect();
    let quarters_latent = if count == BUS_LIMIT { 2 + random.below(3) } else { random.below(5) };
    for place in 0..count {
        let from = order[place];
        let mut sends = sends_from(random, &later_than(place), 3);
        if chained && place + 1 < count && !sends.iter().any(|(to, _)| *to == order[place + 1]) {
            sends.push((order[place + 1], random.amount()));
        }
        buses[from] = Strip { latency: random.latency(MOST_BUS_LATENCY, quarters_latent), sends: at_most_all_in_all(sends) };
    }
    buses
}

fn generated_tracks(random: &mut Random, count: usize, how_many: impl FnOnce(&mut Random) -> usize) -> Vec<TrackRouting> {
    let every_bus: Vec<usize> = (0..count).collect();
    let quarters_of_tracks_latent = random.below(5);
    (0..how_many(random))
        .map(|_| {
            let on = (!random.one_in(3)).then(|| random.index_below(count));
            let strip = Strip { latency: random.latency(MOST_TRACK_LATENCY, quarters_of_tracks_latent), sends: sends_from(random, &every_bus, 3) };
            TrackRouting { strip, on }
        })
        .collect()
}

struct Made {
    project: Project,
    tracks: Vec<TrackId>,
    buses: Vec<BusId>,
}

fn plays_in_turn(tracks: usize) -> bool {
    tracks > TRACKS_PLAYING_TOGETHER
}

fn notes_of(place: usize, tracks: usize) -> Vec<Note> {
    if plays_in_turn(tracks) {
        let pitch = LOWEST_PITCH + u8::try_from(place * 7 % PITCHES_IN_TURN).unwrap();
        return vec![Note::new(pitch, IN_TURN_FROM + IN_TURN_APART * place as u64, IN_TURN_LASTS, SOFT)];
    }
    let pitch = LOWEST_PITCH + u8::try_from(5 * place).unwrap();
    vec![Note::new(pitch, NOTE_STARTS, NOTE_LASTS, SOFT), Note::new(pitch, SECOND_NOTE_STARTS, NOTE_LASTS, SOFT)]
}

fn bars_for(tracks: usize) -> u32 {
    if plays_in_turn(tracks) { u32::try_from((IN_TURN_FROM + IN_TURN_APART * tracks as u64 + IN_TURN_LASTS).div_ceil(BAR)).unwrap() } else { 1 }
}

fn calls_for(tracks: usize) -> usize {
    if plays_in_turn(tracks) { (bars_for(tracks) as usize * BAR as usize * FRAMES_A_TICK + RINGS_ON_FOR).div_ceil(A_CALL) } else { CALLS }
}

fn track_playing(project: &mut Project, notes: Vec<Note>, bars: u32) -> TrackId {
    let clip = project.add_clip(Clip::midi(BAR * u64::from(bars), notes));
    let track = project.add_track_playing("Track", Sound::Synth);
    project.place_clip(track, clip, 0);
    track
}

fn made(routing: &Routing) -> Made {
    let mut project = Project::new(TEMPO, TimeSignature::new(4, 4));
    project.apply(Command::SetMasterVolume { percent: QUIET_ENOUGH_NEVER_TO_CLIP }).unwrap();
    let (count, bars) = (routing.tracks.len(), bars_for(routing.tracks.len()));
    project.apply(Command::SetLength { bars }).unwrap();
    let tracks: Vec<TrackId> = (0..count).map(|place| track_playing(&mut project, notes_of(place, count), bars)).collect();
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
    fn of(self, strip: &Strip, place: usize) -> Vec<Box<dyn Effect>> {
        let frames = match self {
            Latency::AsGenerated => strip.latency,
            Latency::None => 0,
        };
        let marked = if place.is_multiple_of(2) { LOUDER } else { QUIETER };
        vec![Box::new(HeardLater::by(frames)), Box::new(marked)]
    }
}

fn through(routing: &Routing, made: &Made, latency: Latency) -> PlayingThrough {
    let effects = routing.tracks.iter().zip(&made.tracks).enumerate().filter(|(_, (routed, _))| routed.strip.latency > 0).map(|(place, (routed, &track))| (track, latency.of(&routed.strip, place))).collect();
    let bus_effects = routing.buses.iter().zip(&made.buses).enumerate().filter(|(_, (bus, _))| bus.latency > 0).map(|(place, (bus, id))| (saw_engine::BusId(id.0), latency.of(bus, place))).collect();
    PlayingThrough { effects, bus_effects, ..PlayingThrough::default() }
}

fn engine_playing(project: &Project, through: PlayingThrough) -> (EngineHandle, AudioProcessor) {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    opened(&mut handle, project, through);
    all_taken_in(&mut handle, &mut processor);
    handle.play();
    (handle, processor)
}

fn opened(handle: &mut EngineHandle, project: &Project, through: PlayingThrough) {
    for (track, effects) in through.effects {
        handle.put_effects_on(track, effects);
    }
    for (bus, effects) in through.bus_effects {
        handle.put_switched_effects_on_bus(bus, effects, &[]);
    }
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
}

fn all_taken_in(handle: &mut EngineHandle, processor: &mut AudioProcessor) {
    loop {
        handle.hand_over_what_waits();
        taken_in(processor);
        if handle.has_handed_everything_over() {
            return;
        }
    }
}

fn taken_in(processor: &mut AudioProcessor) {
    processor.process(&mut [0.0; CHANNELS], CHANNELS);
}

fn next(handle: &mut EngineHandle, processor: &mut AudioProcessor, calls: usize) -> Vec<f32> {
    let mut heard = vec![f32::NAN; calls * A_CALL * CHANNELS];
    for call in heard.chunks_mut(A_CALL * CHANNELS) {
        handle.hand_over_what_waits();
        processor.process(call, CHANNELS);
    }
    heard
}

fn played(project: &Project, through: PlayingThrough, calls: usize) -> Vec<f32> {
    let (mut handle, mut processor) = engine_playing(project, through);
    next(&mut handle, &mut processor, calls)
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
    let calls = calls_for(routing.tracks.len());
    let latent = played(&made.project, through(routing, made, Latency::AsGenerated), calls);
    let in_line = played(&made.project, through(routing, made, Latency::None), calls);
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

fn the_routings() -> impl Iterator<Item = (u64, Routing)> {
    let mut seeds = Random(SEED);
    let generated = (0..ROUTINGS).map(move |_| {
        let seed = seeds.next();
        (seed, routing_from(seed))
    });
    let a_chain_of_every_depth = (1..=BUS_LIMIT).map(|depth| {
        let seed = SEED ^ depth as u64;
        (seed, generated_with(&mut Random(seed), depth, true))
    });
    let many_tracks = (0..ROUTINGS_OF_MANY_TRACKS).map(|routed| {
        let seed = SEED.rotate_left(17) ^ routed as u64;
        (seed, generated_with_many_tracks(&mut Random(seed), MORE_TRACKS_THAN_STRIPS_ONCE_HAD, MOST_TRACKS_TRIED))
    });
    let past_the_queue = (0..ROUTINGS_PAST_THE_QUEUE).map(|routed| {
        let seed = SEED.rotate_left(29) ^ routed as u64;
        (seed, generated_with_many_tracks(&mut Random(seed), TRACKS_PAST_THE_QUEUE, MOST_TRACKS_PAST_THE_QUEUE))
    });
    generated.chain(a_chain_of_every_depth).chain(many_tracks).chain(past_the_queue)
}

fn reaches_a_latent_bus(routing: &Routing, track: &TrackRouting) -> bool {
    let mut reached: Vec<usize> = track.on.into_iter().chain(track.strip.sends.iter().map(|(to, _)| *to)).collect();
    let mut next = 0;
    while let Some(&bus) = reached.get(next) {
        reached.extend(routing.buses[bus].sends.iter().map(|(to, _)| *to).filter(|to| !reached.contains(to)).collect::<Vec<_>>());
        next += 1;
    }
    reached.iter().any(|bus| routing.buses[*bus].latency > 0)
}

fn tracks_needing_a_chain(routing: &Routing) -> usize {
    routing.tracks.iter().filter(|track| track.strip.latency > 0 || reaches_a_latent_bus(routing, track)).count()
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
    for (routed, (seed, routing)) in the_routings().enumerate().filter(|(routed, _)| routed % SHARDS == shard) {
        let made = made(&routing);
        let stem_of = made.tracks[routed / SHARDS % made.tracks.len()];
        let in_the_files = || ((routed / SHARDS).is_multiple_of(FILES_EVERY)).then(|| out_of_line_in_the_files(&routing, &made, stem_of)).flatten();
        let found = out_of_line_in_playback(&routing, &made).or_else(in_the_files);
        if let Some(found) = found {
            panic!("routing {routed} (seed {seed:#x}, {} buses, {} deep) is out of line: {found}\n{routing:#?}", routing.buses.len(), depth_of(&routing));
        }
    }
}

#[test]
fn the_routings_tried_reach_every_depth_up_to_the_bus_limit_and_every_share_of_latent_strips() {
    let routings: Vec<Routing> = the_routings().map(|(_, routing)| routing).collect();
    let every_depth = (1..=BUS_LIMIT).all(|depth| routings.iter().any(|routing| depth_of(routing) == depth));
    let deepest = routings.iter().map(depth_of).max().unwrap();
    let at_the_limit = routings.iter().filter(|routing| routing.buses.len() == BUS_LIMIT).count();
    let every_bus_latent = routings.iter().filter(|routing| routing.buses.len() > 1 && routing.buses.iter().all(|bus| bus.latency > 0)).count();
    let a_plain_track_on_one_of_every_bus_latent_at_the_limit = |routing: &&Routing| routing.tracks.iter().any(|track| track.strip.latency == 0 && track.on.is_some());
    let every_bus_latent_at_the_limit =
        routings.iter().filter(|routing| routing.buses.len() == BUS_LIMIT && routing.buses.iter().all(|bus| bus.latency > 0)).filter(a_plain_track_on_one_of_every_bus_latent_at_the_limit).count();
    let none_latent = routings.iter().filter(|routing| routing.buses.iter().all(|bus| bus.latency == 0) && routing.tracks.iter().all(|track| track.strip.latency == 0)).count();
    let routes_meeting = routings.iter().filter(|routing| meeting_somewhere(routing)).count();
    let most_needing_a_chain = routings.iter().map(tracks_needing_a_chain).max().unwrap();
    let past_the_old_strips = routings.iter().filter(|routing| tracks_needing_a_chain(routing) >= MORE_TRACKS_THAN_STRIPS_ONCE_HAD).count();
    let past_the_queue = routings.iter().filter(|routing| tracks_needing_a_chain(routing) >= MORE_CHAINS_THAN_THE_QUEUE_HOLDS).count();
    let found = [routings.len() >= ROUTINGS, every_depth, deepest == BUS_LIMIT, at_the_limit > 0, every_bus_latent > 0, every_bus_latent_at_the_limit > 0, none_latent > 0, routes_meeting > 0, past_the_old_strips >= ROUTINGS_OF_MANY_TRACKS / 2, most_needing_a_chain >= 2 * MORE_TRACKS_THAN_STRIPS_ONCE_HAD, past_the_queue >= ROUTINGS_PAST_THE_QUEUE / 2];
    assert!(
        found.iter().all(|found| *found),
        "deepest {deepest}, at the limit {at_the_limit}, every bus latent {every_bus_latent} ({every_bus_latent_at_the_limit} at the limit), none latent {none_latent}, routes meeting {routes_meeting}, {past_the_old_strips} with 65 or more tracks needing a chain (at most {most_needing_a_chain}), {past_the_queue} with 257 or more"
    );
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
    let sending_into = |bus: usize| TrackRouting { strip: Strip { latency: 0, sends: vec![(bus, ALL)] }, on: None };
    Routing { tracks: vec![a_track(Some(0)), sending_into(BUS_LIMIT / 2), sending_into(BUS_LIMIT - 1), sending_into(1)], buses }
}

#[test]
fn a_chain_as_long_as_the_bus_limit_with_every_bus_latent_is_heard_through_every_bus_in_line() {
    let routing = the_longest_chain();
    let made = made(&routing);
    assert_eq!(depth_of(&routing), BUS_LIMIT);

    assert_eq!(out_of_line_in_playback(&routing, &made), None);
    assert_eq!(out_of_line_in_the_files(&routing, &made, made.tracks[0]), None);
}

const A_HUNDRED: usize = 100;
const OWN_LATENCY_EVERY: usize = 9;
const ON_THE_SECOND_BUS_EVERY: usize = 3;
const SECOND_BUS_LATENCY: usize = 30;

fn a_hundred_tracks_each_playing_into_a_latent_bus() -> Routing {
    let buses = vec![Strip { latency: MOST_BUS_LATENCY as usize, sends: Vec::new() }, Strip { latency: SECOND_BUS_LATENCY, sends: vec![(0, 50)] }];
    let tracks = (0..A_HUNDRED)
        .map(|place| TrackRouting {
            strip: Strip { latency: if place % OWN_LATENCY_EVERY == 4 { 1 + place * 3 } else { 0 }, sends: vec![(0, 40)] },
            on: (place % ON_THE_SECOND_BUS_EVERY == 0).then_some(1),
        })
        .collect();
    Routing { tracks, buses }
}

#[test]
fn every_one_of_a_hundred_tracks_playing_into_a_latent_bus_is_in_line_and_through_its_own_plugins() {
    let routing = a_hundred_tracks_each_playing_into_a_latent_bus();
    let made = made(&routing);
    assert_eq!(tracks_needing_a_chain(&routing), A_HUNDRED);

    assert_eq!(out_of_line_in_playback(&routing, &made), None);
    assert_eq!(out_of_line_in_the_files(&routing, &made, made.tracks[A_HUNDRED - 1]), None);
}

const ITS_VOLUME: f32 = 0.3;
const ITS_PAN: i8 = -50;
const ITS_SEND: u8 = 40;

struct LastTrack {
    project: Project,
    track: TrackId,
    buses: Vec<BusId>,
}

fn the_last_of(tracks_before_it: usize) -> LastTrack {
    let mut project = Project::new(TEMPO, TimeSignature::new(4, 4));
    project.apply(Command::SetMasterVolume { percent: QUIET_ENOUGH_NEVER_TO_CLIP }).unwrap();
    project.apply(Command::SetLength { bars: 1 }).unwrap();
    for _ in 0..tracks_before_it {
        project.add_track_playing("Silent", Sound::Synth);
    }
    let track = track_playing(&mut project, notes_of(0, 1), 1);
    let buses: Vec<BusId> = ["On", "Sent to"]
        .into_iter()
        .map(|name| {
            project.apply(Command::AddBus { name: name.to_owned() }).unwrap();
            project.buses().last().unwrap().id
        })
        .collect();
    project.set_track_setting(track, TrackSetting::Volume(ITS_VOLUME)).unwrap();
    project.apply(Command::SetTrackPan { track, pan: ITS_PAN }).unwrap();
    project.apply(Command::AddSend { strip: StripKey::Track(track), place: 0, bus: buses[1], amount: ITS_SEND }).unwrap();
    project.apply(Command::RouteTrack { track, output: Output::Bus(buses[0]) }).unwrap();
    LastTrack { project, track, buses }
}

fn its_own_plugins(last: &LastTrack) -> PlayingThrough {
    let latent = |frames: usize, marked: ScaledAndRaised| -> Vec<Box<dyn Effect>> { vec![Box::new(HeardLater::by(frames)), Box::new(marked)] };
    let bus = |place: usize| saw_engine::BusId(last.buses[place].0);
    PlayingThrough { effects: vec![(last.track, latent(7, LOUDER))], bus_effects: vec![(bus(0), latent(20, QUIETER)), (bus(1), latent(50, LOUDER))], ..PlayingThrough::default() }
}

fn heard_and_metered(last: &LastTrack) -> (Vec<f32>, Option<f32>) {
    let (mut handle, mut processor) = engine_playing(&last.project, its_own_plugins(last));
    let heard = next(&mut handle, &mut processor, CALLS);
    let metered = handle.take_levels().into_iter().find(|level| level.track == last.track).map(|level| level.peak);
    (heard, metered)
}

#[test]
fn a_track_past_the_64th_is_heard_and_metered_through_its_own_level_pan_bus_send_and_plugins_as_it_is_alone() {
    let past = the_last_of(A_HUNDRED - 1);
    let alone = the_last_of(0);

    let (heard, metered) = heard_and_metered(&past);
    let (as_alone, metered_alone) = heard_and_metered(&alone);

    assert_eq!(out_of_line("the hundredth track", &heard, &as_alone), None);
    assert!(metered_alone.is_some_and(|peak| peak > 0.0));
    assert_eq!(metered, metered_alone);
}

const CALLS_WITH_AN_EDIT: usize = 48;
const IN_A_SILENT_MOMENT: usize = 20;
const WHILE_THE_FIRST_NOTE_SOUNDS: usize = 8;
const GROUP: usize = 0;
const MID: usize = 1;
const REVERB: usize = 2;
const MID_LATENCY: usize = 45;
const REVERB_LATENCY: usize = 60;

fn a_track(on: Option<usize>) -> TrackRouting {
    TrackRouting { strip: Strip::default(), on }
}

fn group_mid_reverb(mid_latency: usize) -> Routing {
    Routing {
        tracks: vec![a_track(Some(GROUP)), a_track(None)],
        buses: vec![Strip { latency: 0, sends: vec![(MID, 60)] }, Strip { latency: mid_latency, sends: vec![(REVERB, 70)] }, Strip { latency: REVERB_LATENCY, sends: Vec::new() }],
    }
}

#[derive(Debug, Clone)]
enum Edit {
    Routing(Routing),
    BusEffects(usize, Strip),
}

impl Edit {
    fn made_to(&self, handle: &mut EngineHandle, made: &Made, latency: Latency) {
        match self {
            Edit::Routing(routing) => handle.load(Sequence::from_project(&self::made(routing).project, SAMPLE_RATE)),
            Edit::BusEffects(bus, strip) => {
                let effects = if strip.latency == 0 { Vec::new() } else { latency.of(strip, *bus) };
                handle.put_switched_effects_on_bus(saw_engine::BusId(made.buses[*bus].0), effects, &[]);
            }
        }
    }
}

fn played_with_an_edit(routing: &Routing, made: &Made, latency: Latency, edit: &Edit, at_call: usize, calls: usize) -> Vec<f32> {
    let (mut handle, mut processor) = engine_playing(&made.project, through(routing, made, latency));
    let mut heard = next(&mut handle, &mut processor, at_call);
    edit.made_to(&mut handle, made, latency);
    heard.extend(next(&mut handle, &mut processor, calls - at_call));
    heard
}

struct AfterAnEdit {
    out_of_line: Option<(usize, usize)>,
    the_note_under_it_dies: usize,
}

fn after_an_edit(routing: &Routing, edit: &Edit, at_call: usize) -> AfterAnEdit {
    let made = made(routing);
    let latent = played_with_an_edit(routing, &made, Latency::AsGenerated, edit, at_call, CALLS_WITH_AN_EDIT);
    let in_line = played_with_an_edit(routing, &made, Latency::None, edit, at_call, CALLS_WITH_AN_EDIT);
    let allowed = ROUNDED_ON_ANOTHER_PATH * loudest(&in_line);
    let frames_out_of_line: Vec<usize> = (0..latent.len()).filter(|at| (latent[*at] - in_line[*at]).abs() > allowed).map(|at| at / CHANNELS).collect();
    let second_note = usize::try_from(SECOND_NOTE_STARTS).unwrap() * FRAMES_A_TICK;
    let dies_in = |heard: &[f32]| (0..second_note).rev().find(|frame| heard[frame * CHANNELS].abs() > allowed).unwrap_or(0);
    let the_note_under_it_dies = dies_in(&latent).max(dies_in(&in_line));
    assert!(sounds(&in_line[second_note * CHANNELS..]), "the second note is heard");
    AfterAnEdit { out_of_line: frames_out_of_line.first().copied().zip(frames_out_of_line.last().copied()), the_note_under_it_dies }
}

const FRAMES_A_TICK: usize = 10;

fn sounds(samples: &[f32]) -> bool {
    loudest(samples) > HEARD
}

fn assert_in_line_after(routing: &Routing, edit: &Edit) {
    assert_eq!(after_an_edit(routing, edit, IN_A_SILENT_MOMENT).out_of_line.map(|(first, _)| first), None, "made in a silent moment");
    let while_it_sounds = after_an_edit(routing, edit, WHILE_THE_FIRST_NOTE_SOUNDS);
    let edited_at = WHILE_THE_FIRST_NOTE_SOUNDS * A_CALL;
    if let Some((first, last)) = while_it_sounds.out_of_line {
        assert!(edited_at <= first && last <= while_it_sounds.the_note_under_it_dies, "made while a note sounds: out of line from {first} to {last}, the note dies at {}", while_it_sounds.the_note_under_it_dies);
    }
}

fn the_chain_with(change: impl FnOnce(&mut Routing)) -> Edit {
    let mut routing = group_mid_reverb(MID_LATENCY);
    change(&mut routing);
    Edit::Routing(routing)
}

#[test]
fn a_send_into_a_latent_bus_added_while_playing_is_in_line_from_a_silent_moment_and_once_the_note_under_it_dies() {
    let edit = the_chain_with(|routing| routing.tracks[1].strip.sends.push((REVERB, 50)));
    assert_in_line_after(&group_mid_reverb(MID_LATENCY), &edit);
}

#[test]
fn a_buss_send_in_the_middle_of_a_latent_chain_removed_while_playing_is_in_line_from_a_silent_moment_and_once_the_note_under_it_dies() {
    let edit = the_chain_with(|routing| routing.buses[MID].sends.clear());
    assert_in_line_after(&group_mid_reverb(MID_LATENCY), &edit);
}

#[test]
fn a_latent_plugin_put_on_the_bus_in_the_middle_of_the_chain_while_playing_is_in_line_from_a_silent_moment_and_once_the_note_under_it_dies() {
    assert_in_line_after(&group_mid_reverb(0), &Edit::BusEffects(MID, Strip { latency: MID_LATENCY, sends: Vec::new() }));
}

#[test]
fn the_latent_plugin_taken_off_the_bus_in_the_middle_of_the_chain_while_playing_is_in_line_from_a_silent_moment_and_once_the_note_under_it_dies() {
    assert_in_line_after(&group_mid_reverb(MID_LATENCY), &Edit::BusEffects(MID, Strip::default()));
}

#[test]
fn a_track_moved_to_another_bus_or_the_master_while_playing_is_in_line_from_a_silent_moment_and_once_the_note_under_it_dies() {
    assert_in_line_after(&group_mid_reverb(MID_LATENCY), &the_chain_with(|routing| routing.tracks[0].on = Some(MID)));
    assert_in_line_after(&group_mid_reverb(MID_LATENCY), &the_chain_with(|routing| routing.tracks[0].on = Some(REVERB)));
    assert_in_line_after(&group_mid_reverb(MID_LATENCY), &the_chain_with(|routing| routing.tracks[0].on = None));
}

const EDITED_ROUTINGS: usize = 32;
const MOST_BUSES_EDITED: usize = 8;

fn every_send(routing: &Routing) -> Vec<(Option<usize>, usize, usize)> {
    let of_tracks = routing.tracks.iter().enumerate().flat_map(|(track, routed)| (0..routed.strip.sends.len()).map(move |place| (Some(track), usize::MAX, place)));
    let of_buses = routing.buses.iter().enumerate().flat_map(|(bus, strip)| (0..strip.sends.len()).map(move |place| (None, bus, place)));
    of_tracks.chain(of_buses).collect()
}

fn an_edit_of(routing: &Routing, random: &mut Random) -> Edit {
    let mut edited = routing.clone();
    let track = random.index_below(routing.tracks.len());
    let bus = random.index_below(routing.buses.len());
    let sends = every_send(routing);
    match random.below(4) {
        0 if !routing.tracks[track].strip.sends.iter().any(|(to, _)| *to == bus) => edited.tracks[track].strip.sends.push((bus, random.amount())),
        1 if !sends.is_empty() => match sends[random.index_below(sends.len())] {
            (Some(track), _, place) => drop(edited.tracks[track].strip.sends.remove(place)),
            (None, bus, place) => drop(edited.buses[bus].sends.remove(place)),
        },
        2 => {
            let latency = if routing.buses[bus].latency > 0 { 0 } else { random.latency(MOST_BUS_LATENCY, 4) };
            return Edit::BusEffects(bus, Strip { latency, sends: Vec::new() });
        }
        _ => edited.tracks[track].on = (!random.one_in(3)).then_some(bus),
    }
    Edit::Routing(edited)
}

#[test]
fn every_route_of_generated_routings_each_changed_while_playing_by_a_send_a_move_or_a_plugin_is_in_line_from_the_change_on() {
    let mut seeds = Random(SEED ^ 0xED17);
    let mut edited = 0;
    while edited < EDITED_ROUTINGS {
        let seed = seeds.next();
        let mut random = Random(seed);
        let routing = generated(&mut random);
        if routing.buses.len() > MOST_BUSES_EDITED {
            continue;
        }
        let edit = an_edit_of(&routing, &mut random);
        if let Some((first, _)) = after_an_edit(&routing, &edit, IN_A_SILENT_MOMENT).out_of_line {
            panic!("routing seed {seed:#x} out of line from frame {first} after {edit:#?}\n{routing:#?}");
        }
        edited += 1;
    }
}

fn every_bus_with_one_replaced() -> (Made, Project, BusId) {
    let routing = Routing { tracks: vec![a_track(None)], buses: (0..BUS_LIMIT).map(|_| Strip::default()).collect() };
    let made = made(&routing);
    let mut replaced = made.project.clone();
    replaced.apply(Command::RemoveBus { bus: made.buses[0] }).unwrap();
    replaced.apply(Command::AddBus { name: "New".into() }).unwrap();
    let new = replaced.buses().last().unwrap().id;
    replaced.apply(Command::RouteTrack { track: made.tracks[0], output: Output::Bus(new) }).unwrap();
    (made, replaced, new)
}

fn halving(bus: BusId) -> Vec<(saw_engine::BusId, Vec<Box<dyn Effect>>)> {
    vec![(saw_engine::BusId(bus.0), vec![Box::new(HALVED)])]
}

#[test]
fn known_bug_400_a_bus_put_in_place_of_another_in_one_edit_at_the_bus_limit_is_passed_by_until_the_next_edit() {
    let (made, replaced, new) = every_bus_with_one_replaced();
    let through_it = played(&replaced, PlayingThrough { bus_effects: halving(new), ..PlayingThrough::default() }, CALLS);

    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.load(Sequence::from_project(&made.project, SAMPLE_RATE));
    next(&mut handle, &mut processor, 1);
    for (bus, effects) in halving(new) {
        handle.put_switched_effects_on_bus(bus, effects, &[]);
    }
    handle.load(Sequence::from_project(&replaced, SAMPLE_RATE));
    next(&mut handle, &mut processor, 1);
    handle.play();
    let after_the_edit = next(&mut handle, &mut processor, CALLS);

    assert!(sounds(&through_it));
    assert_eq!(loudest(&after_the_edit), 2.0 * loudest(&through_it), "the track is heard past the new bus and its halving plugin");
}

fn the_longest_chain_with_two_tracks_on_its_first_bus() -> Routing {
    Routing { tracks: vec![a_track(Some(0)), a_track(Some(0))], ..the_longest_chain() }
}

fn every_bus_given_its_plugin_after_the_load(routing: &Routing, made: &Made, latency: Latency) -> Vec<f32> {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.load(Sequence::from_project(&made.project, SAMPLE_RATE));
    for (bus, effects) in through(routing, made, latency).bus_effects {
        handle.put_switched_effects_on_bus(bus, effects, &[]);
    }
    all_taken_in(&mut handle, &mut processor);
    handle.play();
    next(&mut handle, &mut processor, CALLS)
}

#[test]
fn two_tracks_on_the_first_bus_of_the_longest_chain_are_in_line_once_every_bus_is_given_a_latent_plugin_after_the_load_with_no_audio_call_between() {
    let routing = the_longest_chain_with_two_tracks_on_its_first_bus();
    let made = made(&routing);

    let latent = every_bus_given_its_plugin_after_the_load(&routing, &made, Latency::AsGenerated);
    let in_line = every_bus_given_its_plugin_after_the_load(&routing, &made, Latency::None);

    assert_eq!(out_of_line("playback", &latent, &in_line), None);
}

fn tracks_each_playing_into_a_latent_bus(count: usize) -> Routing {
    let buses = vec![Strip { latency: MOST_BUS_LATENCY as usize, sends: Vec::new() }, Strip { latency: SECOND_BUS_LATENCY, sends: vec![(0, 50)] }];
    let tracks = (0..count)
        .map(|place| TrackRouting {
            strip: Strip { latency: if place % OWN_LATENCY_EVERY == 4 { 1 + place } else { 0 }, sends: vec![(0, 40)] },
            on: (place % ON_THE_SECOND_BUS_EVERY == 0).then_some(1),
        })
        .collect();
    Routing { tracks, buses }
}

#[test]
fn a_project_of_300_tracks_each_playing_into_a_latent_bus_given_every_chain_and_then_the_load_in_one_go_is_in_line_in_playback_the_mixdown_and_a_stem() {
    let routing = tracks_each_playing_into_a_latent_bus(TRACKS_PAST_THE_QUEUE);
    let made = made(&routing);
    assert_eq!(tracks_needing_a_chain(&routing), TRACKS_PAST_THE_QUEUE);

    assert_eq!(out_of_line_in_playback(&routing, &made), None);
    assert_eq!(out_of_line_in_the_files(&routing, &made, made.tracks[TRACKS_PAST_THE_QUEUE - 1]), None);
}

fn tracks_each_sending_into_one_bus(count: usize, latency: usize) -> Routing {
    let tracks = (0..count).map(|_| TrackRouting { strip: Strip { latency: 0, sends: vec![(0, 40)] }, on: None }).collect();
    Routing { tracks, buses: vec![Strip { latency, sends: Vec::new() }] }
}

#[test]
fn a_latent_plugin_put_while_playing_on_a_bus_that_300_tracks_reach_keeps_every_one_in_line_live_and_in_the_mixdown() {
    let routing = tracks_each_sending_into_one_bus(TRACKS_PAST_THE_QUEUE, 0);
    let made = made(&routing);
    let edit = Edit::BusEffects(0, Strip { latency: MOST_BUS_LATENCY as usize, sends: Vec::new() });
    let calls = calls_for(TRACKS_PAST_THE_QUEUE);

    let latent = played_with_an_edit(&routing, &made, Latency::AsGenerated, &edit, 1, calls);
    let in_line = played_with_an_edit(&routing, &made, Latency::None, &edit, 1, calls);

    assert_eq!(out_of_line("playback", &latent, &in_line), None);
    let latent_bus = tracks_each_sending_into_one_bus(TRACKS_PAST_THE_QUEUE, MOST_BUS_LATENCY as usize);
    assert_eq!(out_of_line("mixdown", &mixed_down(&made, through(&latent_bus, &made, Latency::AsGenerated)), &mixed_down(&made, through(&latent_bus, &made, Latency::None))), None);
}

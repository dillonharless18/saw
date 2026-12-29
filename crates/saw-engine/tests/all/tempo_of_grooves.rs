use std::time::{Duration, Instant};

use saw_core::{Clip, Command, Note, Pad, Project, Sound, TimeSignature};
use saw_engine::{Rhythm, Stereo, render_to_the_end, rhythm};

const QUARTER: u64 = 960;
const SIXTEENTH: u64 = QUARTER / 4;
const EIGHTH: u64 = QUARTER / 2;
const TRIPLET: u64 = QUARTER / 3;
const FULL: u8 = 127;
const SECONDS_PLAYED: f64 = 16.0;
const SECONDS_OF_A_SONG: f64 = 180.0;
const SECONDS_OF_A_SHORT_LOOP: f64 = 6.0;
const SECONDS_OF_THE_SHORTEST_LOOP: f64 = 4.0;
const SWUNG_OFF_BEAT: u64 = QUARTER * 67 / 100;
const BPM_WITHIN_SHARE: f32 = 0.01;
const BEAT_WITHIN_BEATS: f32 = 0.1;
const TIMES_TIMED: usize = 5;
const FASTEST_BETWEEN_THE_TABLES_STEPS: f32 = 158.9;
const SLOW_ROCK_BPM: f32 = 80.0;
const LOOPS_LONG_ENOUGH_FOR_SLOW_ROCKS_BEAT: [f64; 3] = [8.0, 10.0, SECONDS_PLAYED];
const LOOPS_TOO_SHORT_FOR_SLOW_ROCKS_BEAT: [f64; 2] = [SECONDS_OF_THE_SHORTEST_LOOP, SECONDS_OF_A_SHORT_LOOP];
const TEMPOS_THE_LATE_SWING_READ_THREE_QUARTERS_OF: [f32; 3] = [125.0, 145.0, 150.0];
const LOOPS_THE_LATE_SWING_READ_THREE_QUARTERS_OVER: [f64; 4] = [SECONDS_OF_A_SHORT_LOOP, 8.0, 10.0, SECONDS_PLAYED];
const TEMPOS_BETWEEN_THE_TABLES_STEPS: [f32; 6] = [72.5, 88.8, 101.3, 117.7, 133.3, FASTEST_BETWEEN_THE_TABLES_STEPS];

type Hit = (u64, Pad, u8);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Reading {
    Played,
    HalfOrDouble,
    Wrong,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum KnownBug {
    GridSlipsASixteenth683,
}

#[derive(Debug, Clone)]
struct Groove {
    name: &'static str,
    beat_ticks: u64,
    bar_ticks: u64,
    hits: Vec<Hit>,
    known_bug: Option<KnownBug>,
}

fn sixteenths(steps: &[(u64, Pad)]) -> Vec<Hit> {
    steps.iter().map(|&(step, pad)| (step * SIXTEENTH, pad, FULL)).collect()
}

fn every_in_four_four(gap: u64, from: u64, pad: Pad, velocity: u8) -> Vec<Hit> {
    (0..).map(|n| from + n * gap).take_while(|&tick| tick < 4 * QUARTER).map(|tick| (tick, pad, velocity)).collect()
}

fn four_four(name: &'static str, hits: Vec<Hit>) -> Groove {
    Groove { name, beat_ticks: QUARTER, bar_ticks: 4 * QUARTER, hits, known_bug: None }
}

fn with(mut hits: Vec<Hit>, more: Vec<Hit>) -> Vec<Hit> {
    hits.extend(more);
    hits
}

fn rock() -> Groove {
    use Pad::*;
    four_four("rock", sixteenths(&[(0, Kick), (10, Kick), (4, Snare), (12, Snare), (2, ClosedHat), (6, ClosedHat), (10, ClosedHat), (14, ClosedHat)]))
}

fn busy_rock() -> Groove {
    four_four("busy rock", with(rock().hits, sixteenths(&[(7, Pad::Kick)])))
}

fn straight_eighths() -> Groove {
    use Pad::*;
    four_four("straight 8ths", with(sixteenths(&[(0, Kick), (8, Kick), (4, Snare), (12, Snare)]), every_in_four_four(EIGHTH, 0, ClosedHat, 90)))
}

fn swung_eighths() -> Groove {
    swung_eighths_at("swung 8ths", 67)
}

fn half_time() -> Groove {
    use Pad::*;
    four_four("half-time", with(sixteenths(&[(0, Kick), (8, Snare)]), every_in_four_four(EIGHTH, 0, ClosedHat, 90)))
}

fn four_on_the_floor() -> Groove {
    use Pad::*;
    four_four("four on the floor", with(sixteenths(&[(0, Kick), (4, Kick), (8, Kick), (12, Kick), (4, Clap), (12, Clap)]), every_in_four_four(QUARTER, EIGHTH, OpenHat, 90)))
}

fn sparse_kick() -> Groove {
    use Pad::*;
    four_four("sparse kick", with(sixteenths(&[(0, Kick), (4, Snare), (12, Snare)]), every_in_four_four(EIGHTH, 0, ClosedHat, 70)))
}

fn triplet_shuffle() -> Groove {
    use Pad::*;
    four_four("triplet shuffle", with(vec![(0, Kick, FULL), (2 * QUARTER, Kick, FULL), (QUARTER, Snare, FULL), (3 * QUARTER, Snare, FULL)], every_in_four_four(TRIPLET, 0, ClosedHat, 80)))
}

fn six_eight() -> Groove {
    use Pad::*;
    let hats = (0..6).map(|n| (n * EIGHTH, ClosedHat, 80)).collect();
    Groove { name: "6/8", beat_ticks: 3 * EIGHTH, bar_ticks: 6 * EIGHTH, hits: with(vec![(0, Kick, FULL), (3 * EIGHTH, Snare, FULL)], hats), known_bug: None }
}

fn swung_eighths_at(name: &'static str, percent: u64) -> Groove {
    use Pad::*;
    let off_beat = QUARTER * percent / 100;
    let hats = (0..4).flat_map(|beat| [(beat * QUARTER, ClosedHat, 80), (beat * QUARTER + off_beat, ClosedHat, 80)]).collect();
    four_four(name, with(vec![(0, Kick, FULL), (2 * QUARTER + off_beat, Kick, FULL), (QUARTER, Snare, FULL), (3 * QUARTER, Snare, FULL)], hats))
}

fn funk_sixteenths() -> Groove {
    use Pad::*;
    let hats = (0..16).map(|n| (n / 2 * EIGHTH + n % 2 * EIGHTH * 62 / 100, ClosedHat, if n % 4 == 0 { 90 } else { 60 })).collect();
    four_four("funk 16ths", with(sixteenths(&[(0, Kick), (3, Kick), (10, Kick), (4, Snare), (12, Snare), (14, Snare)]), hats))
}

fn one_drop() -> Groove {
    use Pad::*;
    let hats = (0..4).flat_map(|beat| [(beat * QUARTER, ClosedHat, 80), (beat * QUARTER + SWUNG_OFF_BEAT, ClosedHat, 70)]).collect();
    four_four("one drop", with(vec![(2 * QUARTER, Kick, FULL), (2 * QUARTER, Rim, FULL)], hats))
}

fn waltz() -> Groove {
    use Pad::*;
    let hats = (0..6).map(|n| (n * EIGHTH, ClosedHat, 70)).collect();
    Groove { name: "waltz", beat_ticks: QUARTER, bar_ticks: 3 * QUARTER, hits: with(vec![(0, Kick, FULL), (QUARTER, Snare, 100), (2 * QUARTER, Snare, 100)], hats), known_bug: None }
}

fn pushed_rock() -> Groove {
    four_four("pushed rock", with(rock().hits, sixteenths(&[(7, Pad::Kick), (15, Pad::Kick)]))).with_known_bug(KnownBug::GridSlipsASixteenth683)
}

fn swung_eighths_played_late_and_unevenly() -> Groove {
    let lateness = [24, 14, 32, 18, 26, 12, 36, 20];
    let softer = [0, 12, 4, 20, 8, 16];
    let hits = swung_eighths().hits.iter().enumerate().map(|(n, &(tick, pad, velocity))| (tick + lateness[n % lateness.len()], pad, velocity - softer[n % softer.len()])).collect();
    four_four("swung 8ths played late and unevenly", hits)
}

fn grooves_the_table_does_not_hold() -> [Groove; 7] {
    [swung_eighths_at("swung 8ths at 60%", 60), swung_eighths_at("swung 8ths at 75%", 75), funk_sixteenths(), one_drop(), waltz(), pushed_rock(), swung_eighths_played_late_and_unevenly()]
}

fn grooves() -> [Groove; 9] {
    [rock(), busy_rock(), straight_eighths(), swung_eighths(), half_time(), four_on_the_floor(), sparse_kick(), triplet_shuffle(), six_eight()]
}

impl Groove {
    fn with_known_bug(self, known_bug: KnownBug) -> Self {
        Groove { known_bug: Some(known_bug), ..self }
    }

    fn project_bpm(&self, played_bpm: f32) -> f64 {
        f64::from(played_bpm) * self.beat_ticks as f64 / QUARTER as f64
    }

    fn bars_rendered(&self, played_bpm: f32, seconds: f64) -> u32 {
        (seconds * self.project_bpm(played_bpm) / 240.0).ceil() as u32 + 1
    }

    fn last_beat_played(&self, played_bpm: f32, seconds: f64) -> f32 {
        let ticks_played = u64::from(self.bars_rendered(played_bpm, seconds) - 1) * 4 * QUARTER;
        (ticks_played / self.beat_ticks - 1) as f32
    }

    fn samples(&self, played_bpm: f32, seconds: f64) -> (Vec<f32>, u32) {
        let project_bpm = self.project_bpm(played_bpm);
        let mut project = Project::new(project_bpm, TimeSignature::new(4, 4));
        let bars = self.bars_rendered(played_bpm, seconds);
        project.apply(Command::SetLength { bars }).expect("a length within the most bars");
        let end = u64::from(bars - 1) * 4 * QUARTER;
        let notes = (0..)
            .map(|n| n * self.bar_ticks)
            .take_while(|&start| start < end)
            .flat_map(|start| self.hits.iter().map(move |&(tick, pad, velocity)| Note::new(pad.pitch(), start + tick, SIXTEENTH, velocity)))
            .collect();
        let clip = project.add_clip(Clip::midi(end, notes));
        let track = project.add_track_playing("Drums", Sound::DrumKit);
        project.place_clip(track, clip, 0);
        let render = render_to_the_end(&project, &[]);
        (render.frames.iter().map(|frame: &Stereo| 0.5 * (frame.left + frame.right)).collect(), render.sample_rate)
    }

    fn rhythm_over(&self, played_bpm: f32, seconds: f64) -> Option<Rhythm> {
        let (samples, rate) = self.samples(played_bpm, seconds);
        rhythm(&samples, rate)
    }

    fn read_over(&self, played_bpm: f32, seconds: f64) -> f32 {
        self.rhythm_over(played_bpm, seconds).map_or(0.0, |read| read.bpm)
    }
}

fn readings_off_the_played_beats<'a>(readings: impl Iterator<Item = (f32, &'a Rhythm)>) -> Vec<(f32, Vec<f32>)> {
    readings.map(|(bpm, read)| (bpm, beats_off_the_played_ones(read, bpm))).filter(|(_, off)| !off.is_empty()).collect()
}

fn beats_off_the_played_ones(read: &Rhythm, played: f32) -> Vec<f32> {
    let step = match reading(read.bpm, played) {
        Reading::Wrong => return Vec::new(),
        Reading::HalfOrDouble if read.bpm > played => 0.5,
        Reading::Played | Reading::HalfOrDouble => 1.0,
    };
    let in_beats_played = read.beats.iter().map(|seconds| seconds * played / 60.0);
    in_beats_played.filter(|beat| ((beat / step - (beat / step).round()) * step).abs() > BEAT_WITHIN_BEATS).collect()
}

fn reading(read: f32, played: f32) -> Reading {
    let near = |ratio: f32| near_ratio(read, played, ratio);
    if near(1.0) {
        Reading::Played
    } else if near(0.5) || near(2.0) {
        Reading::HalfOrDouble
    } else {
        Reading::Wrong
    }
}

fn played_tempos() -> impl Iterator<Item = f32> {
    (70..=180).step_by(5).map(|bpm| bpm as f32)
}

fn assert_reads_its_tempo_or_its_half_or_double_and_its_beats_where_played(groove: Groove) {
    for seconds in [SECONDS_PLAYED, SECONDS_OF_A_SHORT_LOOP] {
        let readings: Vec<(f32, Rhythm)> = played_tempos().filter_map(|bpm| Some((bpm, groove.rhythm_over(bpm, seconds)?))).collect();
        assert_eq!(readings.len(), played_tempos().count(), "{} over {seconds} s: some tempos read nothing", groove.name);
        let wrong: Vec<(f32, f32)> = readings.iter().map(|(bpm, read)| (*bpm, read.bpm)).filter(|&(bpm, read)| reading(read, bpm) == Reading::Wrong).collect();
        assert!(wrong.is_empty(), "{} over {seconds} s: (played, read) {wrong:?}", groove.name);
        let off_beat = readings_off_the_played_beats(readings.iter().map(|(bpm, read)| (*bpm, read)));
        assert!(off_beat.is_empty(), "{} over {seconds} s: (played, beats off the played ones, in beats) {off_beat:?}", groove.name);
        let short: Vec<(f32, f32)> = readings.iter().filter_map(|(bpm, read)| short_of_the_last_beat_played(&groove, read, *bpm, seconds).map(|last| (*bpm, last))).collect();
        assert!(short.is_empty(), "{} over {seconds} s: (played, last beat of the grid, in beats) {short:?}", groove.name);
    }
}

fn short_of_the_last_beat_played(groove: &Groove, read: &Rhythm, played: f32, seconds: f64) -> Option<f32> {
    let last = read.beats.last()? * played / 60.0;
    let beats_a_period = played / read.bpm;
    (last < groove.last_beat_played(played, seconds) - beats_a_period - BEAT_WITHIN_BEATS).then_some(last)
}

#[test]
fn a_rock_groove_reads_its_tempo_or_its_half_or_double_and_beats_where_played() {
    assert_reads_its_tempo_or_its_half_or_double_and_its_beats_where_played(rock());
}

#[test]
fn a_rock_groove_with_a_kick_before_three_reads_its_tempo_or_its_half_or_double_and_beats_where_played() {
    assert_reads_its_tempo_or_its_half_or_double_and_its_beats_where_played(busy_rock());
}

#[test]
fn straight_eighths_read_their_tempo_or_its_half_or_double_and_beats_where_played() {
    assert_reads_its_tempo_or_its_half_or_double_and_its_beats_where_played(straight_eighths());
}

#[test]
fn swung_eighths_read_their_tempo_or_its_half_or_double_and_beats_where_played() {
    assert_reads_its_tempo_or_its_half_or_double_and_its_beats_where_played(swung_eighths());
}

#[test]
fn a_short_swung_loops_beat_grid_runs_on_the_beat_to_its_last_beat_played() {
    let groove = swung_eighths();
    let short_of_the_end: Vec<(f32, Option<f32>)> = played_tempos()
        .filter_map(|bpm| {
            let last = groove.rhythm_over(bpm, SECONDS_OF_A_SHORT_LOOP)?.beats.last().map(|seconds| seconds * bpm / 60.0);
            let at_the_end = last.is_some_and(|beat| (beat - groove.last_beat_played(bpm, SECONDS_OF_A_SHORT_LOOP)).abs() <= BEAT_WITHIN_BEATS);
            (!at_the_end).then_some((bpm, last))
        })
        .collect();
    assert!(short_of_the_end.is_empty(), "(played, last beat of the grid, in beats) {short_of_the_end:?}");
}

#[test]
fn a_half_time_groove_reads_its_tempo_or_its_half_or_double_and_beats_where_played() {
    assert_reads_its_tempo_or_its_half_or_double_and_its_beats_where_played(half_time());
}

#[test]
fn four_on_the_floor_reads_its_tempo_or_its_half_or_double_and_beats_where_played() {
    assert_reads_its_tempo_or_its_half_or_double_and_its_beats_where_played(four_on_the_floor());
}

#[test]
fn a_sparse_kick_reads_its_tempo_or_its_half_or_double_and_beats_where_played() {
    assert_reads_its_tempo_or_its_half_or_double_and_its_beats_where_played(sparse_kick());
}

#[test]
fn a_triplet_shuffle_reads_its_beat_not_a_straight_one() {
    assert_reads_its_tempo_or_its_half_or_double_and_its_beats_where_played(triplet_shuffle());
}

#[test]
fn six_eight_reads_its_dotted_quarter_not_a_straight_beat() {
    assert_reads_its_tempo_or_its_half_or_double_and_its_beats_where_played(six_eight());
}

fn near_ratio(read: f32, played: f32, ratio: f32) -> bool {
    (read / played - ratio).abs() <= BPM_WITHIN_SHARE * ratio
}

fn assert_reads_its_tempo_or_its_half_or_double_and_beats_where_played_over(seconds: f64) {
    for groove in grooves_the_table_does_not_hold() {
        let readings: Vec<(f32, Option<Rhythm>)> = TEMPOS_BETWEEN_THE_TABLES_STEPS.iter().map(|&bpm| (bpm, groove.rhythm_over(bpm, seconds))).collect();
        let off: Vec<(f32, f32)> = readings.iter().map(|(bpm, read)| (*bpm, read.as_ref().map_or(0.0, |read| read.bpm))).filter(|&(bpm, read)| reading(read, bpm) == Reading::Wrong).collect();
        assert!(off.is_empty(), "{} over {seconds} s: (played, read) {off:?}", groove.name);
        if groove.known_bug == Some(KnownBug::GridSlipsASixteenth683) {
            continue;
        }
        let off_beat = readings_off_the_played_beats(readings.iter().filter_map(|(bpm, read)| Some((*bpm, read.as_ref()?))));
        assert!(off_beat.is_empty(), "{} over {seconds} s: (played, beats off the played ones, in beats) {off_beat:?}", groove.name);
    }
}

#[test]
fn the_fast_grooves_bug_672_names_read_their_tempo_or_its_half_or_double_over_16_s() {
    let named = [(pushed_rock(), 133.3), (pushed_rock(), FASTEST_BETWEEN_THE_TABLES_STEPS), (swung_eighths_at("swung 8ths at 60%", 60), FASTEST_BETWEEN_THE_TABLES_STEPS), (swung_eighths_at("swung 8ths at 75%", 75), FASTEST_BETWEEN_THE_TABLES_STEPS)];
    for (groove, bpm) in named {
        let read = groove.read_over(bpm, SECONDS_PLAYED);
        assert_ne!(reading(read, bpm), Reading::Wrong, "{} at {bpm} read {read}", groove.name);
    }
}

#[test]
fn rock_and_busy_rock_at_80_read_80_over_8_s_and_longer_and_stay_on_the_card_below() {
    for groove in [rock(), busy_rock()] {
        for seconds in LOOPS_LONG_ENOUGH_FOR_SLOW_ROCKS_BEAT {
            let read = groove.read_over(SLOW_ROCK_BPM, seconds);
            assert_eq!(reading(read, SLOW_ROCK_BPM), Reading::Played, "{} over {seconds} s read {read}", groove.name);
        }
        for seconds in LOOPS_TOO_SHORT_FOR_SLOW_ROCKS_BEAT {
            let read = groove.read_over(SLOW_ROCK_BPM, seconds);
            assert_ne!(reading(read, SLOW_ROCK_BPM), Reading::Wrong, "{} over {seconds} s read {read}", groove.name);
        }
    }
}

#[test]
fn swung_eighths_played_late_and_unevenly_read_their_tempo_where_they_read_three_quarters_of_it() {
    for bpm in TEMPOS_THE_LATE_SWING_READ_THREE_QUARTERS_OF {
        for seconds in LOOPS_THE_LATE_SWING_READ_THREE_QUARTERS_OVER {
            let read = swung_eighths_played_late_and_unevenly().read_over(bpm, seconds);
            assert_eq!(reading(read, bpm), Reading::Played, "{bpm} over {seconds} s read {read}");
        }
    }
}

#[test]
fn swung_eighths_played_late_and_unevenly_read_158_9_not_three_quarters_of_it_over_4_s() {
    let read = swung_eighths_played_late_and_unevenly().read_over(FASTEST_BETWEEN_THE_TABLES_STEPS, SECONDS_OF_THE_SHORTEST_LOOP);
    assert!(near_ratio(read, FASTEST_BETWEEN_THE_TABLES_STEPS, 1.0), "read {read}");
}

#[test]
fn known_bug_683_pushed_rocks_beat_grid_slips_a_sixteenth_early() {
    let read = pushed_rock().rhythm_over(101.3, SECONDS_OF_A_SHORT_LOOP).expect("a rhythm");
    assert!(beats_off_the_played_ones(&read, 101.3).len() > read.beats.len() / 2, "{:?}", read.beats);
}

#[test]
fn grooves_the_table_does_not_hold_read_their_tempo_or_its_half_or_double_and_beats_where_played_over_4_s() {
    assert_reads_its_tempo_or_its_half_or_double_and_beats_where_played_over(SECONDS_OF_THE_SHORTEST_LOOP);
}

#[test]
fn grooves_the_table_does_not_hold_read_their_tempo_or_its_half_or_double_and_beats_where_played_over_6_s() {
    assert_reads_its_tempo_or_its_half_or_double_and_beats_where_played_over(6.0);
}

#[test]
fn grooves_the_table_does_not_hold_read_their_tempo_or_its_half_or_double_and_beats_where_played_over_8_s() {
    assert_reads_its_tempo_or_its_half_or_double_and_beats_where_played_over(8.0);
}

#[test]
fn grooves_the_table_does_not_hold_read_their_tempo_or_its_half_or_double_and_beats_where_played_over_10_s() {
    assert_reads_its_tempo_or_its_half_or_double_and_beats_where_played_over(10.0);
}

fn median(mut took: Vec<Duration>) -> Duration {
    took.sort();
    took[took.len() / 2]
}

fn marked_readings(groove: &Groove, seconds: f64) -> String {
    played_tempos()
        .map(|bpm| {
            let read = groove.read_over(bpm, seconds);
            let mark = match reading(read, bpm) {
                Reading::Played => "",
                Reading::HalfOrDouble => "~",
                Reading::Wrong => "!",
            };
            format!(" {bpm:.0}:{read:.0}{mark}")
        })
        .collect()
}

#[test]
#[ignore = "prints the table of readings and the time a song-long example takes, for the plan: run with --run-ignored only --no-capture"]
fn the_table_of_grooves() {
    for groove in grooves() {
        println!("{:<18}{}", groove.name, marked_readings(&groove, SECONDS_PLAYED));
    }
    for groove in grooves() {
        println!("{:<10} {SECONDS_OF_A_SHORT_LOOP} s{}", groove.name, marked_readings(&groove, SECONDS_OF_A_SHORT_LOOP));
    }
    let (song, rate) = rock().samples(140.0, SECONDS_OF_A_SONG);
    let took = (0..TIMES_TIMED)
        .map(|_| {
            let started = Instant::now();
            assert!(rhythm(&song, rate).is_some());
            started.elapsed()
        })
        .collect();
    println!("reading {SECONDS_OF_A_SONG} s of rock at 140: median {:?} of {TIMES_TIMED}", median(took));
}

#[derive(Default)]
struct Census {
    readings: usize,
    half_or_double: usize,
    off_the_card: usize,
    off_the_beat: usize,
}

fn census_of(groove: &Groove, seconds: f64) -> Census {
    played_tempos().fold(Census::default(), |census, bpm| {
        let read = groove.rhythm_over(bpm, seconds);
        let half_or_double = read.as_ref().is_some_and(|read| reading(read.bpm, bpm) == Reading::HalfOrDouble);
        let off_the_card = read.as_ref().is_none_or(|read| reading(read.bpm, bpm) == Reading::Wrong);
        let off_the_beat = read.as_ref().is_some_and(|read| !beats_off_the_played_ones(read, bpm).is_empty());
        Census { readings: census.readings + 1, half_or_double: census.half_or_double + usize::from(half_or_double), off_the_card: census.off_the_card + usize::from(off_the_card), off_the_beat: census.off_the_beat + usize::from(off_the_beat) }
    })
}

#[test]
#[ignore = "prints, for every groove and length, how many readings are half or double the tempo played, how many are off the card's tempos and how many grids have a beat off the played ones, for the plan: run with --run-ignored only --no-capture"]
fn the_census_of_grooves() {
    let every_groove: Vec<Groove> = grooves().into_iter().chain(grooves_the_table_does_not_hold()).collect();
    let rows: Vec<String> = std::thread::scope(|scope| {
        let counting: Vec<_> = [SECONDS_OF_THE_SHORTEST_LOOP, 6.0, 8.0, 10.0, SECONDS_PLAYED]
            .into_iter()
            .flat_map(|seconds| every_groove.iter().map(move |groove| (seconds, groove)))
            .map(|(seconds, groove)| {
                scope.spawn(move || {
                    let census = census_of(groove, seconds);
                    format!("{seconds:>4} s {:<36} of {}: half or double {}, off the card {}, off the beat {}", groove.name, census.readings, census.half_or_double, census.off_the_card, census.off_the_beat)
                })
            })
            .collect();
        counting.into_iter().map(|row| row.join().expect("a census")).collect()
    });
    for row in rows {
        println!("{row}");
    }
}

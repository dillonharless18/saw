use std::path::Path;

use saw_core::{Pad, sounds_heard};
use saw_engine::{Hit, HitSound, hits};

use crate::recorded_takes::mono_16_bit;

const THE_BEATBOX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/test-beatbox.wav");
const THE_PENCIL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/test-pencil.wav");
const PATTERN: [Kind; 4] = [Kind::Kick, Kind::Hat, Kind::Snare, Kind::Hat];
const TIMES_PLAYED: usize = 4;
const PATTERN_HITS: usize = PATTERN.len() * TIMES_PLAYED;
const ALL_HITS: usize = PATTERN_HITS + 1;
const COUNT_WITHIN: f32 = 0.1;
const ONSET_TOLERANCE_MS: f32 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Kick,
    Hat,
    Snare,
    LongHiss,
}

struct HeardTake {
    hits: Vec<Hit>,
    rate: u32,
}

impl HeardTake {
    fn of(path: &str) -> Option<Self> {
        if !Path::new(path).exists() {
            eprintln!("skipped: {path} is not recorded yet");
            return None;
        }
        let (samples, rate) = mono_16_bit(path);
        Some(Self { hits: hits(&samples, rate), rate })
    }

    fn onsets_ms(&self) -> Vec<f32> {
        self.hits.iter().map(|hit| hit.start as f32 * 1_000.0 / self.rate as f32).collect()
    }
}

fn kind_played(at: usize) -> Kind {
    if at < PATTERN_HITS { PATTERN[at % PATTERN.len()] } else { Kind::LongHiss }
}

fn steady_beat(onsets: &[f32]) -> Vec<f32> {
    let count = onsets.len() as f32;
    let mean_at = (count - 1.0) / 2.0;
    let mean_onset = onsets.iter().sum::<f32>() / count;
    let spread: f32 = (0..onsets.len()).map(|n| (n as f32 - mean_at).powi(2)).sum();
    let beat = (0..onsets.len()).map(|n| (n as f32 - mean_at) * (onsets[n] - mean_onset)).sum::<f32>() / spread;
    (0..onsets.len()).map(|n| mean_onset + beat * (n as f32 - mean_at)).collect()
}

fn farthest_within_and_nearest_outside(sounds: &[(Kind, HitSound)], kind: Kind) -> (f32, f32) {
    let distances = |same: bool| {
        sounds.iter().filter(move |(k, _)| *k == kind).flat_map(move |(_, a)| {
            sounds.iter().filter(move |(k, b)| (*k == kind) == same && a != b).map(move |(_, b)| a.distance(b))
        })
    };
    (distances(true).fold(0.0, f32::max), distances(false).fold(f32::MAX, f32::min))
}

#[test]
fn the_recorded_beatbox_gives_its_patterns_hits_within_10_percent_on_a_steady_beat() {
    let Some(take) = HeardTake::of(THE_BEATBOX) else { return };

    let found = take.hits.len();
    assert!(found.abs_diff(ALL_HITS) as f32 <= COUNT_WITHIN * ALL_HITS as f32, "{found} hits for {ALL_HITS}");
    let onsets = take.onsets_ms();
    let played = &onsets[..PATTERN_HITS.min(onsets.len())];
    for (onset, on_the_beat) in played.iter().zip(steady_beat(played)) {
        assert!((onset - on_the_beat).abs() <= ONSET_TOLERANCE_MS, "{onset} ms, on the beat at {on_the_beat}");
    }
}

#[test]
fn the_recorded_beatboxs_hits_group_by_kind() {
    let Some(take) = HeardTake::of(THE_BEATBOX) else { return };
    assert_eq!(take.hits.len(), ALL_HITS, "{:?}", take.onsets_ms());

    let sounds: Vec<(Kind, HitSound)> =
        take.hits.iter().enumerate().map(|(n, hit)| (kind_played(n), hit.sound)).collect();

    for kind in [Kind::Kick, Kind::Hat, Kind::Snare] {
        let (within, outside) = farthest_within_and_nearest_outside(&sounds, kind);
        assert!(within < outside, "{kind:?}: within {within}, nearest other {outside}");
    }
    let (long_hiss, hats): (Vec<_>, Vec<_>) = sounds
        .iter()
        .filter(|(kind, _)| matches!(kind, Kind::LongHiss | Kind::Hat))
        .partition(|(kind, _)| *kind == Kind::LongHiss);
    let longest_hat = hats.iter().map(|(_, sound)| sound.decay).fold(0.0, f32::max);
    assert!(
        long_hiss[0].1.decay > longest_hat,
        "the long hiss rings {} s, a hat {longest_hat} s",
        long_hiss[0].1.decay
    );
}

fn pad_of(kind: Kind) -> Pad {
    match kind {
        Kind::Kick => Pad::Kick,
        Kind::Snare => Pad::Snare,
        Kind::Hat => Pad::ClosedHat,
        Kind::LongHiss => Pad::OpenHat,
    }
}

#[test]
fn the_recorded_beatbox_grouped_gives_the_patterns_sounds_on_the_right_pads() {
    let Some(take) = HeardTake::of(THE_BEATBOX) else { return };
    assert_eq!(take.hits.len(), ALL_HITS, "{:?}", take.onsets_ms());

    let found: Vec<HitSound> = take.hits.iter().map(|hit| hit.sound).collect();
    let sounds = sounds_heard(&found);

    for kind in [Kind::Kick, Kind::Snare, Kind::Hat, Kind::LongHiss] {
        let played: Vec<usize> = (0..ALL_HITS).filter(|&n| kind_played(n) == kind).collect();
        let heard = sounds.iter().find(|sound| sound.hits.contains(&played[0]));
        assert_eq!(
            heard.map(|sound| (&sound.hits, sound.pad)),
            Some((&played, pad_of(kind))),
            "{kind:?} in {sounds:?}"
        );
    }
}

#[test]
#[ignore = "prints how the step hears the recorded beatbox and pencil, for the plan"]
fn print_the_recorded_takes_hits() {
    for path in [THE_BEATBOX, THE_PENCIL] {
        let Some(take) = HeardTake::of(path) else { continue };
        println!("{path}: {} hits", take.hits.len());
        for (onset, hit) in take.onsets_ms().iter().zip(&take.hits) {
            println!("{onset:.0} ms {hit:?}");
        }
    }
}

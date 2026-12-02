use std::time::{Duration, Instant};

use saw_engine::{SungNote, hear};

const TAKES: [&str; 2] = [
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/test-hum.wav"),
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/test-sung.wav"),
];
const TIMED_RUNS: usize = 20;
const UPDATE_MS: usize = 20;
const TAIL_SECONDS: [f32; 3] = [1.0, 2.0, 4.0];
const SAME_START_MS: f32 = 50.0;
const SAME_END_MS: f32 = 30.0;
const FULL_SCALE: f32 = 32_768.0;

struct Take {
    name: String,
    samples: Vec<f32>,
    rate: u32,
}

impl Take {
    fn seconds(&self) -> f32 {
        self.samples.len() as f32 / self.rate as f32
    }

    fn ms(&self, samples: usize) -> f32 {
        samples as f32 * 1_000.0 / self.rate as f32
    }

    fn samples_in_ms(&self, ms: f32) -> usize {
        (ms * self.rate as f32 / 1_000.0) as usize
    }
}

fn upsampled(samples: &[f32], factor: usize) -> Vec<f32> {
    samples
        .windows(2)
        .flat_map(|pair| (0..factor).map(move |k| pair[0] + (pair[1] - pair[0]) * k as f32 / factor as f32))
        .collect()
}

fn fastest_of(runs: usize, mut work: impl FnMut()) -> Duration {
    (0..runs)
        .map(|_| {
            let started = Instant::now();
            work();
            started.elapsed()
        })
        .min()
        .unwrap_or_default()
}

fn same_note(take: &Take, heard: &SungNote, finished: &SungNote) -> bool {
    take.ms(heard.start.abs_diff(finished.start)) <= SAME_START_MS && heard.pitch.round() == finished.pitch.round()
}

fn same_end(take: &Take, heard: &SungNote, finished: &SungNote) -> bool {
    same_note(take, heard, finished)
        && take.ms((heard.start + heard.length).abs_diff(finished.start + finished.length)) <= SAME_END_MS
}

fn settled_since(moments: &[(usize, Vec<SungNote>)], holds: impl Fn(&[SungNote]) -> bool) -> Option<usize> {
    moments.iter().rev().take_while(|(_, notes)| holds(notes)).last().map(|(heard_at, _)| *heard_at)
}

fn growing(take: &Take, update: usize) -> Vec<(usize, Vec<SungNote>)> {
    (1..=take.samples.len() / update)
        .map(|n| n * update)
        .chain(std::iter::once(take.samples.len()))
        .map(|heard_at| (heard_at, hear(&take.samples[..heard_at], take.rate)))
        .collect()
}

fn tailing(take: &Take, update: usize, tail: usize) -> Vec<(usize, Vec<SungNote>)> {
    (1..=take.samples.len() / update)
        .map(|n| n * update)
        .map(|heard_at| {
            let from = heard_at.saturating_sub(tail);
            let notes = hear(&take.samples[from..heard_at], take.rate)
                .into_iter()
                .map(|note| SungNote { start: note.start + from, ..note })
                .collect();
            (heard_at, notes)
        })
        .collect()
}

fn delays(take: &Take, finished: &[SungNote], moments: &[(usize, Vec<SungNote>)]) -> (Vec<f32>, Vec<f32>) {
    let starts = finished
        .iter()
        .filter_map(|note| {
            let since = settled_since(moments, |notes| notes.iter().any(|heard| same_note(take, heard, note)))?;
            Some(take.ms(since) - take.ms(note.start))
        })
        .collect();
    let ends = finished
        .iter()
        .filter_map(|note| {
            let since = settled_since(moments, |notes| notes.iter().any(|heard| same_end(take, heard, note)))?;
            Some(take.ms(since) - take.ms(note.start + note.length))
        })
        .collect();
    (starts, ends)
}

fn first_seen(take: &Take, finished: &[SungNote], moments: &[(usize, Vec<SungNote>)]) -> Vec<f32> {
    finished
        .iter()
        .filter_map(|note| {
            let seen = moments.iter().find(|(_, notes)| notes.iter().any(|heard| same_note(take, heard, note)))?;
            Some(take.ms(seen.0) - take.ms(note.start))
        })
        .collect()
}

fn summary(values: &[f32]) -> String {
    if values.is_empty() {
        return "none".into();
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    let at = |q: f32| sorted[((sorted.len() - 1) as f32 * q).round() as usize];
    format!("n {:>2}  min {:>5.0}  median {:>5.0}  p90 {:>5.0}  max {:>5.0} ms", sorted.len(), at(0.0), at(0.5), at(0.9), at(1.0))
}

fn report_cost(take: &Take) {
    let spent = fastest_of(TIMED_RUNS, || {
        std::hint::black_box(hear(std::hint::black_box(&take.samples), take.rate));
    });
    let per_second = spent.as_secs_f64() * 1_000.0 / f64::from(take.seconds());
    println!(
        "{:<24} {:>5.1} s at {:>5} Hz: hear {:>7.2} ms, {:>6.3} ms per second of audio, {:>5.0}x real time",
        take.name,
        take.seconds(),
        take.rate,
        spent.as_secs_f64() * 1_000.0,
        per_second,
        1_000.0 / per_second
    );
}

fn report_streaming(take: &Take) {
    let finished = hear(&take.samples, take.rate);
    let update = take.samples_in_ms(UPDATE_MS as f32);
    println!("{} ({} notes), re-heard every {UPDATE_MS} ms", take.name, finished.len());

    let started = Instant::now();
    let grown = growing(take, update);
    let grown_cost = started.elapsed();
    let (starts, ends) = delays(take, &finished, &grown);
    println!("  whole take so far, {} updates in {:.1} s", grown.len(), grown_cost.as_secs_f32());
    println!("    first seen after its start  {}", summary(&first_seen(take, &finished, &grown)));
    println!("    settled after its start     {}", summary(&starts));
    println!("    end settled after its end   {}", summary(&ends));

    for tail_seconds in TAIL_SECONDS {
        let tail = (tail_seconds * take.rate as f32) as usize;
        let window = &take.samples[..tail.min(take.samples.len())];
        let one_update = fastest_of(TIMED_RUNS, || {
            std::hint::black_box(hear(std::hint::black_box(window), take.rate));
        });
        let tailed = tailing(take, update, tail);
        let seen = first_seen(take, &finished, &tailed);
        let busy = one_update.as_secs_f64() * 1_000.0 / UPDATE_MS as f64 * 100.0;
        println!(
            "  last {tail_seconds} s only: {:.3} ms an update ({busy:.2}% of one core), {} of {} notes seen, first seen {}",
            one_update.as_secs_f64() * 1_000.0,
            seen.len(),
            finished.len(),
            summary(&seen)
        );
    }
}

fn mono_16_bit(path: &str) -> (Vec<f32>, u32) {
    let mut wav = hound::WavReader::open(path).expect("a fixture opens");
    let spec = wav.spec();
    assert_eq!((spec.channels, spec.bits_per_sample), (1, 16), "one channel of 16-bit samples");
    let samples = wav.samples::<i16>().map(|sample| f32::from(sample.expect("a fixture decodes")) / FULL_SCALE).collect();
    (samples, spec.sample_rate)
}

fn takes() -> Vec<Take> {
    TAKES
        .iter()
        .flat_map(|path| {
            let (mono, rate) = mono_16_bit(path);
            let name = std::path::Path::new(path).file_stem().unwrap().to_string_lossy().into_owned();
            [
                Take { name: format!("{name} (as recorded)"), samples: mono.clone(), rate },
                Take { name: format!("{name} (3x upsampled)"), samples: upsampled(&mono, 3), rate: rate * 3 },
            ]
        })
        .collect()
}

fn print_notes(take: &Take) {
    for note in hear(&take.samples, take.rate) {
        println!("{} {:>6.0} {:>6.0} {:>3.0}", take.name, take.ms(note.start), take.ms(note.length), note.pitch.round());
    }
}

fn main() {
    let takes = takes();
    if std::env::args().any(|arg| arg == "--notes") {
        takes.iter().for_each(print_notes);
        return;
    }
    println!("== cost of one whole-take hearing, fastest of {TIMED_RUNS}");
    takes.iter().for_each(report_cost);
    if std::env::args().any(|arg| arg == "--cost-only") {
        return;
    }
    println!("\n== a streaming finder, simulated");
    takes.iter().filter(|take| take.rate <= 16_000).for_each(report_streaming);
}

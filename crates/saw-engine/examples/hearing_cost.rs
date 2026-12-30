use std::time::{Duration, Instant};

use saw_engine::{SungNote, hear, hear_analysed_at};

#[path = "../tests/all/made_voice.rs"]
mod made_voice;

const REAL_TAKES: [&str; 2] = [
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/real-takes/test-hum.wav"),
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/real-takes/test-sung.wav"),
];
const TIMED_RUNS: usize = 20;
const UPSAMPLED_BY: usize = 3;
const UPDATE_MS: f32 = 20.0;
const TAIL_SECONDS: [f32; 3] = [1.0, 2.0, 4.0];
const SAME_START_MS: f32 = 50.0;
const SAME_END_MS: f32 = 30.0;
const FULL_SCALE: f32 = 32_768.0;
const ANALYSIS_RATES: [u32; 2] = [16_000, 8_000];

struct Recording {
    name: String,
    samples: Vec<f32>,
    rate: u32,
    upsampled: bool,
}

impl Recording {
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

struct Moment {
    heard_at: usize,
    notes: Vec<SungNote>,
}

struct Cost {
    whole_take: Duration,
    per_second_ms: f32,
}

struct Delays {
    first_seen: Vec<f32>,
    start_settled: Vec<f32>,
    end_settled: Vec<f32>,
}

struct TailCost {
    seconds: f32,
    an_update: Duration,
    first_seen: Vec<f32>,
}

fn ms_of(duration: Duration) -> f32 {
    duration.as_secs_f32() * 1_000.0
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

fn fastest_hearing(samples: &[f32], hearing: impl Fn(&[f32]) -> Vec<SungNote>) -> Duration {
    fastest_of(TIMED_RUNS, || {
        std::hint::black_box(hearing(std::hint::black_box(samples)));
    })
}

fn same_note(recording: &Recording, heard: &SungNote, finished: &SungNote) -> bool {
    recording.ms(heard.start.abs_diff(finished.start)) <= SAME_START_MS && heard.pitch.round() == finished.pitch.round()
}

fn same_end(recording: &Recording, heard: &SungNote, finished: &SungNote) -> bool {
    same_note(recording, heard, finished)
        && recording.ms((heard.start + heard.length).abs_diff(finished.start + finished.length)) <= SAME_END_MS
}

fn update_points(recording: &Recording, update: usize) -> impl Iterator<Item = usize> {
    (1..=recording.samples.len() / update).map(move |n| n * update)
}

fn growing(recording: &Recording, update: usize) -> Vec<Moment> {
    update_points(recording, update)
        .chain(std::iter::once(recording.samples.len()))
        .map(|heard_at| Moment { heard_at, notes: hear(&recording.samples[..heard_at], recording.rate) })
        .collect()
}

fn tailing(recording: &Recording, update: usize, tail: usize) -> Vec<Moment> {
    update_points(recording, update)
        .map(|heard_at| {
            let from = heard_at.saturating_sub(tail);
            let notes = hear(&recording.samples[from..heard_at], recording.rate)
                .into_iter()
                .map(|note| SungNote { start: note.start + from, ..note })
                .collect();
            Moment { heard_at, notes }
        })
        .collect()
}

fn settled_since(moments: &[Moment], holds: impl Fn(&[SungNote]) -> bool) -> Option<usize> {
    moments.iter().rev().take_while(|moment| holds(&moment.notes)).last().map(|moment| moment.heard_at)
}

fn first_since(moments: &[Moment], holds: impl Fn(&[SungNote]) -> bool) -> Option<usize> {
    moments.iter().find(|moment| holds(&moment.notes)).map(|moment| moment.heard_at)
}

fn delays_after(
    recording: &Recording,
    finished: &[SungNote],
    when: impl Fn(&dyn Fn(&[SungNote]) -> bool) -> Option<usize>,
    matches: fn(&Recording, &SungNote, &SungNote) -> bool,
    reference: fn(&SungNote) -> usize,
) -> Vec<f32> {
    finished
        .iter()
        .filter_map(|note| {
            let since = when(&|notes: &[SungNote]| notes.iter().any(|heard| matches(recording, heard, note)))?;
            Some(recording.ms(since) - recording.ms(reference(note)))
        })
        .collect()
}

fn note_start(note: &SungNote) -> usize {
    note.start
}

fn note_end(note: &SungNote) -> usize {
    note.start + note.length
}

fn first_seen(recording: &Recording, finished: &[SungNote], moments: &[Moment]) -> Vec<f32> {
    delays_after(recording, finished, |holds| first_since(moments, holds), same_note, note_start)
}

fn delays(recording: &Recording, finished: &[SungNote], moments: &[Moment]) -> Delays {
    Delays {
        first_seen: first_seen(recording, finished, moments),
        start_settled: delays_after(recording, finished, |holds| settled_since(moments, holds), same_note, note_start),
        end_settled: delays_after(recording, finished, |holds| settled_since(moments, holds), same_end, note_end),
    }
}

fn cost(recording: &Recording, analysis_rate: u32) -> Cost {
    let whole_take = fastest_hearing(&recording.samples, |samples| hear_analysed_at(samples, recording.rate, analysis_rate));
    Cost { whole_take, per_second_ms: ms_of(whole_take) / recording.seconds() }
}

fn tail_cost(recording: &Recording, finished: &[SungNote], update: usize, seconds: f32) -> TailCost {
    let tail = (seconds * recording.rate as f32) as usize;
    let an_update = fastest_hearing(&recording.samples[..tail.min(recording.samples.len())], |samples| hear(samples, recording.rate));
    TailCost { seconds, an_update, first_seen: first_seen(recording, finished, &tailing(recording, update, tail)) }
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

fn report_cost(recording: &Recording, analysis_rate: u32) {
    let Cost { whole_take, per_second_ms } = cost(recording, analysis_rate);
    println!(
        "{:<24} {:>5.1} s at {:>5} Hz, analysed at {:>5} Hz: hear {:>7.2} ms, {:>6.3} ms per second of audio, {:>5.0}x real time",
        recording.name,
        recording.seconds(),
        recording.rate,
        analysis_rate,
        ms_of(whole_take),
        per_second_ms,
        1_000.0 / per_second_ms
    );
}

fn report_streaming(recording: &Recording) {
    let finished = hear(&recording.samples, recording.rate);
    let update = recording.samples_in_ms(UPDATE_MS);
    println!("{} ({} notes), re-heard every {UPDATE_MS} ms", recording.name, finished.len());

    let started = Instant::now();
    let grown = growing(recording, update);
    let took = started.elapsed();
    let Delays { first_seen, start_settled, end_settled } = delays(recording, &finished, &grown);
    println!("  whole take so far, {} updates in {:.1} s", grown.len(), took.as_secs_f32());
    println!("    first seen after its start  {}", summary(&first_seen));
    println!("    settled after its start     {}", summary(&start_settled));
    println!("    end settled after its end   {}", summary(&end_settled));

    for TailCost { seconds, an_update, first_seen } in
        TAIL_SECONDS.map(|seconds| tail_cost(recording, &finished, update, seconds))
    {
        println!(
            "  last {seconds} s only: {:.3} ms an update ({:.2}% of one core), {} of {} notes seen, first seen {}",
            ms_of(an_update),
            ms_of(an_update) / UPDATE_MS * 100.0,
            first_seen.len(),
            finished.len(),
            summary(&first_seen)
        );
    }
}

fn report_notes(recording: &Recording, analysis_rate: u32) {
    for note in hear_analysed_at(&recording.samples, recording.rate, analysis_rate) {
        println!(
            "{} at {analysis_rate} Hz {:>6.0} {:>6.0} {:>3.0}",
            recording.name,
            recording.ms(note.start),
            recording.ms(note.length),
            note.pitch.round()
        );
    }
}

fn mono_16_bit(path: &str) -> (Vec<f32>, u32) {
    let mut wav = hound::WavReader::open(path).expect("a take opens");
    let spec = wav.spec();
    assert_eq!((spec.channels, spec.bits_per_sample), (1, 16), "one channel of 16-bit samples");
    let samples = wav.samples::<i16>().map(|sample| f32::from(sample.expect("a take decodes")) / FULL_SCALE).collect();
    (samples, spec.sample_rate)
}

fn made_takes() -> Vec<(String, Vec<f32>, u32)> {
    vec![
        ("made hum".to_owned(), made_voice::the_made_hum(), made_voice::VOICE_RATE),
        ("made sung take".to_owned(), made_voice::the_made_sung_take(), made_voice::VOICE_RATE),
    ]
}

fn real_takes_on_this_mac() -> Vec<(String, Vec<f32>, u32)> {
    REAL_TAKES
        .iter()
        .filter(|path| std::path::Path::new(path).exists())
        .map(|path| {
            let (mono, rate) = mono_16_bit(path);
            let name = std::path::Path::new(path).file_stem().expect("a take has a name").to_string_lossy().into_owned();
            (name, mono, rate)
        })
        .collect()
}

fn recordings() -> Vec<Recording> {
    made_takes()
        .into_iter()
        .chain(real_takes_on_this_mac())
        .flat_map(|(name, mono, rate)| {
            [
                Recording { name: name.clone(), samples: mono.clone(), rate, upsampled: false },
                Recording {
                    name: format!("{name} ({UPSAMPLED_BY}x upsampled)"),
                    samples: upsampled(&mono, UPSAMPLED_BY),
                    rate: rate * UPSAMPLED_BY as u32,
                    upsampled: true,
                },
            ]
        })
        .collect()
}

fn main() {
    let recordings = recordings();
    let asked = |flag: &str| std::env::args().any(|arg| arg == flag);
    if asked("--notes") {
        ANALYSIS_RATES.iter().for_each(|&rate| recordings.iter().for_each(|recording| report_notes(recording, rate)));
        return;
    }
    println!("== cost of one whole-take hearing, fastest of {TIMED_RUNS}");
    ANALYSIS_RATES.iter().for_each(|&rate| recordings.iter().for_each(|recording| report_cost(recording, rate)));
    if asked("--cost-only") {
        return;
    }
    println!("\n== a streaming finder, simulated");
    recordings.iter().filter(|recording| !recording.upsampled).for_each(report_streaming);
}

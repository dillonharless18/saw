use std::path::PathBuf;

use saw_core::{Project, TimeSignature};
use saw_engine::{Effect, Filter, FilterMode, FilterSetting, Metronome, Sequence, Stereo, Transport, Wobble, WobbleRate, WobbleShape, create_engine, render_offline};

const SMALL_FILE_SAMPLE_RATE: u32 = 16_000;
const MONO: usize = 1;
const A_BLOCK: usize = 256;
const ACROSS_MACHINES_TOLERANCE: f32 = 1e-3;
const UPDATE_GOLDEN: &str = "UPDATE_GOLDEN";
const AFTER_AN_INTENDED_CHANGE: &str = "if the sound was meant to change, listen, then regenerate with UPDATE_GOLDEN=1 cargo nextest run --workspace -E 'package(saw-engine) & binary(all) & test(/^golden::/)'";
const DEMO_TWO_BARS: &str = "demo_two_bars.i16";
const AN_EIGHTH_WOBBLE_AT_140: &str = "filter_wobble_an_eighth_at_140.i16";
const WOBBLE_TEMPO: f64 = 140.0;
const LOW_SAW_HZ: f32 = 55.0;
const LOW_SAW: f32 = 0.3;
const SECONDS_A_MINUTE: f64 = 60.0;
const QUARTERS_A_BAR: f64 = 4.0;
const AN_EIGHTH_WOBBLE: FilterSetting =
    FilterSetting { mode: FilterMode::LowPass, cutoff_hz: 3_000.0, resonance: 0.5, wobble: Wobble { rate: WobbleRate::Eighth, depth: 0.6, shape: WobbleShape::Sine } };

fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name)
}

fn render_demo_two_bars() -> Vec<f32> {
    let project = Project::demo();
    let (_, loop_end) = project.loop_range();
    let frames = project.frame_at_tick(loop_end, SMALL_FILE_SAMPLE_RATE) as usize;
    render(&project, frames)
}

fn render(project: &Project, frames: usize) -> Vec<f32> {
    render_offline(Sequence::from_project(project, SMALL_FILE_SAMPLE_RATE), SMALL_FILE_SAMPLE_RATE, frames)
}

fn to_i16_bytes(samples: &[f32]) -> Vec<u8> {
    samples
        .iter()
        .flat_map(|s| ((s.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16).to_le_bytes())
        .collect()
}

fn from_i16_bytes(bytes: &[u8]) -> Vec<f32> {
    bytes.as_chunks::<2>().0.iter().map(|pair| i16::from_le_bytes(*pair) as f32 / i16::MAX as f32).collect()
}

fn the_golden_file(name: &str) -> Vec<f32> {
    let path = golden_path(name);
    let Ok(bytes) = std::fs::read(&path) else {
        panic!("no golden file at {}; run with UPDATE_GOLDEN=1 to record it", path.display());
    };
    from_i16_bytes(&bytes)
}

fn worst_difference(golden: &[f32], rendered: &[f32]) -> f32 {
    golden.iter().zip(rendered).map(|(g, r)| (g - r).abs()).fold(0.0f32, f32::max)
}

fn matches_the_golden_file(name: &str, rendered: &[f32]) {
    if std::env::var_os(UPDATE_GOLDEN).is_some() {
        std::fs::write(golden_path(name), to_i16_bytes(rendered)).expect("write golden file");
        return;
    }

    let golden = the_golden_file(name);
    assert_eq!(golden.len(), rendered.len(), "{name}: render length changed; {AFTER_AN_INTENDED_CHANGE}");
    let worst = worst_difference(&golden, rendered);
    assert!(worst <= ACROSS_MACHINES_TOLERANCE, "{name}: render differs from golden by up to {worst}; {AFTER_AN_INTENDED_CHANGE}");
}

#[test]
fn demo_render_matches_the_golden_file() {
    matches_the_golden_file(DEMO_TWO_BARS, &render_demo_two_bars());
}

fn a_bar_of_a_low_saw_through(setting: FilterSetting) -> Vec<f32> {
    let frames = (QUARTERS_A_BAR * SECONDS_A_MINUTE / WOBBLE_TEMPO * f64::from(SMALL_FILE_SAMPLE_RATE)) as usize;
    let mut saw: Vec<Stereo> = (0..frames).map(|frame| Stereo::centred(LOW_SAW * (2.0 * (LOW_SAW_HZ * frame as f32 / SMALL_FILE_SAMPLE_RATE as f32).fract() - 1.0))).collect();
    let mut filter = Filter::at(SMALL_FILE_SAMPLE_RATE, setting);
    for (at, run) in saw.chunks_mut(A_BLOCK).enumerate() {
        filter.told(Transport { playing: true, frame: (at * A_BLOCK) as u64, tempo_bpm: WOBBLE_TEMPO, meter: TimeSignature::new(4, 4), looped: None });
        filter.process(run);
    }
    saw.iter().map(|frame| frame.left).collect()
}

#[test]
fn a_bar_of_a_low_saw_through_saws_filter_wobbling_in_eighths_at_140_bpm_matches_its_golden_file() {
    let wobbling = a_bar_of_a_low_saw_through(AN_EIGHTH_WOBBLE);
    let still = a_bar_of_a_low_saw_through(FilterSetting { wobble: Wobble::AS_ADDED, ..AN_EIGHTH_WOBBLE });

    assert!(worst_difference(&wobbling, &still) > 0.05, "the wobble is heard");
    matches_the_golden_file(AN_EIGHTH_WOBBLE_AT_140, &wobbling);
}

#[test]
fn the_golden_file_is_two_bars_at_110_bpm_kept_small_at_a_low_rate() {
    let seconds = render_demo_two_bars().len() as f32 / SMALL_FILE_SAMPLE_RATE as f32;

    assert!((seconds - 4.4).abs() < 0.05, "{seconds} s");
}

#[test]
fn the_tolerance_across_machines_is_about_33_steps_of_16_bit_audio() {
    assert_eq!((ACROSS_MACHINES_TOLERANCE * i16::MAX as f32).round(), 33.0);
}

#[test]
fn an_offline_render_is_the_frames_asked_for_and_a_shorter_one_is_the_start_of_a_longer_one() {
    let frames_ending_in_a_short_block = 1_000;
    let longer = render(&Project::demo(), frames_ending_in_a_short_block * 3);
    let shorter = render(&Project::demo(), frames_ending_in_a_short_block);

    assert!(shorter.iter().any(|&s| s != 0.0), "the demo sounds from its first beat");
    assert_eq!(shorter.len(), frames_ending_in_a_short_block);
    assert_eq!(longer.len(), frames_ending_in_a_short_block * 3);
    assert_eq!(shorter[..], longer[..frames_ending_in_a_short_block]);
}

#[test]
fn played_live_with_the_metronome_switched_on_and_then_off_the_demo_still_matches_the_golden_file() {
    let project = Project::demo();
    let golden = the_golden_file(DEMO_TWO_BARS);
    let (mut handle, mut processor) = create_engine(SMALL_FILE_SAMPLE_RATE);
    handle.metronome(Metronome::On);
    handle.metronome(Metronome::Off);
    handle.load(Sequence::from_project(&project, SMALL_FILE_SAMPLE_RATE));
    handle.play();

    let mut rendered = vec![0.0; golden.len()];
    for block in rendered.chunks_mut(A_BLOCK) {
        processor.process(block, MONO);
    }

    let worst = worst_difference(&golden, &rendered);
    assert!(worst <= ACROSS_MACHINES_TOLERANCE, "with the metronome off the render differs from golden by up to {worst}");
}

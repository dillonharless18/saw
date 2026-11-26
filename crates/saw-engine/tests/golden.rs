use std::path::PathBuf;

use saw_core::Project;
use saw_engine::{Sequence, render_offline};

const SMALL_FILE_SAMPLE_RATE: u32 = 16_000;
const ACROSS_MACHINES_TOLERANCE: f32 = 1e-3;
const UPDATE_GOLDEN: &str = "UPDATE_GOLDEN";
const AFTER_AN_INTENDED_CHANGE: &str =
    "if the sound was meant to change, listen, then regenerate with UPDATE_GOLDEN=1 cargo test -p saw-engine --test golden";

fn golden_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/demo_two_bars.i16")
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
    bytes
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / i16::MAX as f32)
        .collect()
}

#[test]
fn demo_render_matches_the_golden_file() {
    let rendered = render_demo_two_bars();
    let path = golden_path();

    if std::env::var_os(UPDATE_GOLDEN).is_some() {
        std::fs::write(&path, to_i16_bytes(&rendered)).expect("write golden file");
        return;
    }
    let Ok(bytes) = std::fs::read(&path) else {
        panic!("no golden file at {}; run with UPDATE_GOLDEN=1 to record it", path.display());
    };

    let golden = from_i16_bytes(&bytes);
    assert_eq!(golden.len(), rendered.len(), "render length changed; {AFTER_AN_INTENDED_CHANGE}");
    let worst = golden
        .iter()
        .zip(&rendered)
        .map(|(g, r)| (g - r).abs())
        .fold(0.0f32, f32::max);
    assert!(worst <= ACROSS_MACHINES_TOLERANCE, "render differs from golden by up to {worst}; {AFTER_AN_INTENDED_CHANGE}");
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

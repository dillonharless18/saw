//! Golden-file snapshot of an offline render.
//!
//! This guards against *unintended changes* to the sound. It cannot prove the
//! first recording was right — the timing tests in `transport.rs` do that.
//! After an intended change to the sound, listen, then regenerate with:
//!   UPDATE_GOLDEN=1 cargo test -p saw-engine --test golden

use std::path::PathBuf;

use saw_core::Project;
use saw_engine::{Sequence, create_engine};

/// Low rate keeps the committed file small (2 bars at 110 bpm ≈ 4.4 s).
const SAMPLE_RATE: u32 = 16_000;
/// Tolerates float differences across machines; ≈ 33 steps of 16-bit audio.
const TOLERANCE: f32 = 1e-3;

fn golden_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/demo_two_bars.i16")
}

fn render_demo_two_bars() -> Vec<f32> {
    let project = Project::demo();
    let (_, loop_end) = project.loop_range();
    let frames = project.frame_at_tick(loop_end, SAMPLE_RATE) as usize;

    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    handle.play();

    let mut out = vec![0.0; frames];
    for block in out.chunks_mut(256) {
        processor.process(block, 1);
    }
    out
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

    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, to_i16_bytes(&rendered)).expect("write golden file");
        return;
    }
    let Ok(bytes) = std::fs::read(&path) else {
        panic!("no golden file at {}; run with UPDATE_GOLDEN=1 to record it", path.display());
    };

    let golden = from_i16_bytes(&bytes);
    assert_eq!(golden.len(), rendered.len(), "render length changed");
    let worst = golden
        .iter()
        .zip(&rendered)
        .map(|(g, r)| (g - r).abs())
        .fold(0.0f32, f32::max);
    assert!(worst <= TOLERANCE, "render differs from golden by up to {worst}");
}

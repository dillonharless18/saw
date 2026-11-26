use crate::{Sequence, create_engine};

const OFFLINE_BLOCK_FRAMES: usize = 256;
const MONO: usize = 1;

pub fn render_offline(sequence: Sequence, sample_rate: u32, frames: usize) -> Vec<f32> {
    let (mut handle, mut processor) = create_engine(sample_rate);
    handle.load(sequence);
    handle.play();

    let mut out = vec![0.0; frames];
    for block in out.chunks_mut(OFFLINE_BLOCK_FRAMES) {
        processor.process(block, MONO);
    }
    out
}

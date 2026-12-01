use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use rtrb::{Consumer, Producer, RingBuffer};

use crate::refused::{MicState, RefusalCheck};
use crate::when_heard::Moment;

const FRAMES_A_BLOCK_AT_LEAST: usize = 16;

#[derive(Debug, Clone, Copy)]
struct Stamp {
    at: Moment,
    kept: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CapturedBlock {
    pub captured_at: Moment,
    pub samples: Vec<f32>,
}

pub struct Capture {
    samples: Producer<f32>,
    stamps: Producer<Stamp>,
    dropped: Arc<AtomicU64>,
}

pub struct Captured {
    samples: Consumer<f32>,
    stamps: Consumer<Stamp>,
    dropped: Arc<AtomicU64>,
    refusal: RefusalCheck,
}

pub fn voice_ring(capacity: usize, sample_rate: u32) -> (Capture, Captured) {
    let (samples_in, samples_out) = RingBuffer::new(capacity);
    let (stamps_in, stamps_out) = RingBuffer::new(capacity.div_ceil(FRAMES_A_BLOCK_AT_LEAST).max(1));
    let dropped = Arc::new(AtomicU64::new(0));
    (
        Capture { samples: samples_in, stamps: stamps_in, dropped: Arc::clone(&dropped) },
        Captured { samples: samples_out, stamps: stamps_out, dropped, refusal: RefusalCheck::at(sample_rate) },
    )
}

fn mono(frame: &[f32]) -> f32 {
    frame.iter().sum::<f32>() / frame.len() as f32
}

impl Capture {
    pub fn take(&mut self, interleaved: &[f32], channels: usize, at: Moment) {
        let frames = interleaved.chunks_exact(channels.max(1));
        let in_the_block = frames.len();
        let kept = if self.stamps.is_full() { 0 } else { in_the_block.min(self.samples.slots()) };
        if kept > 0 {
            self.keep(frames.map(mono), kept, at);
        }
        self.count_dropped(in_the_block - kept);
    }

    fn keep(&mut self, mono_frames: impl Iterator<Item = f32>, kept: usize, at: Moment) {
        if let Ok(chunk) = self.samples.write_chunk_uninit(kept) {
            chunk.fill_from_iter(mono_frames);
        }
        let _room_was_checked_before_the_samples_were_kept = self.stamps.push(Stamp { at, kept });
    }

    fn count_dropped(&self, samples: usize) {
        if samples > 0 {
            self.dropped.fetch_add(samples as u64, Ordering::Relaxed);
        }
    }
}

impl Captured {
    pub fn read(&mut self) -> Vec<CapturedBlock> {
        let mut blocks = Vec::with_capacity(self.stamps.slots());
        while let Ok(stamp) = self.stamps.pop() {
            let samples = self.samples_of(stamp);
            self.refusal = self.refusal.after(&samples);
            blocks.push(CapturedBlock { captured_at: stamp.at, samples });
        }
        blocks
    }

    fn samples_of(&mut self, stamp: Stamp) -> Vec<f32> {
        self.samples.read_chunk(stamp.kept).map(|chunk| chunk.into_iter().collect()).unwrap_or_default()
    }

    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    pub fn mic(&self) -> MicState {
        self.refusal.state()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 16_000;
    const MONO: usize = 1;
    const STEREO: usize = 2;

    fn at(nanos: u64) -> Moment {
        Moment::from_nanos(nanos)
    }

    fn samples_read(captured: &mut Captured) -> Vec<f32> {
        captured.read().into_iter().flat_map(|block| block.samples).collect()
    }

    #[test]
    fn each_frame_of_a_stereo_block_is_the_mean_of_its_two_sides() {
        let (mut capture, mut captured) = voice_ring(64, RATE);

        capture.take(&[0.5, 0.25, -1.0, 1.0, 0.0, -0.5], STEREO, at(7));

        assert_eq!(captured.read(), vec![CapturedBlock { captured_at: at(7), samples: vec![0.375, 0.0, -0.25] }]);
    }

    #[test]
    fn a_frame_short_of_its_channels_at_the_end_of_a_block_is_left_out() {
        let (mut capture, mut captured) = voice_ring(64, RATE);

        capture.take(&[0.5, 0.5, 0.25], STEREO, at(7));

        assert_eq!(samples_read(&mut captured), vec![0.5]);
    }

    #[test]
    fn a_full_ring_keeps_what_fits_and_counts_the_rest_as_dropped() {
        let (mut capture, mut captured) = voice_ring(64, RATE);
        let block: Vec<f32> = (0..40).map(|n| n as f32).collect();

        capture.take(&block, MONO, at(1));
        capture.take(&block, MONO, at(2));
        capture.take(&block, MONO, at(3));

        let blocks = captured.read();
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].samples, block);
        assert_eq!(blocks[1], CapturedBlock { captured_at: at(2), samples: block[..24].to_vec() });
        assert_eq!(captured.dropped(), 16 + 40);
    }

    #[test]
    fn a_ring_read_from_has_room_again() {
        let (mut capture, mut captured) = voice_ring(64, RATE);
        let block = vec![0.5; 64];

        capture.take(&block, MONO, at(1));
        assert_eq!(captured.read().len(), 1);
        capture.take(&block, MONO, at(2));

        assert_eq!(captured.read(), vec![CapturedBlock { captured_at: at(2), samples: block }]);
        assert_eq!(captured.dropped(), 0);
    }

    #[test]
    fn with_no_room_left_to_stamp_a_block_the_whole_block_is_dropped() {
        let (mut capture, mut captured) = voice_ring(64, RATE);

        for n in 0..5 {
            capture.take(&[n as f32], MONO, at(n));
        }

        assert_eq!(samples_read(&mut captured), vec![0.0, 1.0, 2.0, 3.0]);
        assert_eq!(captured.dropped(), 1);
    }

    #[test]
    fn a_ring_nobody_reads_never_holds_up_the_capture() {
        let (mut capture, captured) = voice_ring(256, RATE);
        let block = vec![0.25; 512];

        for n in 0..10_000 {
            capture.take(&block, STEREO, at(n));
        }

        assert_eq!(captured.dropped(), 10_000 * 256 - 256);
    }

    #[test]
    fn what_is_read_is_heard_for_a_refused_mic() {
        let (mut capture, mut captured) = voice_ring(16_000, RATE);
        capture.take(&vec![0.0; 8_000], MONO, at(0));
        assert_eq!(captured.mic(), MicState::StillListening);

        captured.read();

        assert_eq!(captured.mic(), MicState::Refused);
    }
}

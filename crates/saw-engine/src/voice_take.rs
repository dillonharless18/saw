use std::ops::Range;

use saw_core::{PlacedHit, PlacedSungNote};

use crate::beatbox::{Hit, hits};
use crate::capture::CapturedBlock;
use crate::hum::{Heard, SungNote, hear, hear_latest};
use crate::wav::MonoSound;
use crate::when_heard::{Moment, WhenHeard};

const PASS_BREAK_DIVISOR: u64 = 10;
const LATELY_DIVISOR: u32 = 10;

#[derive(Debug, Clone, PartialEq)]
pub struct SungPass {
    start_frame: u64,
    samples: Vec<f32>,
    rates: Rates,
}

pub fn sung_in_frames(blocks: &[CapturedBlock], mic_rate: u32, anchors: &[WhenHeard], cycle: Range<u64>) -> Vec<Vec<PlacedSungNote>> {
    passes_sung(blocks, mic_rate, anchors, cycle).iter().map(SungPass::heard).collect()
}

pub fn heard_lately(blocks: &[CapturedBlock], mic_rate: u32) -> Heard {
    let wanted = (mic_rate / LATELY_DIVISOR) as usize;
    let mut lately: Vec<f32> = blocks.iter().rev().flat_map(|block| block.samples.iter().rev()).take(wanted).copied().collect();
    lately.reverse();
    hear_latest(&lately, mic_rate)
}

pub fn passes_sung(blocks: &[CapturedBlock], mic_rate: u32, anchors: &[WhenHeard], cycle: Range<u64>) -> Vec<SungPass> {
    let Some(output_rate) = anchors.first().map(|anchor| anchor.sample_rate) else { return Vec::new() };
    passes(blocks, anchors, &cycle, Rates { mic: mic_rate, output: output_rate })
}

pub fn after_the_count_in<'a>(blocks: &'a [CapturedBlock], anchors: &[WhenHeard], held_at: u64) -> &'a [CapturedBlock] {
    let Some(first) = anchors.first() else { return &[] };
    let held_at = i64::try_from(held_at).unwrap_or(i64::MAX);
    let counted_in = blocks.partition_point(|block| first.frame_at(block.captured_at) < held_at);
    &blocks[counted_in..]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rates {
    mic: u32,
    output: u32,
}

impl Rates {
    fn as_output_frames(self, mic_samples: usize) -> u64 {
        mic_samples as u64 * u64::from(self.output) / u64::from(self.mic.max(1))
    }

    fn as_mic_samples(self, output_frames: u64) -> usize {
        usize::try_from(output_frames * u64::from(self.mic) / u64::from(self.output.max(1))).unwrap_or(usize::MAX)
    }
}

impl SungPass {
    pub fn heard(&self) -> Vec<PlacedSungNote> {
        hear(&self.samples, self.rates.mic)
            .into_iter()
            .map(|SungNote { start, length, pitch, loudness }| PlacedSungNote {
                start_frame: self.start_frame + self.rates.as_output_frames(start),
                end_frame: self.start_frame + self.rates.as_output_frames(start + length),
                pitch,
                loudness,
            })
            .collect()
    }

    pub fn hits_heard(&self) -> Vec<PlacedHit> {
        self.hits_heard_with_clips().into_iter().map(|(placed, _)| placed).collect()
    }

    pub fn hits_heard_with_clips(&self) -> Vec<(PlacedHit, MonoSound)> {
        hits(&self.samples, self.rates.mic)
            .into_iter()
            .map(|Hit { start, length, loudness, sound }| {
                let placed = PlacedHit { start_frame: self.start_frame + self.rates.as_output_frames(start), loudness, sound };
                let clip = self.samples.get(start..(start + length).min(self.samples.len())).unwrap_or_default();
                (placed, MonoSound { samples: clip.to_vec(), rate: self.rates.mic })
            })
            .collect()
    }

    fn end(&self) -> u64 {
        self.start_frame + self.rates.as_output_frames(self.samples.len())
    }
}

fn passes(blocks: &[CapturedBlock], anchors: &[WhenHeard], cycle: &Range<u64>, rates: Rates) -> Vec<SungPass> {
    let most_out_of_step = u64::from(rates.output) / PASS_BREAK_DIVISOR;
    blocks.iter().fold(Vec::new(), |mut passes: Vec<SungPass>, block| {
        let frame = frame_heard_at(anchors, block.captured_at, cycle);
        match passes.last_mut() {
            Some(pass) if frame.abs_diff(pass.end()) <= most_out_of_step => {
                let gap = frame.saturating_sub(pass.end());
                pass.samples.extend(std::iter::repeat_n(0.0, rates.as_mic_samples(gap)));
                pass.samples.extend_from_slice(&block.samples);
            }
            _ => passes.push(SungPass { start_frame: frame, samples: block.samples.clone(), rates }),
        }
        passes
    })
}

fn frame_heard_at(anchors: &[WhenHeard], moment: Moment, cycle: &Range<u64>) -> u64 {
    let anchor = anchors.iter().rev().find(|anchor| anchor.at <= moment).or(anchors.first()).expect("anchors are checked before placing");
    let frame = u64::try_from(anchor.frame_at(moment)).unwrap_or(0);
    let ran_past_the_cycle = anchor.frame < cycle.end && frame >= cycle.end && !cycle.is_empty();
    if ran_past_the_cycle { cycle.start + (frame - cycle.end) % (cycle.end - cycle.start) } else { frame }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIC_RATE: u32 = 16_000;
    const OUTPUT_RATE: u32 = 48_000;
    const BLOCK: usize = 160;
    const LOUD: f32 = 0.5;
    const A3_HZ: f32 = 220.0;
    const E4_HZ: f32 = 329.63;
    const A3: f32 = 57.0;
    const E4: f32 = 64.0;
    const START: Moment = Moment::from_nanos(1_000_000_000);
    const NO_CYCLE: Range<u64> = 0..u64::MAX;
    const NEAR: u64 = OUTPUT_RATE as u64 / 25;
    const THUMP_HZ: f32 = 60.0;
    const THUMP_DIES_AWAY_IN: f32 = 0.06;

    fn sine(hz: f32, seconds: f32) -> Vec<f32> {
        let count = (seconds * MIC_RATE as f32) as usize;
        (0..count).map(|n| LOUD * (std::f32::consts::TAU * hz * n as f32 / MIC_RATE as f32).sin()).collect()
    }

    fn silence(seconds: f32) -> Vec<f32> {
        vec![0.0; (seconds * MIC_RATE as f32) as usize]
    }

    fn in_blocks(samples: &[f32]) -> Vec<CapturedBlock> {
        samples
            .chunks(BLOCK)
            .enumerate()
            .map(|(index, chunk)| CapturedBlock { captured_at: START.after_samples((index * BLOCK) as u64, MIC_RATE), samples: chunk.to_vec() })
            .collect()
    }

    fn anchor(seconds_after_start: f32, frame: u64) -> WhenHeard {
        let at = START.after_samples((seconds_after_start * MIC_RATE as f32) as u64, MIC_RATE);
        WhenHeard { at, frame, sample_rate: OUTPUT_RATE }
    }

    fn output_frames(seconds: f32) -> u64 {
        (seconds * OUTPUT_RATE as f32) as u64
    }

    fn assert_near(heard: &PlacedSungNote, start_frame: u64, pitch: f32) {
        assert!(heard.start_frame.abs_diff(start_frame) <= NEAR, "starts at {} not near {start_frame}", heard.start_frame);
        assert!((heard.pitch - pitch).abs() < 0.5, "pitch {} is not {pitch}", heard.pitch);
    }

    #[test]
    fn a_hum_lands_at_the_frame_heard_when_it_was_sung() {
        let take = [silence(0.25), sine(A3_HZ, 0.5), silence(0.25)].concat();
        let anchors = [anchor(0.0, output_frames(1.0))];

        let sung = sung_in_frames(&in_blocks(&take), MIC_RATE, &anchors, NO_CYCLE).concat();

        assert_eq!(sung.len(), 1, "{sung:?}");
        assert_near(&sung[0], output_frames(1.25), A3);
        assert!(sung[0].end_frame.abs_diff(output_frames(1.75)) <= NEAR, "ends at {}", sung[0].end_frame);
    }

    fn thump(seconds: f32) -> Vec<f32> {
        let count = (seconds * MIC_RATE as f32) as usize;
        (0..count)
            .map(|n| {
                let at = n as f32 / MIC_RATE as f32;
                LOUD * (std::f32::consts::TAU * THUMP_HZ * at).sin() * (-at / THUMP_DIES_AWAY_IN).exp()
            })
            .collect()
    }

    #[test]
    fn a_beatbox_hit_lands_at_the_frame_heard_when_it_was_made() {
        let take = [silence(0.25), thump(0.3), silence(0.45), thump(0.3), silence(0.2)].concat();
        let anchors = [anchor(0.0, output_frames(1.0))];

        let passes = passes_sung(&in_blocks(&take), MIC_RATE, &anchors, NO_CYCLE);
        let hit = passes.iter().flat_map(SungPass::hits_heard).collect::<Vec<_>>();

        assert_eq!(hit.len(), 2, "{hit:?}");
        assert!(hit[0].start_frame.abs_diff(output_frames(1.25)) <= NEAR, "starts at {}", hit[0].start_frame);
        assert!(hit[1].start_frame.abs_diff(output_frames(2.0)) <= NEAR, "starts at {}", hit[1].start_frame);
        assert!(hit.iter().all(|hit| hit.loudness > 0.0 && hit.sound.low_share > 0.9), "{hit:?}");
    }

    #[test]
    fn each_beatbox_hit_comes_with_its_clip_at_the_mic_rate() {
        let take = [silence(0.25), thump(0.3), silence(0.45)].concat();
        let anchors = [anchor(0.0, output_frames(1.0))];

        let passes = passes_sung(&in_blocks(&take), MIC_RATE, &anchors, NO_CYCLE);
        let heard = passes.iter().flat_map(SungPass::hits_heard_with_clips).collect::<Vec<_>>();

        assert_eq!(heard.len(), 1, "{heard:?}");
        let (_, clip) = &heard[0];
        assert_eq!(clip.rate, MIC_RATE);
        let seconds = clip.samples.len() as f32 / MIC_RATE as f32;
        assert!(seconds > 0.05 && seconds <= 0.75, "{seconds}");
        assert!(clip.samples.iter().any(|sample| sample.abs() > LOUD / 2.0));
    }

    #[test]
    fn a_capture_before_the_first_anchor_is_placed_back_from_it() {
        let take = [silence(0.25), sine(A3_HZ, 0.5), silence(0.25)].concat();
        let anchors = [anchor(0.5, output_frames(1.5))];

        let sung = sung_in_frames(&in_blocks(&take), MIC_RATE, &anchors, NO_CYCLE).concat();

        assert_near(&sung[0], output_frames(1.25), A3);
    }

    #[test]
    fn a_hum_across_a_cycle_wrap_is_two_passes_each_heard_and_placed_in_the_cycle_on_its_own() {
        let cycle = 0..output_frames(2.0);
        let take = [silence(0.5), sine(A3_HZ, 0.4), silence(0.3), sine(E4_HZ, 0.4), silence(0.4)].concat();
        let anchors = [anchor(0.0, output_frames(1.0)), anchor(1.5, output_frames(0.5))];

        let passes = sung_in_frames(&in_blocks(&take), MIC_RATE, &anchors, cycle);

        assert_eq!(passes.iter().map(Vec::len).collect::<Vec<_>>(), vec![1, 1], "{passes:?}");
        assert_near(&passes[0][0], output_frames(1.5), A3);
        assert_near(&passes[1][0], output_frames(0.2), E4);
    }

    #[test]
    fn blocks_dropped_from_the_ring_leave_the_notes_after_them_in_time() {
        let take = [silence(0.5), sine(A3_HZ, 0.5), silence(0.2)].concat();
        let mut blocks = in_blocks(&take);
        blocks.drain(10..20);
        let anchors = [anchor(0.0, 0)];

        let sung = sung_in_frames(&blocks, MIC_RATE, &anchors, NO_CYCLE).concat();

        assert_eq!(sung.len(), 1, "{sung:?}");
        assert_near(&sung[0], output_frames(0.5), A3);
    }

    #[test]
    fn what_was_heard_lately_is_the_last_pitch_sung_and_its_level() {
        let take = [sine(A3_HZ, 0.5), sine(E4_HZ, 0.3)].concat();

        let heard = heard_lately(&in_blocks(&take), MIC_RATE);

        assert!((heard.pitch.expect("a pitch") - E4).abs() < 0.5, "{heard:?}");
        assert!((heard.level - LOUD / 2f32.sqrt()).abs() < 0.05, "{heard:?}");
    }

    #[test]
    fn after_singing_stops_what_was_heard_lately_has_no_pitch() {
        let take = [sine(A3_HZ, 0.5), silence(0.3)].concat();

        assert_eq!(heard_lately(&in_blocks(&take), MIC_RATE).pitch, None);
    }

    #[test]
    fn with_nothing_captured_nothing_was_heard_lately() {
        assert_eq!(heard_lately(&[], MIC_RATE), Heard { pitch: None, level: 0.0 });
    }

    #[test]
    fn after_a_count_in_only_the_blocks_heard_from_the_frame_it_held_are_kept() {
        let held_at = output_frames(1.0);
        let blocks = in_blocks(&[sine(E4_HZ, 2.0), sine(A3_HZ, 0.5)].concat());
        let anchors = [anchor(2.25, held_at + output_frames(0.25))];

        let kept = after_the_count_in(&blocks, &anchors, held_at);

        assert_eq!(kept.len(), blocks.len() - 2 * MIC_RATE as usize / BLOCK);
        let sung = sung_in_frames(kept, MIC_RATE, &anchors, NO_CYCLE).concat();
        assert_eq!(sung.len(), 1, "{sung:?}");
        assert_near(&sung[0], held_at, A3);
    }

    #[test]
    fn after_a_count_in_blocks_placed_before_the_held_frame_by_a_later_wrap_are_kept() {
        let cycle = 0..output_frames(1.0);
        let held_at = output_frames(0.5);
        let blocks = in_blocks(&sine(A3_HZ, 1.0));
        let anchors = [anchor(0.0, held_at), anchor(0.5, 0)];

        assert_eq!(after_the_count_in(&blocks, &anchors, held_at).len(), blocks.len());
        assert_eq!(passes_sung(&blocks, MIC_RATE, &anchors, cycle).len(), 2);
    }

    #[test]
    fn after_a_count_in_with_no_anchor_yet_nothing_is_kept() {
        assert!(after_the_count_in(&in_blocks(&sine(A3_HZ, 0.5)), &[], 0).is_empty());
    }

    #[test]
    fn with_no_anchor_nothing_can_be_placed() {
        assert_eq!(sung_in_frames(&in_blocks(&sine(A3_HZ, 0.5)), MIC_RATE, &[], NO_CYCLE), Vec::<Vec<PlacedSungNote>>::new());
    }
}

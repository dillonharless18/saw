use std::convert::Infallible;

use saw_core::{Project, TrackId};

use crate::wav::rounds_to_zero_in_24_bits;
use crate::{AudioProcessor, AudioRegion, BusId, Effect, EngineHandle, Instrument, Sequence, Stereo, create_engine, end_frame_of};

const OFFLINE_BLOCK_FRAMES: usize = 256;
const MONO: usize = 1;

pub const RENDER_SAMPLE_RATE: u32 = 48_000;
const RING_OUT_CAP_SECONDS: usize = 4;
const RING_OUT_CAP: usize = RING_OUT_CAP_SECONDS * RENDER_SAMPLE_RATE as usize;

#[derive(Default)]
pub struct PlayingThrough {
    pub instruments: Vec<(TrackId, Box<dyn Instrument>)>,
    pub effects: Vec<(TrackId, Vec<Box<dyn Effect>>)>,
    pub bus_effects: Vec<(BusId, Vec<Box<dyn Effect>>)>,
    pub master_effects: Vec<Box<dyn Effect>>,
}

impl PlayingThrough {
    pub fn instruments(instruments: Vec<(TrackId, Box<dyn Instrument>)>) -> PlayingThrough {
        PlayingThrough { instruments, ..PlayingThrough::default() }
    }

    fn before_the_master(self) -> PlayingThrough {
        PlayingThrough { master_effects: Vec::new(), ..self }
    }

    pub fn handed_to(self, handle: &mut EngineHandle, processor: &mut AudioProcessor) {
        for (track, instrument) in self.instruments {
            handle.play_through(track, instrument);
            taken_in_full(handle, processor);
        }
        for (track, effects) in self.effects {
            handle.put_effects_on(track, effects);
            taken_in_full(handle, processor);
        }
        for (bus, effects) in self.bus_effects {
            handle.put_switched_effects_on_bus(bus, effects, &[]);
            taken_in_full(handle, processor);
        }
        handle.put_switched_effects_on_master(self.master_effects, &[]);
        taken_in_full(handle, processor);
    }
}

fn taken_in_full(handle: &mut EngineHandle, processor: &mut AudioProcessor) {
    processor.apply_pending_commands();
    while !handle.has_handed_everything_over() {
        handle.hand_over_what_waits();
        processor.apply_pending_commands();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Render {
    pub sample_rate: u32,
    pub frames: Vec<Stereo>,
}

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

pub fn render_to_the_end(project: &Project, regions: &[AudioRegion]) -> Render {
    render_to_the_end_through(project, regions, PlayingThrough::default())
}

pub fn render_to_the_end_through(project: &Project, regions: &[AudioRegion], through: PlayingThrough) -> Render {
    Render { sample_rate: RENDER_SAMPLE_RATE, frames: collected(|put| render_to_the_end_playing_through_into(project, regions, through, put)) }
}

pub fn render_to_the_end_playing_through_into<E>(
    project: &Project,
    regions: &[AudioRegion],
    through: PlayingThrough,
    put: impl FnMut(&[Stereo]) -> Result<(), E>,
) -> Result<u64, E> {
    rendered_into(Sequence::to_the_end_of(project, RENDER_SAMPLE_RATE, regions), through, put)
}

fn rendered(sequence: Sequence, through: PlayingThrough) -> Render {
    Render { sample_rate: RENDER_SAMPLE_RATE, frames: collected(|put| rendered_into(sequence, through, put)) }
}

#[derive(Clone, Copy, PartialEq)]
enum TheMaster {
    Limits,
    IsOpen,
}

fn playing_to_the_end(sequence: Sequence, through: PlayingThrough, master: TheMaster) -> (AudioProcessor, usize) {
    let (mut handle, mut processor) = create_engine(RENDER_SAMPLE_RATE);
    handle.note_the_routing_of(&sequence);
    through.handed_to(&mut handle, &mut processor);
    let end = sequence.cycle.end() as usize;
    if master == TheMaster::IsOpen {
        processor.open_the_master();
    }
    processor.play_at_full_level(sequence);
    (processor, end)
}

pub fn render_stem(project: &Project, track: TrackId, regions: &[AudioRegion]) -> Render {
    rendered(Sequence::for_a_stem(project, track, RENDER_SAMPLE_RATE, regions), PlayingThrough::default())
}

pub fn render_stem_into<E>(project: &Project, track: TrackId, regions: &[AudioRegion], put: impl FnMut(&[Stereo]) -> Result<(), E>) -> Result<u64, E> {
    render_stem_playing_through_into(project, track, regions, PlayingThrough::default(), put)
}

pub fn render_stem_playing_through_into<E>(
    project: &Project,
    track: TrackId,
    regions: &[AudioRegion],
    through: PlayingThrough,
    put: impl FnMut(&[Stereo]) -> Result<(), E>,
) -> Result<u64, E> {
    rendered_into(Sequence::for_a_stem(project, track, RENDER_SAMPLE_RATE, regions), through.before_the_master(), put)
}

pub fn render_bounce_playing_through_into<E>(
    project: &Project,
    track: TrackId,
    regions: &[AudioRegion],
    through: PlayingThrough,
    put: impl FnMut(&[Stereo]) -> Result<(), E>,
) -> Result<u64, E> {
    let sequence = Sequence::for_a_stem(&project.track_bounced(track), track, RENDER_SAMPLE_RATE, regions);
    rendered_past_the_master_into(sequence, through.before_the_master(), TheMaster::IsOpen, put)
}

fn rendered_into<E>(sequence: Sequence, through: PlayingThrough, put: impl FnMut(&[Stereo]) -> Result<(), E>) -> Result<u64, E> {
    rendered_past_the_master_into(sequence, through, TheMaster::Limits, put)
}

fn rendered_past_the_master_into<E>(sequence: Sequence, through: PlayingThrough, master: TheMaster, put: impl FnMut(&[Stereo]) -> Result<(), E>) -> Result<u64, E> {
    let (mut processor, end) = playing_to_the_end(sequence, through, master);
    past_what_the_master_holds_back(&mut processor);
    rung_out_into(|block| processor.render(block), end, RING_OUT_CAP, put).map(|frames| frames as u64)
}

pub fn most_frames_a_stem_runs(project: &Project) -> u64 {
    end_frame_of(project, RENDER_SAMPLE_RATE).saturating_add(RING_OUT_CAP as u64)
}

pub fn render_stems(project: &Project, tracks: &[TrackId], regions: &[AudioRegion]) -> Vec<Render> {
    let stems: Vec<Render> = tracks.iter().map(|&track| render_stem(project, track, regions)).collect();
    let longest = stems.iter().map(|stem| stem.frames.len()).max().unwrap_or(0);
    stems.into_iter().map(|stem| padded_with_silence(stem, longest)).collect()
}

fn padded_with_silence(mut render: Render, frames: usize) -> Render {
    render.frames.resize(frames, Stereo::SILENCE);
    render
}

fn collected<R>(render_into: impl FnOnce(&mut dyn FnMut(&[Stereo]) -> Result<(), Infallible>) -> Result<R, Infallible>) -> Vec<Stereo> {
    let mut frames = Vec::new();
    let Ok(_) = render_into(&mut |block| {
        frames.extend_from_slice(block);
        Ok(())
    });
    frames
}

fn past_what_the_master_holds_back(processor: &mut AudioProcessor) {
    let mut block = [Stereo::SILENCE; OFFLINE_BLOCK_FRAMES];
    let mut held_back = processor.master_latency() as usize;
    while held_back > 0 {
        let frames = OFFLINE_BLOCK_FRAMES.min(held_back);
        processor.render(&mut block[..frames]);
        held_back -= frames;
    }
}

fn rung_out_into<E>(mut render_block: impl FnMut(&mut [Stereo]), end: usize, cap: usize, mut put: impl FnMut(&[Stereo]) -> Result<(), E>) -> Result<usize, E> {
    let mut block = [Stereo::SILENCE; OFFLINE_BLOCK_FRAMES];
    let mut rendered = 0;
    let mut render_and_put = |frames: usize| {
        let block = &mut block[..frames];
        block.fill(Stereo::SILENCE);
        render_block(block);
        put(block).map(|()| is_silent(block))
    };
    while rendered < end {
        let frames = OFFLINE_BLOCK_FRAMES.min(end - rendered);
        render_and_put(frames)?;
        rendered += frames;
    }
    let last = end + cap;
    while rendered < last {
        let frames = OFFLINE_BLOCK_FRAMES.min(last - rendered);
        let silent = render_and_put(frames)?;
        rendered += frames;
        if silent {
            break;
        }
    }
    Ok(rendered)
}

fn is_silent(block: &[Stereo]) -> bool {
    block.iter().all(|frame| rounds_to_zero_in_24_bits(frame.left) && rounds_to_zero_in_24_bits(frame.right))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rung_out(render_block: impl FnMut(&mut [Stereo]), end: usize, cap: usize) -> Vec<Stereo> {
        collected(|put| rung_out_into(render_block, end, cap, put))
    }

    const ONE_24_BIT_STEP: f32 = 1.0 / 8_388_608.0;

    const END: usize = 1_000;
    const CAP: usize = 3_000;
    const SOUNDING: Stereo = Stereo { left: 0.25, right: -0.25 };

    fn sounding_for(frames: usize) -> impl FnMut(&mut [Stereo]) {
        let mut rendered = 0;
        move |block| {
            for frame in block {
                *frame = if rendered < frames { SOUNDING } else { Stereo::SILENCE };
                rendered += 1;
            }
        }
    }

    #[test]
    fn a_render_that_never_falls_silent_stops_at_the_cap() {
        let frames = rung_out(sounding_for(usize::MAX), END, CAP);

        assert_eq!(frames.len(), END + CAP);
        assert!(frames.iter().all(|frame| *frame == SOUNDING));
    }

    #[test]
    fn a_render_rings_out_until_the_first_block_after_the_end_that_is_silent() {
        let rung_out_by = 300;
        let frames = rung_out(sounding_for(END + rung_out_by), END, CAP);

        let rings_into_the_second_block_and_the_third_is_silent = 3 * OFFLINE_BLOCK_FRAMES;
        assert_eq!(frames.len() - END, rings_into_the_second_block_and_the_third_is_silent);
        assert_eq!(frames[END + rung_out_by - 1], SOUNDING);
        assert_eq!(frames[END + rung_out_by], Stereo::SILENCE);
    }

    #[test]
    fn a_render_silent_at_its_end_runs_one_block_past_it_and_silence_before_the_end_never_stops_it() {
        let frames = rung_out(sounding_for(0), END, CAP);

        assert_eq!(frames.len(), END + OFFLINE_BLOCK_FRAMES);
    }

    #[test]
    fn silence_is_what_a_24_bit_file_writes_as_zero_on_both_sides() {
        let just_heard = 0.5 * ONE_24_BIT_STEP;
        let just_silent = 0.49 * ONE_24_BIT_STEP;
        assert!(is_silent(&[Stereo { left: just_silent, right: -just_silent }]));
        assert!(!is_silent(&[Stereo { left: 0.0, right: -just_heard }]));
        assert!(!is_silent(&[Stereo::SILENCE, Stereo { left: just_heard, right: 0.0 }]));
    }
}

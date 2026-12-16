use saw_core::{Command, Project, Sound, TimeSignature};

use crate::effect::HeardLater;
use crate::{AudioProcessor, EngineHandle, Moment, OutputTimestamp, Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BLOCK_FRAMES: usize = 100;
const FRAMES_A_TICK: usize = 25;
const BEAT: u64 = 960;
const BAR: u64 = 4 * BEAT;
const A_BEAT_OF_FRAMES: usize = BEAT as usize * FRAMES_A_TICK;
const A_BAR_OF_FRAMES: usize = BAR as usize * FRAMES_A_TICK;
const NO_LATENCY: u64 = 0;
const A_LATENCY_OF_25_MS: u64 = 25_000_000;
const LATENCY_FRAMES: usize = 1_200;
const LATENCY_TICKS: u64 = (LATENCY_FRAMES / FRAMES_A_TICK) as u64;
const A_LINEAR_PHASE_LOOKAHEAD: usize = 4_000;
const LOOKAHEAD_TICKS: u64 = (A_LINEAR_PHASE_LOOKAHEAD / FRAMES_A_TICK) as u64;
const NANOS_A_BLOCK: u64 = 1_000_000_000 * BLOCK_FRAMES as u64 / SAMPLE_RATE as u64;
const SLOWER_BPM: f64 = 60.0;
const BLOCK_TICKS_AT_THE_SLOWER_TEMPO: u64 = (BLOCK_FRAMES / (2 * FRAMES_A_TICK)) as u64;

struct Heard {
    handle: EngineHandle,
    processor: AudioProcessor,
    latency_nanos: u64,
    blocks: u64,
}

impl Heard {
    fn of(p: &Project, latency_nanos: u64) -> Heard {
        let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
        handle.load(sequence_of(p));
        processor.apply_pending_commands();
        Heard { handle, processor, latency_nanos, blocks: 0 }
    }

    fn sent(&mut self, then: impl FnOnce(&mut EngineHandle)) {
        then(&mut self.handle);
        self.processor.apply_pending_commands();
    }

    fn run(&mut self, frames: usize) {
        let mut block = vec![0.0; BLOCK_FRAMES * CHANNELS];
        for _ in 0..frames / BLOCK_FRAMES {
            let callback = Moment::from_nanos(self.blocks * NANOS_A_BLOCK);
            let playback = Moment::from_nanos(self.blocks * NANOS_A_BLOCK + self.latency_nanos);
            self.processor.process_heard_at(&mut block, CHANNELS, OutputTimestamp { callback, playback });
            self.blocks += 1;
        }
    }

    fn playing_for(p: &Project, latency_nanos: u64, frames: usize) -> Heard {
        let mut heard = Heard::of(p, latency_nanos);
        heard.sent(|handle| {
            handle.play();
        });
        heard.run(frames);
        heard
    }

    fn tick_rendered(&self) -> u64 {
        self.handle.playhead_frame() / FRAMES_A_TICK as u64
    }
}

fn sequence_of(p: &Project) -> Sequence {
    Sequence::from_project(p, SAMPLE_RATE)
}

fn cycling(bars: u64) -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.add_track_playing("Played", Sound::Synth);
    p.set_loop(0, bars * BAR);
    p
}

#[test]
fn with_no_latency_the_playhead_is_where_the_music_has_played_to() {
    let heard = Heard::playing_for(&cycling(2), NO_LATENCY, 2 * A_BEAT_OF_FRAMES);

    assert_eq!(heard.handle.playhead_tick(), 2 * BEAT);
    assert_eq!(heard.tick_rendered(), 2 * BEAT);
}

#[test]
fn the_playhead_trails_what_is_rendered_by_the_output_latency() {
    let heard = Heard::playing_for(&cycling(2), A_LATENCY_OF_25_MS, 2 * A_BEAT_OF_FRAMES);

    assert_eq!(heard.tick_rendered(), 2 * BEAT);
    assert_eq!(heard.handle.playhead_tick(), 2 * BEAT - LATENCY_TICKS);
}

#[test]
fn the_playhead_trails_what_is_rendered_by_a_latent_master_effect_too() {
    let mut heard = Heard::of(&cycling(2), A_LATENCY_OF_25_MS);
    heard.sent(|handle| {
        handle.put_switched_effects_on_master(vec![Box::new(HeardLater::by(A_LINEAR_PHASE_LOOKAHEAD))], &[true]);
        handle.play();
    });
    heard.run(2 * A_BEAT_OF_FRAMES);

    assert_eq!(heard.handle.playhead_tick(), 2 * BEAT - LATENCY_TICKS - LOOKAHEAD_TICKS);
}

#[test]
fn a_seek_while_stopped_reaches_the_playhead_once_it_can_be_heard() {
    let mut heard = Heard::of(&cycling(2), A_LATENCY_OF_25_MS);
    heard.run(LATENCY_FRAMES);

    heard.sent(|handle| handle.seek(A_BEAT_OF_FRAMES as u64));
    heard.run(LATENCY_FRAMES - BLOCK_FRAMES);
    assert_eq!(heard.handle.playhead_tick(), 0, "the frames after the seek are not heard yet");

    heard.run(BLOCK_FRAMES);
    assert_eq!(heard.handle.playhead_tick(), BEAT);
}

#[test]
fn a_wrap_reaches_the_playhead_only_when_the_cycles_start_is_heard() {
    let mut heard = Heard::playing_for(&cycling(1), A_LATENCY_OF_25_MS, A_BAR_OF_FRAMES + 2 * BLOCK_FRAMES);

    let before_the_wrap_is_heard = BAR - LATENCY_TICKS + (2 * BLOCK_FRAMES / FRAMES_A_TICK) as u64;
    assert_eq!(heard.handle.playhead_tick(), before_the_wrap_is_heard);

    heard.run(LATENCY_FRAMES);
    assert_eq!(heard.handle.playhead_tick(), (2 * BLOCK_FRAMES / FRAMES_A_TICK) as u64);
}

#[test]
fn a_new_tempo_while_playing_keeps_the_playhead_on_the_tick_heard() {
    let mut p = cycling(2);
    let mut heard = Heard::playing_for(&p, A_LATENCY_OF_25_MS, 2 * A_BEAT_OF_FRAMES);
    let heard_before = heard.handle.playhead_tick();

    p.apply(Command::SetTempo { bpm: SLOWER_BPM }).unwrap();
    heard.sent(|handle| handle.load(sequence_of(&p)));
    heard.run(BLOCK_FRAMES);

    assert_eq!(heard.handle.playhead_tick(), heard_before + BLOCK_TICKS_AT_THE_SLOWER_TEMPO);
}

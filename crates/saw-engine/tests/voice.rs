use saw_core::{Clip, Note, Project, TimeSignature};
use saw_engine::{
    AudioProcessor, CapturedBlock, EngineHandle, FakeVoice, InputInfo, MicState, Moment, OutputTimestamp, PreparedBlock, Sequence, VoiceInput, WhenHeard, create_engine,
};

const MIC_RATE: u32 = 16_000;
const OUTPUT_RATE: u32 = 48_000;
const OUTPUT_CHANNELS: usize = 2;
const BLOCK_FRAMES: usize = 160;
const A_MILLISECOND: u64 = 1_000_000;
const TEN_MS: u64 = 10 * A_MILLISECOND;
const HALF_A_SECOND_OF_BLOCKS: usize = MIC_RATE as usize / 2 / BLOCK_FRAMES;
const ROOMY: usize = MIC_RATE as usize * 4;
const A4: u8 = 69;
const A_BAR: u64 = 3_840;
const TEN_MS_OF_OUTPUT: i64 = 480;
const FIVE_MS_OF_OUTPUT: i64 = 240;

fn mic(channels: u16) -> InputInfo {
    InputInfo { device_name: "Fake mic".into(), sample_rate: MIC_RATE, channels }
}

fn fake(channels: u16, capacity: usize, blocks: Vec<PreparedBlock>) -> FakeVoice {
    FakeVoice { info: mic(channels), capacity, blocks }
}

fn at(nanos: u64) -> Moment {
    Moment::from_nanos(nanos)
}

fn heard_at(nanos: u64) -> OutputTimestamp {
    OutputTimestamp { callback: at(nanos), playback: at(nanos) }
}

fn counted(n: usize) -> f32 {
    n as f32 / 10_000.0
}

fn counting_block(from: usize, at_nanos: u64) -> PreparedBlock {
    PreparedBlock { interleaved: (from..from + BLOCK_FRAMES).map(counted).collect(), at: at(at_nanos) }
}

fn blocks_of(sample: f32, count: usize) -> Vec<PreparedBlock> {
    (0..count).map(|n| PreparedBlock { interleaved: vec![sample; BLOCK_FRAMES], at: at(n as u64 * TEN_MS) }).collect()
}

#[test]
fn the_fake_mic_reports_its_name_and_rate() {
    let listening = fake(1, ROOMY, Vec::new()).open().unwrap();

    assert_eq!(listening.info(), &mic(1));
}

#[test]
fn samples_come_out_in_order_each_block_with_its_capture_time() {
    let blocks = (0..3).map(|n| counting_block(n * BLOCK_FRAMES, 1_000 * A_MILLISECOND + n as u64 * TEN_MS)).collect();
    let mut listening = fake(1, ROOMY, blocks).open().unwrap();

    let heard = listening.read();

    let times: Vec<Moment> = heard.iter().map(|block| block.captured_at).collect();
    assert_eq!(times, vec![at(1_000 * A_MILLISECOND), at(1_010 * A_MILLISECOND), at(1_020 * A_MILLISECOND)]);
    let samples: Vec<f32> = heard.into_iter().flat_map(|block| block.samples).collect();
    let in_order: Vec<f32> = (0..3 * BLOCK_FRAMES).map(counted).collect();
    assert_eq!(samples, in_order);
    assert_eq!(listening.dropped(), 0);
}

#[test]
fn what_was_read_is_not_read_again() {
    let mut listening = fake(1, ROOMY, vec![counting_block(0, 0)]).open().unwrap();
    listening.read();

    assert_eq!(listening.read(), Vec::<CapturedBlock>::new());
}

#[test]
fn a_stereo_mic_comes_out_as_mono() {
    let left_loud_right_quiet = PreparedBlock { interleaved: [0.75, 0.25].repeat(BLOCK_FRAMES), at: at(5) };
    let opposite_sides = PreparedBlock { interleaved: [0.5, -0.5].repeat(BLOCK_FRAMES), at: at(6) };
    let mut listening = fake(2, ROOMY, vec![left_loud_right_quiet, opposite_sides]).open().unwrap();

    let heard = listening.read();

    assert_eq!(heard[0], CapturedBlock { captured_at: at(5), samples: vec![0.5; BLOCK_FRAMES] });
    assert_eq!(heard[1], CapturedBlock { captured_at: at(6), samples: vec![0.0; BLOCK_FRAMES] });
}

#[test]
fn a_full_ring_drops_and_counts_samples_rather_than_hold_up_the_mic() {
    let capacity = 4 * BLOCK_FRAMES;
    let blocks = (0..10).map(|n| counting_block(n * BLOCK_FRAMES, n as u64 * TEN_MS)).collect();
    let mut listening = fake(1, capacity, blocks).open().unwrap();

    let heard = listening.read();

    assert_eq!(heard.len(), 4);
    assert_eq!(heard.last().unwrap().captured_at, at(3 * TEN_MS));
    assert_eq!(listening.dropped(), 6 * BLOCK_FRAMES as u64);
}

#[test]
fn exact_zeros_for_the_first_half_second_are_a_refused_mic() {
    let mut listening = fake(1, ROOMY, blocks_of(0.0, HALF_A_SECOND_OF_BLOCKS + 5)).open().unwrap();
    assert_eq!(listening.mic(), MicState::StillListening);

    listening.read();

    assert_eq!(listening.mic(), MicState::Refused);
}

#[test]
fn low_noise_through_the_first_half_second_is_a_mic_that_hears() {
    let hiss = (0..HALF_A_SECOND_OF_BLOCKS + 5)
        .map(|n| PreparedBlock {
            interleaved: (0..BLOCK_FRAMES).map(|s| if (n + s) % 2 == 0 { 0.0001 } else { -0.0001 }).collect(),
            at: at(n as u64 * TEN_MS),
        })
        .collect();
    let mut listening = fake(1, ROOMY, hiss).open().unwrap();

    listening.read();

    assert_eq!(listening.mic(), MicState::Hearing);
}

#[test]
fn less_than_half_a_second_of_zeros_says_nothing_yet() {
    let mut listening = fake(1, ROOMY, blocks_of(0.0, HALF_A_SECOND_OF_BLOCKS - 1)).open().unwrap();

    listening.read();

    assert_eq!(listening.mic(), MicState::StillListening);
}

fn a_bar_of_a4() -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    let clip = p.add_clip(Clip::midi(A_BAR, vec![Note::new(A4, 0, A_BAR, 100)]));
    let track = p.add_track("Synth");
    p.place_clip(track, clip, 0);
    p
}

fn playing_a_bar_of_a4() -> (EngineHandle, AudioProcessor, Vec<f32>) {
    let (mut handle, processor) = create_engine(OUTPUT_RATE);
    let block = vec![0.0; BLOCK_FRAMES * OUTPUT_CHANNELS];
    handle.load(Sequence::from_project(&a_bar_of_a4(), OUTPUT_RATE));
    handle.play();
    (handle, processor, block)
}

#[test]
fn the_output_publishes_when_each_block_will_be_heard_and_its_frame() {
    let (handle, mut processor, mut block) = playing_a_bar_of_a4();
    assert_eq!(handle.when_heard(), None);

    processor.process_heard_at(&mut block, OUTPUT_CHANNELS, heard_at(2_000 * A_MILLISECOND));
    assert_eq!(handle.when_heard(), Some(WhenHeard { at: at(2_000 * A_MILLISECOND), frame: 0, sample_rate: OUTPUT_RATE }));

    processor.process_heard_at(&mut block, OUTPUT_CHANNELS, heard_at(2_003 * A_MILLISECOND));
    let after_one_block = WhenHeard { at: at(2_003 * A_MILLISECOND), frame: BLOCK_FRAMES as u64, sample_rate: OUTPUT_RATE };
    assert_eq!(handle.when_heard(), Some(after_one_block));
}

#[test]
fn the_frame_published_is_where_the_block_starts_after_a_seek_sent_before_it() {
    let (mut handle, mut processor, mut block) = playing_a_bar_of_a4();

    handle.seek(12_000);
    processor.process_heard_at(&mut block, OUTPUT_CHANNELS, heard_at(7));

    assert_eq!(handle.when_heard().map(|heard| heard.frame), Some(12_000));
}

#[test]
fn a_hummed_sample_maps_to_the_frame_heard_when_it_was_sung() {
    let (mut handle, mut processor, mut block) = playing_a_bar_of_a4();
    handle.seek(OUTPUT_RATE as u64);
    processor.process_heard_at(&mut block, OUTPUT_CHANNELS, heard_at(3_000 * A_MILLISECOND));
    let mut listening = fake(1, ROOMY, vec![counting_block(0, 2_990 * A_MILLISECOND)]).open().unwrap();

    let sung = &listening.read()[0];
    let heard = handle.when_heard().unwrap();

    assert_eq!(heard.frame_at(sung.captured_at), OUTPUT_RATE as i64 - TEN_MS_OF_OUTPUT);
    assert_eq!(heard.frame_at(sung.captured_at.after_samples(80, MIC_RATE)), OUTPUT_RATE as i64 - TEN_MS_OF_OUTPUT + FIVE_MS_OF_OUTPUT);
}

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use saw_core::{Clip, Command, Note, Pad, Project, Sound, TimeSignature, TrackId};
use saw_engine::{AudioProcessor, AudioRegion, KeyEvent, LiveKeys, Moment, OutputTimestamp, SampleBuffer, Sequence, Stereo, create_engine, voice_ring};

struct CountedOnThisThread;

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static COUNTED: Cell<usize> = const { Cell::new(0) };
}

fn count() {
    let _outside_a_thread_there_is_nothing_to_count = COUNTING.try_with(|counting| {
        if counting.get() {
            COUNTED.with(|counted| counted.set(counted.get() + 1));
        }
    });
}

unsafe impl GlobalAlloc for CountedOnThisThread {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count();
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountedOnThisThread = CountedOnThisThread;

fn allocations_and_frees_while(work: impl FnOnce()) -> usize {
    COUNTED.with(|counted| counted.set(0));
    COUNTING.with(|counting| counting.set(true));
    work();
    COUNTING.with(|counting| counting.set(false));
    COUNTED.with(Cell::get)
}

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BLOCK_FRAMES: usize = 512;
const BLOCKS: usize = 20;
const TWO_BARS: u64 = 7_680;
const BEAT: u64 = 960;
const LOUD: u8 = 110;
const A4: u8 = 69;
const C5: u8 = 72;
const A1: u8 = 33;
const E2: u8 = 40;
const A_SECOND_IN: u64 = SAMPLE_RATE as u64;
const SLOWER_BPM: f64 = 90.0;
const TWO_BARS_OF_FRAMES: usize = 4 * SAMPLE_RATE as usize;
const PASSES_PAST_THE_SLOWER_CYCLE_END: usize = 2 * TWO_BARS_OF_FRAMES / (BLOCK_FRAMES * BLOCKS);

fn synth_bass_and_drums() -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, TWO_BARS);
    let tracks = [
        (Sound::Synth, vec![Note::new(A4, 0, TWO_BARS, LOUD), Note::new(C5, BEAT, BEAT, LOUD)]),
        (Sound::Bass, vec![Note::new(A1, 0, BEAT, LOUD), Note::new(E2, BEAT, BEAT, LOUD)]),
        (Sound::DrumKit, vec![Note::new(Pad::Kick.pitch(), 0, BEAT, LOUD), Note::new(Pad::OpenHat.pitch(), BEAT, BEAT, LOUD)]),
    ];
    for (sound, notes) in tracks {
        let clip = p.add_clip(Clip::midi(TWO_BARS, notes));
        let track = p.add_track_playing("Track", sound);
        p.place_clip(track, clip, 0);
    }
    p
}

fn processed(processor: &mut AudioProcessor, buffer: &mut [f32]) -> usize {
    allocations_and_frees_while(|| {
        for _ in 0..BLOCKS {
            processor.process(buffer, CHANNELS);
        }
    })
}

#[test]
fn the_count_sees_an_allocation_and_its_free_on_this_thread() {
    assert_eq!(allocations_and_frees_while(|| drop(std::hint::black_box(vec![0u8; 16]))), 2);
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_through_play_load_seek_delete_and_stop() {
    let mut p = synth_bass_and_drums();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = vec![0.0; BLOCK_FRAMES * CHANNELS];

    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");

    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "load");

    handle.seek(A_SECOND_IN);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "seek");

    let sounding = p.tracks()[0].id;
    p.apply(Command::RemoveTrack { track: sounding }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a sounding track deleted");

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

fn audio_on_every_track(p: &Project) -> Vec<AudioRegion> {
    let buffer = SampleBuffer::new(vec![Stereo::centred(0.25); TWO_BARS_OF_FRAMES]);
    p.tracks()
        .iter()
        .map(|track| AudioRegion {
            track: track.id,
            start_tick: 0,
            end_tick: TWO_BARS,
            buffer: buffer.clone(),
            source_start: 0,
            source_frames: TWO_BARS_OF_FRAMES,
        })
        .collect()
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_with_audio_through_play_load_tempo_seek_wrap_removal_and_stop() {
    let mut p = synth_bass_and_drums();
    let regions = audio_on_every_track(&p);
    let with_audio = |p: &Project| Sequence::from_project_with_audio(p, SAMPLE_RATE, &regions);
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = vec![0.0; BLOCK_FRAMES * CHANNELS];

    handle.load(with_audio(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");

    handle.load(with_audio(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "load");

    p.apply(Command::SetTempo { bpm: SLOWER_BPM }).unwrap();
    handle.load(with_audio(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a new tempo");

    handle.seek(A_SECOND_IN);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "seek");

    for pass in 0..PASSES_PAST_THE_SLOWER_CYCLE_END {
        assert_eq!(processed(&mut processor, &mut buffer), 0, "towards the wrap, {pass}");
    }

    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "the audio taken away");

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

#[test]
fn what_the_audio_thread_handed_back_is_freed_when_the_handle_is_asked_with_nothing_sent() {
    let p = synth_bass_and_drums();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = vec![0.0; BLOCK_FRAMES * CHANNELS];
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    processed(&mut processor, &mut buffer);

    assert!(allocations_and_frees_while(|| handle.free_what_the_audio_thread_handed_back()) > 0);
    assert_eq!(allocations_and_frees_while(|| handle.free_what_the_audio_thread_handed_back()), 0);
}

#[test]
fn publishing_when_each_block_is_heard_neither_allocates_nor_frees() {
    let p = synth_bass_and_drums();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = vec![0.0; BLOCK_FRAMES * CHANNELS];
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    handle.play();
    processed(&mut processor, &mut buffer);

    let heard_at = allocations_and_frees_while(|| {
        for block in 0..BLOCKS as u64 {
            let at = Moment::from_nanos(block * 10_000_000);
            processor.process_heard_at(&mut buffer, CHANNELS, OutputTimestamp { callback: at, playback: at });
        }
    });

    assert_eq!(heard_at, 0);
}

#[test]
fn the_mic_callback_neither_allocates_nor_frees_with_room_in_the_ring_or_none() {
    let (mut capture, captured) = voice_ring(SAMPLE_RATE as usize, SAMPLE_RATE);
    let stereo_block = vec![0.25; BLOCK_FRAMES * CHANNELS];

    let with_room = allocations_and_frees_while(|| capture.take(&stereo_block, CHANNELS, Moment::from_nanos(1)));
    let filling_and_full = allocations_and_frees_while(|| {
        for block in 0..BLOCKS as u64 * 10 {
            capture.take(&stereo_block, CHANNELS, Moment::from_nanos(block));
        }
    });

    assert_eq!((with_room, filling_and_full), (0, 0));
    assert!(captured.dropped() > 0, "the ring filled");
}

const STOPPED_AND_PLAYING: [bool; 2] = [false, true];

fn keys_on_every_track(keys: &mut LiveKeys, tracks: &[TrackId], event: KeyEvent) -> usize {
    allocations_and_frees_while(|| {
        for &track in tracks {
            keys.key(track, event);
        }
    })
}

#[test]
fn live_keys_neither_allocate_nor_free_when_pressed_or_played_stopped_or_playing() {
    let p = synth_bass_and_drums();
    let tracks: Vec<TrackId> = p.tracks().iter().map(|track| track.id).collect();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut keys = handle.take_live_keys().unwrap();
    let mut buffer = vec![0.0; BLOCK_FRAMES * CHANNELS];
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    processed(&mut processor, &mut buffer);

    for playing in STOPPED_AND_PLAYING {
        if playing {
            handle.play();
        }
        for pitch in [A1, Pad::Kick.pitch(), A4] {
            assert_eq!(keys_on_every_track(&mut keys, &tracks, KeyEvent::Down { pitch, velocity: LOUD }), 0, "{playing}: pressed");
        }
        assert_eq!(processed(&mut processor, &mut buffer), 0, "{playing}: key-downs");

        assert_eq!(keys_on_every_track(&mut keys, &tracks, KeyEvent::Up { pitch: A4 }), 0, "{playing}: let go");
        assert_eq!(processed(&mut processor, &mut buffer), 0, "{playing}: key-ups");

        assert_eq!(allocations_and_frees_while(|| keys.all_keys_up()), 0, "{playing}: all keys up sent");
        assert_eq!(processed(&mut processor, &mut buffer), 0, "{playing}: all keys up");
    }
}

const PASSES_PAST_THE_CYCLE_END: usize = TWO_BARS_OF_FRAMES / (BLOCK_FRAMES * BLOCKS) + 1;
const NANOS_A_BLOCK: u64 = 1_000_000_000 * BLOCK_FRAMES as u64 / SAMPLE_RATE as u64;
const A_LATENCY_OF_25_MS: u64 = 25_000_000;

fn processed_heard_late(processor: &mut AudioProcessor, buffer: &mut [f32]) -> usize {
    allocations_and_frees_while(|| {
        for block in 0..BLOCKS as u64 {
            let callback = Moment::from_nanos(block * NANOS_A_BLOCK);
            let playback = Moment::from_nanos(block * NANOS_A_BLOCK + A_LATENCY_OF_25_MS);
            processor.process_heard_at(buffer, CHANNELS, OutputTimestamp { callback, playback });
        }
    })
}

#[test]
fn recording_heard_late_neither_allocates_nor_frees_through_record_keys_a_wrap_a_load_and_stop() {
    let mut p = synth_bass_and_drums();
    let recorded_track = p.tracks()[0].id;
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut keys = handle.take_live_keys().unwrap();
    let mut recorded = handle.take_recorded().unwrap();
    let mut buffer = vec![0.0; BLOCK_FRAMES * CHANNELS];
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    processed_heard_late(&mut processor, &mut buffer);

    handle.record(recorded_track);
    assert_eq!(processed_heard_late(&mut processor, &mut buffer), 0, "record");

    for pitch in [A4, C5] {
        keys.key(recorded_track, KeyEvent::Down { pitch, velocity: LOUD });
    }
    assert_eq!(processed_heard_late(&mut processor, &mut buffer), 0, "key-downs");
    keys.key(recorded_track, KeyEvent::Up { pitch: A4 });
    assert_eq!(processed_heard_late(&mut processor, &mut buffer), 0, "a key-up");

    for pass in 0..PASSES_PAST_THE_CYCLE_END {
        assert_eq!(processed_heard_late(&mut processor, &mut buffer), 0, "over the wrap, {pass}");
    }

    keys.key(recorded_track, KeyEvent::Down { pitch: A4, velocity: LOUD });
    p.apply(Command::SetTempo { bpm: SLOWER_BPM }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    assert_eq!(processed_heard_late(&mut processor, &mut buffer), 0, "a load at a new tempo");

    keys.all_keys_up();
    assert_eq!(processed_heard_late(&mut processor, &mut buffer), 0, "all keys up");

    keys.key(recorded_track, KeyEvent::Down { pitch: A4, velocity: LOUD });
    handle.stop();
    assert_eq!(processed_heard_late(&mut processor, &mut buffer), 0, "stop");

    assert!(recorded.by_ref().count() > 0, "the take came back");
}

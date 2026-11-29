use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use saw_core::{Clip, Command, Note, Pad, Project, Sound, TimeSignature};
use saw_engine::{AudioProcessor, Sequence, create_engine};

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

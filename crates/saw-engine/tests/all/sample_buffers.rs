use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};

use saw_core::{PPQ, Project, TimeSignature};
use saw_engine::{AudioProcessor, AudioRegion, SampleBuffer, Sequence, Stereo, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BAR: u64 = 4 * PPQ;
const BAR_FRAMES: usize = 2 * SAMPLE_RATE as usize;
const BLOCK_FRAMES: usize = 512;
const A_TENTH_OF_A_SECOND: usize = SAMPLE_RATE as usize / 10;

struct CountsItsDrops {
    frames: Vec<Stereo>,
    dropped_on: Arc<Mutex<Vec<ThreadId>>>,
}

impl AsRef<[Stereo]> for CountsItsDrops {
    fn as_ref(&self) -> &[Stereo] {
        &self.frames
    }
}

impl Drop for CountsItsDrops {
    fn drop(&mut self) {
        self.dropped_on.lock().unwrap().push(thread::current().id());
    }
}

fn on_an_audio_thread_of_its_own(processor: AudioProcessor, frames: usize) -> AudioProcessor {
    thread::spawn(move || {
        let mut processor = processor;
        let mut block = vec![0.0; BLOCK_FRAMES * CHANNELS];
        for _ in 0..frames.div_ceil(BLOCK_FRAMES) {
            processor.process(&mut block, CHANNELS);
        }
        processor
    })
    .join()
    .unwrap()
}

#[test]
fn the_audio_thread_never_drops_the_last_reference_to_a_sample_buffer() {
    let dropped_on = Arc::new(Mutex::new(Vec::new()));
    let buffer = SampleBuffer::new(CountsItsDrops {
        frames: vec![Stereo::centred(0.5); 2 * BAR_FRAMES],
        dropped_on: Arc::clone(&dropped_on),
    });
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let track = project.add_track("Audio");
    project.set_loop(0, 2 * BAR);
    let regions = [AudioRegion {
        track,
        start_tick: 0,
        end_tick: 2 * BAR,
        buffer,
        source_start: 0,
        source_frames: 2 * BAR_FRAMES,
        repeat: false,
        fades: saw_engine::RegionFades::NONE,
    }];
    let (mut handle, processor) = create_engine(SAMPLE_RATE);

    handle.load(Sequence::from_project_with_audio(&project, SAMPLE_RATE, &regions));
    handle.play();
    let processor = on_an_audio_thread_of_its_own(processor, A_TENTH_OF_A_SECOND);
    drop(regions);

    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    let processor = on_an_audio_thread_of_its_own(processor, A_TENTH_OF_A_SECOND);
    handle.free_what_the_audio_thread_handed_back();
    handle.seek(BAR_FRAMES as u64);
    let processor = on_an_audio_thread_of_its_own(processor, 2 * BAR_FRAMES);
    handle.stop();
    let processor = on_an_audio_thread_of_its_own(processor, A_TENTH_OF_A_SECOND);
    assert!(dropped_on.lock().unwrap().is_empty(), "still kept while the engine runs");

    drop(processor);
    drop(handle);

    assert_eq!(*dropped_on.lock().unwrap(), vec![thread::current().id()]);
}

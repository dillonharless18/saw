use std::time::{Duration, Instant};

use saw_core::{Clip, Note, Sound};
use saw_engine::{Instrument, NoteEvent, Sequence, Stereo, create_engine};
use saw_plugin_host::Deadline;
use saw_plugin_host::fake::SLOW_RENDER_SHARE_OF_A_RUN;

use crate::common::{A4, BEAT, BLOCK_FRAMES, LOUD, SAMPLE_RATE, TWO_BARS, TWO_CHANNELS, first_sounding, in_a_helper_with, project_playing};

const SLOW_PLUGIN: &str = "fake:slow";
const SLOW_TRACKS: usize = 3;
const CALLBACKS: usize = 40;

fn a_run() -> Duration {
    Duration::from_secs_f64(BLOCK_FRAMES as f64 / f64::from(SAMPLE_RATE))
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

#[test]
fn slow_plugins_on_several_tracks_share_half_the_callback_so_it_ends_in_time() {
    assert!(SLOW_RENDER_SHARE_OF_A_RUN * SLOW_TRACKS as f64 > 1.0, "the slow plugins together take longer than a run");
    let (mut project, first) = project_playing(vec![Note::new(A4, 0, BEAT, LOUD)]);
    let clip = project.add_clip(Clip::midi(TWO_BARS, vec![Note::new(A4, 0, BEAT, LOUD)]));
    let others: Vec<_> = (1..SLOW_TRACKS).map(|_| project.add_track_playing("Slow", Sound::Synth)).collect();
    for &track in &others {
        project.place_clip(track, clip, 0);
    }
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let helpers: Vec<_> = std::iter::once(first)
        .chain(others)
        .map(|track| {
            let (helper, instrument) = in_a_helper_with(SLOW_PLUGIN, Deadline::HalfTheCallback);
            handle.play_through(track, Box::new(instrument) as Box<dyn Instrument>);
            helper
        })
        .collect();
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    handle.play();

    let mut block = [0.0; BLOCK_FRAMES * TWO_CHANNELS];
    let times: Vec<Duration> = (0..CALLBACKS)
        .map(|_| {
            let started = Instant::now();
            processor.process(&mut block, TWO_CHANNELS);
            started.elapsed()
        })
        .collect();

    let took = median(times);
    assert!(took < a_run(), "a callback took {took:?} of a {:?} run with {} slow helpers", a_run(), helpers.len());
}

#[test]
fn slow_plugins_told_their_run_ahead_render_it_side_by_side_and_all_sound() {
    let mut slow: Vec<_> = (0..SLOW_TRACKS).map(|_| in_a_helper_with(SLOW_PLUGIN, Deadline::HalfTheCallback)).collect();
    let mut blocks = vec![[Stereo::SILENCE; BLOCK_FRAMES]; SLOW_TRACKS];

    let started = Instant::now();
    for (_helper, instrument) in &mut slow {
        instrument.hear(NoteEvent::On { pitch: A4, velocity: LOUD });
        instrument.will_process(BLOCK_FRAMES);
    }
    for ((_helper, instrument), block) in slow.iter_mut().zip(&mut blocks) {
        instrument.process(block);
    }
    let took = started.elapsed();

    assert!(took < a_run(), "the slow plugins took {took:?} of a {:?} run", a_run());
    assert!(blocks.iter().all(|block| first_sounding(block).is_some()), "every slow plugin answered in time");
}

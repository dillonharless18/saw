use std::thread;
use std::time::{Duration, Instant};

use saw_core::{Clip, Note, Sound};
use saw_engine::{AT_THE_RUNS_START, Instrument, NoteEvent, Stereo};
use saw_lib::plugin_helper::InAHelper;
use saw_plugin_host::Deadline;
use saw_plugin_host::fake::LATE_FIRST_RENDER_TAKES;

use crate::common::{A4, BEAT, BLOCK_FRAMES, C5, LONG_ENOUGH_FOR_A_BUSY_MACHINE, LOUD, TWO_BARS, first_sounding, in_a_helper_with, played_back, project_playing};

const A_LATE_PLUGIN: &str = "fake:late";
const DEADLINE: Duration = Duration::from_millis(150);
const BETWEEN_TRIES: Duration = Duration::from_millis(20);

fn timed(work: impl FnOnce()) -> Duration {
    let started = Instant::now();
    work();
    started.elapsed()
}

fn sounds_once_the_helper_keeps_up(instrument: &mut InAHelper, block: &mut [Stereo]) -> bool {
    let started = Instant::now();
    while started.elapsed() < LONG_ENOUGH_FOR_A_BUSY_MACHINE {
        instrument.process(block);
        if first_sounding(block).is_some() {
            return true;
        }
        thread::sleep(BETWEEN_TRIES);
    }
    false
}

#[test]
fn a_missed_deadline_silences_the_plugin_until_it_catches_up_and_is_waited_for_once() {
    let (_helper, mut instrument) = in_a_helper_with(A_LATE_PLUGIN, Deadline::Fixed(DEADLINE));
    let mut block = [Stereo::SILENCE; BLOCK_FRAMES];
    instrument.hear(AT_THE_RUNS_START, NoteEvent::On { pitch: A4, velocity: LOUD });

    let waited = timed(|| instrument.process(&mut block));
    assert!(waited >= DEADLINE && waited < LATE_FIRST_RENDER_TAKES, "waited {waited:?}");
    assert_eq!(first_sounding(&block), None, "the late slice is silent");

    let waited = timed(|| instrument.process(&mut block));
    assert!(waited < DEADLINE, "a helper still at work is not waited for again: {waited:?}");
    assert_eq!(first_sounding(&block), None);

    assert!(sounds_once_the_helper_keeps_up(&mut instrument, &mut block), "the note sent with the late slice plays on once the helper keeps up");
}

#[test]
fn notes_heard_while_the_helper_is_late_reach_it_with_the_next_slice() {
    let (_helper, mut instrument) = in_a_helper_with(A_LATE_PLUGIN, Deadline::Fixed(DEADLINE));
    let mut block = [Stereo::SILENCE; BLOCK_FRAMES];
    instrument.process(&mut block);
    instrument.hear(AT_THE_RUNS_START, NoteEvent::On { pitch: C5, velocity: LOUD });
    instrument.process(&mut block);

    assert!(sounds_once_the_helper_keeps_up(&mut instrument, &mut block));
}

#[test]
fn the_other_tracks_play_on_while_a_plugin_is_late() {
    let (mut project, late_track) = project_playing(vec![Note::new(A4, 0, BEAT, LOUD)]);
    let clip = project.add_clip(Clip::midi(TWO_BARS, vec![Note::new(C5, 0, BEAT, LOUD)]));
    let built_in = project.add_track_playing("Built in", Sound::Synth);
    project.place_clip(built_in, clip, 0);
    let (_helper, instrument) = in_a_helper_with(A_LATE_PLUGIN, Deadline::SharedInEachCallback);

    let played = played_back(&project, vec![(late_track, Box::new(instrument))], BLOCK_FRAMES);
    let built_in_alone = played_back(&project.track_alone(built_in), Vec::new(), BLOCK_FRAMES);

    assert_eq!(played, built_in_alone, "the first slice holds the built-in track alone");
    assert!(first_sounding(&played).is_some());
}

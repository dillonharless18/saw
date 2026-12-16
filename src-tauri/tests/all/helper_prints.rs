use std::fs::{self, File};
use std::path::PathBuf;
use std::process::Stdio;

use saw_core::Note;
use saw_engine::{AT_THE_RUNS_START, Instrument, NoteEvent, Stereo};
use saw_plugin_host::fake::{CHATTY_SAYS_AS_IT_LOADS, CHATTY_SAYS_AS_IT_RENDERS};
use saw_plugin_host::link::Helper;
use saw_plugin_host::{Reply, Request};

use crate::common::{A4, BEAT, BLOCK_FRAMES, FRAMES_A_BEAT, LONG_ENOUGH_FOR_A_BUSY_MACHINE, LOUD, SAMPLE_RATE, in_a_helper, played_back, project_playing, the_fake_tone_in_this_process, the_fake_helper};

const FAKE_CHATTY: &str = "fake:chatty";
const MANY_BLOCKS: usize = 40;

#[test]
fn a_plugin_that_prints_to_stdout_as_it_loads_loads_in_the_helper_and_plays_as_the_tone_does() {
    let (project, track) = project_playing(vec![Note::new(A4, BEAT, BEAT / 2, LOUD)]);
    let (_helper, instrument) = in_a_helper(FAKE_CHATTY);

    let through_the_helper = played_back(&project, vec![(track, Box::new(instrument))], 2 * FRAMES_A_BEAT);
    let in_this_process = played_back(&project, vec![(track, Box::new(the_fake_tone_in_this_process()))], 2 * FRAMES_A_BEAT);

    assert_eq!(through_the_helper, in_this_process);
}

#[test]
fn a_plugin_that_prints_on_every_block_it_renders_keeps_playing_and_the_helpers_replies_stay_whole() {
    let (mut helper, mut instrument) = in_a_helper(FAKE_CHATTY);
    let mut reference = the_fake_tone_in_this_process();
    instrument.hear(AT_THE_RUNS_START, NoteEvent::On { pitch: A4, velocity: LOUD });
    reference.hear(AT_THE_RUNS_START, NoteEvent::On { pitch: A4, velocity: LOUD });
    let (mut through_the_helper, mut in_this_process) = ([Stereo::SILENCE; BLOCK_FRAMES], [Stereo::SILENCE; BLOCK_FRAMES]);

    for _ in 0..MANY_BLOCKS {
        instrument.process(&mut through_the_helper);
        reference.process(&mut in_this_process);
        assert_eq!(through_the_helper, in_this_process);
    }

    let half = 0.5f32.to_le_bytes().to_vec();
    assert_eq!(helper.answer(&Request::Report).unwrap(), Reply::Report { latency_frames: 0, tail_frames: 0 });
    assert_eq!(helper.answer(&Request::SetState { state: half.clone() }).unwrap(), Reply::StateSet);
    instrument.process(&mut through_the_helper);
    assert_eq!(helper.answer(&Request::GetState).unwrap(), Reply::State { state: half });
}

fn a_log_file() -> PathBuf {
    std::env::temp_dir().join(format!("saw-helper-prints-{}.log", std::process::id()))
}

#[test]
fn what_a_plugin_prints_to_stdout_as_it_loads_and_renders_lands_in_the_helpers_log() {
    let log = a_log_file();
    let (mut helper, mut asker) = Helper::start_logging_to(the_fake_helper(), SAMPLE_RATE, Stdio::from(File::create(&log).unwrap())).expect("the helper starts");
    assert_eq!(helper.answer(&Request::Load { id: FAKE_CHATTY.to_string() }).unwrap(), Reply::Loaded);
    let _the_sound_is_not_what_is_checked = asker.ask(BLOCK_FRAMES, LONG_ENOUGH_FOR_A_BUSY_MACHINE).expect("an answer in time").frames().count();
    drop((helper, asker));

    let logged = fs::read_to_string(&log).unwrap();
    let _a_left_temporary_file_is_harmless = fs::remove_file(&log);

    assert!(logged.contains(CHATTY_SAYS_AS_IT_LOADS), "the helper's log was {logged:?}");
    assert!(logged.contains(CHATTY_SAYS_AS_IT_RENDERS), "the helper's log was {logged:?}");
}

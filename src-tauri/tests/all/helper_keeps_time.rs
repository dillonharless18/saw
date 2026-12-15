use saw_engine::{Instrument, NoteEvent, Stereo};

use crate::common::{A4, BLOCK_FRAMES, LOUD, first_sounding, in_a_helper};

const SOUNDS_ONLY_IN_REAL_TIME: &str = "fake:keeps-time";

#[test]
fn a_plugin_in_a_helper_renders_on_a_real_time_thread_so_a_busy_mac_does_not_wake_it_late() {
    let (_helper, mut instrument) = in_a_helper(SOUNDS_ONLY_IN_REAL_TIME);
    let mut block = [Stereo::SILENCE; BLOCK_FRAMES];
    instrument.hear(NoteEvent::On { pitch: A4, velocity: LOUD });

    instrument.process(&mut block);

    assert!(first_sounding(&block).is_some(), "the plugin rendered at normal priority");
}

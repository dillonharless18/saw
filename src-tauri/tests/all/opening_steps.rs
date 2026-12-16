use saw_core::{PluginRef, StripKey, TrackId};
use saw_lib::helper_starts::{PluginsStarted, Starts, Wanted};
use saw_lib::plugin_helpers::{HelperStart, StartsWithin};
use saw_plugin_host::Deadline;

use crate::common::{FAKE_QUIETER, FAKE_TONE, LONG_ENOUGH_FOR_A_BUSY_MACHINE, SAMPLE_RATE, the_fake_helper};

fn plugin(id: &str) -> PluginRef {
    PluginRef { id: id.to_string(), state: Vec::new() }
}

fn fake_helpers() -> HelperStart {
    HelperStart {
        program: the_fake_helper().to_path_buf(),
        sample_rate: SAMPLE_RATE,
        deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE),
        starts_within: StartsWithin { a_plugin: LONG_ENOUGH_FOR_A_BUSY_MACHINE, all_at_once: LONG_ENOUGH_FOR_A_BUSY_MACHINE * 3 },
    }
}

fn steps_told(wanted: Vec<Wanted>) -> Vec<PluginsStarted> {
    let start = fake_helpers();
    let mut told = Vec::new();
    let _what_started_is_not_needed_here = Starts::new(start.clone(), start.starting(), wanted).started_telling(|step| told.push(step));
    told
}

#[test]
fn each_plugin_started_is_told_from_none_of_them_counting_each_effect_of_a_chain() {
    let told = steps_told(vec![
        Wanted::Instrument(TrackId(1), plugin(FAKE_TONE)),
        Wanted::Effects(StripKey::Master, vec![plugin(FAKE_QUIETER), plugin(FAKE_QUIETER)]),
    ]);

    assert_eq!(told, vec![PluginsStarted { started: 0, of: 3 }, PluginsStarted { started: 1, of: 3 }, PluginsStarted { started: 3, of: 3 }]);
}

#[test]
fn a_plugin_that_cannot_start_is_still_a_step() {
    let told = steps_told(vec![Wanted::Instrument(TrackId(1), plugin("fake:not-a-plugin")), Wanted::Instrument(TrackId(2), plugin(FAKE_TONE))]);

    assert_eq!(told, vec![PluginsStarted { started: 0, of: 2 }, PluginsStarted { started: 1, of: 2 }, PluginsStarted { started: 2, of: 2 }]);
}

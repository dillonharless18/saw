use saw_plugin_host::assigning::{own_data, transplanted, with_own_data};
use saw_plugin_host::audio_unit::AudioUnitPlugin;
use saw_plugin_host::{Parameter, Plugin, Probed, Setup};

use crate::common::{MOST_FRAMES_A_BLOCK, SAMPLE_RATE};

const DELAY_CODES: &str = "aufx:dely:appl";

fn loaded() -> AudioUnitPlugin {
    AudioUnitPlugin::load(DELAY_CODES, Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: MOST_FRAMES_A_BLOCK }).expect("Apple's delay loads")
}

fn named(plugin: &dyn Probed, name: &str) -> Parameter {
    plugin.parameters().into_iter().find(|parameter| parameter.name == name).unwrap_or_else(|| panic!("no {name:?}"))
}

fn state_with(name: &str, value: f32) -> Vec<u8> {
    let mut delay = loaded();
    let id = named(&delay, name).id;
    delay.set_parameter(id, value).expect("set");
    delay.state().expect("a state")
}

#[test]
fn apples_delay_takes_back_its_own_state_with_its_own_data_rewritten_unchanged() {
    let state = loaded().state().expect("a state");
    let rewritten = with_own_data(&state, own_data(&state)).expect("written");
    assert_eq!(rewritten, state);
    loaded().set_state(&rewritten).expect("taken");
}

#[test]
fn a_change_to_one_control_written_into_a_state_that_differs_in_another_loads_with_both() {
    let before = loaded().state().expect("a state");
    let after = state_with("Delay Time", 0.5);
    let base = state_with("Feedback", 10.0);
    let placed = transplanted(&base, &before, &after).expect("placed");
    let mut scratch = loaded();
    scratch.set_state(&placed.state).expect("taken");
    assert_eq!((named(&scratch, "Delay Time").value, named(&scratch, "Feedback").value), (0.5, 10.0), "context {}", placed.context);
}

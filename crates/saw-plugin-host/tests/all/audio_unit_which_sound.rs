use std::thread;
use std::time::{Duration, Instant};

use saw_plugin_host::audio_unit::{self, AudioUnitPlugin};
use saw_plugin_host::which_sound::{attempts, look, looks_like_a_sound_selector, readable_text, text_change};
use saw_plugin_host::{Plugin, Probed, Setup};

use crate::common::{MOST_FRAMES_A_BLOCK, SAMPLE_RATE};

const DYNAMICS_CODES: &str = "aufx:dcmp:appl";
const DLS_CODES: &str = "aumu:dls :appl";
const HARD: i32 = 1;
const EQ_CODES: &str = "aufx:nbeq:appl";
const SETTLED_FOR: Duration = Duration::from_millis(50);

fn loaded(codes: &str) -> AudioUnitPlugin {
    AudioUnitPlugin::load(codes, Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: MOST_FRAMES_A_BLOCK }).expect("Apple's Audio Unit loads")
}

fn settled(_plugin: &dyn Plugin) {
    let until = Instant::now() + SETTLED_FOR;
    while Instant::now() < until {
        audio_unit::pump();
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_picked_presets_name_comes_into_the_saved_states_readable_text() {
    let mut dynamics = loaded(DYNAMICS_CODES);
    let before = readable_text(&dynamics.state().expect("a state"));
    dynamics.pick_preset(HARD).expect("a listed preset is picked");
    let change = text_change(&before, &readable_text(&dynamics.state().expect("a state")));
    assert!(change.came.contains(&"Hard".to_string()), "{change:?}");
}

#[test]
fn apples_dynamics_processor_lists_its_parameters_by_name_with_their_ranges() {
    let parameters = loaded(DYNAMICS_CODES).parameters();
    let threshold = parameters.iter().find(|parameter| parameter.name == "Compression Threshold").expect("a threshold");
    assert!(threshold.least < threshold.value && threshold.value < threshold.most, "{threshold:?}");
    assert!(!parameters.iter().any(looks_like_a_sound_selector), "{parameters:?}");
}

#[test]
fn setting_a_parameter_through_the_seam_changes_the_saved_state_and_the_probe_puts_it_back() {
    let mut dynamics = loaded(DYNAMICS_CODES);
    let from = dynamics.state().expect("a state");
    let threshold = dynamics.parameters().into_iter().filter(|parameter| parameter.name == "Compression Threshold").collect::<Vec<_>>();
    let tried = attempts(&mut dynamics, &from, &threshold, &mut settled);
    let outcome = tried[1].outcome.as_ref().expect("the threshold is set");
    assert!(outcome.state_changed, "{tried:?}");
    assert_eq!(dynamics.state().expect("a state"), from);
}

#[test]
fn apples_dls_synth_takes_a_program_change_and_its_saved_state_does_not_say_so() {
    let mut dls = loaded(DLS_CODES);
    let from = dls.state().expect("a state");
    let tried = attempts(&mut dls, &from, &[], &mut settled);
    assert_eq!(tried.len(), 7);
    assert!(tried.iter().all(|attempt| attempt.outcome.as_ref().is_ok_and(|outcome| !outcome.state_changed)), "{tried:?}");
}

#[test]
fn an_effect_refuses_a_program_change_in_words() {
    let mut dynamics = loaded(DYNAMICS_CODES);
    assert!(dynamics.change_program(0).is_err());
}

#[test]
fn a_look_at_apples_unit_holds_its_state_parameters_and_present_preset() {
    let dynamics = loaded(DYNAMICS_CODES);
    let seen = look(&dynamics).expect("a look");
    assert!(!seen.state.is_empty() && !seen.parameters.is_empty() && seen.present.is_some());
}


#[test]
fn an_indexed_parameter_brings_the_names_of_its_values() {
    let parameters = loaded(EQ_CODES).parameters();
    let kind = parameters.iter().find(|parameter| parameter.name == "Type").expect("a filter type");
    assert_eq!(kind.value_names.first().map(String::as_str), Some("Parametric"));
    assert_eq!(kind.value_names.len() as f32, kind.most - kind.least + 1.0);
}

#[test]
fn a_picked_presets_name_is_one_piece_of_text_not_glued_to_its_neighbours() {
    let mut dynamics = loaded(DYNAMICS_CODES);
    let before = readable_text(&dynamics.state().expect("a state"));
    dynamics.pick_preset(HARD).expect("a listed preset is picked");
    let change = text_change(&before, &readable_text(&dynamics.state().expect("a state")));
    assert_eq!((change.went, change.came), (vec!["Fast and Smooth".to_string()], vec!["Hard".to_string()]));
}

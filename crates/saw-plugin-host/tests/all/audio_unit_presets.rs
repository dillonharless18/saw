use std::time::{Duration, Instant};

use saw_plugin_host::audio_unit::{self, AudioUnitPlugin, listed};
use saw_plugin_host::{Edit, Plugin, Preset, Refused, Setup, no_sounds_of_its_own};

use crate::common::{MOST_FRAMES_A_BLOCK, SAMPLE_RATE};

const DYNAMICS_CODES: &str = "aufx:dcmp:appl";
const DLS_CODES: &str = "aumu:dls :appl";
const HARD: i32 = 1;
const UNLISTED: i32 = 99;
const AS_A_USER_PRESET: i32 = -1;
const LONG_ENOUGH_TO_BE_TOLD: Duration = Duration::from_secs(2);

fn loaded(codes: &str) -> AudioUnitPlugin {
    AudioUnitPlugin::load(codes, Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: MOST_FRAMES_A_BLOCK }).expect("Apple's Audio Unit loads")
}

fn preset(number: i32, name: &str) -> Preset {
    Preset { number, name: name.to_string() }
}

fn replaced_heard(plugin: &mut AudioUnitPlugin) -> bool {
    let until = Instant::now() + LONG_ENOUGH_TO_BE_TOLD;
    while Instant::now() < until {
        audio_unit::pump();
        if plugin.edits().contains(&Edit::Replaced) {
            return true;
        }
    }
    false
}

#[test]
fn apples_dynamics_processor_lists_its_factory_presets() {
    let presets = loaded(DYNAMICS_CODES).presets();
    assert_eq!(presets.first(), Some(&preset(0, "Fast and Smooth")));
    assert!(presets.contains(&preset(HARD, "Hard")), "{presets:?}");
}

#[test]
fn a_picked_factory_preset_becomes_the_present_one_and_changes_the_saved_state() {
    let mut dynamics = loaded(DYNAMICS_CODES);
    let before = dynamics.state().expect("its state is read");
    dynamics.pick_preset(HARD).expect("a listed preset is picked");
    assert_eq!(dynamics.present_preset(), Some(preset(HARD, "Hard")));
    assert_ne!(dynamics.state().expect("its state is read"), before);
}

#[test]
fn a_saved_state_brings_back_the_picked_presets_name_but_apple_numbers_it_as_a_user_preset() {
    let mut picked = loaded(DYNAMICS_CODES);
    picked.pick_preset(HARD).expect("a listed preset is picked");
    let mut reopened = loaded(DYNAMICS_CODES);
    reopened.set_state(&picked.state().expect("its state is read")).expect("the state is taken");
    assert_eq!(reopened.present_preset(), Some(preset(AS_A_USER_PRESET, "Hard")));
}

#[test]
fn a_picked_preset_is_heard_as_a_whole_state_change_so_it_makes_an_undo_step() {
    let mut dynamics = loaded(DYNAMICS_CODES);
    dynamics.pick_preset(HARD).expect("a listed preset is picked");
    assert!(replaced_heard(&mut dynamics));
}

#[test]
fn a_preset_the_unit_does_not_list_is_refused_and_changes_nothing() {
    let mut dynamics = loaded(DYNAMICS_CODES);
    let before = dynamics.state().expect("its state is read");
    assert_eq!(dynamics.pick_preset(UNLISTED), Err(Refused(format!("this plugin lists no sound numbered {UNLISTED}"))));
    assert_eq!(dynamics.state().expect("its state is read"), before);
}

#[test]
fn an_instrument_with_no_factory_presets_lists_none_and_refuses_a_pick() {
    let mut dls = loaded(DLS_CODES);
    assert_eq!(dls.presets(), Vec::new());
    assert_eq!(dls.pick_preset(0), Err(no_sounds_of_its_own()));
}

#[test]
fn a_preset_is_found_by_its_number_among_those_listed() {
    let presets = [preset(0, "Small Room"), preset(4, "Large Hall")];
    assert_eq!(listed(&presets, 4), Ok(&presets[1]));
    assert!(listed(&presets, 1).is_err());
    assert_eq!(listed(&[], 0), Err(no_sounds_of_its_own()));
}

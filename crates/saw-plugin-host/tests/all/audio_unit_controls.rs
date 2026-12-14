use std::thread;
use std::time::{Duration, Instant};

use saw_plugin_host::audio_unit::{self, AudioUnitPlugin};
use saw_plugin_host::controls::{Outcome, Setter, listing_for_claude, probe};
use saw_plugin_host::{Parameter, Plugin, Probed, Refused, Setup};

use crate::common::{MOST_FRAMES_A_BLOCK, SAMPLE_RATE};

const DELAY_CODES: &str = "aufx:dely:appl";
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

fn named(parameters: &[Parameter], name: &str) -> Parameter {
    parameters.iter().find(|parameter| parameter.name == name).cloned().unwrap_or_else(|| panic!("no {name:?} in {parameters:?}"))
}

fn announced(plugin: &mut dyn Probed, id: u32, value: f32) -> Result<(), Refused> {
    plugin.turn_parameter(id, value)
}

fn unannounced(plugin: &mut dyn Probed, id: u32, value: f32) -> Result<(), Refused> {
    plugin.set_parameter(id, value)
}

fn delays_mix_set(set: Setter) -> Outcome {
    let mut delay = loaded(DELAY_CODES);
    let from = delay.state().expect("a state");
    let mix = named(&delay.parameters(), "Dry/Wet Mix");
    let probe = probe(&mut delay, &from, &[mix], set, &mut settled);
    probe.tried[0].outcome.clone().expect("the mix is set")
}

#[test]
fn apples_delay_offers_its_controls_by_name_with_units_and_ranges() {
    let parameters = loaded(DELAY_CODES).parameters();
    let cutoff = named(&parameters, "Lowpass Cutoff Frequency");
    assert_eq!((cutoff.unit.as_str(), cutoff.least, cutoff.most), ("Hz", 10.0, 24_000.0));
    assert_eq!(named(&parameters, "Delay Time").unit, "s");
    assert!(parameters.iter().all(|parameter| parameter.writable), "{parameters:?}");
}

#[test]
fn a_control_set_as_a_window_sets_it_changes_the_sound_and_the_state_and_is_heard() {
    let outcome = delays_mix_set(&mut announced);
    assert!(outcome.state_changed && outcome.sound_changed && outcome.heard, "{outcome:?}");
    assert_eq!(outcome.reads_back, 0.0);
}

#[test]
fn a_control_set_without_announcing_it_changes_the_state_but_is_not_heard() {
    let outcome = delays_mix_set(&mut unannounced);
    assert!(outcome.state_changed && !outcome.heard, "{outcome:?}");
}

#[test]
fn apples_eq_repeats_each_bands_control_names_so_claude_is_told_them_numbered() {
    let parameters = loaded(EQ_CODES).parameters();
    assert!(parameters.iter().filter(|parameter| parameter.name == "Frequency").count() > 1, "{parameters:?}");
    let listing = listing_for_claude(&parameters);
    assert!(listing.contains("\nFrequency 2: "), "{listing}");
}

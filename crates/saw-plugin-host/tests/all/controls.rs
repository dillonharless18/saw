use saw_plugin_host::controls::{Findings, Probe, Setter, difference, line_for_claude, listing_for_claude, named_for_claude, probe, report, says_what_it_does, sound_changed, sweep, worth_trying};
use saw_plugin_host::{Found, Frame, Parameter, Plugin, Probed, PluginKind, Refused, Setup, fake};

use crate::common::{MOST_FRAMES_A_BLOCK, SAMPLE_RATE};

fn fake(name: &str) -> Box<dyn Probed> {
    fake::probed(name, Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: MOST_FRAMES_A_BLOCK }).expect("a fake loads")
}

fn settled(_plugin: &dyn Plugin) {}

fn announced(plugin: &mut dyn Probed, id: u32, value: f32) -> Result<(), Refused> {
    plugin.turn_parameter(id, value)
}

fn unannounced(plugin: &mut dyn Probed, id: u32, value: f32) -> Result<(), Refused> {
    plugin.set_parameter(id, value)
}

fn control(name: &str, unit: &str, least: f32, most: f32, value: f32) -> Parameter {
    Parameter { id: 0, name: name.to_string(), value, least, most, unit: unit.to_string(), writable: true, logarithmic: false, can_ramp: false, value_names: Vec::new() }
}

fn probed_with(plugin: &mut dyn Probed, set: Setter) -> Probe {
    let from = plugin.state().expect("a state");
    let chosen = worth_trying(&plugin.parameters());
    probe(plugin, &from, &chosen, set, &mut settled)
}

fn probed(plugin: &mut dyn Probed) -> Probe {
    probed_with(plugin, &mut announced)
}

#[test]
fn a_name_that_only_numbers_a_slot_says_nothing_of_what_it_does() {
    for name in ["Param 37", "Parameter 12", "Automation 1", "#5", "", "P12", "Macro 3", "CC 74", "Unassigned", "Performance Parameter 3"] {
        assert!(!says_what_it_does(name), "{name:?}");
    }
    for name in ["Filter Cutoff", "Dry/Wet Mix", "Delay Time", "Volume", "Osc 2 Detune"] {
        assert!(says_what_it_does(name), "{name:?}");
    }
}

#[test]
fn claude_reads_a_control_as_its_range_and_unit_or_its_named_values_and_where_it_is_now() {
    assert_eq!(line_for_claude(&control("Cutoff", "Hz", 20.0, 20_000.0, 1_200.0)), "Cutoff: 20 to 20000 Hz, now 1200");
    assert_eq!(line_for_claude(&control("Bypass", "on or off", 0.0, 1.0, 1.0)), "Bypass: on or off, now on");
    let shape = Parameter { value_names: vec!["Sine".to_string(), "Saw".to_string()], ..control("Shape", "", 0.0, 1.0, 1.0) };
    assert_eq!(line_for_claude(&shape), "Shape: one of Sine, Saw, now Saw");
}

#[test]
fn claude_is_shown_only_the_controls_the_host_may_set() {
    let meter = Parameter { writable: false, ..control("Output Level", "dB", -96.0, 0.0, -12.0) };
    assert_eq!(listing_for_claude(&[control("Mix", "%", 0.0, 100.0, 50.0), meter]), "Mix: 0 to 100 %, now 50\n");
}

#[test]
fn the_probe_tries_only_settable_named_controls_that_have_a_range() {
    let fixed = control("Fixed", "", 1.0, 1.0, 1.0);
    let read_only = Parameter { writable: false, ..control("Meter", "dB", -96.0, 0.0, 0.0) };
    let tried = worth_trying(&[control("Param 1", "", 0.0, 1.0, 0.0), fixed, read_only, control("Mix", "%", 0.0, 100.0, 50.0)]);
    assert_eq!(tried.iter().map(|parameter| parameter.name.as_str()).collect::<Vec<_>>(), ["Mix"]);
}

#[test]
fn a_sound_has_changed_only_past_a_whisper_and_well_past_what_it_varies_by_by_itself() {
    let quiet = [Frame { left: 0.0, right: 0.0 }];
    let a_whisper = difference(&quiet, &[Frame { left: 0.000_01, right: 0.000_01 }]);
    let a_note = difference(&quiet, &[Frame { left: 0.01, right: 0.01 }]);
    assert!(!sound_changed(a_whisper, 0.0));
    assert!(sound_changed(a_note, 0.0));
    assert!(!sound_changed(a_note, a_note / 2.0));
}

#[test]
fn controls_that_share_a_name_are_numbered_for_claude() {
    let bands = [control("Gain", "dB", -12.0, 12.0, 0.0), control("Gain", "dB", -12.0, 12.0, 3.0), control("Mix", "%", 0.0, 100.0, 50.0)];
    assert_eq!(listing_for_claude(&bands), "Gain 1: -12 to 12 dB, now 0\nGain 2: -12 to 12 dB, now 3\nMix: 0 to 100 %, now 50\n");
}

#[test]
fn setting_the_fakes_level_changes_its_state_and_its_sound_and_is_heard() {
    let mut controls = fake("controls");
    let probe = probed(&mut *controls);
    assert_eq!(probe.varies_by_itself, 0.0);
    assert_eq!(probe.tried.len(), 1, "{probe:?}");
    let outcome = probe.tried[0].outcome.as_ref().expect("the level is set");
    assert!(outcome.state_changed && outcome.heard, "{outcome:?}");
    assert!(outcome.sound_changed);
    assert_eq!(outcome.reads_back, 0.0);
}

#[test]
fn the_probe_leaves_the_plugin_in_the_state_it_found_it() {
    let mut controls = fake("controls");
    let from = controls.state().expect("a state");
    let _probe = probed(&mut *controls);
    assert_eq!(controls.state().expect("a state"), from);
}

#[test]
fn a_plugin_with_no_controls_has_nothing_tried() {
    assert_eq!(probed(&mut *fake("sounds")).tried, Vec::new());
}

#[test]
fn the_report_counts_names_lists_for_claude_and_says_what_setting_did() {
    let mut controls = fake("controls");
    let parameters = controls.parameters();
    let announced = probed(&mut *controls);
    let found = Found { id: "fake:controls".to_string(), name: "Controls".to_string(), maker: "SAW".to_string(), kind: PluginKind::Instrument, declared: vec![] };
    let text = report(&Findings { found, parameters, announced: announced.clone(), unannounced: announced, all_listed: false });
    assert!(text.contains("Controls: 3, of which SAW may set 2"), "{text}");
    assert!(text.contains("Names that say what they do: 2 of 3"), "{text}");
    assert!(text.contains(r#"Names that don't, for example: "Param 2""#), "{text}");
    assert!(text.contains("  Level: 0 to 1 gain, now 1"), "{text}");
    assert!(text.contains("Level from 1 gain to 0 gain: reads back 0 gain, saved state changed: yes, sound changed in 2 s of a note: yes, heard by listeners (what a window listens for): yes"), "{text}");
}

#[test]
fn the_fakes_level_set_without_announcing_it_is_not_heard() {
    let probe = probed_with(&mut *fake("controls"), &mut unannounced);
    let outcome = probe.tried[0].outcome.as_ref().expect("the level is set");
    assert!(outcome.state_changed && !outcome.heard, "{outcome:?}");
}

#[test]
fn a_plugin_that_cannot_tell_its_window_refuses_an_announced_set() {
    let mut sounds = fake("sounds");
    assert!(sounds.turn_parameter(0, 0.5).is_err());
}

#[test]
fn a_plugin_that_will_not_take_its_state_back_has_its_refusal_reported() {
    let mut controls = fake("controls");
    let chosen = worth_trying(&controls.parameters());
    let probe = probe(&mut *controls, b"not a state", &chosen, &mut announced, &mut settled);
    assert!(probe.refused.is_some() && probe.tried.is_empty(), "{probe:?}");
    let found = Found { id: "fake:controls".to_string(), name: "Controls".to_string(), maker: "SAW".to_string(), kind: PluginKind::Instrument, declared: vec![] };
    let text = report(&Findings { found, parameters: controls.parameters(), announced: probe.clone(), unannounced: probe, all_listed: false });
    assert!(text.contains("Nothing tried: the plugin would not take its own state back"), "{text}");
}

#[test]
fn a_numbered_name_from_claudes_listing_finds_its_control() {
    let bands = [control("Gain", "dB", -12.0, 12.0, 0.0), Parameter { id: 1, ..control("Gain", "dB", -12.0, 12.0, 3.0) }];
    assert_eq!(named_for_claude(&bands, "gain 2").map(|parameter| parameter.id), Some(1));
    assert_eq!(named_for_claude(&bands, "Gain"), None);
}

#[test]
fn a_sweep_goes_from_where_a_control_is_to_its_other_end_and_back_in_even_steps() {
    assert_eq!(sweep(&control("Mix", "%", 0.0, 100.0, 0.0), 4), vec![0.0, 25.0, 50.0, 75.0, 100.0, 75.0, 50.0, 25.0, 0.0]);
}

#[test]
fn a_sweep_of_no_steps_is_taken_as_one() {
    assert_eq!(sweep(&control("Mix", "%", 0.0, 100.0, 0.0), 0), vec![0.0, 100.0, 0.0]);
}

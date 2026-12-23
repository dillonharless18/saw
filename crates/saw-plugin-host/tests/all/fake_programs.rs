use saw_plugin_host::which_sound::{Attempt, Look, attempts, look, readable_text};
use saw_plugin_host::{Parameter, Plugin, Probed, Preset, Setup, fake};

use crate::common::{MOST_FRAMES_A_BLOCK, SAMPLE_RATE};

const RHODES: &[u8] = br#"sound="Rhodes""#;
const WURLI: &[u8] = br#"sound="Wurli""#;
const CLAV: &[u8] = br#"sound="Clav""#;

fn fake(name: &str) -> Box<dyn Probed> {
    fake::probed(name, Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: MOST_FRAMES_A_BLOCK }).expect("a fake loads")
}

fn settled(_plugin: &dyn Plugin) {}

fn tried(plugin: &mut dyn Probed) -> Vec<Attempt> {
    let from = plugin.state().expect("a state");
    let selectors = plugin.parameters();
    attempts(plugin, &from, &selectors, &mut settled)
}

fn said(attempt: &Attempt) -> (String, bool, Vec<String>) {
    let outcome = attempt.outcome.as_ref().expect("the attempt is taken");
    (attempt.tried.to_string(), outcome.state_changed, outcome.came.clone())
}

#[test]
fn the_fake_with_programs_keeps_its_sounds_name_as_readable_text_in_its_state() {
    let mut programs = fake("programs");
    assert_eq!(programs.state(), Ok(RHODES.to_vec()));
    programs.open_window("Keys").expect("its window opens");
    assert_eq!(readable_text(&programs.state().expect("a state")), ["sound", "Wurli"]);
}

#[test]
fn the_fake_with_programs_names_its_program_parameter_and_present_sound() {
    let programs = fake("programs");
    let names = ["Rhodes", "Wurli", "Clav"].map(ToString::to_string).to_vec();
    assert_eq!(programs.parameters(), vec![Parameter { id: 0, name: "Program".to_string(), value: 0.0, least: 0.0, most: 2.0, unit: String::new(), writable: true, logarithmic: false, can_ramp: false, value_names: names }]);
    assert_eq!(programs.present_preset(), Some(Preset { number: 0, name: "Rhodes".to_string() }));
}

#[test]
fn a_look_holds_the_state_the_parameters_and_the_present_preset() {
    let programs = fake("programs");
    let Look { state, parameters, present } = look(&*programs).expect("a look");
    assert_eq!((state.as_slice(), parameters.len(), present.map(|preset| preset.name)), (RHODES, 1, Some("Rhodes".to_string())));
}

#[test]
fn the_probe_puts_the_state_back_once_as_a_baseline_then_tries_the_selector_then_programs_0_to_5_each_from_the_state_left_and_puts_it_back() {
    let mut programs = fake("programs");
    programs.open_window("Keys").expect("its window opens");
    let tried = tried(&mut *programs);
    assert_eq!(
        tried.iter().map(said).collect::<Vec<_>>(),
        vec![
            ("Your sound put back, nothing else done".to_string(), false, Vec::new()),
            ("Setting Program to 2".to_string(), true, vec!["Clav".to_string()]),
            ("Program change 0".to_string(), true, vec!["Rhodes".to_string()]),
            ("Program change 1".to_string(), false, Vec::new()),
            ("Program change 2".to_string(), true, vec!["Clav".to_string()]),
            ("Program change 3".to_string(), false, Vec::new()),
            ("Program change 4".to_string(), false, Vec::new()),
            ("Program change 5".to_string(), false, Vec::new()),
        ]
    );
    assert_eq!(programs.state(), Ok(WURLI.to_vec()));
}

#[test]
fn a_program_change_is_heard_as_the_fake_switches_its_sound() {
    let mut programs = fake("programs");
    programs.change_program(2).expect("a program change is taken");
    assert_eq!(programs.state(), Ok(CLAV.to_vec()));
}

#[test]
fn the_probe_on_a_plugin_with_neither_parameters_nor_program_change_says_each_was_refused() {
    let mut sounds = fake("sounds");
    let tried = tried(&mut *sounds);
    assert_eq!(tried.len(), 7);
    assert!(tried[0].outcome.as_ref().is_ok_and(|outcome| !outcome.state_changed), "{tried:?}");
    assert!(tried[1..].iter().all(|attempt| attempt.outcome == Err("this plugin takes no program change".to_string())), "{tried:?}");
}

#[test]
fn a_plugin_without_parameters_lists_none_and_refuses_to_set_one() {
    let mut sounds = fake("sounds");
    assert_eq!(sounds.parameters(), Vec::new());
    assert!(sounds.set_parameter(0, 1.0).is_err());
    assert_eq!(sounds.present_preset(), None);
}

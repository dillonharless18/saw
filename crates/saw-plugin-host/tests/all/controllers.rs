use saw_plugin_host::controls::{CONTROLLERS_PROBED, ControllerTried, ControllersProbe, controllers_report, probe_controllers};
use saw_plugin_host::{Found, Plugin, PluginKind, Probed, Setup, fake};

use crate::common::{MOST_FRAMES_A_BLOCK, SAMPLE_RATE};

const CHANNEL_VOLUME: u8 = 7;

fn fake(name: &str) -> Box<dyn Probed> {
    fake::probed(name, Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: MOST_FRAMES_A_BLOCK }).expect("a fake loads")
}

fn settled(_plugin: &dyn Plugin) {}

fn probed(plugin: &mut dyn Probed) -> ControllersProbe {
    let from = plugin.state().expect("a state");
    probe_controllers(plugin, &from, CONTROLLERS_PROBED, &mut settled).expect("the fake takes its state back")
}

fn changed(tried: &[ControllerTried]) -> Vec<&ControllerTried> {
    tried.iter().filter(|tried| tried.changed_at.is_some()).collect()
}

#[test]
fn every_controller_from_1_to_119_is_tried() {
    let tried = probed(&mut *fake("controls")).tried;
    assert_eq!(tried.iter().map(|tried| tried.controller).collect::<Vec<_>>(), (1..=119).collect::<Vec<_>>());
}

#[test]
fn the_controller_the_fake_listens_to_is_found_with_the_value_that_changed_it_and_the_control_it_moved() {
    let tried = probed(&mut *fake("controls")).tried;
    assert_eq!(
        changed(&tried),
        [&ControllerTried { controller: CHANNEL_VOLUME, changed_at: Some(0), moved: vec!["Level".to_string()] }],
        "127 is where the fake's level already is, so 0 is tried next; its read-only meter moves too but is not a control SAW may set"
    );
}

#[test]
fn a_plugin_whose_state_stays_put_while_it_plays_is_seen_not_to_change_by_itself() {
    assert!(!probed(&mut *fake("controls")).changes_by_itself);
}

#[test]
fn the_controller_probe_leaves_the_plugin_in_the_state_it_found_it() {
    let mut controls = fake("controls");
    let from = controls.state().expect("a state");
    let _tried = probed(&mut *controls);
    assert_eq!(controls.state().expect("a state"), from);
}

#[test]
fn a_plugin_that_will_not_take_its_state_back_refuses_the_controller_probe() {
    let mut controls = fake("controls");
    assert!(probe_controllers(&mut *controls, &[1, 2, 3], CONTROLLERS_PROBED, &mut settled).is_err());
}

fn found() -> Found {
    Found { id: "au:aumu:Syn2:IKml".to_string(), name: "Syntronik 2".to_string(), maker: "IK Multimedia".to_string(), kind: PluginKind::Instrument, declared: vec![] }
}

#[test]
fn the_controller_report_lists_each_controller_that_changed_the_saved_state_and_counts_the_rest() {
    let tried = vec![
        ControllerTried { controller: 1, changed_at: Some(127), moved: vec!["Mod Wheel".to_string(), "Vibrato".to_string()] },
        ControllerTried { controller: 2, changed_at: None, moved: Vec::new() },
        ControllerTried { controller: 74, changed_at: Some(0), moved: Vec::new() },
        ControllerTried { controller: 75, changed_at: None, moved: Vec::new() },
    ];
    let text = controllers_report(&found(), &ControllersProbe { changes_by_itself: false, tried });
    assert!(!text.contains("changes from playing"), "{text}");
    assert!(text.starts_with("Syntronik 2 by IK Multimedia (au:aumu:Syn2:IKml), an instrument\n"), "{text}");
    assert!(text.contains("Sent CC 1 to 119 one at a time"), "{text}");
    assert!(text.contains("Controllers that changed its saved state: 2 of 4\n"), "{text}");
    assert!(text.contains("  CC 1 at 127: moved Mod Wheel, Vibrato\n"), "{text}");
    assert!(text.contains("  CC 74 at 0: moved no settable control\n"), "{text}");
    assert!(text.contains("Controllers that changed nothing: 2\n"), "{text}");
}

#[test]
fn a_report_with_no_controller_that_changed_anything_says_so() {
    let tried = vec![ControllerTried { controller: 1, changed_at: None, moved: Vec::new() }];
    let text = controllers_report(&found(), &ControllersProbe { changes_by_itself: false, tried });
    assert!(text.contains("Controllers that changed its saved state: 0 of 1\n  none\n"), "{text}");
}

#[test]
fn a_report_on_a_plugin_whose_state_changes_by_itself_warns_that_a_change_may_not_be_the_controllers() {
    let tried = vec![ControllerTried { controller: 1, changed_at: Some(127), moved: Vec::new() }];
    let text = controllers_report(&found(), &ControllersProbe { changes_by_itself: true, tried });
    assert!(text.contains("Its saved state changes from playing a block with no controller at all, so a change below may not be the controller's doing.\n"), "{text}");
}

use saw_plugin_host::sounds::{Tried, chosen, report};
use saw_plugin_host::{Found, PluginKind, Preset};

fn found(id: &str, name: &str) -> Found {
    Found { id: id.to_string(), name: name.to_string(), maker: "Maker".to_string(), kind: PluginKind::Instrument, declared: vec![] }
}

fn preset(number: i32, name: &str) -> Preset {
    Preset { number, name: name.to_string() }
}

fn installed() -> Vec<Found> {
    vec![found("au:aumu:syn2:mkr1", "Synth 2"), found("au:aumu:syn3:mkr1", "Synth 2 Bass"), found("au:aufx:dly :mkr1", "Delay")]
}

fn ids(found: Vec<&Found>) -> Vec<&str> {
    found.into_iter().map(|found| found.id.as_str()).collect()
}

#[test]
fn a_plugin_is_chosen_by_its_id_then_by_its_whole_name_then_by_part_of_its_name() {
    let installed = installed();
    assert_eq!(ids(chosen(&installed, "au:aumu:syn3:mkr1")), ["au:aumu:syn3:mkr1"]);
    assert_eq!(ids(chosen(&installed, "synth 2")), ["au:aumu:syn2:mkr1"]);
    assert_eq!(ids(chosen(&installed, "SYNTH")), ["au:aumu:syn2:mkr1", "au:aumu:syn3:mkr1"]);
    assert_eq!(ids(chosen(&installed, "Choir")), Vec::<&str>::new());
}

#[test]
fn the_report_lists_each_factory_preset_the_present_one_and_what_a_pick_changed() {
    let tried = Tried { picked: preset(1, "Soft"), state_changed: true, present_after: Some(preset(1, "Soft")), heard: true };
    assert_eq!(
        report(&found("au:aumu:syn2:mkr1", "Synth 2"), 4, &[preset(0, "Full"), preset(1, "Soft")], Some(&preset(0, "Full")), Some(&tried)),
        "Synth 2 by Maker (au:aumu:syn2:mkr1), an instrument\n\
         Saved state: 4 bytes\n\
         Factory presets: 2\n\
         \x20 0  Full\n\
         \x20 1  Soft\n\
         Present preset: 0  Full\n\
         Picked 1  Soft:\n\
         \x20 saved state changed: yes\n\
         \x20 present preset now: 1  Soft\n\
         \x20 SAW heard the change: yes\n"
    );
}

#[test]
fn the_report_says_plainly_when_a_plugin_offers_the_host_no_presets() {
    assert_eq!(
        report(&found("au:aumu:syn2:mkr1", "Synth 2"), 0, &[], None, None),
        "Synth 2 by Maker (au:aumu:syn2:mkr1), an instrument\n\
         Saved state: 0 bytes\n\
         Factory presets: none offered to the host\n\
         Present preset: none reported\n"
    );
}

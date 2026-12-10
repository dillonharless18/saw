use saw_plugin_host::app::{HostSeen, missing};

fn seen(bundle_identifier: Option<&str>, app_launched: bool) -> HostSeen {
    HostSeen { bundle_identifier: bundle_identifier.map(str::to_string), app_launched }
}

#[test]
fn a_launched_app_with_a_bundle_identifier_misses_nothing() {
    assert!(missing(&seen(Some("com.saw.app.plugin-helper"), true)).is_empty());
}

#[test]
fn a_bare_executable_that_never_launched_an_app_misses_both() {
    assert_eq!(missing(&seen(None, false)), ["a bundle identifier", "a launched app"]);
}

#[test]
fn an_empty_bundle_identifier_is_no_identifier() {
    assert_eq!(missing(&seen(Some(""), true)), ["a bundle identifier"]);
}

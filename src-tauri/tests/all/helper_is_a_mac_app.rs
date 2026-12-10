use saw_plugin_host::link::Helper;
use saw_plugin_host::{Reply, Request};

use crate::common::{SAMPLE_RATE, the_helper};

const NEEDS_AN_APP: &str = "fake:needs-an-app";

#[test]
fn a_plugin_that_needs_its_host_to_be_a_launched_app_with_a_bundle_identifier_loads_in_the_helper() {
    let (mut helper, _asker) = Helper::start(the_helper(), SAMPLE_RATE).expect("the helper starts");

    let reply = helper.answer(&Request::Load { id: NEEDS_AN_APP.to_string() }).expect("the helper answers");

    assert_eq!(reply, Reply::Loaded);
}

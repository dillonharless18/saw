use std::thread;

use saw_plugin_host::link::Helper;
use saw_plugin_host::{Reply, Request};

use crate::common::{SAMPLE_RATE, the_fake_helper};

const NEEDS_AN_APP: &str = "fake:needs-an-app";
const HELPERS_STARTED_AT_ONCE: usize = 32;

fn needs_an_app_loaded_in_a_new_helper() -> Reply {
    let (mut helper, _asker) = Helper::start(the_fake_helper(), SAMPLE_RATE).expect("the helper starts");
    helper.answer(&Request::Load { id: NEEDS_AN_APP.to_string() }).expect("the helper answers")
}

#[test]
fn a_plugin_that_needs_its_host_to_be_a_launched_app_with_a_bundle_identifier_loads_in_the_helper() {
    assert_eq!(needs_an_app_loaded_in_a_new_helper(), Reply::Loaded);
}

#[test]
fn a_plugin_that_needs_a_launched_app_loads_in_every_helper_of_many_started_at_once() {
    let starting: Vec<_> = (0..HELPERS_STARTED_AT_ONCE).map(|_| thread::spawn(needs_an_app_loaded_in_a_new_helper)).collect();
    let replies: Vec<Reply> = starting.into_iter().map(|helper| helper.join().expect("the helper's thread ends")).collect();

    assert_eq!(replies, vec![Reply::Loaded; HELPERS_STARTED_AT_ONCE]);
}

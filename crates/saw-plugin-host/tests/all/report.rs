use saw_plugin_host::{Reply, Request};

use crate::common::{A4, FAKE_TONE, first_sounding, host_with_the_fake, loaded, on, rendered};

#[test]
fn the_fake_reports_no_latency_and_no_tail() {
    assert_eq!(
        loaded(FAKE_TONE).answer(Request::Report),
        Reply::Report {
            latency_frames: 0,
            tail_frames: 0
        }
    );
}

#[test]
fn no_report_without_a_plugin() {
    assert_eq!(
        host_with_the_fake().answer(Request::Report),
        Reply::Refused {
            reason: "no plugin is loaded".to_string()
        }
    );
}

#[test]
fn a_reset_silences_every_held_note() {
    let mut host = loaded(FAKE_TONE);
    rendered(&mut host, &[on(0, A4)]);
    assert_eq!(host.answer(Request::Reset), Reply::Reset);
    assert_eq!(first_sounding(&rendered(&mut host, &[])), None);
}

#[test]
fn a_new_load_replaces_the_plugin_and_its_held_notes() {
    let mut host = loaded(FAKE_TONE);
    rendered(&mut host, &[on(0, A4)]);
    assert_eq!(
        host.answer(Request::Load {
            id: FAKE_TONE.to_string()
        }),
        Reply::Loaded
    );
    assert_eq!(first_sounding(&rendered(&mut host, &[])), None);
}

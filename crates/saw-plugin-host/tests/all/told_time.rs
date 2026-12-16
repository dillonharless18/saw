use saw_plugin_host::Frame;
use saw_plugin_host::fake::told_time_frame;
use saw_plugin_host::host_time::{Meter, Transport};

use crate::common::{BLOCK, loaded};

const FAKE_TOLD_TIME: &str = "fake:told-time";
const PLAYING_AT_120: Transport = Transport { playing: true, sample: 9_000, tempo: 120.0, meter: Meter::FOUR_FOUR, cycle: None };

#[test]
fn a_render_at_a_transport_tells_the_plugin_before_it_renders() {
    let mut host = loaded(FAKE_TOLD_TIME);
    let mut out = vec![Frame::SILENCE; BLOCK];
    host.render_at(PLAYING_AT_120, &[], &mut out).expect("a block within the most");
    assert_eq!(out[0], Frame { left: 9_000.0, right: 120.0 });
    assert_eq!(out[BLOCK - 1], told_time_frame(PLAYING_AT_120.after(BLOCK - 1)));
}

#[test]
fn a_render_told_nothing_leaves_the_plugin_where_it_was_told_last() {
    let mut host = loaded(FAKE_TOLD_TIME);
    let stopped = Transport { playing: false, ..PLAYING_AT_120 };
    let mut out = vec![Frame::SILENCE; BLOCK];
    host.render_at(stopped, &[], &mut out).expect("a block within the most");
    host.render(&[], &mut out).expect("a block within the most");
    assert!(out.iter().all(|frame| *frame == Frame { left: 9_000.0, right: 0.0 }));
}

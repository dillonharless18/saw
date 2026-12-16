use saw_plugin_host::Frame;
use saw_plugin_host::host_time::{Meter, Transport};

use crate::common::counting::allocations_and_frees_while;
use crate::common::{A4, BLOCK, FAKE_TONE, loaded, off, on};

#[test]
fn rendering_through_the_host_allocates_nothing() {
    let mut host = loaded(FAKE_TONE);
    let mut out = vec![Frame::SILENCE; BLOCK];
    let notes = [on(0, A4), on(10, A4 + 3), off(200, A4), off(BLOCK as u32 + 9, A4 + 3)];
    let counted = allocations_and_frees_while(|| {
        host.render(&notes, &mut out).expect("a block within the most");
        host.render(&[], &mut out).expect("a block within the most");
    });
    assert_eq!(counted, 0);
}

#[test]
fn rendering_told_the_time_allocates_nothing() {
    let mut host = loaded("fake:told-time");
    let mut out = vec![Frame::SILENCE; BLOCK];
    let now = Transport { playing: true, sample: 48_000, tempo: 120.0, meter: Meter::FOUR_FOUR, cycle: None };
    let counted = allocations_and_frees_while(|| {
        host.render_at(now, &[], &mut out).expect("a block within the most");
        host.render_at(now.after(BLOCK), &[], &mut out).expect("a block within the most");
    });
    assert_eq!(counted, 0);
}

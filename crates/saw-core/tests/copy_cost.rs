mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use common::{BAR, C4, SIXTEENTH, project_with};
use saw_core::{BarsCopy, Command, Note, Session};

struct CountingAllocator;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let live = LIVE.fetch_add(layout.size(), Ordering::SeqCst) + layout.size();
        PEAK.fetch_max(live, Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::SeqCst);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING: CountingAllocator = CountingAllocator;

const MIB: usize = 1 << 20;

#[test]
fn a_copy_refused_for_adding_too_many_notes_is_refused_before_any_copy_is_made() {
    let dense = (0..20_000).map(|i| Note::new(C4, i % BAR, SIXTEENTH, 100)).collect();
    let mut s = Session::new(project_with(dense).0);
    s.edit(vec![Command::SetLength { bars: 999 }]).unwrap();
    let copy = BarsCopy { track: Some("Synth"), from_start_bar: 3, from_end_bar: 3, to_start_bar: 4, times: 400, variation: None, into: None };

    let before = LIVE.load(Ordering::SeqCst);
    PEAK.store(before, Ordering::SeqCst);
    let refused = s.copy_bars(copy).map(|_| ()).unwrap_err().to_string();
    let grew = PEAK.load(Ordering::SeqCst) - before;

    assert!(refused.starts_with("nothing was proposed: a proposal adds at most 20000 notes"), "{refused}");
    assert!(refused.contains("would add 8000000"), "{refused}");
    assert!(s.proposal().is_none());
    assert!(grew < 16 * MIB, "grew by {} MiB", grew / MIB);
}

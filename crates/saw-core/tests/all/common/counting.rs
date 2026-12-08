use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

pub struct CountingAllocator;

thread_local! {
    static LIVE: Cell<usize> = const { Cell::new(0) };
    static PEAK: Cell<usize> = const { Cell::new(0) };
}

fn on_this_thread(change: impl FnOnce(&Cell<usize>, &Cell<usize>)) {
    let _a_thread_being_torn_down_has_nothing_to_count = LIVE.try_with(|live| PEAK.try_with(|peak| change(live, peak)));
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        on_this_thread(|live, peak| {
            live.set(live.get() + layout.size());
            peak.set(peak.get().max(live.get()));
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        on_this_thread(|live, _| live.set(live.get().saturating_sub(layout.size())));
        unsafe { System.dealloc(ptr, layout) }
    }
}

pub const MIB: usize = 1 << 20;

pub fn growth_while<T>(work: impl FnOnce() -> T) -> (T, usize) {
    let before = LIVE.with(Cell::get);
    PEAK.with(|peak| peak.set(before));
    let done = work();
    (done, PEAK.with(Cell::get).saturating_sub(before))
}

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct CountedOnThisThread;

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static COUNTED: Cell<usize> = const { Cell::new(0) };
    static LIVE_BYTES: Cell<usize> = const { Cell::new(0) };
    static PEAK_BYTES: Cell<usize> = const { Cell::new(0) };
}

fn held(change: impl FnOnce(&Cell<usize>, &Cell<usize>)) {
    let _a_thread_being_torn_down_has_nothing_to_hold = LIVE_BYTES.try_with(|live| PEAK_BYTES.try_with(|peak| change(live, peak)));
}

fn count() {
    let _outside_a_thread_there_is_nothing_to_count = COUNTING.try_with(|counting| {
        if counting.get() {
            COUNTED.with(|counted| counted.set(counted.get() + 1));
        }
    });
}

unsafe impl GlobalAlloc for CountedOnThisThread {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        held(|live, peak| {
            live.set(live.get() + layout.size());
            peak.set(peak.get().max(live.get()));
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count();
        held(|live, _| live.set(live.get().saturating_sub(layout.size())));
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountedOnThisThread = CountedOnThisThread;

pub fn allocations_and_frees_while(work: impl FnOnce()) -> usize {
    COUNTED.with(|counted| counted.set(0));
    COUNTING.with(|counting| counting.set(true));
    work();
    COUNTING.with(|counting| counting.set(false));
    COUNTED.with(Cell::get)
}

#[allow(dead_code)]
pub const MIB: usize = 1 << 20;

#[allow(dead_code)]
pub fn most_bytes_held_while<T>(work: impl FnOnce() -> T) -> (T, usize) {
    let before = LIVE_BYTES.with(Cell::get);
    PEAK_BYTES.with(|peak| peak.set(before));
    let done = work();
    (done, PEAK_BYTES.with(Cell::get).saturating_sub(before))
}

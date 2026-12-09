use std::sync::atomic::{AtomicUsize, Ordering};

type MallocLogger = unsafe extern "C" fn(u32, usize, usize, usize, usize, u32);

const ALLOCATED: u32 = 2;
const FREED: u32 = 4;
const NO_THREAD: usize = 0;

unsafe extern "C" {
    static mut malloc_logger: Option<MallocLogger>;
    fn pthread_self() -> usize;
}

static WATCHED: AtomicUsize = AtomicUsize::new(NO_THREAD);
static COUNTED: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" fn count(kind: u32, _zone: usize, _first: usize, _second: usize, _result: usize, _frames_to_skip: u32) {
    if kind & (ALLOCATED | FREED) != 0 && WATCHED.load(Ordering::Relaxed) == unsafe { pthread_self() } {
        COUNTED.fetch_add(1, Ordering::Relaxed);
    }
}

pub fn mallocs_and_frees_while(work: impl FnOnce()) -> usize {
    let before = unsafe { malloc_logger };
    unsafe { malloc_logger = Some(count) };
    COUNTED.store(0, Ordering::Relaxed);
    WATCHED.store(unsafe { pthread_self() }, Ordering::Relaxed);
    work();
    WATCHED.store(NO_THREAD, Ordering::Relaxed);
    unsafe { malloc_logger = before };
    COUNTED.load(Ordering::Relaxed)
}

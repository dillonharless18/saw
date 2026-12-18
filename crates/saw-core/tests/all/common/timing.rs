use std::time::Duration;

#[repr(C)]
struct Timespec {
    seconds: i64,
    nanoseconds: i64,
}

#[cfg(target_os = "macos")]
const THIS_THREADS_CPU_TIME: i32 = 16;
#[cfg(target_os = "linux")]
const THIS_THREADS_CPU_TIME: i32 = 3;

unsafe extern "C" {
    fn clock_gettime(clock: i32, now: *mut Timespec) -> i32;
}

fn cpu_time_of_this_thread() -> Duration {
    let mut now = Timespec { seconds: 0, nanoseconds: 0 };
    let failed = unsafe { clock_gettime(THIS_THREADS_CPU_TIME, &mut now) } != 0;
    assert!(!failed, "this thread's CPU time can be read");
    Duration::new(now.seconds as u64, now.nanoseconds as u32)
}

pub fn cpu_time_of<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let started = cpu_time_of_this_thread();
    let done = work();
    (done, cpu_time_of_this_thread() - started)
}

pub fn fastest_of_each<S, const N: usize>(runs: usize, sizes: [u64; N], mut setup: impl FnMut(u64) -> S, mut work: impl FnMut(&mut S)) -> [Duration; N] {
    let mut fastest = [Duration::MAX; N];
    for _ in 0..runs {
        for (size, best) in sizes.iter().zip(fastest.iter_mut()) {
            let mut ready = setup(*size);
            let ((), took) = cpu_time_of(|| work(&mut ready));
            *best = (*best).min(took);
        }
    }
    fastest
}

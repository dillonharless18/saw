use std::io;
use std::time::Duration;

use crate::plugin::Setup;

const TIME_CONSTRAINT_POLICY: u32 = 2;
const TIME_CONSTRAINT_POLICY_COUNT: u32 = 4;
const KERN_SUCCESS: i32 = 0;
const PREEMPTIBLE: i32 = 1;
const A_SHARE_OF_THE_PERIOD: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeConstraint {
    pub period: Duration,
    pub computation: Duration,
    pub constraint: Duration,
}

pub fn time_constraint_of(setup: Setup) -> TimeConstraint {
    let period = Duration::from_secs_f64(setup.most_frames_a_block as f64 / f64::from(setup.sample_rate.max(1)));
    let half = period / A_SHARE_OF_THE_PERIOD;
    TimeConstraint { period, computation: half, constraint: half }
}

#[repr(C)]
struct Policy {
    period: u32,
    computation: u32,
    constraint: u32,
    preemptible: i32,
}

#[repr(C)]
struct Timebase {
    numer: u32,
    denom: u32,
}

type Pthread = *mut std::ffi::c_void;

unsafe extern "C" {
    fn pthread_self() -> Pthread;
    fn pthread_mach_thread_np(thread: Pthread) -> u32;
    fn thread_policy_set(thread: u32, flavor: u32, policy_info: *mut i32, count: u32) -> i32;
    fn thread_policy_get(thread: u32, flavor: u32, policy_info: *mut i32, count: *mut u32, get_default: *mut u32) -> i32;
    fn mach_timebase_info(info: *mut Timebase) -> i32;
}

fn this_thread() -> u32 {
    unsafe { pthread_mach_thread_np(pthread_self()) }
}

fn in_ticks(duration: Duration, timebase: &Timebase) -> u32 {
    let ticks = duration.as_nanos() * u128::from(timebase.denom) / u128::from(timebase.numer.max(1));
    u32::try_from(ticks).unwrap_or(u32::MAX)
}

fn timebase() -> io::Result<Timebase> {
    let mut timebase = Timebase { numer: 0, denom: 0 };
    match unsafe { mach_timebase_info(&raw mut timebase) } {
        KERN_SUCCESS => Ok(timebase),
        refused => Err(io::Error::other(format!("the clock's timebase could not be read ({refused})"))),
    }
}

pub fn this_thread_kept_to(constraint: TimeConstraint) -> io::Result<()> {
    let timebase = timebase()?;
    let mut policy = Policy {
        period: in_ticks(constraint.period, &timebase),
        computation: in_ticks(constraint.computation, &timebase),
        constraint: in_ticks(constraint.constraint, &timebase),
        preemptible: PREEMPTIBLE,
    };
    match unsafe { thread_policy_set(this_thread(), TIME_CONSTRAINT_POLICY, (&raw mut policy).cast(), TIME_CONSTRAINT_POLICY_COUNT) } {
        KERN_SUCCESS => Ok(()),
        refused => Err(io::Error::other(format!("macOS refused real-time scheduling ({refused})"))),
    }
}

pub fn this_thread_is_kept_to_time() -> bool {
    let mut policy = Policy { period: 0, computation: 0, constraint: 0, preemptible: 0 };
    let mut count = TIME_CONSTRAINT_POLICY_COUNT;
    let mut only_the_default: u32 = 0;
    let read = unsafe { thread_policy_get(this_thread(), TIME_CONSTRAINT_POLICY, (&raw mut policy).cast(), &raw mut count, &raw mut only_the_default) };
    read == KERN_SUCCESS && only_the_default == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 48_000;
    const A_BLOCK: usize = 512;

    #[test]
    fn a_helper_is_kept_to_a_block_and_given_half_of_it_the_time_the_audio_thread_waits() {
        let constraint = time_constraint_of(Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: A_BLOCK });
        assert_eq!(constraint.period, Duration::from_nanos(10_666_667));
        assert_eq!(constraint.computation, constraint.period / 2);
        assert_eq!(constraint.constraint, constraint.period / 2);
    }

    #[test]
    fn a_thread_asks_for_real_time_and_is_then_kept_to_it() {
        let kept = std::thread::spawn(|| {
            let before = this_thread_is_kept_to_time();
            this_thread_kept_to(time_constraint_of(Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: A_BLOCK })).expect("macOS grants it");
            (before, this_thread_is_kept_to_time())
        })
        .join()
        .expect("the thread ends");
        assert_eq!(kept, (false, true));
    }
}

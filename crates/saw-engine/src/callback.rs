use std::cell::Cell;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallbackSoFar {
    pub frames: usize,
    pub elapsed: Duration,
}

#[derive(Clone, Copy)]
struct Begun {
    at: Instant,
    frames: usize,
}

thread_local! {
    static THIS_CALLBACK: Cell<Option<Begun>> = const { Cell::new(None) };
}

pub fn this_callback_so_far() -> Option<CallbackSoFar> {
    THIS_CALLBACK.get().map(|begun| CallbackSoFar { frames: begun.frames, elapsed: begun.at.elapsed() })
}

struct PutBackOnLeaving(Option<Begun>);

impl Drop for PutBackOnLeaving {
    fn drop(&mut self) {
        THIS_CALLBACK.set(self.0);
    }
}

pub(crate) fn during_a_callback<T>(frames: usize, work: impl FnOnce() -> T) -> T {
    let _outside = PutBackOnLeaving(THIS_CALLBACK.replace(Some(Begun { at: Instant::now(), frames })));
    work()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAMES: usize = 512;

    #[test]
    fn outside_a_callback_there_is_none() {
        assert_eq!(this_callback_so_far(), None);
    }

    #[test]
    fn during_a_callback_its_frames_are_known_and_after_it_there_is_none() {
        let seen = during_a_callback(FRAMES, this_callback_so_far);
        assert_eq!(seen.map(|so_far| so_far.frames), Some(FRAMES));
        assert_eq!(this_callback_so_far(), None);
    }

    #[test]
    fn the_time_since_the_callback_began_is_counted() {
        let (first, then) = during_a_callback(FRAMES, || (this_callback_so_far(), this_callback_so_far()));
        assert!(first.zip(then).is_some_and(|(first, then)| then.elapsed >= first.elapsed));
    }
}

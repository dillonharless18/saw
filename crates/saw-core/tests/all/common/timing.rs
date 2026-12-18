use std::time::{Duration, Instant};

pub fn fastest_of_each<S>(runs: usize, sizes: [u64; 2], mut setup: impl FnMut(u64) -> S, mut work: impl FnMut(S)) -> [Duration; 2] {
    let mut fastest = [Duration::MAX; 2];
    for _ in 0..runs {
        for (size, best) in sizes.iter().zip(fastest.iter_mut()) {
            let ready = setup(*size);
            let started = Instant::now();
            work(ready);
            *best = (*best).min(started.elapsed());
        }
    }
    fastest
}

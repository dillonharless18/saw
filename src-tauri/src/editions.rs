use std::sync::atomic::{AtomicU64, Ordering};

static EDITIONS: AtomicU64 = AtomicU64::new(1);

pub(crate) fn next() -> u64 {
    EDITIONS.fetch_add(1, Ordering::Relaxed)
}

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Debug, Clone)]
pub(crate) struct Dial<const N: usize>(Arc<[AtomicU32; N]>);

impl<const N: usize> Dial<N> {
    pub(crate) fn at(values: [f32; N]) -> Dial<N> {
        Dial(Arc::new(values.map(|value| AtomicU32::new(value.to_bits()))))
    }

    pub(crate) fn turn_to(&self, values: [f32; N]) {
        for (held, value) in self.0.iter().zip(values) {
            held.store(value.to_bits(), Ordering::Relaxed);
        }
    }

    pub(crate) fn read(&self) -> [f32; N] {
        std::array::from_fn(|at| f32::from_bits(self.0[at].load(Ordering::Relaxed)))
    }
}

#[cfg(test)]
mod tests {
    use super::Dial;

    #[test]
    fn a_dial_reads_back_what_it_was_turned_to_through_any_of_its_clones() {
        let dial = Dial::at([0.5, -1.0, 20_000.0]);
        let held_elsewhere = dial.clone();

        dial.turn_to([0.25, f32::MIN_POSITIVE, 400.0]);

        assert_eq!(held_elsewhere.read(), [0.25, f32::MIN_POSITIVE, 400.0]);
    }
}

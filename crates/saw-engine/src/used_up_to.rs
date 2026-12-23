#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct UsedUpTo(usize);

impl UsedUpTo {
    pub const NOTHING: UsedUpTo = UsedUpTo(0);

    pub fn mark(&mut self, place: usize) {
        self.0 = self.0.max(place + 1);
    }

    pub fn places(self) -> std::ops::Range<usize> {
        0..self.0
    }

    pub fn of_mut<T>(self, each: &mut [T]) -> &mut [T] {
        let used = self.0.min(each.len());
        &mut each[..used]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_used_reaches_up_to_the_furthest_place_marked_and_never_back() {
        let mut used = UsedUpTo::NOTHING;
        assert_eq!(used.of_mut(&mut [1, 2, 3, 4]), &mut [] as &mut [i32]);
        used.mark(2);
        used.mark(0);

        assert_eq!((used.of_mut(&mut [1, 2, 3, 4]), used.places()), (&mut [1, 2, 3][..], 0..3));
        used.mark(9);
        assert_eq!(used.of_mut(&mut [1, 2]), &mut [1, 2]);
    }
}

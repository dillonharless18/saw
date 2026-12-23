const MOST: u8 = 100;

pub(crate) fn hundredths_at(state: &[u8], at: usize) -> Option<f32> {
    state.get(at).copied().filter(|&byte| byte <= MOST).map(|byte| f32::from(byte) / f32::from(MOST))
}

pub(crate) fn in_hundredths(fraction: f32) -> u8 {
    (fraction.clamp(0.0, 1.0) * f32::from(MOST)).round() as u8
}

#[cfg(test)]
mod tests {
    use super::{hundredths_at, in_hundredths};

    #[test]
    fn a_byte_from_0_to_100_reads_as_its_share_of_100_and_any_other_or_none_reads_as_nothing() {
        assert_eq!([0, 1, 2, 3].map(|at| hundredths_at(&[0, 40, 101], at)), [Some(0.0), Some(0.4), None, None]);
    }

    #[test]
    fn a_share_is_written_as_the_nearest_whole_hundredth_kept_from_0_to_100() {
        assert_eq!([-0.5, 0.334, 0.336, 1.7].map(in_hundredths), [0, 33, 34, 100]);
    }
}

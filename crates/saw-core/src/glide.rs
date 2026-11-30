pub const MAX_GLIDE_MS: u32 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlideTime {
    ms: u32,
}

impl GlideTime {
    pub const AT_REST: GlideTime = GlideTime { ms: 50 };

    pub fn of_ms(ms: u64) -> Option<GlideTime> {
        (ms <= u64::from(MAX_GLIDE_MS)).then_some(GlideTime { ms: ms as u32 })
    }

    pub const fn ms(self) -> u32 {
        self.ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glide_time_is_a_whole_number_of_milliseconds_from_0_to_1000() {
        assert_eq!(GlideTime::of_ms(0).map(GlideTime::ms), Some(0));
        assert_eq!(GlideTime::of_ms(1000).map(GlideTime::ms), Some(1000));
        assert_eq!(GlideTime::of_ms(1001), None);
        assert_eq!(GlideTime::of_ms(u64::MAX), None);
    }

    #[test]
    fn a_glide_time_at_rest_is_50_ms() {
        assert_eq!(GlideTime::AT_REST.ms(), 50);
    }
}

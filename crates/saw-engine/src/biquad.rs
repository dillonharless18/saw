use std::f64::consts::{FRAC_1_SQRT_2, PI};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Biquad {
    pub(crate) b: [f64; 3],
    pub(crate) a: [f64; 2],
}

impl Biquad {
    pub(crate) fn low_pass(corner_hz: f64, sample_rate: u32) -> Biquad {
        let k = warped(corner_hz, sample_rate);
        let norm = 1.0 / (1.0 + k / FRAC_1_SQRT_2 + k * k);
        let b0 = k * k * norm;
        Biquad { b: [b0, 2.0 * b0, b0], a: [2.0 * (k * k - 1.0) * norm, (1.0 - k / FRAC_1_SQRT_2 + k * k) * norm] }
    }

    pub(crate) fn high_pass(corner_hz: f64, sample_rate: u32) -> Biquad {
        let k = warped(corner_hz, sample_rate);
        let norm = 1.0 / (1.0 + k / FRAC_1_SQRT_2 + k * k);
        Biquad { b: [norm, -2.0 * norm, norm], a: [2.0 * (k * k - 1.0) * norm, (1.0 - k / FRAC_1_SQRT_2 + k * k) * norm] }
    }

    pub(crate) fn gain_at(self, hz: f64, sample_rate: u32) -> f64 {
        let w = 2.0 * PI * hz / f64::from(sample_rate);
        let at = |c: [f64; 3]| {
            let re = c[0] + c[1] * w.cos() + c[2] * (2.0 * w).cos();
            let im = -c[1] * w.sin() - c[2] * (2.0 * w).sin();
            re.hypot(im)
        };
        at(self.b) / at([1.0, self.a[0], self.a[1]])
    }

    pub(crate) fn filtered(self, input: &[f64]) -> Vec<f64> {
        let mut was_in = [0.0; 2];
        let mut was_out = [0.0; 2];
        input
            .iter()
            .map(|&x| {
                let y = self.b[0] * x + self.b[1] * was_in[0] + self.b[2] * was_in[1] - self.a[0] * was_out[0] - self.a[1] * was_out[1];
                was_in = [x, was_in[0]];
                was_out = [y, was_out[0]];
                y
            })
            .collect()
    }
}

pub(crate) fn warped(corner_hz: f64, sample_rate: u32) -> f64 {
    (PI * corner_hz / f64::from(sample_rate)).tan()
}

pub(crate) fn through(filters: &[Biquad], input: &[f64]) -> Vec<f64> {
    filters.iter().fold(input.to_vec(), |signal, filter| filter.filtered(&signal))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn sine(hz: f64, frames: usize) -> Vec<f64> {
        (0..frames).map(|n| (2.0 * PI * hz * n as f64 / f64::from(RATE)).sin()).collect()
    }

    fn gain_db(filtered: &[f64]) -> f64 {
        let settled = &filtered[filtered.len() / 2..];
        let mean_square = settled.iter().map(|x| x * x).sum::<f64>() / settled.len() as f64;
        10.0 * (2.0 * mean_square).log10()
    }

    #[test]
    fn a_butterworth_low_or_high_pass_is_3_db_down_at_its_corner_and_passes_far_from_it() {
        let frames = RATE as usize;
        assert!((gain_db(&Biquad::low_pass(1_000.0, RATE).filtered(&sine(1_000.0, frames))) + 3.01).abs() < 0.05);
        assert!((gain_db(&Biquad::high_pass(1_000.0, RATE).filtered(&sine(1_000.0, frames))) + 3.01).abs() < 0.05);
        assert!(gain_db(&Biquad::low_pass(1_000.0, RATE).filtered(&sine(50.0, frames))).abs() < 0.05);
        assert!(gain_db(&Biquad::high_pass(1_000.0, RATE).filtered(&sine(10_000.0, frames))).abs() < 0.05);
    }

    #[test]
    fn the_gain_worked_out_is_the_gain_heard() {
        let filter = Biquad::low_pass(1_000.0, RATE);
        for hz in [300.0, 1_000.0, 2_500.0] {
            let heard = gain_db(&filter.filtered(&sine(hz, RATE as usize)));
            assert!((20.0 * filter.gain_at(hz, RATE).log10() - heard).abs() < 0.05, "{hz} Hz");
        }
    }
}

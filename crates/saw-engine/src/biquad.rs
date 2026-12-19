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

    pub(crate) fn filter_in_place(self, signal: &mut [f64]) {
        Filtering::from_rest(self).through(signal);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Filtering {
    biquad: Biquad,
    was_in: [f64; 2],
    was_out: [f64; 2],
}

impl Filtering {
    pub(crate) fn from_rest(biquad: Biquad) -> Filtering {
        Filtering { biquad, was_in: [0.0; 2], was_out: [0.0; 2] }
    }

    pub(crate) fn through(&mut self, span: &mut [f64]) {
        let Biquad { b, a } = self.biquad;
        for sample in span {
            let x = *sample;
            let y = b[0] * x + b[1] * self.was_in[0] + b[2] * self.was_in[1] - a[0] * self.was_out[0] - a[1] * self.was_out[1];
            self.was_in = [x, self.was_in[0]];
            self.was_out = [y, self.was_out[0]];
            *sample = y;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PairFiltering {
    biquad: Biquad,
    was_in: [[f64; 2]; 2],
    was_out: [[f64; 2]; 2],
}

impl PairFiltering {
    pub(crate) fn from_rest(biquad: Biquad) -> PairFiltering {
        PairFiltering { biquad, was_in: [[0.0; 2]; 2], was_out: [[0.0; 2]; 2] }
    }

    pub(crate) fn through(&mut self, span: &mut [[f64; 2]]) {
        let Biquad { b, a } = self.biquad;
        for pair in span {
            let x = *pair;
            let y = std::array::from_fn(|side| {
                b[0] * x[side] + b[1] * self.was_in[0][side] + b[2] * self.was_in[1][side] - a[0] * self.was_out[0][side] - a[1] * self.was_out[1][side]
            });
            self.was_in = [x, self.was_in[0]];
            self.was_out = [y, self.was_out[0]];
            *pair = y;
        }
    }
}

pub(crate) fn warped(corner_hz: f64, sample_rate: u32) -> f64 {
    (PI * corner_hz / f64::from(sample_rate)).tan()
}

pub(crate) fn filtered_through(filters: &[Biquad], input: &[f64]) -> Vec<f64> {
    let mut signal = input.to_vec();
    for filter in filters {
        filter.filter_in_place(&mut signal);
    }
    signal
}

pub(crate) fn power_of(span: &[f64]) -> f64 {
    span.iter().map(|x| x * x).sum::<f64>() / span.len() as f64
}

pub(crate) fn power_in_spans(signal: &[f64], span: usize) -> impl Iterator<Item = f64> + '_ {
    signal.chunks_exact(span).map(power_of)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn sine(hz: f64, frames: usize) -> Vec<f64> {
        (0..frames).map(|n| (2.0 * PI * hz * n as f64 / f64::from(RATE)).sin()).collect()
    }

    fn filtered(filter: Biquad, input: &[f64]) -> Vec<f64> {
        filtered_through(&[filter], input)
    }

    fn gain_db(filtered: &[f64]) -> f64 {
        let settled = &filtered[filtered.len() / 2..];
        let mean_square = settled.iter().map(|x| x * x).sum::<f64>() / settled.len() as f64;
        10.0 * (2.0 * mean_square).log10()
    }

    #[test]
    fn a_butterworth_low_or_high_pass_is_3_db_down_at_its_corner_and_passes_far_from_it() {
        let frames = RATE as usize;
        assert!((gain_db(&filtered(Biquad::low_pass(1_000.0, RATE), &sine(1_000.0, frames))) + 3.01).abs() < 0.05);
        assert!((gain_db(&filtered(Biquad::high_pass(1_000.0, RATE), &sine(1_000.0, frames))) + 3.01).abs() < 0.05);
        assert!(gain_db(&filtered(Biquad::low_pass(1_000.0, RATE), &sine(50.0, frames))).abs() < 0.05);
        assert!(gain_db(&filtered(Biquad::high_pass(1_000.0, RATE), &sine(10_000.0, frames))).abs() < 0.05);
    }

    #[test]
    fn the_gain_worked_out_is_the_gain_heard() {
        let filter = Biquad::low_pass(1_000.0, RATE);
        for hz in [300.0, 1_000.0, 2_500.0] {
            let heard = gain_db(&filtered(filter, &sine(hz, RATE as usize)));
            assert!((20.0 * filter.gain_at(hz, RATE).log10() - heard).abs() < 0.05, "{hz} Hz");
        }
    }
}

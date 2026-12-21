pub(crate) fn fft(re: &mut [f32], im: &mut [f32]) {
    if re.len() < 2 {
        return;
    }
    in_bit_reversed_order(re, im);
    let size = re.len();
    let mut span = 2;
    while span <= size {
        butterflies(re, im, span);
        span *= 2;
    }
}

fn in_bit_reversed_order(re: &mut [f32], im: &mut [f32]) {
    let size = re.len();
    let bits = size.trailing_zeros();
    for n in 0..size {
        let reversed = n.reverse_bits() >> (usize::BITS - bits);
        if n < reversed {
            re.swap(n, reversed);
            im.swap(n, reversed);
        }
    }
}

fn butterflies(re: &mut [f32], im: &mut [f32], span: usize) {
    let step = -std::f32::consts::TAU / span as f32;
    for k in 0..span / 2 {
        let (sin, cos) = (step * k as f32).sin_cos();
        for start in (0..re.len()).step_by(span) {
            let (a, b) = (start + k, start + k + span / 2);
            let (b_re, b_im) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
            re[b] = re[a] - b_re;
            im[b] = im[a] - b_im;
            re[a] += b_re;
            im[a] += b_im;
        }
    }
}

pub(crate) fn hann(size: usize) -> Vec<f32> {
    (0..size)
        .map(|n| 0.5 - 0.5 * (std::f32::consts::TAU * n as f32 / size as f32).cos())
        .collect()
}

pub(crate) fn windowed_fft(frame: &[f32], window: &[f32], re: &mut [f32], im: &mut [f32]) {
    re.iter_mut()
        .zip(frame)
        .zip(window)
        .for_each(|((re, sample), w)| *re = sample * w);
    im.fill(0.0);
    fft(re, im);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fft_of_a_sine_peaks_at_its_bin() {
        let size = 256;
        let mut re: Vec<f32> = (0..size)
            .map(|n| (std::f32::consts::TAU * 8.0 * n as f32 / size as f32).cos())
            .collect();
        let mut im = vec![0.0; size];

        fft(&mut re, &mut im);

        let power: Vec<f32> = re
            .iter()
            .zip(&im)
            .map(|(re, im)| re * re + im * im)
            .collect();
        let loudest = (0..size / 2)
            .max_by(|&a, &b| power[a].total_cmp(&power[b]))
            .unwrap();
        assert_eq!(loudest, 8);
        assert!(
            (power[8].sqrt() - size as f32 / 2.0).abs() < 0.01,
            "{}",
            power[8]
        );
    }

    #[test]
    fn an_fft_of_one_sample_or_none_leaves_it_as_it_is() {
        let (mut re, mut im) = (vec![0.5], vec![0.0]);
        fft(&mut re, &mut im);
        assert_eq!((re, im), (vec![0.5], vec![0.0]));
        fft(&mut [], &mut []);
    }
}

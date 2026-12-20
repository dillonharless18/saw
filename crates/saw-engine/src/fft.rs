pub(crate) fn fft(re: &mut [f32], im: &mut [f32]) {
    let size = re.len();
    if size < 2 {
        return;
    }
    let bits = size.trailing_zeros();
    for n in 0..size {
        let reversed = n.reverse_bits() >> (usize::BITS - bits);
        if n < reversed {
            re.swap(n, reversed);
            im.swap(n, reversed);
        }
    }
    let mut span = 2;
    while span <= size {
        let step = -std::f32::consts::TAU / span as f32;
        for k in 0..span / 2 {
            let (sin, cos) = (step * k as f32).sin_cos();
            for start in (0..size).step_by(span) {
                let (a, b) = (start + k, start + k + span / 2);
                let (b_re, b_im) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                re[b] = re[a] - b_re;
                im[b] = im[a] - b_im;
                re[a] += b_re;
                im[a] += b_im;
            }
        }
        span *= 2;
    }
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

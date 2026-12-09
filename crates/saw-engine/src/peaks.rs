use crate::stereo::Stereo;

pub const FRAMES_A_PEAK: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Peak {
    pub low: f32,
    pub high: f32,
}

pub fn peaks_of(frames: &[Stereo], frames_a_peak: usize) -> Vec<Peak> {
    frames.chunks(frames_a_peak.max(1)).map(peak_of).collect()
}

fn peak_of(bucket: &[Stereo]) -> Peak {
    bucket.iter().map(|frame| frame.within_full_scale()).flat_map(|frame| [frame.left, frame.right]).fold(Peak::NOT_YET, Peak::reaching)
}

impl Peak {
    const NOT_YET: Peak = Peak { low: f32::INFINITY, high: f32::NEG_INFINITY };

    fn reaching(self, sample: f32) -> Peak {
        Peak { low: self.low.min(sample), high: self.high.max(sample) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(left: f32, right: f32) -> Stereo {
        Stereo { left, right }
    }

    fn peak(low: f32, high: f32) -> Peak {
        Peak { low, high }
    }

    #[test]
    fn each_bucket_holds_the_lowest_and_highest_sample_of_either_channel() {
        let frames = [frame(0.1, -0.2), frame(0.5, 0.0), frame(-0.25, 0.75), frame(0.0, 0.0), frame(-0.5, 0.25), frame(0.125, -0.125)];

        assert_eq!(peaks_of(&frames, 3), vec![peak(-0.25, 0.75), peak(-0.5, 0.25)]);
    }

    #[test]
    fn the_last_bucket_takes_what_frames_are_left() {
        let frames = [frame(0.5, 0.5), frame(-0.5, -0.5), frame(0.25, -0.75)];

        assert_eq!(peaks_of(&frames, 2), vec![peak(-0.5, 0.5), peak(-0.75, 0.25)]);
    }

    #[test]
    fn a_sine_over_a_whole_cycle_a_bucket_peaks_at_full_scale_either_way() {
        let cycle = 64;
        let frames: Vec<Stereo> = (0..4 * cycle).map(|n| Stereo::centred((n as f32 / cycle as f32 * std::f32::consts::TAU).sin())).collect();

        let peaks = peaks_of(&frames, cycle);

        assert_eq!(peaks.len(), 4);
        for each in peaks {
            assert!((each.low + 1.0).abs() < 1e-3 && (each.high - 1.0).abs() < 1e-3, "{each:?}");
        }
    }

    #[test]
    fn a_bucket_wholly_above_the_middle_peaks_no_lower_than_its_lowest_sample() {
        let frames = [frame(0.25, 0.5), frame(0.75, 0.375)];

        assert_eq!(peaks_of(&frames, 2), vec![peak(0.25, 0.75)]);
    }

    #[test]
    fn silence_peaks_at_nothing() {
        assert_eq!(peaks_of(&[Stereo::SILENCE; 5], 5), vec![peak(0.0, 0.0)]);
    }

    #[test]
    fn samples_past_full_scale_or_not_numbers_count_as_full_scale_or_silence() {
        let frames = [frame(1.5, f32::NAN), frame(-3.0, 0.0)];

        assert_eq!(peaks_of(&frames, 2), vec![peak(-1.0, 1.0)]);
        assert_eq!(peaks_of(&[frame(f32::NAN, f32::INFINITY)], 1), vec![peak(0.0, 0.0)]);
    }

    #[test]
    fn no_frames_no_peaks() {
        assert_eq!(peaks_of(&[], FRAMES_A_PEAK), vec![]);
    }
}

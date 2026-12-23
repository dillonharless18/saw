use crate::stereo::Stereo;

pub struct KeptRuns {
    kept: Box<[Stereo]>,
    next: usize,
}

impl KeptRuns {
    pub fn with_room(frames: usize) -> KeptRuns {
        KeptRuns { kept: vec![Stereo::SILENCE; frames].into_boxed_slice(), next: 0 }
    }

    pub fn room(&self) -> usize {
        self.kept.len()
    }

    pub fn keep(&mut self, run: &[Stereo]) {
        if self.kept.is_empty() {
            return;
        }
        for frame in run {
            self.kept[self.next] = *frame;
            self.next = (self.next + 1) % self.kept.len();
        }
    }

    pub fn later(&self, run: &[Stereo], at: usize, by: u64) -> Stereo {
        let by = usize::try_from(by).unwrap_or(usize::MAX).min(self.room());
        match by.checked_sub(at) {
            None | Some(0) => run[at - by],
            Some(before_the_run) => self.before_the_run(before_the_run),
        }
    }

    fn before_the_run(&self, frames_back: usize) -> Stereo {
        self.kept[(self.next + self.room() - frames_back) % self.room()]
    }

    pub fn forget(&mut self) {
        self.kept.fill(Stereo::SILENCE);
    }

    pub fn carries_on_from(&mut self, old: &KeptRuns) {
        let carried = old.room().min(self.room());
        for frames_back in (1..=carried).rev() {
            let frame = old.before_the_run(frames_back);
            self.keep(std::slice::from_ref(&frame));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counting(from: usize, frames: usize) -> Vec<Stereo> {
        (from..from + frames).map(|frame| Stereo::centred(frame as f32)).collect()
    }

    fn heard_later(kept: &mut KeptRuns, runs: &[usize], by: u64) -> Vec<Stereo> {
        let mut heard = Vec::new();
        let mut from = 1;
        for &frames in runs {
            let run = counting(from, frames);
            heard.extend((0..frames).map(|at| kept.later(&run, at, by)));
            kept.keep(&run);
            from += frames;
        }
        heard
    }

    #[test]
    fn each_frame_comes_back_as_many_frames_later_as_asked_whatever_the_runs() {
        let mut kept = KeptRuns::with_room(5);
        let heard = heard_later(&mut kept, &[2, 3, 1, 4], 3);
        let silence_then_counting: Vec<Stereo> = [0.0, 0.0, 0.0].map(Stereo::centred).into_iter().chain(counting(1, 7)).collect();
        assert_eq!(heard, silence_then_counting);
    }

    #[test]
    fn asked_for_none_later_each_frame_comes_back_as_it_is() {
        let mut kept = KeptRuns::with_room(4);
        assert_eq!(heard_later(&mut kept, &[3, 2], 0), counting(1, 5));
        let mut none = KeptRuns::with_room(0);
        assert_eq!(heard_later(&mut none, &[3, 2], 0), counting(1, 5));
    }

    #[test]
    fn asked_for_more_than_its_room_it_gives_as_late_as_its_room_holds() {
        let mut kept = KeptRuns::with_room(2);
        assert_eq!(heard_later(&mut kept, &[3, 3], 10), heard_later(&mut KeptRuns::with_room(2), &[3, 3], 2));
        let mut none = KeptRuns::with_room(0);
        assert_eq!(heard_later(&mut none, &[2], 4), counting(1, 2));
    }

    #[test]
    fn having_forgotten_what_it_kept_it_gives_silence_from_before_the_run() {
        let mut kept = KeptRuns::with_room(4);
        kept.keep(&counting(1, 4));
        kept.forget();
        let run = counting(5, 2);
        let heard: Vec<Stereo> = (0..2).map(|at| kept.later(&run, at, 3)).collect();
        assert_eq!(heard, vec![Stereo::SILENCE; 2]);
    }

    #[test]
    fn given_more_room_it_carries_on_from_what_the_smaller_one_kept() {
        let mut small = KeptRuns::with_room(3);
        small.keep(&counting(1, 4));
        let mut bigger = KeptRuns::with_room(6);
        bigger.carries_on_from(&small);
        let run = counting(5, 2);
        let heard: Vec<Stereo> = (0..2).map(|at| bigger.later(&run, at, 3)).collect();
        assert_eq!(heard, counting(2, 2));
    }
}

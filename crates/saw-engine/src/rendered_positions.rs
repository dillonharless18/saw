const STRETCHES_KEPT: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Motion {
    Runs,
    HoldsStill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stretch {
    rendered_from: u64,
    frame: u64,
    motion: Motion,
}

impl Stretch {
    fn frame_at(self, rendered: u64) -> u64 {
        match self.motion {
            Motion::Runs => self.frame + rendered.saturating_sub(self.rendered_from),
            Motion::HoldsStill => self.frame,
        }
    }
}

pub(crate) struct RenderedPositions {
    stretches: [Stretch; STRETCHES_KEPT],
    kept: usize,
}

impl RenderedPositions {
    pub fn starting_at(frame: u64) -> Self {
        let first = Stretch { rendered_from: 0, frame, motion: Motion::HoldsStill };
        Self { stretches: [first; STRETCHES_KEPT], kept: 1 }
    }

    pub fn rendered(&mut self, rendered: u64, frame: u64) {
        let newest = self.newest();
        if newest.frame_at(rendered) == frame {
            return;
        }
        if newest.rendered_from == rendered {
            self.stretches[self.kept - 1] = Stretch { frame, ..newest };
            return;
        }
        let before = newest.frame_at(rendered.saturating_sub(1));
        let motion = if frame == before + 1 {
            Motion::Runs
        } else if frame == before {
            Motion::HoldsStill
        } else {
            newest.motion
        };
        self.keep(Stretch { rendered_from: rendered, frame, motion });
    }

    pub fn heard_at(&self, rendered: u64) -> u64 {
        self.stretches[self.place_heard_at(rendered)].frame_at(rendered)
    }

    pub fn forget_before(&mut self, rendered: u64) {
        let heard = self.place_heard_at(rendered);
        self.stretches.copy_within(heard..self.kept, 0);
        self.kept -= heard;
    }

    pub fn carried(&mut self, rendered: u64, carry: impl Fn(u64) -> u64) {
        self.forget_before(rendered);
        let heard = self.stretches[0];
        let from = rendered.max(heard.rendered_from);
        self.stretches[0] = Stretch { rendered_from: from, frame: carry(heard.frame_at(from)), ..heard };
        for stretch in &mut self.stretches[1..self.kept] {
            stretch.frame = carry(stretch.frame);
        }
    }

    fn newest(&self) -> Stretch {
        self.stretches[self.kept - 1]
    }

    fn place_heard_at(&self, rendered: u64) -> usize {
        self.stretches[..self.kept].iter().rposition(|stretch| stretch.rendered_from <= rendered).unwrap_or(0)
    }

    fn keep(&mut self, stretch: Stretch) {
        if self.kept == STRETCHES_KEPT {
            self.stretches.copy_within(1.., 0);
            self.kept -= 1;
        }
        self.stretches[self.kept] = stretch;
        self.kept += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rendered_one_at_a_time(positions: &mut RenderedPositions, from: u64, frames: &[u64]) {
        for (rendered, frame) in (from..).zip(frames) {
            positions.rendered(rendered, *frame);
        }
    }

    #[test]
    fn before_anything_is_rendered_the_frame_heard_is_where_it_started() {
        let positions = RenderedPositions::starting_at(700);
        assert_eq!(positions.heard_at(0), 700);
        assert_eq!(positions.heard_at(1_000), 700);
    }

    #[test]
    fn a_playhead_that_runs_is_heard_where_it_was_that_many_frames_rendered_ago() {
        let mut positions = RenderedPositions::starting_at(100);
        rendered_one_at_a_time(&mut positions, 0, &[100, 101, 102, 103, 104]);

        assert_eq!(positions.heard_at(4), 104);
        assert_eq!(positions.heard_at(2), 102);
        assert_eq!(positions.heard_at(0), 100);
    }

    #[test]
    fn a_playhead_that_holds_still_then_runs_is_heard_still_until_it_began_to_run() {
        let mut positions = RenderedPositions::starting_at(50);
        rendered_one_at_a_time(&mut positions, 0, &[50, 50, 50, 51, 52]);

        assert_eq!(positions.heard_at(1), 50);
        assert_eq!(positions.heard_at(2), 50);
        assert_eq!(positions.heard_at(3), 51);
        assert_eq!(positions.heard_at(4), 52);
    }

    #[test]
    fn a_jump_back_while_running_is_heard_only_once_its_frames_are() {
        let mut positions = RenderedPositions::starting_at(9_000);
        rendered_one_at_a_time(&mut positions, 0, &[8_998, 8_999, 0, 1, 2]);

        assert_eq!(positions.heard_at(1), 8_999);
        assert_eq!(positions.heard_at(2), 0);
        assert_eq!(positions.heard_at(4), 2);
    }

    #[test]
    fn a_stop_that_runs_out_then_rewinds_holds_still_where_it_rewound_to() {
        let mut positions = RenderedPositions::starting_at(400);
        rendered_one_at_a_time(&mut positions, 0, &[400, 401, 402, 0, 0, 0]);

        assert_eq!(positions.heard_at(2), 402);
        assert_eq!(positions.heard_at(3), 0);
        assert_eq!(positions.heard_at(5), 0);
        assert_eq!(positions.heard_at(500), 0);
    }

    #[test]
    fn a_seek_seen_twice_at_one_count_is_the_later_one() {
        let mut positions = RenderedPositions::starting_at(0);
        positions.rendered(0, 0);
        positions.rendered(1, 0);
        positions.rendered(1, 3_000);
        positions.rendered(2, 3_000);

        assert_eq!(positions.heard_at(0), 0);
        assert_eq!(positions.heard_at(1), 3_000);
        assert_eq!(positions.heard_at(2), 3_000);
    }

    #[test]
    fn forgetting_what_is_already_heard_keeps_what_is_heard_from_then_on() {
        let mut positions = RenderedPositions::starting_at(9_000);
        rendered_one_at_a_time(&mut positions, 0, &[8_998, 8_999, 0, 1, 2, 2_000, 2_001]);

        positions.forget_before(3);

        assert_eq!(positions.heard_at(3), 1);
        assert_eq!(positions.heard_at(5), 2_000);
        assert_eq!(positions.heard_at(6), 2_001);
    }

    #[test]
    fn carrying_to_a_new_tempo_carries_the_frame_heard_from_then_on_and_every_stretch_after_it() {
        let mut positions = RenderedPositions::starting_at(9_000);
        rendered_one_at_a_time(&mut positions, 0, &[8_990, 8_991, 8_992, 0, 1]);
        let twice_as_slow = |frame: u64| frame * 2;

        positions.carried(1, twice_as_slow);

        assert_eq!(positions.heard_at(1), 2 * 8_991);
        assert_eq!(positions.heard_at(2), 2 * 8_991 + 1);
        assert_eq!(positions.heard_at(3), 0);
    }

    #[test]
    fn with_every_stretch_kept_taken_a_new_one_lets_go_of_the_oldest() {
        let mut positions = RenderedPositions::starting_at(0);
        for n in 0..=STRETCHES_KEPT as u64 {
            positions.rendered(n, n * 1_000);
        }

        assert_eq!(positions.heard_at(STRETCHES_KEPT as u64), STRETCHES_KEPT as u64 * 1_000);
        assert_eq!(positions.heard_at(1), 1_000);
        assert_eq!(positions.heard_at(0), 1_000, "the oldest is gone; the oldest kept stands for what came before");
    }
}

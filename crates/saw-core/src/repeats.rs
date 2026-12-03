use std::ops::Range;

use crate::{ClipPlacement, Project, Track};

pub(crate) struct Repeating {
    pub(crate) placement: ClipPlacement,
    pub(crate) clip_name: String,
    pub(crate) played: Range<u64>,
    pub(crate) repeats: Range<u64>,
}

impl Repeating {
    fn reaches_into(&self, ticks: &Range<u64>) -> bool {
        self.repeats.start < ticks.end && ticks.start < self.repeats.end
    }
}

impl Project {
    pub(crate) fn repeats_on(&self, track: &Track) -> Vec<Repeating> {
        let project_end = self.length_ticks();
        let mut repeating: Vec<Repeating> = self
            .clips_on(track)
            .into_iter()
            .map(|on| {
                let repeats = on.placement.repeats(on.clip.length_ticks);
                Repeating {
                    placement: on.placement,
                    clip_name: on.clip.name().to_string(),
                    played: on.placement.ticks_played(on.clip.length_ticks),
                    repeats: repeats.start..repeats.end.min(project_end),
                }
            })
            .filter(|repeating| !repeating.repeats.is_empty())
            .collect();
        repeating.sort_by_key(|repeating| repeating.repeats.start);
        repeating
    }

    pub(crate) fn repeats_reaching_into(&self, track: &Track, ticks: Range<u64>) -> Option<Repeating> {
        self.repeats_on(track).into_iter().find(|repeating| repeating.reaches_into(&ticks))
    }
}

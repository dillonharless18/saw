use std::fmt;
use std::ops::Range;

use crate::commands::span_words;
use crate::notation::quoted_name;
use crate::{BarSpan, ClipPlacement, Project, Track};

#[derive(Clone)]
pub(crate) struct Repeating {
    pub(crate) placement: ClipPlacement,
    pub(crate) clip_name: String,
    pub(crate) played: Range<u64>,
    pub(crate) repeats: Range<u64>,
}

pub(crate) fn reaches_into(span: &Range<u64>, read: &Range<u64>) -> bool {
    !span.is_empty() && span.start < read.end && read.start < span.end
}

impl Repeating {
    fn reaches_into(&self, ticks: &Range<u64>) -> bool {
        reaches_into(&self.repeats, ticks)
    }

    fn cut_to(&self, ticks: &Range<u64>) -> Repeating {
        Repeating {
            repeats: self.repeats.start.max(ticks.start)..self.repeats.end.min(ticks.end),
            ..self.clone()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatsHeard {
    pub track: String,
    pub clip: String,
    pub repeats: BarSpan,
    pub played: BarSpan,
}

impl RepeatsHeard {
    pub(crate) fn changed_by(&self, doing: &str) -> String {
        format!("{self}: {doing} {} to change every repeat, or unloop first", span_words(&self.played))
    }
}

impl fmt::Display for RepeatsHeard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} of {} repeat {} of {}", span_words(&self.repeats), quoted_name(&self.track), span_words(&self.played), quoted_name(&self.clip))
    }
}

impl Project {
    pub(crate) fn repeats_on(&self, track: &Track) -> Vec<Repeating> {
        let project_end = self.length_ticks();
        let mut repeating: Vec<Repeating> = self
            .clips_on(track)
            .into_iter()
            .map(|on| Repeating {
                placement: on.placement,
                clip_name: on.clip.name().to_string(),
                played: on.placement.ticks_played(on.clip.length_ticks),
                repeats: on.placement.repeats_heard(on.clip.length_ticks, project_end),
            })
            .filter(|repeating| !repeating.repeats.is_empty())
            .collect();
        repeating.sort_by_key(|repeating| repeating.repeats.start);
        repeating
    }

    pub(crate) fn repeats_reaching_into(&self, track: &Track, ticks: Range<u64>) -> Option<Repeating> {
        self.repeats_on(track).into_iter().find(|repeating| repeating.reaches_into(&ticks))
    }

    pub(crate) fn repeats_heard(&self, track: &Track, repeating: &Repeating) -> RepeatsHeard {
        RepeatsHeard {
            track: track.name.clone(),
            clip: repeating.clip_name.clone(),
            repeats: self.bars_of(repeating.repeats.clone()),
            played: self.bars_of(repeating.played.clone()),
        }
    }

    pub(crate) fn not_into_repeats(&self, track: &Track, ticks: Range<u64>) -> Result<(), RepeatsHeard> {
        match self.repeats_reaching_into(track, ticks) {
            Some(repeating) => Err(self.repeats_heard(track, &repeating)),
            None => Ok(()),
        }
    }

    pub(crate) fn repeats_heard_within(&self, track: &Track, ticks: &Range<u64>) -> Vec<RepeatsHeard> {
        self.repeats_on(track)
            .iter()
            .filter(|repeating| repeating.reaches_into(ticks))
            .map(|repeating| self.repeats_heard(track, &repeating.cut_to(ticks)))
            .collect()
    }
}

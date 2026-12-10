use crate::commands::{bar_number, span_words};
use crate::notation::quoted_name;
use crate::{ClipPlacement, Project};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AudioOnItsBars {
    track: usize,
    placement: ClipPlacement,
    fit: Fit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fit {
    RunsOutAt { tenths_of_bars: u64 },
    EndsWithIt,
    LengthensUpTo { last_bar: u32 },
}

impl AudioOnItsBars {
    fn moved_from(&self, was: &AudioOnItsBars) -> bool {
        (was.track, was.placement) == (self.track, self.placement) && was.fit != self.fit
    }
}

impl Project {
    pub(crate) fn audio_on_its_bars(&self) -> Vec<AudioOnItsBars> {
        self.tracks
            .iter()
            .enumerate()
            .flat_map(|(track, on)| on.placements.iter().map(move |&placement| (track, placement)))
            .filter_map(|(track, placement)| Some(AudioOnItsBars { track, placement, fit: self.fit_of(placement)? }))
            .collect()
    }

    fn fit_of(&self, placement: ClipPlacement) -> Option<Fit> {
        let ticks_per_bar = self.time_signature.ticks_per_bar();
        let runs_out = self.tick_its_audio_runs_out(placement)?;
        let reach = self.end_its_audio_reaches(placement)?;
        let ends = self.ticks_played_by(placement).end;
        Some(if runs_out < ends {
            Fit::RunsOutAt { tenths_of_bars: runs_out * 10 / ticks_per_bar }
        } else if reach <= ends {
            Fit::EndsWithIt
        } else {
            Fit::LengthensUpTo { last_bar: bar_number(reach - 1, ticks_per_bar) }
        })
    }

    pub(crate) fn audio_moved_on_its_bars_since(&self, before: &[AudioOnItsBars]) -> Vec<String> {
        self.audio_on_its_bars()
            .into_iter()
            .filter(|now| before.iter().any(|was| now.moved_from(was)))
            .map(|now| self.audio_on_its_bars_in_words(now))
            .collect()
    }

    fn audio_on_its_bars_in_words(&self, audio: AudioOnItsBars) -> String {
        let named = format!(
            "the audio clip {} ({}) on {}",
            quoted_name(&self.clip_name(audio.placement.clip)),
            span_words(&self.bars_played_by(audio.placement)),
            quoted_name(&self.tracks[audio.track].name)
        );
        match audio.fit {
            Fit::RunsOutAt { tenths_of_bars } => {
                format!("{named} now runs out at bar {} and is silent after it; it cannot be lengthened", bar_to_a_tenth(tenths_of_bars))
            }
            Fit::EndsWithIt => format!("{named} now ends where its audio does; it cannot be lengthened"),
            Fit::LengthensUpTo { last_bar } => format!("{named} can now be lengthened up to bar {last_bar}, where its audio file ends"),
        }
    }
}

fn bar_to_a_tenth(tenths_of_bars: u64) -> String {
    let (bar, tenth) = (tenths_of_bars / 10 + 1, tenths_of_bars % 10);
    if tenth == 0 { bar.to_string() } else { format!("{bar}.{tenth}") }
}

#[cfg(test)]
mod tests {
    use super::bar_to_a_tenth;

    #[test]
    fn a_tenth_of_bars_gone_is_named_by_its_bar_and_tenth_counting_bars_from_one() {
        assert_eq!(bar_to_a_tenth(0), "1");
        assert_eq!(bar_to_a_tenth(2), "1.2");
        assert_eq!(bar_to_a_tenth(9), "1.9");
        assert_eq!(bar_to_a_tenth(213), "22.3");
    }
}

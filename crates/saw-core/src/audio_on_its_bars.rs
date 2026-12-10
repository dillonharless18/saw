use crate::commands::{bar_number, span_words};
use crate::notation::quoted_name;
use crate::{ClipPlacement, Project};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AudioOnItsBars {
    track: usize,
    placement: ClipPlacement,
    runs_out: u64,
    reach: u64,
}

impl Project {
    pub(crate) fn audio_on_its_bars(&self) -> Vec<AudioOnItsBars> {
        self.tracks
            .iter()
            .enumerate()
            .flat_map(|(track, on)| on.placements.iter().map(move |&placement| (track, placement)))
            .filter_map(|(track, placement)| {
                Some(AudioOnItsBars { track, placement, runs_out: self.tick_its_audio_runs_out(placement)?, reach: self.end_its_audio_reaches(placement)? })
            })
            .collect()
    }

    pub(crate) fn audio_moved_on_its_bars_since(&self, before: &[AudioOnItsBars]) -> Vec<String> {
        self.audio_on_its_bars()
            .into_iter()
            .filter(|now| before.iter().any(|was| was.track == now.track && was.placement == now.placement && was.reach != now.reach))
            .map(|now| self.audio_on_its_bars_in_words(now))
            .collect()
    }

    fn audio_on_its_bars_in_words(&self, audio: AudioOnItsBars) -> String {
        let ticks_per_bar = self.time_signature.ticks_per_bar();
        let plays = self.ticks_played_by(audio.placement);
        let on = &self.tracks[audio.track];
        let named = format!(
            "the audio clip {} ({}) on {}",
            quoted_name(&self.clip_name(audio.placement.clip)),
            span_words(&self.bars_of(plays.clone())),
            quoted_name(&on.name)
        );
        if audio.runs_out < plays.end {
            format!("{named} now runs out at bar {} and is silent after it; it cannot be lengthened", bar_to_a_tenth(audio.runs_out, ticks_per_bar))
        } else if audio.reach <= plays.end {
            format!("{named} now ends where its audio does; it cannot be lengthened")
        } else {
            format!("{named} can now be lengthened up to bar {}, where its audio file ends", bar_number(audio.reach - 1, ticks_per_bar))
        }
    }
}

fn bar_to_a_tenth(tick: u64, ticks_per_bar: u64) -> String {
    let tenths = tick * 10 / ticks_per_bar;
    let (bar, tenth) = (tenths / 10 + 1, tenths % 10);
    if tenth == 0 { bar.to_string() } else { format!("{bar}.{tenth}") }
}

#[cfg(test)]
mod tests {
    use super::bar_to_a_tenth;

    const BAR: u64 = 3_840;

    #[test]
    fn a_tick_is_named_by_its_bar_and_the_tenths_of_it_gone_never_rounded_up_into_the_next() {
        assert_eq!(bar_to_a_tenth(0, BAR), "1");
        assert_eq!(bar_to_a_tenth(BAR / 4, BAR), "1.2");
        assert_eq!(bar_to_a_tenth(BAR - 1, BAR), "1.9");
        assert_eq!(bar_to_a_tenth(21 * BAR + 3 * BAR / 10, BAR), "22.3");
    }
}

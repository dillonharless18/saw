use std::collections::BTreeSet;

use crate::history::apply_outside_history;
use crate::notation::join_with_and;
use crate::{Command, CommandError, MAX_TICKS, MIDI_MAX, Note, NoteRef, Project, Sound, TrackId};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LeftOut {
    pub past_the_end: usize,
    pub not_on_a_pad: usize,
    pub on_repeats: usize,
    pub outside_any_clip: usize,
}

impl LeftOut {
    pub fn total(&self) -> usize {
        self.past_the_end + self.not_on_a_pad + self.on_repeats + self.outside_any_clip
    }

    pub fn in_words(&self) -> String {
        let reasons: Vec<String> = [
            (self.past_the_end, "past the project's end"),
            (self.not_on_a_pad, "not on a drum pad"),
            (self.on_repeats, "on a looped clip's repeats"),
            (self.outside_any_clip, "where only part of a bar has a clip"),
        ]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, why)| format!("{count} {why}"))
        .collect();
        match self.total() {
            0 => String::new(),
            1 => format!("1 note was left out: {}.", join_with_and(&reasons)),
            total => format!("{total} notes were left out: {}.", join_with_and(&reasons)),
        }
    }

    fn count(&mut self, why: WhyLeftOut) {
        match why {
            WhyLeftOut::PastTheEnd => self.past_the_end += 1,
            WhyLeftOut::NotOnAPad => self.not_on_a_pad += 1,
            WhyLeftOut::OnRepeats => self.on_repeats += 1,
            WhyLeftOut::OutsideAnyClip => self.outside_any_clip += 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WhyLeftOut {
    PastTheEnd,
    NotOnAPad,
    OnRepeats,
    OutsideAnyClip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassJoined {
    pub added: Vec<NoteRef>,
    pub left_out: LeftOut,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct JoiningPass {
    pub(crate) commands: Vec<Command>,
    pub(crate) left_out: LeftOut,
}

enum Landing {
    InAClip,
    InAnEmptyBar,
    Nowhere(WhyLeftOut),
}

pub(crate) fn pass_commands(project: &Project, track: TrackId, played: &[Note]) -> Result<JoiningPass, CommandError> {
    let sound = project.track_with(track).ok_or(CommandError::UnknownTrack(track))?.sound_of_notes().map_err(CommandError::AudioTrack)?;
    let mut left_out = LeftOut::default();
    let mut landed = Vec::with_capacity(played.len());
    for note in played.iter().map(|note| held_to_the_note_rules(*note)) {
        match landing(project, track, sound, note)? {
            Landing::Nowhere(why) => left_out.count(why),
            landing => landed.push((note, landing)),
        }
    }
    let fills = fills_for(project, track, landed.iter().filter(|(_, landing)| matches!(landing, Landing::InAnEmptyBar)).map(|(note, _)| note.start_tick));
    let filled = with_fills_applied(project, &fills)?;
    let mut kept = Vec::with_capacity(landed.len());
    for (note, _) in landed {
        match filled.clip_at(track, note.start_tick) {
            Ok(_) => kept.push(note),
            Err(CommandError::NoClipAt { .. }) => left_out.count(WhyLeftOut::OutsideAnyClip),
            Err(other) => return Err(other),
        }
    }
    if kept.is_empty() {
        return Ok(JoiningPass { commands: Vec::new(), left_out });
    }
    let adds = kept.into_iter().map(|note| Command::AddNote {
        track,
        pitch: note.pitch,
        start_tick: note.start_tick,
        duration_ticks: note.duration_ticks,
        velocity: note.velocity,
    });
    Ok(JoiningPass { commands: fills.into_iter().chain(adds).collect(), left_out })
}

fn held_to_the_note_rules(note: Note) -> Note {
    Note {
        duration_ticks: note.duration_ticks.clamp(1, MAX_TICKS),
        velocity: note.velocity.min(MIDI_MAX),
        ..note
    }
}

fn landing(project: &Project, track: TrackId, sound: Sound, note: Note) -> Result<Landing, CommandError> {
    if note.start_tick >= project.length_ticks() {
        return Ok(Landing::Nowhere(WhyLeftOut::PastTheEnd));
    }
    if !sound.plays(note.pitch) {
        return Ok(Landing::Nowhere(WhyLeftOut::NotOnAPad));
    }
    match project.clip_at(track, note.start_tick) {
        Ok(_) => Ok(Landing::InAClip),
        Err(CommandError::InRepeats { .. }) => Ok(Landing::Nowhere(WhyLeftOut::OnRepeats)),
        Err(CommandError::NoClipAt { .. }) => Ok(Landing::InAnEmptyBar),
        Err(other) => Err(other),
    }
}

fn fills_for(project: &Project, track: TrackId, starts: impl Iterator<Item = u64>) -> Vec<Command> {
    let ticks_per_bar = project.time_signature.ticks_per_bar();
    let bars: BTreeSet<u64> = starts.map(|tick| tick / ticks_per_bar).collect();
    runs_of_neighbours(bars)
        .into_iter()
        .map(|(first, last)| Command::FillGaps { track, start_tick: first * ticks_per_bar, end_tick: (last + 1) * ticks_per_bar })
        .collect()
}

fn runs_of_neighbours(bars: BTreeSet<u64>) -> Vec<(u64, u64)> {
    bars.into_iter().fold(Vec::new(), |mut runs: Vec<(u64, u64)>, bar| {
        match runs.last_mut() {
            Some((_, last)) if *last + 1 == bar => *last = bar,
            _ => runs.push((bar, bar)),
        }
        runs
    })
}

fn with_fills_applied(project: &Project, fills: &[Command]) -> Result<Project, CommandError> {
    let mut filled = project.clone();
    apply_outside_history(&mut filled, fills.to_vec())?;
    Ok(filled)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{LeftOut, runs_of_neighbours};

    #[test]
    fn nothing_left_out_is_said_as_nothing() {
        assert_eq!(LeftOut::default().in_words(), "");
    }

    #[test]
    fn one_note_left_out_is_said_in_the_singular() {
        assert_eq!(LeftOut { outside_any_clip: 1, ..LeftOut::default() }.in_words(), "1 note was left out: 1 where only part of a bar has a clip.");
    }

    #[test]
    fn every_reason_is_said_in_one_list_ending_in_and() {
        let all = LeftOut { past_the_end: 1, not_on_a_pad: 2, on_repeats: 3, outside_any_clip: 4 };
        assert_eq!(
            all.in_words(),
            "10 notes were left out: 1 past the project's end, 2 not on a drum pad, 3 on a looped clip's repeats and 4 where only part of a bar has a clip."
        );
    }

    #[test]
    fn neighbouring_bars_join_into_one_run() {
        assert_eq!(runs_of_neighbours(BTreeSet::from([5, 6, 8, 9, 10, 13])), [(5, 6), (8, 10), (13, 13)]);
        assert!(runs_of_neighbours(BTreeSet::new()).is_empty());
    }
}

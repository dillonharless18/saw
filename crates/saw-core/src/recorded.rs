use crate::history::apply_outside_history;
use crate::notation::join_with_and;
use crate::quantise::nearest_step_within;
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
    pub placed: Vec<Option<NoteRef>>,
    pub left_out: LeftOut,
}

pub(crate) struct PassCommands {
    pub(crate) commands: Vec<Command>,
    pub(crate) left_out: LeftOut,
    pub(crate) landed_from: Vec<usize>,
}

pub(crate) fn placed_as_played(played: usize, landed_from: &[usize], added: &[NoteRef]) -> Vec<Option<NoteRef>> {
    debug_assert_eq!(landed_from.len(), added.len(), "each note kept is one note added");
    let mut placed = vec![None; played];
    if landed_from.len() == added.len() {
        for (&from, &note) in landed_from.iter().zip(added) {
            placed[from] = Some(note);
        }
    }
    placed
}

pub(crate) fn pass_commands(project: &Project, track: TrackId, played: &[Note]) -> Result<PassCommands, CommandError> {
    let (_, sound) = project.track_taking_notes(track)?;
    let mut left_out = LeftOut::default();
    let landed = sorted_out(project, track, sound, played, &mut left_out)?;
    let fills: Vec<Command> = span_of(&landed.iter().map(|(_, note)| *note).collect::<Vec<Note>>(), project.length_ticks()).map(|(start_tick, end_tick)| Command::FillGaps { track, start_tick, end_tick }).into_iter().collect();
    let filled = with_fills_applied(project, &fills)?;
    let kept = kept_inside_clips(&filled, track, landed, &mut left_out)?;
    if kept.is_empty() {
        return Ok(PassCommands { commands: Vec::new(), left_out, landed_from: Vec::new() });
    }
    let landed_from = kept.iter().map(|(from, _)| *from).collect();
    let adds = kept.into_iter().map(|(_, note)| Command::add_note(track, note));
    Ok(PassCommands { commands: fills.into_iter().chain(adds).collect(), left_out, landed_from })
}

pub(crate) fn snapped(played: &[Note], step: Option<u64>, project_end: u64) -> Vec<Note> {
    let Some(step) = step else { return played.to_vec() };
    played.iter().map(|note| Note { start_tick: nearest_step_within(note.start_tick, step, 0..project_end), ..*note }).collect()
}

fn sorted_out(project: &Project, track: TrackId, sound: Sound, played: &[Note], left_out: &mut LeftOut) -> Result<Vec<(usize, Note)>, CommandError> {
    let mut landed = Vec::with_capacity(played.len());
    for (from, note) in played.iter().map(|note| held_to_the_note_rules(*note)).enumerate() {
        match why_left_out(project, track, sound, note)? {
            Some(why) => left_out.count(why),
            None => landed.push((from, note)),
        }
    }
    Ok(landed)
}

fn kept_inside_clips(filled: &Project, track: TrackId, landed: Vec<(usize, Note)>, left_out: &mut LeftOut) -> Result<Vec<(usize, Note)>, CommandError> {
    let mut kept = Vec::with_capacity(landed.len());
    for (from, note) in landed {
        match filled.clip_at(track, note.start_tick) {
            Ok(_) => kept.push((from, note)),
            Err(CommandError::NoClipAt { .. }) => left_out.count(WhyLeftOut::OutsideAnyClip),
            Err(other) => return Err(other),
        }
    }
    Ok(kept)
}

pub(crate) fn held_to_the_note_rules(note: Note) -> Note {
    Note {
        duration_ticks: note.duration_ticks.clamp(1, MAX_TICKS),
        velocity: note.velocity.min(MIDI_MAX),
        ..note
    }
}

fn why_left_out(project: &Project, track: TrackId, sound: Sound, note: Note) -> Result<Option<WhyLeftOut>, CommandError> {
    if note.start_tick >= project.length_ticks() {
        return Ok(Some(WhyLeftOut::PastTheEnd));
    }
    if !sound.plays(note.pitch) {
        return Ok(Some(WhyLeftOut::NotOnAPad));
    }
    match project.clip_at(track, note.start_tick) {
        Err(CommandError::InRepeats { .. }) => Ok(Some(WhyLeftOut::OnRepeats)),
        Ok(_) | Err(CommandError::NoClipAt { .. }) => Ok(None),
        Err(other) => Err(other),
    }
}

fn span_of(notes: &[Note], project_end: u64) -> Option<(u64, u64)> {
    let start = notes.iter().map(|note| note.start_tick).min()?;
    let end = notes.iter().map(|note| note.start_tick.saturating_add(note.duration_ticks)).max()?;
    Some((start, end.min(project_end)))
}

fn with_fills_applied(project: &Project, fills: &[Command]) -> Result<Project, CommandError> {
    let mut filled = project.clone();
    apply_outside_history(&mut filled, fills.to_vec())?;
    Ok(filled)
}

#[cfg(test)]
mod tests {
    use super::{LeftOut, span_of};
    use crate::Note;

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
    fn a_pass_spans_its_first_start_to_its_last_end_within_the_project() {
        let notes = [Note::new(60, 500, 100, 90), Note::new(62, 100, 50, 90), Note::new(64, 300, 1_000, 90)];
        assert_eq!(span_of(&notes, 10_000), Some((100, 1_300)));
        assert_eq!(span_of(&notes, 1_000), Some((100, 1_000)));
        assert_eq!(span_of(&[], 1_000), None);
    }
}

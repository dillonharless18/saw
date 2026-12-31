use std::collections::HashMap;

use crate::transform::whole_bars_holding;
use crate::{Locks, Note, NoteRef, Part, Project, Proposal, TimelineNote, TrackId, Variation};

pub(crate) type Bars = (u64, u64);

pub(crate) struct NotesHeard {
    first_heard: HashMap<(TrackId, NoteRef), TimelineNote>,
    ticks_per_bar: u64,
}

impl NotesHeard {
    pub(crate) fn of(project: &Project) -> NotesHeard {
        let mut first_heard = HashMap::new();
        for note in project.timeline_notes() {
            first_heard.entry((note.track, note.id)).or_insert(note);
        }
        NotesHeard { first_heard, ticks_per_bar: project.time_signature().ticks_per_bar() }
    }

    fn on(&self, track: TrackId, note: NoteRef) -> Option<TimelineNote> {
        self.first_heard.get(&(track, note)).copied()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Cut {
    pub(crate) taken: Option<Part>,
    pub(crate) rest: Option<Part>,
}

struct Side {
    bars_taken: Vec<Bars>,
    removed: Vec<TimelineNote>,
    added: Vec<Note>,
    paired: Vec<(NoteRef, Note)>,
}

pub(crate) fn cut(part: &Part, heard: &NotesHeard, bars: Bars) -> Cut {
    let within = |tick: u64| (bars.0..bars.1).contains(&tick);
    let removed: Vec<TimelineNote> = part.removed.iter().filter_map(|&note| heard.on(part.track, note)).collect();
    let old_within = |old: &NoteRef| removed.iter().find(|note| note.id == *old).map(|note| within(note.start_tick));
    let (removed_within, removed_outside): (Vec<TimelineNote>, Vec<TimelineNote>) = removed.iter().partition(|note| within(note.start_tick));
    let (added_within, added_outside): (Vec<Note>, Vec<Note>) = part.added.iter().partition(|note| within(note.start_tick));
    let paired_within = part.paired.iter().filter(|(old, new)| within(new.start_tick) && old_within(old) != Some(false));
    let paired_outside = part.paired.iter().filter(|(old, new)| !within(new.start_tick) || old_within(old) == Some(false)).filter(|(old, new)| within(new.start_tick) || old_within(old) != Some(true));
    let taken = Side { bars_taken: overlaps(&part.bars_taken, bars), removed: removed_within, added: added_within, paired: paired_within.copied().collect() };
    let rest = Side { bars_taken: outside(&part.bars_taken, bars), removed: removed_outside, added: added_outside, paired: paired_outside.copied().collect() };
    Cut { taken: piece_of(part, taken, heard.ticks_per_bar), rest: piece_of(part, rest, heard.ticks_per_bar) }
}

fn piece_of(part: &Part, side: Side, ticks_per_bar: u64) -> Option<Part> {
    if side.removed.is_empty() && side.added.is_empty() {
        return None;
    }
    let starts = side.removed.iter().map(|note| note.start_tick).chain(side.added.iter().map(|note| note.start_tick));
    let stretches = side.bars_taken.iter().flat_map(|&(start, end)| [start, end - 1]);
    let (start_tick, end_tick) = whole_bars_holding(starts.chain(stretches), ticks_per_bar).unwrap_or((part.start_tick, part.end_tick));
    let piece = Part {
        start_tick,
        end_tick,
        bars_taken: side.bars_taken,
        removed: side.removed.iter().map(|note| note.id).collect(),
        added: side.added,
        paired: side.paired,
        ..part.clone()
    };
    Some(piece.retallied(&side.removed))
}

fn overlaps(stretches: &[Bars], (start, end): Bars) -> Vec<Bars> {
    stretches.iter().map(|&(from, to)| (from.max(start), to.min(end))).filter(|(from, to)| from < to).collect()
}

fn outside(stretches: &[Bars], (start, end): Bars) -> Vec<Bars> {
    stretches.iter().flat_map(|&(from, to)| [(from, to.min(start)), (from.max(end), to)]).filter(|(from, to)| from < to).collect()
}

impl Proposal {
    pub(crate) fn taken(&self, project: &Project) -> Vec<Part> {
        let picked = self.picked_let_in(&project.locks()).into_iter();
        match self.picks.bars() {
            Some(bars) => {
                let heard = NotesHeard::of(project);
                picked.filter_map(|part| cut(part, &heard, bars).taken).collect()
            }
            None => picked.cloned().collect(),
        }
    }

    pub(crate) fn rest_after(&self, heard: &NotesHeard, bars: Bars, locks: &Locks) -> Proposal {
        let rest_of = |part: &Part| if self.is_out(part.track, locks) { Some(part.clone()) } else { cut(part, heard, bars).rest };
        let variations = self.variations.iter().map(|variation| Variation { label: variation.label.clone(), parts: variation.parts.iter().filter_map(rest_of).collect() }).collect();
        Proposal { id: self.id, variations, picks: self.picks.clone().only_bars(None), by: self.by.clone() }
    }

    pub(crate) fn takes_a_row(&self, locks: &Locks) -> bool {
        self.rows(locks).iter().any(|row| !row.left_out)
    }
}

#[cfg(test)]
mod tests {
    use super::{cut, outside, overlaps};
    use crate::{Changed, Note, NoteId, NoteRef, Part, Project, Takes, TimeSignature, TrackId};
    use crate::{ClipId, Command};

    const BAR: u64 = 3_840;

    fn note(pitch: u8, start_tick: u64) -> Note {
        Note::new(pitch, start_tick, 960, 100)
    }

    struct Song {
        project: Project,
        track: TrackId,
        refs: Vec<NoteRef>,
    }

    fn song_of(notes: &[Note]) -> Song {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        project.apply(Command::SetLength { bars: 8 }).unwrap();
        let clip = project.add_clip(crate::Clip::midi(8 * BAR, notes.to_vec()));
        let track = project.add_track("Synth");
        project.place_clip(track, clip, 0);
        let refs = project.timeline_notes().iter().map(|n| n.id).collect();
        Song { project, track, refs }
    }

    fn part_of(song: &Song, takes: Takes, removed: Vec<NoteRef>, added: Vec<Note>, paired: Vec<(NoteRef, Note)>, bars_taken: Vec<(u64, u64)>) -> Part {
        Part {
            track: song.track,
            start_tick: 0,
            end_tick: 8 * BAR,
            takes,
            bars_taken,
            removed,
            added,
            paired,
            track_name: "Synth".to_string(),
            changed: Changed::default(),
            summary: String::new(),
        }
    }

    #[test]
    fn the_bars_a_stretch_keeps_are_its_overlap_and_the_bars_either_side() {
        assert_eq!(overlaps(&[(0, 4 * BAR)], (2 * BAR, 6 * BAR)), [(2 * BAR, 4 * BAR)]);
        assert_eq!(outside(&[(0, 4 * BAR)], (2 * BAR, 3 * BAR)), [(0, 2 * BAR), (3 * BAR, 4 * BAR)]);
        assert_eq!(outside(&[(0, 4 * BAR)], (0, 8 * BAR)), []);
        assert_eq!(overlaps(&[(0, BAR)], (2 * BAR, 3 * BAR)), []);
    }

    #[test]
    fn a_note_goes_with_the_bar_it_starts_in_even_when_it_rings_past_it() {
        let song = song_of(&[note(60, BAR / 2), Note::new(62, 2 * BAR - 10, BAR, 100)]);
        let part = part_of(&song, Takes::Bars, song.refs.clone(), vec![note(64, BAR), Note::new(65, 2 * BAR - 5, 2 * BAR, 90), note(67, 0)], vec![], vec![(0, 2 * BAR)]);
        let heard = super::NotesHeard::of(&song.project);

        let first_bar = cut(&part, &heard, (0, BAR));

        let taken = first_bar.taken.unwrap();
        let rest = first_bar.rest.unwrap();
        assert_eq!((taken.removed.clone(), taken.added.clone()), (vec![song.refs[0]], vec![note(67, 0)]));
        assert_eq!(taken.bars_taken, [(0, BAR)]);
        assert_eq!((rest.removed.clone(), rest.added.len()), (vec![song.refs[1]], 2));
        assert_eq!(rest.bars_taken, [(BAR, 2 * BAR)]);
    }

    #[test]
    fn a_note_moved_across_the_edge_is_taken_away_with_its_old_bar_and_put_on_with_its_new_one() {
        let song = song_of(&[note(60, BAR - 100)]);
        let moved = note(60, BAR + 20);
        let part = part_of(&song, Takes::Notes, song.refs.clone(), vec![moved], vec![(song.refs[0], moved)], vec![]);
        let heard = super::NotesHeard::of(&song.project);

        let old_bar_first = cut(&part, &heard, (0, BAR));
        let taken = old_bar_first.taken.unwrap();
        let rest = old_bar_first.rest.unwrap();
        assert_eq!((taken.removed.clone(), taken.added.clone(), taken.paired.clone()), (vec![song.refs[0]], vec![], vec![]));
        assert_eq!((rest.removed.clone(), rest.added.clone(), rest.paired.clone()), (vec![], vec![moved], vec![]), "its new self is put on alone");

        let new_bar_first = cut(&part, &heard, (BAR, 2 * BAR));
        let taken = new_bar_first.taken.unwrap();
        let rest = new_bar_first.rest.unwrap();
        assert_eq!((taken.removed.clone(), taken.added.clone()), (vec![], vec![moved]));
        assert_eq!((rest.removed.clone(), rest.added.clone(), rest.paired.clone()), (vec![song.refs[0]], vec![], vec![(song.refs[0], moved)]), "the pair still says which old note to take away");
    }

    #[test]
    fn a_pair_inside_the_bars_goes_whole_and_one_outside_stays_whole() {
        let song = song_of(&[note(60, 0), note(62, 4 * BAR)]);
        let louder = |n: Note| Note { velocity: 120, ..n };
        let (first, second) = (louder(note(60, 0)), louder(note(62, 4 * BAR)));
        let part = part_of(&song, Takes::Notes, song.refs.clone(), vec![first, second], vec![(song.refs[0], first), (song.refs[1], second)], vec![]);

        let split = cut(&part, &super::NotesHeard::of(&song.project), (0, BAR));

        assert_eq!(split.taken.unwrap().paired, [(song.refs[0], first)]);
        let rest = split.rest.unwrap();
        assert_eq!(rest.paired, [(song.refs[1], second)]);
        assert_eq!((rest.start_tick, rest.end_tick), (4 * BAR, 5 * BAR));
    }

    #[test]
    fn bars_that_hold_none_of_a_part_take_nothing_and_leave_it_whole() {
        let song = song_of(&[note(60, 0)]);
        let part = part_of(&song, Takes::Bars, song.refs.clone(), vec![note(64, 0)], vec![], vec![(0, BAR)]);

        let split = cut(&part, &super::NotesHeard::of(&song.project), (4 * BAR, 5 * BAR));

        assert_eq!(split.taken, None);
        assert_eq!(split.rest.map(|rest| (rest.removed, rest.added)), Some((part.removed.clone(), part.added.clone())));
    }

    #[test]
    fn a_note_no_longer_heard_is_nothing_to_take_away() {
        let song = song_of(&[note(60, 0)]);
        let gone = NoteRef { clip: ClipId(999), note: NoteId(1) };
        let part = part_of(&song, Takes::Bars, vec![gone], vec![], vec![], vec![(0, BAR)]);

        assert_eq!(cut(&part, &super::NotesHeard::of(&song.project), (0, BAR)), super::Cut::default());
    }
}

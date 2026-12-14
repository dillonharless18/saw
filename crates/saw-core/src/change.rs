use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::notation::quoted_name;
use crate::{Lyric, Note, NoteRef, Part, TimelineNote};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteBeforeAndAfter {
    pub before: Option<TimelineNote>,
    pub after: Option<Note>,
}

pub struct KindOfChange {
    pub name: &'static str,
    pub wording: &'static str,
    pub test: fn(&NoteBeforeAndAfter) -> bool,
}

impl PartialEq for KindOfChange {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for KindOfChange {}

impl fmt::Debug for KindOfChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}

pub const KINDS_OF_CHANGE: [KindOfChange; 9] = [
    KindOfChange { name: "new", wording: "new", test: is_new },
    KindOfChange { name: "removed", wording: "removed", test: is_removed },
    KindOfChange { name: "moved", wording: "moved", test: is_moved },
    KindOfChange { name: "transposed", wording: "transposed", test: is_transposed },
    KindOfChange { name: "pad", wording: "on another pad", test: is_on_another_pad },
    KindOfChange { name: "length", wording: "longer or shorter", test: is_longer_or_shorter },
    KindOfChange { name: "louder", wording: "harder", test: is_harder },
    KindOfChange { name: "quieter", wording: "softer", test: is_softer },
    KindOfChange { name: "words", wording: "with other words", test: has_other_words },
];

fn is_new(change: &NoteBeforeAndAfter) -> bool {
    change.before.is_none() && change.after.is_some()
}

fn is_removed(change: &NoteBeforeAndAfter) -> bool {
    change.before.is_some() && change.after.is_none()
}

fn kept_but(change: &NoteBeforeAndAfter, differs: fn(&TimelineNote, &Note) -> bool) -> bool {
    change.before.zip(change.after).is_some_and(|(before, after)| differs(&before, &after))
}

fn is_moved(change: &NoteBeforeAndAfter) -> bool {
    kept_but(change, |before, after| before.start_tick != after.start_tick)
}

fn is_transposed(change: &NoteBeforeAndAfter) -> bool {
    kept_but(change, |before, after| !before.sound.is_kit() && before.pitch != after.pitch)
}

fn is_on_another_pad(change: &NoteBeforeAndAfter) -> bool {
    kept_but(change, |before, after| before.sound.is_kit() && before.pitch != after.pitch)
}

fn is_longer_or_shorter(change: &NoteBeforeAndAfter) -> bool {
    kept_but(change, |before, after| before.duration_ticks != after.duration_ticks)
}

fn is_harder(change: &NoteBeforeAndAfter) -> bool {
    kept_but(change, |before, after| after.velocity > before.velocity)
}

fn is_softer(change: &NoteBeforeAndAfter) -> bool {
    kept_but(change, |before, after| after.velocity < before.velocity)
}

fn has_other_words(change: &NoteBeforeAndAfter) -> bool {
    kept_but(change, |before, after| before.lyric != after.lyric)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KindCount {
    pub kind: &'static KindOfChange,
    pub notes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Changed {
    pub notes: usize,
    pub kinds: Vec<KindCount>,
}

impl Changed {
    pub(crate) fn of(changes: impl IntoIterator<Item = NoteBeforeAndAfter>) -> Changed {
        let (notes, counts) = changes.into_iter().fold((0, [0; KINDS_OF_CHANGE.len()]), |(notes, mut counts), change| {
            let kinds: Vec<usize> = KINDS_OF_CHANGE.iter().enumerate().filter(|(_, kind)| (kind.test)(&change)).map(|(place, _)| place).collect();
            kinds.iter().for_each(|&place| counts[place] += 1);
            (notes + usize::from(!kinds.is_empty()), counts)
        });
        let kinds = KINDS_OF_CHANGE.iter().zip(counts).filter(|&(_, notes)| notes > 0).map(|(kind, notes)| KindCount { kind, notes }).collect();
        Changed { notes, kinds }
    }

    pub(crate) fn tallied(paired: &[(NoteRef, Note)], taken: &[TimelineNote], added: &[Note]) -> Changed {
        let pairs = pairs_taken_and_added(paired, taken, added);
        let paired_old: HashSet<NoteRef> = pairs.iter().map(|(old, _)| old.id).collect();
        let unpaired_old: Vec<TimelineNote> = taken.iter().filter(|note| !paired_old.contains(&note.id)).copied().collect();
        let unpaired_new: Vec<Note> = unmatched(added, |note| *note, counted(pairs.iter().map(|(_, new)| *new))).copied().collect();
        let kept = pairs.iter().map(|(before, after)| NoteBeforeAndAfter { before: Some(*before), after: Some(*after) });
        Changed::of(kept.chain(over_bars(&unpaired_old, &unpaired_new)))
    }
}

fn pairs_taken_and_added(paired: &[(NoteRef, Note)], taken: &[TimelineNote], added: &[Note]) -> Vec<(TimelineNote, Note)> {
    let mut unpaired: HashMap<NoteRef, TimelineNote> = taken.iter().map(|note| (note.id, *note)).collect();
    let mut unclaimed = counted(added.iter().copied());
    paired
        .iter()
        .filter_map(|(old, new)| {
            let before = *unpaired.get(old)?;
            claimed(&mut unclaimed, new).then(|| {
                unpaired.remove(old);
                (before, *new)
            })
        })
        .collect()
}

fn over_bars(before: &[TimelineNote], after: &[Note]) -> Vec<NoteBeforeAndAfter> {
    let (gone, new) = not_in_both(before, after);
    let (reworded, gone, new) = reworded(gone, new);
    let reworded = reworded.into_iter().map(|(before, after)| NoteBeforeAndAfter { before: Some(before), after: Some(after) });
    let gone = gone.into_iter().map(|before| NoteBeforeAndAfter { before: Some(before), after: None });
    let new = new.into_iter().map(|after| NoteBeforeAndAfter { before: None, after: Some(after) });
    reworded.chain(gone).chain(new).collect()
}

fn unsung(note: Note) -> Note {
    note.sung(Lyric::NONE)
}

type Reworded = (Vec<(TimelineNote, Note)>, Vec<TimelineNote>, Vec<Note>);

fn reworded(gone: Vec<TimelineNote>, new: Vec<Note>) -> Reworded {
    let mut gone_by_note: HashMap<Note, Vec<TimelineNote>> = HashMap::new();
    for note in gone {
        gone_by_note.entry(unsung(note.as_played())).or_default().push(note);
    }
    let (mut pairs, mut still_new) = (Vec::new(), Vec::new());
    for after in new {
        match gone_by_note.get_mut(&unsung(after)).and_then(Vec::pop) {
            Some(before) => pairs.push((before, after)),
            None => still_new.push(after),
        }
    }
    (pairs, gone_by_note.into_values().flatten().collect(), still_new)
}

fn not_in_both(before: &[TimelineNote], after: &[Note]) -> (Vec<TimelineNote>, Vec<Note>) {
    let staying = in_both(before, after);
    let gone = unmatched(before, TimelineNote::as_played, staying.clone()).copied().collect();
    let new = unmatched(after, |note| *note, staying).copied().collect();
    (gone, new)
}

fn counted(notes: impl Iterator<Item = Note>) -> HashMap<Note, usize> {
    notes.fold(HashMap::new(), |mut counts, note| {
        *counts.entry(note).or_default() += 1;
        counts
    })
}

fn claimed(counts: &mut HashMap<Note, usize>, note: &Note) -> bool {
    match counts.get_mut(note) {
        Some(left) if *left > 0 => {
            *left -= 1;
            true
        }
        _ => false,
    }
}

fn in_both(before: &[TimelineNote], after: &[Note]) -> HashMap<Note, usize> {
    let mut unclaimed = counted(before.iter().map(TimelineNote::as_played));
    after.iter().fold(HashMap::new(), |mut both, note| {
        if claimed(&mut unclaimed, note) {
            *both.entry(*note).or_default() += 1;
        }
        both
    })
}

fn unmatched<T>(notes: &[T], played: fn(&T) -> Note, mut to_cancel: HashMap<Note, usize>) -> impl Iterator<Item = &T> {
    notes.iter().filter(move |note| !claimed(&mut to_cancel, &played(note)))
}

pub(crate) fn rows_in_words<'a>(parts: impl Iterator<Item = &'a Part>) -> String {
    let rows: Vec<String> = parts.map(row_in_words).collect();
    if rows.is_empty() { "no note changes".to_string() } else { rows.join("; ") }
}

fn row_in_words(part: &Part) -> String {
    let kinds: Vec<String> = part.changed.kinds.iter().map(|count| format!("{} {}", count.notes, count.kind.wording)).collect();
    format!("{}: {} note(s) ({})", quoted_name(&part.track_name), part.changed.notes, kinds.join(", "))
}

#[cfg(test)]
mod tests {
    use super::{Changed, KINDS_OF_CHANGE, NoteBeforeAndAfter};
    use crate::{ClipId, Lyric, Note, NoteId, NoteRef, Sound, TimelineNote, TrackId};

    fn paired(before: &[TimelineNote], after: &[Note]) -> Changed {
        let pairs: Vec<(NoteRef, Note)> = before.iter().map(|note| note.id).zip(after.iter().copied()).collect();
        Changed::tallied(&pairs, before, after)
    }

    fn over_bars(before: &[TimelineNote], after: &[Note]) -> Changed {
        Changed::tallied(&[], before, after)
    }

    const C4: u8 = 60;
    const KICK: u8 = 36;
    const SNARE: u8 = 38;
    const BEAT: u64 = 960;

    fn on(sound: Sound, id: u32, pitch: u8, start_tick: u64) -> TimelineNote {
        TimelineNote {
            id: NoteRef { clip: ClipId(1), note: NoteId(id) },
            track: TrackId(1),
            sound,
            pitch,
            start_tick,
            duration_ticks: BEAT,
            velocity: 100,
            lyric: Lyric::NONE,
        }
    }

    fn synth(id: u32, pitch: u8, start_tick: u64) -> TimelineNote {
        on(Sound::Synth, id, pitch, start_tick)
    }

    fn played(note: &TimelineNote) -> Note {
        note.as_played()
    }

    fn kinds(changed: &Changed) -> Vec<(&'static str, usize)> {
        changed.kinds.iter().map(|count| (count.kind.name, count.notes)).collect()
    }

    fn kinds_of(before: Option<TimelineNote>, after: Option<Note>) -> Vec<&'static str> {
        let change = NoteBeforeAndAfter { before, after };
        KINDS_OF_CHANGE.iter().filter(|kind| (kind.test)(&change)).map(|kind| kind.name).collect()
    }

    #[test]
    fn each_kind_has_its_own_name_and_wording() {
        let names: Vec<&str> = KINDS_OF_CHANGE.iter().map(|kind| kind.name).collect();
        let mut unique = names.clone();
        unique.sort_unstable();
        unique.dedup();

        assert_eq!(names, ["new", "removed", "moved", "transposed", "pad", "length", "louder", "quieter", "words"]);
        assert_eq!(unique.len(), names.len());
        assert!(KINDS_OF_CHANGE.iter().all(|kind| !kind.wording.is_empty()));
    }

    #[test]
    fn a_velocity_change_is_worded_harder_or_softer_as_claude_says_it() {
        let wording = |name: &str| KINDS_OF_CHANGE.iter().find(|kind| kind.name == name).map(|kind| kind.wording);

        assert_eq!((wording("louder"), wording("quieter")), (Some("harder"), Some("softer")));
    }

    #[test]
    fn a_note_with_nothing_before_it_is_new() {
        assert_eq!(kinds_of(None, Some(Note::new(C4, 0, BEAT, 100))), ["new"]);
    }

    #[test]
    fn a_note_with_nothing_after_it_is_removed() {
        assert_eq!(kinds_of(Some(synth(1, C4, 0)), None), ["removed"]);
    }

    #[test]
    fn a_note_that_starts_elsewhere_is_moved() {
        assert_eq!(kinds_of(Some(synth(1, C4, 0)), Some(Note::new(C4, BEAT, BEAT, 100))), ["moved"]);
    }

    #[test]
    fn a_new_pitch_on_a_pitched_track_is_transposed() {
        assert_eq!(kinds_of(Some(synth(1, C4, 0)), Some(Note::new(C4 + 2, 0, BEAT, 100))), ["transposed"]);
    }

    #[test]
    fn a_new_pitch_on_a_kit_is_another_pad() {
        assert_eq!(kinds_of(Some(on(Sound::DrumKit, 1, KICK, 0)), Some(Note::new(SNARE, 0, BEAT, 100))), ["pad"]);
    }

    #[test]
    fn a_new_length_is_longer_or_shorter() {
        assert_eq!(kinds_of(Some(synth(1, C4, 0)), Some(Note::new(C4, 0, BEAT / 2, 100))), ["length"]);
    }

    #[test]
    fn a_higher_velocity_is_harder_and_a_lower_one_softer() {
        assert_eq!(kinds_of(Some(synth(1, C4, 0)), Some(Note::new(C4, 0, BEAT, 110))), ["louder"]);
        assert_eq!(kinds_of(Some(synth(1, C4, 0)), Some(Note::new(C4, 0, BEAT, 90))), ["quieter"]);
    }

    #[test]
    fn a_note_left_as_it_is_has_no_kind() {
        let before = synth(1, C4, 0);

        assert_eq!(kinds_of(Some(before), Some(played(&before))), Vec::<&str>::new());
    }

    #[test]
    fn a_note_changed_in_two_ways_is_under_each_kind_and_counted_once() {
        let before = [synth(1, C4, 0)];
        let after = [Note::new(C4 + 1, BEAT, BEAT, 120)];

        let changed = paired(&before, &after);

        assert_eq!(changed.notes, 1);
        assert_eq!(kinds(&changed), [("moved", 1), ("transposed", 1), ("louder", 1)]);
    }

    #[test]
    fn paired_notes_a_transform_leaves_as_they_are_are_not_counted() {
        let before = [synth(1, C4, 0), synth(2, C4, BEAT), synth(3, C4, 2 * BEAT)];
        let after = [played(&before[0]), Note::new(C4, BEAT, BEAT, 90), played(&before[2])];

        let changed = paired(&before, &after);

        assert_eq!(changed.notes, 1);
        assert_eq!(kinds(&changed), [("quieter", 1)]);
    }

    #[test]
    fn kinds_come_out_in_the_lists_order_whatever_order_the_notes_are_in() {
        let before = [synth(1, C4, 0), synth(2, C4, BEAT)];
        let after = [Note::new(C4, 0, BEAT, 120), Note::new(C4, 2 * BEAT, BEAT, 100)];

        assert_eq!(kinds(&paired(&before, &after)), [("moved", 1), ("louder", 1)]);
    }

    #[test]
    fn over_bars_every_note_written_is_new_and_every_note_it_replaces_removed() {
        let before = [synth(1, C4, 0), synth(2, C4, BEAT)];
        let after = [Note::new(C4 + 4, 0, BEAT, 100)];

        let changed = over_bars(&before, &after);

        assert_eq!(changed.notes, 3);
        assert_eq!(kinds(&changed), [("new", 1), ("removed", 2)]);
    }

    #[test]
    fn over_bars_a_note_written_again_as_it_was_is_not_counted() {
        let before = [synth(1, C4, 0), synth(2, C4, BEAT)];
        let after = [played(&before[0]), played(&before[1]), Note::new(C4, 2 * BEAT, BEAT, 100)];

        let changed = over_bars(&before, &after);

        assert_eq!(changed.notes, 1);
        assert_eq!(kinds(&changed), [("new", 1)]);
    }

    #[test]
    fn over_bars_a_note_written_twice_cancels_only_the_one_it_replaces() {
        let before = [synth(1, C4, 0)];
        let after = [played(&before[0]), played(&before[0])];

        assert_eq!(kinds(&over_bars(&before, &after)), [("new", 1)]);
    }

    #[test]
    fn a_pair_whose_old_note_is_not_taken_leaves_its_new_note_new() {
        let gone = synth(9, C4, 0);
        let pairs = [(gone.id, Note::new(C4 + 2, 0, BEAT, 100))];

        assert_eq!(kinds(&Changed::tallied(&pairs, &[], &[pairs[0].1])), [("new", 1)]);
    }

    #[test]
    fn paired_notes_and_notes_over_bars_are_tallied_together() {
        let before = [synth(1, C4, 0), synth(2, C4, BEAT)];
        let after = [Note::new(C4 + 2, 0, BEAT, 100)];
        let pairs = [(before[0].id, after[0])];

        let changed = Changed::tallied(&pairs, &before, &after);

        assert_eq!(changed.notes, 2);
        assert_eq!(kinds(&changed), [("removed", 1), ("transposed", 1)]);
    }

    #[test]
    fn nothing_changed_has_no_notes_and_no_kinds() {
        let before = [synth(1, C4, 0)];

        assert_eq!(over_bars(&before, &[played(&before[0])]), Changed::default());
        assert_eq!(paired(&before, &[played(&before[0])]), Changed::default());
    }

    fn sung(note: TimelineNote, words: &str) -> TimelineNote {
        TimelineNote { lyric: Lyric::new(words).unwrap(), ..note }
    }

    fn singing(note: Note, words: &str) -> Note {
        note.sung(Lyric::new(words).unwrap())
    }

    #[test]
    fn a_note_set_cleared_or_given_another_lyric_has_other_words() {
        let unsung = synth(1, C4, 0);

        assert_eq!(kinds_of(Some(unsung), Some(singing(played(&unsung), "twin"))), ["words"]);
        assert_eq!(kinds_of(Some(sung(unsung, "twin")), Some(played(&unsung))), ["words"]);
        assert_eq!(kinds_of(Some(sung(unsung, "twin")), Some(singing(played(&unsung), "kle"))), ["words"]);
        assert_eq!(kinds_of(Some(sung(unsung, "twin")), Some(singing(played(&unsung), "twin"))), Vec::<&str>::new());
    }

    #[test]
    fn over_bars_a_note_written_again_with_other_words_is_that_note_reworded_not_removed_and_new() {
        let before = [sung(synth(1, C4, 0), "twin"), synth(2, C4, BEAT)];
        let after = [singing(played(&before[0]), "star"), singing(played(&before[1]), "kle")];

        let changed = over_bars(&before, &after);

        assert_eq!(changed.notes, 2);
        assert_eq!(kinds(&changed), [("words", 2)]);
    }

    #[test]
    fn over_bars_a_note_moved_with_other_words_is_still_removed_and_new() {
        let before = [sung(synth(1, C4, 0), "twin")];
        let after = [singing(Note::new(C4, BEAT, BEAT, 100), "star")];

        assert_eq!(kinds(&over_bars(&before, &after)), [("new", 1), ("removed", 1)]);
    }
}

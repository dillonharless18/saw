use std::collections::HashMap;
use std::fmt;

use crate::notation::quoted_name;
use crate::transform::as_it_is;
use crate::{Note, Part, TimelineNote};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteChange {
    pub before: Option<TimelineNote>,
    pub after: Option<Note>,
}

pub struct KindOfChange {
    pub name: &'static str,
    pub wording: &'static str,
    pub test: fn(&NoteChange) -> bool,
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

pub const KINDS_OF_CHANGE: [KindOfChange; 8] = [
    KindOfChange { name: "new", wording: "new", test: is_new },
    KindOfChange { name: "removed", wording: "removed", test: is_removed },
    KindOfChange { name: "moved", wording: "moved", test: is_moved },
    KindOfChange { name: "transposed", wording: "transposed", test: is_transposed },
    KindOfChange { name: "pad", wording: "on another pad", test: is_on_another_pad },
    KindOfChange { name: "length", wording: "longer or shorter", test: is_longer_or_shorter },
    KindOfChange { name: "louder", wording: "louder", test: is_louder },
    KindOfChange { name: "quieter", wording: "quieter", test: is_quieter },
];

fn is_new(change: &NoteChange) -> bool {
    change.before.is_none() && change.after.is_some()
}

fn is_removed(change: &NoteChange) -> bool {
    change.before.is_some() && change.after.is_none()
}

fn kept_but(change: &NoteChange, differs: fn(&TimelineNote, &Note) -> bool) -> bool {
    change.before.zip(change.after).is_some_and(|(before, after)| differs(&before, &after))
}

fn is_moved(change: &NoteChange) -> bool {
    kept_but(change, |before, after| before.start_tick != after.start_tick)
}

fn is_transposed(change: &NoteChange) -> bool {
    kept_but(change, |before, after| !before.sound.is_kit() && before.pitch != after.pitch)
}

fn is_on_another_pad(change: &NoteChange) -> bool {
    kept_but(change, |before, after| before.sound.is_kit() && before.pitch != after.pitch)
}

fn is_longer_or_shorter(change: &NoteChange) -> bool {
    kept_but(change, |before, after| before.duration_ticks != after.duration_ticks)
}

fn is_louder(change: &NoteChange) -> bool {
    kept_but(change, |before, after| after.velocity > before.velocity)
}

fn is_quieter(change: &NoteChange) -> bool {
    kept_but(change, |before, after| after.velocity < before.velocity)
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
    pub(crate) fn of(changes: impl IntoIterator<Item = NoteChange>) -> Changed {
        let (notes, counts) = changes.into_iter().fold((0, [0; KINDS_OF_CHANGE.len()]), |(notes, mut counts), change| {
            let kinds: Vec<usize> = KINDS_OF_CHANGE.iter().enumerate().filter(|(_, kind)| (kind.test)(&change)).map(|(place, _)| place).collect();
            kinds.iter().for_each(|&place| counts[place] += 1);
            (notes + usize::from(!kinds.is_empty()), counts)
        });
        let kinds = KINDS_OF_CHANGE.iter().zip(counts).filter(|&(_, notes)| notes > 0).map(|(kind, notes)| KindCount { kind, notes }).collect();
        Changed { notes, kinds }
    }

    pub(crate) fn paired(before: &[TimelineNote], after: &[Note]) -> Changed {
        Changed::of(before.iter().zip(after).map(|(before, after)| NoteChange { before: Some(*before), after: Some(*after) }))
    }

    pub(crate) fn over_bars(before: &[TimelineNote], after: &[Note]) -> Changed {
        let staying = in_both(before, after);
        let gone = unmatched(before, as_it_is, staying.clone()).map(|before| NoteChange { before: Some(*before), after: None });
        let new = unmatched(after, |note| *note, staying).map(|after| NoteChange { before: None, after: Some(*after) });
        Changed::of(gone.chain(new))
    }
}

fn in_both(before: &[TimelineNote], after: &[Note]) -> HashMap<Note, usize> {
    let mut unclaimed: HashMap<Note, usize> = HashMap::new();
    before.iter().for_each(|note| *unclaimed.entry(as_it_is(note)).or_default() += 1);
    after.iter().fold(HashMap::new(), |mut both, note| {
        if let Some(left) = unclaimed.get_mut(note).filter(|left| **left > 0) {
            *left -= 1;
            *both.entry(*note).or_default() += 1;
        }
        both
    })
}

fn unmatched<T>(notes: &[T], played: fn(&T) -> Note, mut to_cancel: HashMap<Note, usize>) -> impl Iterator<Item = &T> {
    notes.iter().filter(move |note| match to_cancel.get_mut(&played(note)) {
        Some(left) if *left > 0 => {
            *left -= 1;
            false
        }
        _ => true,
    })
}

pub fn kind_named(name: &str) -> Option<&'static KindOfChange> {
    KINDS_OF_CHANGE.iter().find(|kind| kind.name == name)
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
    use super::{Changed, KINDS_OF_CHANGE, NoteChange, kind_named};
    use crate::{ClipId, Note, NoteId, NoteRef, Sound, TimelineNote, TrackId};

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
        }
    }

    fn synth(id: u32, pitch: u8, start_tick: u64) -> TimelineNote {
        on(Sound::Synth, id, pitch, start_tick)
    }

    fn played(note: &TimelineNote) -> Note {
        Note::new(note.pitch, note.start_tick, note.duration_ticks, note.velocity)
    }

    fn kinds(changed: &Changed) -> Vec<(&'static str, usize)> {
        changed.kinds.iter().map(|count| (count.kind.name, count.notes)).collect()
    }

    fn kinds_of(before: Option<TimelineNote>, after: Option<Note>) -> Vec<&'static str> {
        let change = NoteChange { before, after };
        KINDS_OF_CHANGE.iter().filter(|kind| (kind.test)(&change)).map(|kind| kind.name).collect()
    }

    #[test]
    fn each_kind_has_its_own_name_and_wording() {
        let names: Vec<&str> = KINDS_OF_CHANGE.iter().map(|kind| kind.name).collect();
        let mut unique = names.clone();
        unique.sort_unstable();
        unique.dedup();

        assert_eq!(names, ["new", "removed", "moved", "transposed", "pad", "length", "louder", "quieter"]);
        assert_eq!(unique.len(), names.len());
        assert!(KINDS_OF_CHANGE.iter().all(|kind| !kind.wording.is_empty()));
    }

    #[test]
    fn a_kind_is_found_by_the_name_saved_for_it() {
        assert_eq!(kind_named("pad").map(|kind| kind.wording), Some("on another pad"));
        assert_eq!(kind_named("sideways"), None);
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
    fn a_higher_velocity_is_louder_and_a_lower_one_quieter() {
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

        let changed = Changed::paired(&before, &after);

        assert_eq!(changed.notes, 1);
        assert_eq!(kinds(&changed), [("moved", 1), ("transposed", 1), ("louder", 1)]);
    }

    #[test]
    fn paired_notes_a_transform_leaves_as_they_are_are_not_counted() {
        let before = [synth(1, C4, 0), synth(2, C4, BEAT), synth(3, C4, 2 * BEAT)];
        let after = [played(&before[0]), Note::new(C4, BEAT, BEAT, 90), played(&before[2])];

        let changed = Changed::paired(&before, &after);

        assert_eq!(changed.notes, 1);
        assert_eq!(kinds(&changed), [("quieter", 1)]);
    }

    #[test]
    fn kinds_come_out_in_the_lists_order_whatever_order_the_notes_are_in() {
        let before = [synth(1, C4, 0), synth(2, C4, BEAT)];
        let after = [Note::new(C4, 0, BEAT, 120), Note::new(C4, 2 * BEAT, BEAT, 100)];

        assert_eq!(kinds(&Changed::paired(&before, &after)), [("moved", 1), ("louder", 1)]);
    }

    #[test]
    fn over_bars_every_note_written_is_new_and_every_note_it_replaces_removed() {
        let before = [synth(1, C4, 0), synth(2, C4, BEAT)];
        let after = [Note::new(C4 + 4, 0, BEAT, 100)];

        let changed = Changed::over_bars(&before, &after);

        assert_eq!(changed.notes, 3);
        assert_eq!(kinds(&changed), [("new", 1), ("removed", 2)]);
    }

    #[test]
    fn over_bars_a_note_written_again_as_it_was_is_not_counted() {
        let before = [synth(1, C4, 0), synth(2, C4, BEAT)];
        let after = [played(&before[0]), played(&before[1]), Note::new(C4, 2 * BEAT, BEAT, 100)];

        let changed = Changed::over_bars(&before, &after);

        assert_eq!(changed.notes, 1);
        assert_eq!(kinds(&changed), [("new", 1)]);
    }

    #[test]
    fn over_bars_a_note_written_twice_cancels_only_the_one_it_replaces() {
        let before = [synth(1, C4, 0)];
        let after = [played(&before[0]), played(&before[0])];

        assert_eq!(kinds(&Changed::over_bars(&before, &after)), [("new", 1)]);
    }

    #[test]
    fn nothing_changed_has_no_notes_and_no_kinds() {
        let before = [synth(1, C4, 0)];

        assert_eq!(Changed::over_bars(&before, &[played(&before[0])]), Changed::default());
        assert_eq!(Changed::paired(&before, &[played(&before[0])]), Changed::default());
    }
}

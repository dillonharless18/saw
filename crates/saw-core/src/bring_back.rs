use std::collections::HashMap;
use std::fmt;
use std::time::SystemTime;

use crate::notation::{bars_long, join_with_and, quoted_name};
use crate::session::PLAIN;
use crate::set_aside::{KeptNow, WhySetAside};
use crate::transform::whole_bars_holding;
use crate::{Note, NoteRef, Part, Project, Proposal, Takes, TimelineNote, Variation};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BringBackError {
    NotKept { id: u32, kept: Vec<u32> },
    NotesGone,
    TrackGone { name: String },
    PastTheEnd { first_bar: u32, last_bar: u32, length_bars: u32 },
    WouldChangeNothing,
    NoLongerApplies { label: String, reason: String },
}

impl BringBackError {
    pub fn shown(&self) -> String {
        self.worded(&|name: &str| format!("“{name}”"))
    }

    fn worded(&self, named: &dyn Fn(&str) -> String) -> String {
        format!("Can't bring back: {}", self.reason_worded(named))
    }

    fn reason_worded(&self, named: &dyn Fn(&str) -> String) -> String {
        match self {
            BringBackError::NotKept { kept, .. } if kept.is_empty() => "no proposals are set aside.".to_string(),
            BringBackError::NotKept { id, kept } => {
                let numbers: Vec<String> = kept.iter().map(u32::to_string).collect();
                format!("no proposal numbered {id} is set aside. The ones set aside are {}.", join_with_and(&numbers))
            }
            BringBackError::NotesGone => "the notes it changed are no longer there".to_string(),
            BringBackError::TrackGone { name } => format!("the track {} is gone", named(name)),
            BringBackError::PastTheEnd { first_bar, last_bar, length_bars } => {
                let are = match (first_bar == last_bar, first_bar > length_bars) {
                    (true, true) => "is past",
                    (true, false) => "reaches past",
                    (false, true) => "are past",
                    (false, false) => "reach past",
                };
                format!("{} {are} the end of the project ({})", bar_span(*first_bar, *last_bar), bars_long(*length_bars))
            }
            BringBackError::WouldChangeNothing => "it would change nothing now".to_string(),
            BringBackError::NoLongerApplies { label, reason } if label.as_str() == PLAIN => reason.clone(),
            BringBackError::NoLongerApplies { label, reason } => format!("in variation {}, {reason}", named(label)),
        }
    }
}

impl fmt::Display for BringBackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.worded(&|name: &str| quoted_name(name)))
    }
}

impl std::error::Error for BringBackError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BroughtBack {
    pub from: u32,
    pub id: u32,
    pub set_aside: Option<u32>,
}

impl fmt::Display for BroughtBack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Brought back proposal {} as proposal {}, which is now open. The user hears it and decides whether to accept it; \
             the music has not changed.",
            self.from, self.id
        )?;
        if let Some(open) = self.set_aside {
            write!(f, " The proposal that was open (number {open}) was set aside; the user can bring it back.")?;
        }
        Ok(())
    }
}

pub(crate) fn rebuilt(project: &Project, kept: &Proposal) -> Result<Vec<Variation>, BringBackError> {
    let parts = kept.variations.iter().flat_map(|v| &v.parts);
    if let Some(gone) = parts.clone().find(|part| project.track_with(part.track).is_none()) {
        return Err(BringBackError::TrackGone { name: gone.track_name.clone() });
    }
    if let Some(refusal) = past_the_end(project, parts) {
        return Err(refusal);
    }
    let now = NotesNow::of(project);
    let repaired: Vec<Vec<Repaired>> = kept.variations.iter().map(|v| v.parts.iter().filter_map(|part| now.repaired(part)).collect()).collect();
    if repaired.iter().all(Vec::is_empty) {
        return Err(BringBackError::NotesGone);
    }
    let rebuilt: Vec<Variation> = kept
        .variations
        .iter()
        .zip(repaired)
        .map(|(kept, parts)| kept.with_parts(parts.into_iter().filter(|r| !r.changes_nothing()).map(|r| r.part)))
        .collect();
    if rebuilt.iter().all(|v| v.parts.is_empty()) {
        return Err(BringBackError::WouldChangeNothing);
    }
    Ok(rebuilt)
}

fn past_the_end<'a>(project: &Project, mut parts: impl Iterator<Item = &'a Part>) -> Option<BringBackError> {
    let end = project.length_ticks();
    let past = parts.find(|part| part.end_tick > end)?;
    let (first_bar, last_bar) = bars_of(past, project.time_signature().ticks_per_bar());
    Some(BringBackError::PastTheEnd { first_bar, last_bar, length_bars: project.length_bars() })
}

struct Repaired {
    part: Part,
    taken_now: Vec<TimelineNote>,
}

impl Repaired {
    fn changes_nothing(&self) -> bool {
        as_played(&self.taken_now) == as_proposed(&self.part)
    }
}

struct NotesNow {
    notes: Vec<TimelineNote>,
    heard_at: HashMap<NoteRef, Vec<usize>>,
    ticks_per_bar: u64,
}

impl NotesNow {
    fn of(project: &Project) -> NotesNow {
        let notes = project.timeline_notes();
        let mut heard_at: HashMap<NoteRef, Vec<usize>> = HashMap::new();
        for (place, note) in notes.iter().enumerate() {
            heard_at.entry(note.id).or_default().push(place);
        }
        NotesNow { notes, heard_at, ticks_per_bar: project.time_signature().ticks_per_bar() }
    }

    fn first_heard(&self, note: &NoteRef, part: &Part) -> Option<TimelineNote> {
        let on_its_track = self.heard_at.get(note)?.iter().map(|&place| self.notes[place]).filter(|n| n.track == part.track);
        let in_its_bars = |n: &TimelineNote| (part.start_tick..part.end_tick).contains(&n.start_tick);
        on_its_track.clone().find(in_its_bars).or_else(|| on_its_track.clone().next())
    }

    fn repaired(&self, part: &Part) -> Option<Repaired> {
        match part.takes {
            Takes::Bars => Some(self.over_its_bars(part)),
            Takes::Notes => self.with_the_pairs_still_there(part),
        }
    }

    fn over_its_bars(&self, part: &Part) -> Repaired {
        let in_its_bars = |n: &&TimelineNote| part.bars_taken.iter().any(|&(start, end)| (start..end).contains(&n.start_tick));
        let taken_now: Vec<TimelineNote> = self.notes.iter().filter(|n| n.track == part.track).filter(in_its_bars).copied().collect();
        Repaired { part: Part { removed: taken_now.iter().map(|n| n.id).collect(), ..part.clone() }, taken_now }
    }

    fn with_the_pairs_still_there(&self, part: &Part) -> Option<Repaired> {
        let (taken_now, proposed): (Vec<TimelineNote>, Vec<Note>) = part
            .removed
            .iter()
            .zip(&part.added)
            .filter_map(|(note, proposed)| Some((self.first_heard(note, part)?, *proposed)))
            .unzip();
        if taken_now.is_empty() {
            return None;
        }
        let starts = taken_now.iter().map(|n| n.start_tick).chain(proposed.iter().map(|n| n.start_tick));
        let (start_tick, end_tick) = whole_bars_holding(starts, self.ticks_per_bar);
        let removed = taken_now.iter().map(|n| n.id).collect();
        Some(Repaired { part: Part { start_tick, end_tick, removed, added: proposed, ..part.clone() }, taken_now })
    }
}

type Played = (u64, u8, u64, u8);

fn as_played(notes: &[TimelineNote]) -> Vec<Played> {
    sorted(notes.iter().map(|n| (n.start_tick, n.pitch, n.duration_ticks, n.velocity)))
}

fn as_proposed(part: &Part) -> Vec<Played> {
    sorted(part.added.iter().map(|n| (n.start_tick, n.pitch, n.duration_ticks, n.velocity)))
}

fn sorted(notes: impl Iterator<Item = Played>) -> Vec<Played> {
    let mut notes: Vec<Played> = notes.collect();
    notes.sort_unstable();
    notes
}

fn bars_of(part: &Part, ticks_per_bar: u64) -> (u32, u32) {
    let first = part.start_tick / ticks_per_bar + 1;
    let last = part.end_tick.div_ceil(ticks_per_bar).max(first);
    (first as u32, last as u32)
}

fn bar_span(first: u32, last: u32) -> String {
    if first == last { format!("bar {first}") } else { format!("bars {first}–{last}") }
}

pub(crate) fn listed(kept: &[KeptNow], ticks_per_bar: u64, now: SystemTime) -> String {
    if kept.is_empty() {
        return "No proposals are set aside.".to_string();
    }
    let lines: Vec<String> = kept.iter().map(|each| kept_in_words(each, ticks_per_bar, now)).collect();
    format!("Set aside, newest first:\n{}", lines.join("\n"))
}

fn kept_in_words(KeptNow { kept, can_bring_back }: &KeptNow, ticks_per_bar: u64, now: SystemTime) -> String {
    let proposal = &kept.proposal;
    let parts: Vec<&Part> = proposal.variations.iter().flat_map(|v| &v.parts).collect();
    let labels: Vec<String> = proposal.variations.iter().filter(|v| v.label != PLAIN).map(|v| quoted_name(&v.label)).collect();
    let variations = if labels.is_empty() { String::new() } else { format!("{}, ", join_with_and(&labels)) };
    let tracks = join_with_and(&first_seen(parts.iter().map(|part| quoted_name(&part.track_name))));
    let bars = bar_spans_in_words(parts.iter().map(|part| bars_of(part, ticks_per_bar)).collect());
    let why = why_in_words(kept.why);
    let ago = ago_in_words(kept.set_aside_at, now);
    let whether = whether_in_words(can_bring_back);
    format!("{}: {variations}{tracks}, {bars}; {why} {ago}; {whether}", proposal.id)
}

fn whether_in_words(can_bring_back: &Result<(), BringBackError>) -> String {
    match can_bring_back {
        Ok(()) => "can be brought back".to_string(),
        Err(refusal) => format!("can't be brought back: {}", refusal.reason_worded(&|name: &str| quoted_name(name))),
    }
}

fn first_seen(names: impl Iterator<Item = String>) -> Vec<String> {
    names.fold(Vec::new(), |mut seen, name| {
        if !seen.contains(&name) {
            seen.push(name);
        }
        seen
    })
}

fn bar_spans_in_words(mut spans: Vec<(u32, u32)>) -> String {
    spans.sort_unstable();
    let merged = spans.into_iter().fold(Vec::<(u32, u32)>::new(), |mut merged, (first, last)| {
        match merged.last_mut() {
            Some(previous) if first <= previous.1 + 1 => previous.1 = previous.1.max(last),
            _ => merged.push((first, last)),
        }
        merged
    });
    match merged.as_slice() {
        [(first, last)] => bar_span(*first, *last),
        many => {
            let each: Vec<String> =
                many.iter().map(|(first, last)| if first == last { first.to_string() } else { format!("{first}–{last}") }).collect();
            format!("bars {}", join_with_and(&each))
        }
    }
}

fn why_in_words(why: WhySetAside) -> &'static str {
    match why {
        WhySetAside::Rejected => "rejected",
        WhySetAside::HandEdit => "set aside by a hand edit",
        WhySetAside::Undo => "set aside by undo",
        WhySetAside::Redo => "set aside by redo",
        WhySetAside::Replaced => "replaced by a newer proposal",
        WhySetAside::TrackChange => "set aside by a track change",
        WhySetAside::ClipChange => "set aside by a clip change",
        WhySetAside::CutOff => "set aside when the project got too short for it",
    }
}

fn ago_in_words(then: SystemTime, now: SystemTime) -> String {
    let seconds = now.duration_since(then).map_or(0, |since| since.as_secs());
    let (count, unit) = match seconds {
        0..60 => return "just now".to_string(),
        60..3_600 => (seconds / 60, "minute"),
        3_600..86_400 => (seconds / 3_600, "hour"),
        _ => (seconds / 86_400, "day"),
    };
    if count == 1 { format!("1 {unit} ago") } else { format!("{count} {unit}s ago") }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::{ago_in_words, bar_spans_in_words};
    use crate::notation::join_with_and;

    fn after(seconds: u64) -> String {
        ago_in_words(SystemTime::UNIX_EPOCH, SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
    }

    #[test]
    fn how_long_ago_is_said_in_the_largest_whole_unit() {
        assert_eq!(after(0), "just now");
        assert_eq!(after(59), "just now");
        assert_eq!(after(60), "1 minute ago");
        assert_eq!(after(4 * 60 + 59), "4 minutes ago");
        assert_eq!(after(3_600), "1 hour ago");
        assert_eq!(after(3 * 3_600 + 1), "3 hours ago");
        assert_eq!(after(86_400), "1 day ago");
        assert_eq!(after(9 * 86_400), "9 days ago");
    }

    #[test]
    fn a_time_after_now_is_just_now() {
        assert_eq!(ago_in_words(SystemTime::UNIX_EPOCH + Duration::from_secs(60), SystemTime::UNIX_EPOCH), "just now");
    }

    #[test]
    fn bars_that_touch_or_overlap_are_said_as_one_span_and_apart_ones_are_listed() {
        assert_eq!(bar_spans_in_words(vec![(3, 3)]), "bar 3");
        assert_eq!(bar_spans_in_words(vec![(3, 4), (1, 2)]), "bars 1–4");
        assert_eq!(bar_spans_in_words(vec![(9, 12), (1, 4), (2, 3)]), "bars 1–4 and 9–12");
        assert_eq!(bar_spans_in_words(vec![(6, 6), (1, 2), (9, 9)]), "bars 1–2, 6 and 9");
    }

    #[test]
    fn a_list_is_joined_with_commas_and_a_last_and() {
        let words = |items: &[&str]| join_with_and(&items.iter().map(|item| item.to_string()).collect::<Vec<_>>());
        assert_eq!(words(&["7"]), "7");
        assert_eq!(words(&["7", "5"]), "7 and 5");
        assert_eq!(words(&["7", "5", "3"]), "7, 5 and 3");
    }
}

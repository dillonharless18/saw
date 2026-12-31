use std::collections::{HashMap, HashSet};
use std::fmt;
use std::time::SystemTime;

use crate::notation::{bars_long, join_with_and, quoted_name};
use crate::session::PLAIN;
use crate::set_aside::{KeptNow, WhySetAside, open_proposal_set_aside_in_words};
use crate::transform::whole_bars_holding;
use crate::{Locks, Note, NoteRef, Part, Project, Proposal, Takes, TimelineNote, Variation};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BringBackError {
    NotKept { id: u32, kept: Vec<u32> },
    TrackGone { name: String },
    PastTheEnd { first_bar: u32, last_bar: u32, length_bars: u32 },
    WouldChangeNothing,
    NoLongerApplies { label: String, reason: String },
    KeptOut { tracks: Vec<String> },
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
            BringBackError::NotKept { id, kept } => not_kept_words(*id, kept),
            BringBackError::TrackGone { name } => format!("the track {} is gone", named(name)),
            BringBackError::PastTheEnd { first_bar, last_bar, length_bars } => past_the_end_words(*first_bar, *last_bar, *length_bars),
            BringBackError::WouldChangeNothing => "it would change nothing now".to_string(),
            BringBackError::NoLongerApplies { label, reason } => in_its_variation(label, reason, named),
            BringBackError::KeptOut { tracks } => format!("AI is kept out of {}", join_with_and(&tracks.iter().map(|name| named(name)).collect::<Vec<_>>())),
        }
    }
}

fn not_kept_words(id: u32, kept: &[u32]) -> String {
    if kept.is_empty() {
        return "no proposals are set aside.".to_string();
    }
    let numbers: Vec<String> = kept.iter().map(u32::to_string).collect();
    format!("no proposal numbered {id} is set aside. The ones set aside are {}.", join_with_and(&numbers))
}

fn past_the_end_words(first_bar: u32, last_bar: u32, length_bars: u32) -> String {
    let one_bar = first_bar == last_bar;
    let starts_past_the_end = first_bar > length_bars;
    let are = match (one_bar, starts_past_the_end) {
        (true, true) => "is past",
        (true, false) => "reaches past",
        (false, true) => "are past",
        (false, false) => "reach past",
    };
    format!("{} {are} the end of the project ({})", bar_span(first_bar, last_bar), bars_long(length_bars))
}

fn in_its_variation(label: &str, reason: &str, named: &dyn Fn(&str) -> String) -> String {
    if label == PLAIN { reason.to_string() } else { format!("in variation {}, {reason}", named(label)) }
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
        f.write_str(&open_proposal_set_aside_in_words(self.set_aside))
    }
}

pub(crate) fn rebuilt(project: &Project, kept: &Proposal) -> Result<Vec<Variation>, BringBackError> {
    let parts = kept.all_parts();
    if let Some(gone) = parts.clone().find(|part| project.track_with(part.track).is_none()) {
        return Err(BringBackError::TrackGone { name: gone.track_name.clone() });
    }
    if let Some(refusal) = past_the_end(project, parts) {
        return Err(refusal);
    }
    let now = NotesNow::of(project);
    let rebuilt: Vec<Variation> = kept
        .variations
        .iter()
        .map(|variation| variation.with_parts(variation.parts.iter().map(|part| now.repaired(part)).filter(|r| !r.changes_nothing()).map(|r| r.part)))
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

    fn repaired(&self, part: &Part) -> Repaired {
        match part.takes {
            Takes::Bars => self.over_its_bars(part),
            Takes::Notes => self.by_its_pairs(part),
        }
    }

    fn over_its_bars(&self, part: &Part) -> Repaired {
        let mut taken_now: Vec<TimelineNote> = self.notes.iter().filter(|n| n.track == part.track && part.takes_every_note_at(n.start_tick)).copied().collect();
        let taken_in_its_bars: HashSet<NoteRef> = taken_now.iter().map(|n| n.id).collect();
        let paired_heard: Vec<TimelineNote> = part.paired.iter().filter_map(|(note, _)| self.first_heard(note, part)).collect();
        taken_now.extend(unique_by_id(paired_heard.into_iter().filter(|n| !taken_in_its_bars.contains(&n.id))));
        let removed: Vec<NoteRef> = taken_now.iter().map(|n| n.id).collect();
        Repaired { part: Part { removed, ..part.clone() }.retallied(&taken_now), taken_now }
    }

    fn by_its_pairs(&self, part: &Part) -> Repaired {
        let taken_now: Vec<TimelineNote> = part.paired.iter().filter_map(|(note, _)| self.first_heard(note, part)).collect();
        let proposed: Vec<Note> = part.added.clone();
        let starts = taken_now.iter().map(|n| n.start_tick).chain(proposed.iter().map(|n| n.start_tick));
        let (start_tick, end_tick) = whole_bars_holding(starts, self.ticks_per_bar).unwrap_or((part.start_tick, part.end_tick));
        let removed: Vec<NoteRef> = taken_now.iter().map(|n| n.id).collect();
        let part = Part { start_tick, end_tick, removed, added: proposed, ..part.clone() };
        Repaired { part: part.retallied(&taken_now), taken_now }
    }
}

fn unique_by_id(notes: impl Iterator<Item = TimelineNote>) -> Vec<TimelineNote> {
    notes.fold(Vec::new(), |mut unique: Vec<TimelineNote>, note| {
        if unique.iter().all(|kept| kept.id != note.id) {
            unique.push(note);
        }
        unique
    })
}

type Played = (u64, u8, u64, u8, String);

fn played(note: &Note) -> Played {
    (note.start_tick, note.pitch, note.duration_ticks, note.velocity, note.lyric.to_string())
}

fn as_played(notes: &[TimelineNote]) -> Vec<Played> {
    sorted(notes.iter().map(|n| played(&n.as_played())))
}

fn as_proposed(part: &Part) -> Vec<Played> {
    sorted(part.added.iter().map(played))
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

fn kept_in_words(kept_now: &KeptNow, ticks_per_bar: u64, now: SystemTime) -> String {
    let kept = kept_now.kept;
    let proposal = kept_now.card();
    let parts: Vec<&Part> = proposal.all_parts().collect();
    let labels: Vec<String> = proposal.variations.iter().filter(|v| v.label != PLAIN).map(|v| quoted_name(&v.label)).collect();
    let variations = if labels.is_empty() { String::new() } else { format!("{}, ", join_with_and(&labels)) };
    let tracks = join_with_and(&first_seen(parts.iter().map(|part| quoted_name(&part.track_name))));
    let bars = bar_spans_in_words(parts.iter().map(|part| bars_of(part, ticks_per_bar)).collect());
    let why = kept.why.in_words();
    let ago = ago_in_words(kept.set_aside_at, now);
    let whether = whether_in_words(kept_now.refusal());
    let shown = proposal.picked_in_words(&Locks::none());
    let from = proposal.by.app_in_words().map_or_else(String::new, |app| format!("from {app}, "));
    format!("{}: {from}{variations}{tracks}, {bars}; the card shows {shown}; {why} {ago}; {whether}", proposal.id)
}

fn whether_in_words(refusal: Option<&BringBackError>) -> String {
    match refusal {
        None => "can be brought back".to_string(),
        Some(refusal) => format!("can't be brought back: {}", refusal.reason_worded(&|name: &str| quoted_name(name))),
    }
}

pub(crate) fn first_seen<T: PartialEq>(items: impl Iterator<Item = T>) -> Vec<T> {
    items.fold(Vec::new(), |mut seen, item| {
        if !seen.contains(&item) {
            seen.push(item);
        }
        seen
    })
}

fn bar_spans_in_words(spans: Vec<(u32, u32)>) -> String {
    match touching_spans_joined(spans).as_slice() {
        [(first, last)] => bar_span(*first, *last),
        many => {
            let each: Vec<String> = many.iter().map(|&(first, last)| bar_numbers(first, last)).collect();
            format!("bars {}", join_with_and(&each))
        }
    }
}

fn touching_spans_joined(mut spans: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    spans.sort_unstable();
    spans.into_iter().fold(Vec::new(), |mut joined: Vec<(u32, u32)>, (first, last)| {
        match joined.last_mut() {
            Some(previous) if first <= previous.1 + 1 => previous.1 = previous.1.max(last),
            _ => joined.push((first, last)),
        }
        joined
    })
}

fn bar_numbers(first: u32, last: u32) -> String {
    if first == last { first.to_string() } else { format!("{first}–{last}") }
}

impl WhySetAside {
    pub fn in_words(self) -> &'static str {
        match self {
            WhySetAside::Rejected => "rejected",
            WhySetAside::HandEdit => "set aside by a hand edit",
            WhySetAside::Undo => "set aside by undo",
            WhySetAside::Redo => "set aside by redo",
            WhySetAside::Replaced => "replaced by a newer proposal",
            WhySetAside::TrackChange => "set aside by a track change",
            WhySetAside::ClipChange => "set aside by a clip change",
            WhySetAside::CutOff => "set aside when the project got too short for it",
            WhySetAside::Saved => "set aside when the project was closed",
            WhySetAside::LeftOut => "left out when the rest was accepted",
        }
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

    use super::{BringBackError, BroughtBack, ago_in_words, bar_spans_in_words};
    use crate::notation::join_with_and;
    use crate::set_aside::WhySetAside;

    #[test]
    fn each_reason_for_setting_aside_is_said_in_its_own_words() {
        let said = [
            (WhySetAside::Rejected, "rejected"),
            (WhySetAside::HandEdit, "set aside by a hand edit"),
            (WhySetAside::Undo, "set aside by undo"),
            (WhySetAside::Redo, "set aside by redo"),
            (WhySetAside::Replaced, "replaced by a newer proposal"),
            (WhySetAside::TrackChange, "set aside by a track change"),
            (WhySetAside::ClipChange, "set aside by a clip change"),
            (WhySetAside::CutOff, "set aside when the project got too short for it"),
            (WhySetAside::Saved, "set aside when the project was closed"),
            (WhySetAside::LeftOut, "left out when the rest was accepted"),
        ];

        for (why, words) in said {
            assert_eq!(why.in_words(), words, "{why:?}");
        }
    }

    #[test]
    fn a_proposal_brought_back_says_its_old_and_new_numbers_and_that_the_music_has_not_changed() {
        let brought = BroughtBack { from: 3, id: 7, set_aside: None };

        assert_eq!(
            brought.to_string(),
            "Brought back proposal 3 as proposal 7, which is now open. The user hears it and decides whether to accept it; \
             the music has not changed."
        );
    }

    #[test]
    fn a_proposal_brought_back_in_place_of_an_open_one_says_that_one_was_set_aside() {
        let brought = BroughtBack { from: 3, id: 7, set_aside: Some(6) };

        assert_eq!(
            brought.to_string(),
            "Brought back proposal 3 as proposal 7, which is now open. The user hears it and decides whether to accept it; \
             the music has not changed. The proposal that was open (number 6) was set aside; the user can bring it back."
        );
    }

    fn for_claude_and_on_the_card(refusal: BringBackError) -> (String, String) {
        (refusal.to_string(), refusal.shown())
    }

    fn the_same_for_both(words: &str) -> (String, String) {
        (words.to_string(), words.to_string())
    }

    #[test]
    fn a_number_not_kept_is_refused_with_the_numbers_kept_or_saying_none_are() {
        let none = BringBackError::NotKept { id: 4, kept: vec![] };
        let one = BringBackError::NotKept { id: 4, kept: vec![2] };
        let many = BringBackError::NotKept { id: 4, kept: vec![5, 3, 2] };

        assert_eq!(for_claude_and_on_the_card(none), the_same_for_both("Can't bring back: no proposals are set aside."));
        assert_eq!(
            for_claude_and_on_the_card(one),
            the_same_for_both("Can't bring back: no proposal numbered 4 is set aside. The ones set aside are 2.")
        );
        assert_eq!(
            for_claude_and_on_the_card(many),
            the_same_for_both("Can't bring back: no proposal numbered 4 is set aside. The ones set aside are 5, 3 and 2.")
        );
    }

    #[test]
    fn a_change_of_nothing_is_refused_in_the_same_words_for_claude_and_the_card() {
        assert_eq!(
            for_claude_and_on_the_card(BringBackError::WouldChangeNothing),
            the_same_for_both("Can't bring back: it would change nothing now")
        );
    }

    #[test]
    fn a_gone_track_is_quoted_for_claude_and_put_in_curly_quotes_on_the_card() {
        let gone = BringBackError::TrackGone { name: "Lead <b>".to_string() };

        assert_eq!(
            for_claude_and_on_the_card(gone),
            (
                "Can't bring back: the track \"Lead \\u003cb\\u003e\" is gone".to_string(),
                "Can't bring back: the track “Lead <b>” is gone".to_string()
            )
        );
    }

    fn past_the_end(first_bar: u32, last_bar: u32, length_bars: u32) -> String {
        BringBackError::PastTheEnd { first_bar, last_bar, length_bars }.to_string()
    }

    #[test]
    fn bars_past_the_end_say_whether_they_are_one_or_many_and_whether_they_start_past_it_or_reach_past_it() {
        assert_eq!(past_the_end(3, 3, 2), "Can't bring back: bar 3 is past the end of the project (2 bars)");
        assert_eq!(past_the_end(2, 2, 2), "Can't bring back: bar 2 reaches past the end of the project (2 bars)");
        assert_eq!(past_the_end(3, 4, 2), "Can't bring back: bars 3–4 are past the end of the project (2 bars)");
        assert_eq!(past_the_end(1, 2, 1), "Can't bring back: bars 1–2 reach past the end of the project (1 bar)");
    }

    #[test]
    fn a_plain_proposal_that_no_longer_applies_gives_the_reason_alone_and_a_variation_is_named() {
        let reason = "the note at 3.1.000 can no longer be placed (no note 1 in clip 2)".to_string();
        let plain = BringBackError::NoLongerApplies { label: String::new(), reason: reason.clone() };
        let labelled = BringBackError::NoLongerApplies { label: "Busy <b>".to_string(), reason };

        assert_eq!(
            for_claude_and_on_the_card(plain),
            the_same_for_both("Can't bring back: the note at 3.1.000 can no longer be placed (no note 1 in clip 2)")
        );
        assert_eq!(
            for_claude_and_on_the_card(labelled),
            (
                "Can't bring back: in variation \"Busy \\u003cb\\u003e\", the note at 3.1.000 can no longer be placed (no note 1 in clip 2)"
                    .to_string(),
                "Can't bring back: in variation “Busy <b>”, the note at 3.1.000 can no longer be placed (no note 1 in clip 2)".to_string()
            )
        );
    }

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

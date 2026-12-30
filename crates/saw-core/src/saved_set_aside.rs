use std::collections::HashSet;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::Lyric;
use crate::proposer::Proposer;
use crate::set_aside::{MAX_SET_ASIDE_NOTES, SetAside, WhySetAside};
use crate::storage::{PadAt, PastKindOfChange, note_fault, pitch_read_through};
use crate::{Changed, ClipId, KINDS_OF_CHANGE, KindCount, MAX_COUNTER, MAX_TICKS, MAX_TRACKS, MAX_VARIATIONS, Note, NoteId, NoteRef, Part, Picks, Proposal, Takes, TrackId, Variation};

#[derive(Serialize, Deserialize)]
pub(crate) struct KeptFile {
    id: u32,
    why: WhyFile,
    set_aside_at: u64,
    picked: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    picked_by_track: Vec<PickFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    left_out: Vec<u32>,
    variations: Vec<VariationFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    by: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum WhyFile {
    Rejected,
    HandEdit,
    Undo,
    Redo,
    Replaced,
    TrackChange,
    ClipChange,
    CutOff,
    Saved,
    LeftOut,
}

#[derive(Serialize, Deserialize)]
struct PickFile {
    track: u32,
    variation: usize,
}

#[derive(Serialize, Deserialize)]
struct VariationFile {
    label: String,
    parts: Vec<PartFile>,
}

#[derive(Serialize, Deserialize)]
struct PartFile {
    track: u32,
    start_tick: u64,
    end_tick: u64,
    takes: TakesFile,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    bars_taken: Vec<TicksFile>,
    removed: Vec<NoteRefFile>,
    added: Vec<NoteFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    paired: Vec<PairFile>,
    name: String,
    notes: usize,
    kinds: Vec<PastKindOfChange>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    summary: String,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum TakesFile {
    Bars,
    Notes,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
struct TicksFile {
    start_tick: u64,
    end_tick: u64,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
struct NoteRefFile {
    clip: u32,
    note: u32,
}

#[derive(Serialize, Deserialize, Clone)]
struct NoteFile {
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    lyric: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct PairFile {
    note: NoteRefFile,
    becomes: NoteFile,
}

impl NoteFile {
    fn on_its_pad(self, pad_at: PadAt) -> NoteFile {
        NoteFile { pitch: pitch_read_through(pad_at, self.pitch), ..self }
    }
}

pub(crate) fn items_held(kept: &SetAside) -> usize {
    kept.proposal.all_parts().map(|part| part.added.len() + part.removed.len() + part.paired.len()).sum()
}

pub(crate) fn kept_from_files(files: Vec<KeptFile>) -> Result<Vec<SetAside>, String> {
    let kept: Vec<SetAside> = files.into_iter().map(KeptFile::into_kept).collect::<Result<_, _>>()?;
    let mut ids = HashSet::new();
    match kept.iter().find(|kept| !ids.insert(kept.proposal.id)) {
        Some(again) => Err(format!("keeps proposal {} twice", again.proposal.id)),
        None => Ok(kept),
    }
}

impl KeptFile {
    pub(crate) fn of(kept: &SetAside) -> KeptFile {
        let proposal = &kept.proposal;
        KeptFile {
            id: proposal.id,
            why: kept.why.into(),
            set_aside_at: nanoseconds_since_1970(kept.set_aside_at),
            picked: proposal.picks.for_every_track(),
            picked_by_track: proposal.picks.by_track().iter().map(|&(track, variation)| PickFile { track: track.0, variation }).collect(),
            left_out: proposal.picks.left_out().iter().map(|track| track.0).collect(),
            variations: proposal.variations.iter().map(VariationFile::of).collect(),
            by: proposal.by.app_name().map(str::to_string),
        }
    }

    pub(crate) fn with_hits_read_through(self, pad_at: PadAt, kit_tracks: &HashSet<TrackId>) -> KeptFile {
        let variations = self.variations.into_iter().map(|variation| variation.with_hits_read_through(pad_at, kit_tracks)).collect();
        KeptFile { variations, ..self }
    }

    fn fault(&self) -> Option<String> {
        let variations = self.variations.len();
        let mut picks = std::iter::once(self.picked).chain(self.picked_by_track.iter().map(|pick| pick.variation));
        (self.id > MAX_COUNTER)
            .then(|| format!("keeps a proposal numbered {}, larger than SAW numbers them", self.id))
            .or_else(|| {
                (!(1..=MAX_VARIATIONS).contains(&variations))
                    .then(|| format!("keeps proposal {} with {variations} variations; a proposal has from 1 to {MAX_VARIATIONS}", self.id))
            })
            .or_else(|| self.picks_fault())
            .or_else(|| picks.find(|&pick| pick >= variations).map(|pick| format!("keeps proposal {} with variation {} picked, of {variations}", self.id, pick + 1)))
            .or_else(|| self.variations.iter().flat_map(|v| &v.parts).find_map(PartFile::fault).map(|fault| format!("keeps proposal {} with {fault}", self.id)))
    }

    fn picks_fault(&self) -> Option<String> {
        let tracks = self.picked_by_track.len().max(self.left_out.len());
        (tracks > MAX_TRACKS).then(|| format!("keeps proposal {} picked apart on {tracks} tracks, and a project holds at most {MAX_TRACKS}", self.id))
    }

    fn into_kept(self) -> Result<SetAside, String> {
        if let Some(fault) = self.fault() {
            return Err(fault);
        }
        let picks = Picks::from_list(self.picked, self.picked_by_track.iter().map(|pick| (TrackId(pick.track), pick.variation))).with_left_out(self.left_out.iter().copied().map(TrackId));
        let variations = self.variations.into_iter().map(VariationFile::into_variation).collect();
        let proposal = Proposal { id: self.id, variations, picks, by: Proposer::app_named(self.by) };
        let kept = SetAside::new(proposal, self.why.into(), SystemTime::UNIX_EPOCH + Duration::from_nanos(self.set_aside_at));
        if kept.too_big_to_save {
            return Err(format!("keeps proposal {} of more than {MAX_SET_ASIDE_NOTES} notes", self.id));
        }
        Ok(kept)
    }
}

fn nanoseconds_since_1970(at: SystemTime) -> u64 {
    at.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| u64::try_from(since.as_nanos()).unwrap_or(u64::MAX))
}

impl VariationFile {
    fn with_hits_read_through(self, pad_at: PadAt, kit_tracks: &HashSet<TrackId>) -> VariationFile {
        let on_a_kit = |part: &PartFile| kit_tracks.contains(&TrackId(part.track));
        let parts = self.parts.into_iter().map(|part| if on_a_kit(&part) { part.with_hits_read_through(pad_at) } else { part }).collect();
        VariationFile { parts, ..self }
    }

    fn of(variation: &Variation) -> VariationFile {
        VariationFile { label: variation.label.clone(), parts: variation.parts.iter().map(PartFile::of).collect() }
    }

    fn into_variation(self) -> Variation {
        Variation { label: self.label, parts: self.parts.into_iter().map(PartFile::into_part).collect() }
    }
}

fn span_fault(start_tick: u64, end_tick: u64) -> Option<String> {
    (start_tick > end_tick || end_tick > MAX_TICKS).then(|| format!("a part over ticks {start_tick} to {end_tick}"))
}

impl NoteFile {
    fn fault(&self) -> Option<String> {
        if self.start_tick > MAX_TICKS {
            return Some(format!("a note starting at tick {}", self.start_tick));
        }
        note_fault(self.pitch, self.velocity, self.duration_ticks)
            .map(|fault| format!("a note of {fault}"))
            .or_else(|| Lyric::new(&self.lyric).err().map(|refused| format!("a note whose lyric SAW refuses: {refused}")))
    }
}

impl PartFile {
    fn with_hits_read_through(self, pad_at: PadAt) -> PartFile {
        let added = self.added.into_iter().map(|hit| hit.on_its_pad(pad_at)).collect();
        let paired = self.paired.into_iter().map(|pair| PairFile { becomes: pair.becomes.on_its_pad(pad_at), ..pair }).collect();
        PartFile { added, paired, ..self }
    }

    fn fault(&self) -> Option<String> {
        let spans = std::iter::once((self.start_tick, self.end_tick)).chain(self.bars_taken.iter().map(|ticks| (ticks.start_tick, ticks.end_tick)));
        let notes = self.added.iter().chain(self.paired.iter().map(|pair| &pair.becomes));
        spans
            .into_iter()
            .find_map(|(start, end)| span_fault(start, end))
            .or_else(|| notes.into_iter().find_map(NoteFile::fault))
            .or_else(|| self.takes_fault())
    }

    fn takes_fault(&self) -> Option<String> {
        match self.takes {
            TakesFile::Notes if self.paired.is_empty() && self.added.is_empty() => Some("a part taking notes with none paired or added".to_string()),
            TakesFile::Bars if self.takes_bars_outside_its_own() => Some("a part taking bars outside its own".to_string()),
            TakesFile::Notes | TakesFile::Bars => None,
        }
    }

    fn takes_bars_outside_its_own(&self) -> bool {
        self.bars_taken.iter().any(|ticks| ticks.start_tick < self.start_tick || ticks.end_tick > self.end_tick)
    }

    fn of(part: &Part) -> PartFile {
        PartFile {
            track: part.track.0,
            start_tick: part.start_tick,
            end_tick: part.end_tick,
            takes: part.takes.into(),
            bars_taken: part.bars_taken.iter().map(|&(start_tick, end_tick)| TicksFile { start_tick, end_tick }).collect(),
            removed: part.removed.iter().copied().map(NoteRefFile::from).collect(),
            added: part.added.iter().copied().map(NoteFile::from).collect(),
            paired: part.paired.iter().map(|&(note, becomes)| PairFile { note: note.into(), becomes: becomes.into() }).collect(),
            name: part.track_name.clone(),
            notes: part.changed.notes,
            kinds: part.changed.kinds.iter().map(|count| PastKindOfChange { kind: count.kind.name.to_string(), notes: u32::try_from(count.notes).unwrap_or(u32::MAX) }).collect(),
            summary: part.summary.clone(),
        }
    }

    fn into_part(self) -> Part {
        Part {
            track: TrackId(self.track),
            start_tick: self.start_tick,
            end_tick: self.end_tick,
            takes: self.takes.into(),
            bars_taken: self.bars_taken.iter().map(|ticks| (ticks.start_tick, ticks.end_tick)).collect(),
            removed: self.removed.into_iter().map(NoteRef::from).collect(),
            added: self.added.into_iter().map(Note::from).collect(),
            paired: self.paired.into_iter().map(|pair| (pair.note.into(), pair.becomes.into())).collect(),
            track_name: self.name,
            changed: Changed { notes: self.notes, kinds: self.kinds.iter().filter_map(known_kind).collect() },
            summary: self.summary,
        }
    }
}

fn known_kind(saved: &PastKindOfChange) -> Option<KindCount> {
    let kind = KINDS_OF_CHANGE.iter().find(|kind| kind.name == saved.kind)?;
    Some(KindCount { kind, notes: saved.notes as usize })
}

impl From<NoteRef> for NoteRefFile {
    fn from(note: NoteRef) -> Self {
        NoteRefFile { clip: note.clip.0, note: note.note.0 }
    }
}

impl From<NoteRefFile> for NoteRef {
    fn from(note: NoteRefFile) -> Self {
        NoteRef { clip: ClipId(note.clip), note: NoteId(note.note) }
    }
}

impl From<Note> for NoteFile {
    fn from(note: Note) -> Self {
        NoteFile { pitch: note.pitch, start_tick: note.start_tick, duration_ticks: note.duration_ticks, velocity: note.velocity, lyric: note.lyric.to_string() }
    }
}

impl From<NoteFile> for Note {
    fn from(note: NoteFile) -> Self {
        let lyric = Lyric::new(&note.lyric).expect("checked when read");
        Note::new(note.pitch, note.start_tick, note.duration_ticks, note.velocity).sung(lyric)
    }
}

impl From<Takes> for TakesFile {
    fn from(takes: Takes) -> Self {
        match takes {
            Takes::Bars => TakesFile::Bars,
            Takes::Notes => TakesFile::Notes,
        }
    }
}

impl From<TakesFile> for Takes {
    fn from(takes: TakesFile) -> Self {
        match takes {
            TakesFile::Bars => Takes::Bars,
            TakesFile::Notes => Takes::Notes,
        }
    }
}

impl From<WhySetAside> for WhyFile {
    fn from(why: WhySetAside) -> Self {
        match why {
            WhySetAside::Rejected => WhyFile::Rejected,
            WhySetAside::HandEdit => WhyFile::HandEdit,
            WhySetAside::Undo => WhyFile::Undo,
            WhySetAside::Redo => WhyFile::Redo,
            WhySetAside::Replaced => WhyFile::Replaced,
            WhySetAside::TrackChange => WhyFile::TrackChange,
            WhySetAside::ClipChange => WhyFile::ClipChange,
            WhySetAside::CutOff => WhyFile::CutOff,
            WhySetAside::Saved => WhyFile::Saved,
            WhySetAside::LeftOut => WhyFile::LeftOut,
        }
    }
}

impl From<WhyFile> for WhySetAside {
    fn from(why: WhyFile) -> Self {
        match why {
            WhyFile::Rejected => WhySetAside::Rejected,
            WhyFile::HandEdit => WhySetAside::HandEdit,
            WhyFile::Undo => WhySetAside::Undo,
            WhyFile::Redo => WhySetAside::Redo,
            WhyFile::Replaced => WhySetAside::Replaced,
            WhyFile::TrackChange => WhySetAside::TrackChange,
            WhyFile::ClipChange => WhySetAside::ClipChange,
            WhyFile::CutOff => WhySetAside::CutOff,
            WhyFile::Saved => WhySetAside::Saved,
            WhyFile::LeftOut => WhySetAside::LeftOut,
        }
    }
}

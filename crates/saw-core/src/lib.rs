use std::collections::{HashMap, HashSet};
use std::ops::Range;

pub const PPQ: u64 = 960;

pub const DEFAULT_BARS: u64 = 4;

pub const MAX_BARS: u32 = 999;

pub const MAX_TRACKS: usize = 1000;

pub const MAX_CLIP_NAME_CHARS: usize = 64;

pub const MAX_TRACK_NAME_CHARS: usize = 64;

pub(crate) const MAX_TICKS: u64 = 1 << 40;

pub(crate) const MAX_COUNTER: u32 = 1 << 31;

pub const MAX_HEARD_NOTES: u64 = 1_000_000;

pub const MAX_AUDIO_TIMES_THROUGH: u64 = 1_000_000;

pub const DEFAULT_TEMPO: f64 = 120.0;
pub const MIN_TEMPO: f64 = 20.0;
pub const MAX_TEMPO: f64 = 300.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadTimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl std::fmt::Display for BadTimeSignature {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}/{} is not a time signature SAW can use: 1 to {MAX_BEATS_IN_A_BAR} beats of a half, quarter, eighth or sixteenth note",
            self.numerator, self.denominator
        )
    }
}

impl std::error::Error for BadTimeSignature {}

const MAX_BEATS_IN_A_BAR: u8 = 32;
const BEAT_NOTE_VALUES: [u8; 4] = [2, 4, 8, 16];

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Self {
        Self {
            numerator,
            denominator,
        }
    }

    pub fn try_new(numerator: u8, denominator: u8) -> Result<Self, BadTimeSignature> {
        if !Self::can_count_in(numerator, denominator) {
            return Err(BadTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self::new(numerator, denominator))
    }

    fn can_count_in(numerator: u8, denominator: u8) -> bool {
        (1..=MAX_BEATS_IN_A_BAR).contains(&numerator) && BEAT_NOTE_VALUES.contains(&denominator)
    }

    pub fn ticks_per_beat(&self) -> u64 {
        PPQ * 4 / self.denominator as u64
    }

    pub(crate) fn holds_a_beat(&self, (start_tick, end_tick): (u64, u64)) -> bool {
        end_tick.saturating_sub(start_tick) >= self.ticks_per_beat()
    }

    pub fn ticks_per_bar(&self) -> u64 {
        self.ticks_per_beat() * self.numerator as u64
    }

    pub fn beats_per_bar(&self) -> u32 {
        self.numerator as u32
    }

    pub fn bars_holding(&self, ticks: u64) -> u64 {
        ticks.div_ceil(self.ticks_per_bar())
    }

    pub fn tick_at(&self, position: Position) -> Result<u64, PositionRefused> {
        Ok(position.bars_before()? * self.ticks_per_bar() + position.beats_before()? * self.ticks_per_beat() + position.tick)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub bar: u32,
    pub beat: u32,
    pub tick: u64,
}

impl Position {
    pub fn new(bar: u32, beat: u32, tick: u64) -> Self {
        Self { bar, beat, tick }
    }

    fn bars_before(self) -> Result<u64, PositionRefused> {
        (self.bar as u64).checked_sub(1).ok_or(PositionRefused::BarZero)
    }

    fn beats_before(self) -> Result<u64, PositionRefused> {
        (self.beat as u64).checked_sub(1).ok_or(PositionRefused::BeatZero)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionRefused {
    BarZero,
    BeatZero,
}

impl std::fmt::Display for PositionRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PositionRefused::BarZero => f.write_str("bars count from 1, so there is no bar 0"),
            PositionRefused::BeatZero => f.write_str("beats count from 1, so there is no beat 0"),
        }
    }
}

impl std::error::Error for PositionRefused {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Note {
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub lyric: Lyric,
}

impl Note {
    pub fn new(pitch: u8, start_tick: u64, duration_ticks: u64, velocity: u8) -> Self {
        Self {
            pitch,
            start_tick,
            duration_ticks,
            velocity,
            lyric: Lyric::NONE,
        }
    }

    pub fn sung(self, lyric: Lyric) -> Self {
        Self { lyric, ..self }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NoteId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NoteRef {
    pub clip: ClipId,
    pub note: NoteId,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClipContent {
    Midi { notes: Vec<(NoteId, Note)> },
    Audio(AudioSource),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioSource {
    pub file: String,
    pub start_frame: u64,
    pub frames: u64,
    pub rate: u32,
    pub trimmed_frames: u64,
    pub fades: Fades,
    pub crossfade_frames: u64,
    pub rings_out_from: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Fades {
    pub in_frames: u64,
    pub out_frames: u64,
}

impl Fades {
    pub const NONE: Fades = Fades { in_frames: 0, out_frames: 0 };

    pub fn fit_in(self, frames: u64) -> bool {
        self.in_frames.checked_add(self.out_frames).is_some_and(|both| both <= frames)
    }

    pub fn fitted_to(self, frames: u64) -> Fades {
        let in_frames = self.in_frames.min(frames);
        Fades { in_frames, out_frames: self.out_frames.min(frames - in_frames) }
    }

    fn of_the_part_before_a_cut(self) -> Fades {
        Fades { out_frames: 0, ..self }
    }

    fn of_the_part_after_a_cut(self) -> Fades {
        Fades { in_frames: 0, ..self }
    }
}

impl AudioSource {
    pub fn new(file: impl Into<String>, start_frame: u64, frames: u64, rate: u32) -> Self {
        AudioSource { file: file.into(), start_frame, frames, rate, trimmed_frames: 0, fades: Fades::NONE, crossfade_frames: 0, rings_out_from: None }
    }

    pub fn faded(self, fades: Fades) -> Self {
        AudioSource { fades, ..self }
    }

    pub fn crossfaded(self, crossfade_frames: u64) -> Self {
        AudioSource { crossfade_frames, ..self }
    }

    pub fn ringing_out_from(self, rings_out_from: Option<u64>) -> Self {
        AudioSource { rings_out_from, ..self }
    }

    pub fn frames_after(&self, frames_into_the_clip: u64) -> u64 {
        self.frames_heard().saturating_sub(frames_into_the_clip)
    }

    pub fn trimmed(self, trimmed_frames: u64) -> Self {
        AudioSource { trimmed_frames, ..self }
    }

    pub fn fade_room(&self, clip_frames: u64) -> u64 {
        clip_frames.min(self.frames_heard())
    }

    pub fn first_frame_heard(&self) -> u64 {
        self.start_frame.saturating_add(self.trimmed_frames)
    }

    pub fn frames_heard(&self) -> u64 {
        self.frames.saturating_sub(self.trimmed_frames)
    }

    fn trimmed_by(&self, frames: u64) -> AudioSource {
        AudioSource { trimmed_frames: self.trimmed_frames.saturating_add(frames), ..self.clone() }
    }

    fn given_back(&self, frames: u64) -> Option<AudioSource> {
        Some(AudioSource { trimmed_frames: self.trimmed_frames.checked_sub(frames)?, ..self.clone() })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    name: String,
    pub length_ticks: u64,
    pub content: ClipContent,
    next_note_id: u32,
}

pub(crate) fn clip_name(text: &str) -> String {
    text.chars().take(MAX_CLIP_NAME_CHARS).collect()
}

pub(crate) fn track_name(text: &str) -> String {
    track_name_ending_with(text, "")
}

fn track_name_ending_with(start: &str, ending: &str) -> String {
    let room = MAX_TRACK_NAME_CHARS.saturating_sub(ending.chars().count());
    if start.chars().count() <= room {
        return format!("{start}{ending}");
    }
    let cut: String = start.chars().take(room).collect();
    format!("{}{ending}", cut.trim_end())
}

pub(crate) fn first_free_track_name(start: &str, ending: &str, taken: impl Fn(&str) -> bool) -> String {
    std::iter::once(ending.to_string())
        .chain((2u32..).map(|n| format!("{ending} {n}")))
        .map(|ending| track_name_ending_with(start, &ending))
        .find(|name| !taken(name))
        .expect("there are more numbers than tracks")
}

const NUMBERED_TRACK_WORD: &str = "Track";

fn numbered_track_name(place: usize, taken: impl Fn(&str) -> bool) -> String {
    (place..).map(|n| track_name_ending_with(NUMBERED_TRACK_WORD, &format!(" {n}"))).find(|name| !taken(name)).expect("there are more numbers than tracks")
}

pub(crate) fn first_track_name() -> String {
    numbered_track_name(1, |_| false)
}

impl Clip {
    pub fn midi(length_ticks: u64, notes: Vec<Note>) -> Self {
        let notes: Vec<(NoteId, Note)> = notes
            .into_iter()
            .enumerate()
            .map(|(i, n)| (NoteId(i as u32 + 1), n))
            .collect();
        Self {
            name: String::new(),
            length_ticks,
            next_note_id: notes.len() as u32 + 1,
            content: ClipContent::Midi { notes },
        }
    }

    pub fn audio(length_ticks: u64, source: AudioSource) -> Self {
        Self {
            name: String::new(),
            length_ticks,
            next_note_id: 1,
            content: ClipContent::Audio(source),
        }
    }

    pub fn audio_source(&self) -> Option<&AudioSource> {
        match &self.content {
            ClipContent::Midi { .. } => None,
            ClipContent::Audio(source) => Some(source),
        }
    }

    pub fn is_audio(&self) -> bool {
        self.audio_source().is_some()
    }

    pub fn named(self, name: &str) -> Self {
        Self { name: clip_name(name), ..self }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    fn replace_name(&mut self, name: String) -> String {
        std::mem::replace(&mut self.name, name)
    }

    pub fn notes(&self) -> &[(NoteId, Note)] {
        match &self.content {
            ClipContent::Midi { notes } => notes,
            ClipContent::Audio(_) => &[],
        }
    }

    fn notes_mut(&mut self) -> Option<&mut Vec<(NoteId, Note)>> {
        match &mut self.content {
            ClipContent::Midi { notes } => Some(notes),
            ClipContent::Audio(_) => None,
        }
    }

    pub(crate) fn split_at(&self, played: Range<u64>, clip_tick: u64) -> SplitParts {
        match &self.content {
            ClipContent::Midi { .. } => self.split_notes_at(played, clip_tick),
            ClipContent::Audio(_) => self.split_audio_at(played, clip_tick),
        }
    }

    fn split_notes_at(&self, played: Range<u64>, clip_tick: u64) -> SplitParts {
        let (kept, moved): (Vec<_>, Vec<_>) = self.notes().iter().copied().partition(|(_, note)| note.start_tick < clip_tick);
        let before = Clip {
            length_ticks: clip_tick - played.start,
            content: ClipContent::Midi { notes: kept },
            ..self.clone()
        };
        let moved_back = moved.into_iter().map(|(_, note)| Note { start_tick: note.start_tick - clip_tick, ..note }).collect();
        let after = Clip::midi(played.end - clip_tick, moved_back).named(&self.name);
        SplitParts { before, after, after_plays_from: 0 }
    }

    fn split_audio_at(&self, played: Range<u64>, clip_tick: u64) -> SplitParts {
        SplitParts {
            before: Clip { length_ticks: clip_tick - played.start, ..self.with_fades_changed(Fades::of_the_part_before_a_cut).without_its_crossfade() },
            after: Clip { length_ticks: played.end - clip_tick, ..self.with_fades_changed(Fades::of_the_part_after_a_cut) },
            after_plays_from: clip_tick,
        }
    }

    fn with_fades_changed(&self, change: impl FnOnce(Fades) -> Fades) -> Clip {
        match &self.content {
            ClipContent::Midi { .. } => self.clone(),
            ClipContent::Audio(source) => Clip { content: ClipContent::Audio(source.clone().faded(change(source.fades))), ..self.clone() },
        }
    }

    pub(crate) fn without_its_crossfade(self) -> Clip {
        self.with_crossfade(0)
    }

    pub(crate) fn with_crossfade(mut self, frames: u64) -> Clip {
        self.set_crossfade(frames);
        self
    }

    pub(crate) fn set_crossfade(&mut self, frames: u64) {
        if let ClipContent::Audio(source) = &mut self.content {
            source.crossfade_frames = frames;
        }
    }

    pub(crate) fn with_fades_fitted(mut self, frames_at: impl Fn(u64, u32) -> u64) -> Clip {
        if let ClipContent::Audio(source) = &mut self.content {
            source.fades = source.fades.fitted_to(source.fade_room(frames_at(self.length_ticks, source.rate)));
        }
        self
    }

    fn replace_fades(&mut self, fades: Fades) -> Option<Fades> {
        match &mut self.content {
            ClipContent::Midi { .. } => None,
            ClipContent::Audio(source) => Some(std::mem::replace(&mut source.fades, fades)),
        }
    }

    pub(crate) fn started_earlier_by(&self, ticks: u64, frames_at: impl Fn(u64, u32) -> u64) -> Option<Clip> {
        if let ClipContent::Audio(source) = &self.content {
            let given_back = source.given_back(frames_at(ticks, source.rate))?;
            return Some(Clip { content: ClipContent::Audio(given_back), ..self.clone() });
        }
        let mut later = self.clone();
        for (_, note) in later.notes_mut().into_iter().flatten() {
            note.start_tick += ticks;
        }
        Some(later)
    }

    pub(crate) fn with_its_audio_trimmed_from(&self, placement: ClipPlacement, frames_at: impl Fn(u64, u32) -> u64) -> Option<(ClipPlacement, Clip)> {
        let ClipContent::Audio(source) = &self.content else { return None };
        (placement.offset_ticks > 0).then(|| {
            let trimmed = source.trimmed_by(frames_at(placement.offset_ticks, source.rate));
            (ClipPlacement { offset_ticks: 0, ..placement }, Clip { content: ClipContent::Audio(trimmed), ..self.clone() })
        })
    }

    pub(crate) fn notes_starting_within(&self, clip_ticks: Range<u64>) -> usize {
        self.notes().iter().filter(|(_, note)| clip_ticks.contains(&note.start_tick)).count()
    }

    pub(crate) fn has_a_note_id_left(&self) -> bool {
        self.next_note_id < MAX_COUNTER
    }

    fn insert_note(&mut self, note: Note) -> Option<NoteId> {
        let id = NoteId(self.next_note_id);
        self.notes_mut()?.push((id, note));
        self.next_note_id += 1;
        Some(id)
    }

    fn place_of_note(&self, id: NoteId) -> Option<usize> {
        self.notes().binary_search_by_key(&id, |(other, _)| *other).ok()
    }

    pub(crate) fn note(&self, id: NoteId) -> Option<&Note> {
        self.place_of_note(id).map(|place| &self.notes()[place].1)
    }

    fn note_mut(&mut self, id: NoteId) -> Option<&mut Note> {
        let place = self.place_of_note(id)?;
        Some(&mut self.notes_mut()?[place].1)
    }

    fn remove_notes(&mut self, ids: &HashSet<NoteId>) {
        if let Some(notes) = self.notes_mut() {
            notes.retain(|(id, _)| !ids.contains(id));
        }
    }

    fn restore_notes(&mut self, mut restored: Vec<(NoteId, Note)>) {
        restored.sort_unstable_by_key(|(id, _)| *id);
        let last_restored = restored.last().map(|(last, _)| last.0 + 1);
        let Some(notes) = self.notes_mut() else {
            return;
        };
        let kept = std::mem::take(notes);
        *notes = merged_in_id_order(kept, restored);
        if let Some(after_the_last) = last_restored {
            self.next_note_id = self.next_note_id.max(after_the_last);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SplitParts {
    pub(crate) before: Clip,
    pub(crate) after: Clip,
    pub(crate) after_plays_from: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClipId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TrackId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClipPlacement {
    pub clip: ClipId,
    pub start_tick: u64,
    pub offset_ticks: u64,
    pub loop_ticks: u64,
}

impl ClipPlacement {
    pub const fn at(clip: ClipId, start_tick: u64) -> Self {
        ClipPlacement { clip, start_tick, offset_ticks: 0, loop_ticks: 0 }
    }

    pub const fn looping_over(self, loop_ticks: u64) -> Self {
        ClipPlacement { loop_ticks, ..self }
    }

    pub(crate) fn to_timeline(self, clip_tick: u64) -> u64 {
        self.start_tick.saturating_add(clip_tick).saturating_sub(self.offset_ticks)
    }

    pub(crate) fn part_after(self, clip: ClipId, clip_tick: u64, plays_from: u64) -> Self {
        ClipPlacement { offset_ticks: plays_from, ..ClipPlacement::at(clip, self.to_timeline(clip_tick)) }
    }

    pub(crate) fn clip_ticks(self, length_ticks: u64) -> Range<u64> {
        self.offset_ticks..self.offset_ticks + length_ticks
    }

    pub(crate) fn clip_ticks_over(self, timeline: Range<u64>) -> Range<u64> {
        let to_clip = |tick: u64| (self.offset_ticks + tick).saturating_sub(self.start_tick);
        to_clip(timeline.start)..to_clip(timeline.end)
    }

    pub(crate) fn trimmed_to(self, clip_tick: u64) -> Self {
        let start_tick = self.to_timeline(clip_tick);
        let loop_ticks = (self.start_tick + self.loop_ticks).saturating_sub(start_tick);
        ClipPlacement { start_tick, offset_ticks: clip_tick, loop_ticks: if self.loop_ticks == 0 { 0 } else { loop_ticks }, ..self }
    }

    pub(crate) fn ticks_played(self, length_ticks: u64) -> Range<u64> {
        let clip_ticks = self.clip_ticks(length_ticks);
        self.to_timeline(clip_ticks.start)..self.to_timeline(clip_ticks.end)
    }

    pub(crate) fn ticks_covered(self, length_ticks: u64) -> Range<u64> {
        let played = self.ticks_played(length_ticks);
        played.start..played.end.max(self.start_tick.saturating_add(self.loop_ticks))
    }

    pub(crate) fn repeats(self, length_ticks: u64) -> Range<u64> {
        self.ticks_played(length_ticks).end..self.ticks_covered(length_ticks).end
    }

    pub(crate) fn repeats_heard(self, length_ticks: u64, project_end: u64) -> Range<u64> {
        let repeats = self.repeats(length_ticks);
        repeats.start..repeats.end.min(project_end).max(repeats.start)
    }

    fn shifts_of_each_time_through(self, length_ticks: u64, heard_until: u64) -> impl Iterator<Item = u64> + use<> {
        let room = heard_until.min(self.ticks_covered(length_ticks).end).saturating_sub(self.start_tick);
        let next_time = move |shift: &u64| Some(shift + length_ticks).filter(|next| length_ticks > 0 && *next < room);
        std::iter::successors(Some(0), next_time)
    }

    fn times_through(self, length_ticks: u64, heard_until: u64) -> u64 {
        let room = heard_until.min(self.ticks_covered(length_ticks).end).saturating_sub(self.start_tick);
        if length_ticks == 0 { 1 } else { room.div_ceil(length_ticks).max(1) }
    }

    fn first_time_and_repeats_heard(self, length_ticks: u64, project_end: u64) -> u64 {
        let repeats = self.repeats_heard(length_ticks, project_end);
        1 + (repeats.end - repeats.start).div_ceil(length_ticks.max(1))
    }

    fn heard_within(self, clip_length: u64, project_end: u64) -> Range<u64> {
        let cut_at_the_end = self.ticks_played(clip_length).end.min(project_end);
        self.start_tick..cut_at_the_end.max(self.start_tick)
    }

    pub(crate) fn to_clip(self, tick: u64, reach_ticks: u64) -> Option<u64> {
        let into_the_placement = tick.checked_sub(self.start_tick)?;
        (into_the_placement < reach_ticks).then_some(into_the_placement + self.offset_ticks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeardNote {
    pub note: TimelineNote,
    pub repeat: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipOnTimeline<'a> {
    pub placement: ClipPlacement,
    pub clip: &'a Clip,
    pub heard: Range<u64>,
    pub repeats_heard: Range<u64>,
    pub rings_out_until: u64,
}

impl ClipOnTimeline<'_> {
    pub fn ticks_covered(&self) -> Range<u64> {
        self.placement.ticks_covered(self.clip.length_ticks)
    }
}

pub const SYNTH_TRACK_NAME: &str = "Synth";

#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub placements: Vec<ClipPlacement>,
    pub strip: Strip,
    pub output: Output,
    pub shown_on_others: bool,
    pub shows_others: bool,
    pub folded: bool,
    pub colour: TrackColour,
    pub glide_time: GlideTime,
    pub instrument: Option<PluginRef>,
    pub automation: TrackAutomation,
    pub settings_tweaked: Option<SoundSettings>,
    pub pans_as_an_instrument: bool,
    pub locked: bool,
}

impl Track {
    pub(crate) fn new(id: TrackId, name: &str, kind: TrackKind, colour: TrackColour) -> Track {
        Track {
            id,
            name: name.to_string(),
            kind,
            placements: Vec::new(),
            strip: Strip::AT_REST,
            output: Output::Master,
            shown_on_others: true,
            shows_others: true,
            folded: false,
            colour,
            glide_time: GlideTime::AT_REST,
            instrument: None,
            automation: TrackAutomation::default(),
            settings_tweaked: None,
            pans_as_an_instrument: false,
            locked: false,
        }
    }

    pub fn sound(&self) -> Option<Sound> {
        self.kind.sound()
    }

    pub fn sound_settings(&self) -> Option<SoundSettings> {
        let defaults = self.sound()?.default_settings()?;
        Some(self.settings_tweaked.unwrap_or(defaults))
    }

    pub fn takes_notes(&self) -> bool {
        self.sound().is_some()
    }

    pub(crate) fn sound_of_notes(&self) -> Result<Sound, NoNotesOnAudio> {
        self.sound().ok_or_else(|| NoNotesOnAudio { track: self.name.clone() })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineNote {
    pub id: NoteRef,
    pub track: TrackId,
    pub sound: Sound,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub lyric: Lyric,
}

pub(crate) type TrackNamesInUse = Vec<String>;

impl TimelineNote {
    fn placed(track: &Track, sound: Sound, placement: &ClipPlacement, id: NoteId, note: &Note) -> Self {
        TimelineNote {
            id: NoteRef {
                clip: placement.clip,
                note: id,
            },
            track: track.id,
            sound,
            pitch: note.pitch,
            start_tick: placement.to_timeline(note.start_tick),
            duration_ticks: note.duration_ticks,
            velocity: note.velocity,
            lyric: note.lyric,
        }
    }

    pub(crate) fn as_played(&self) -> Note {
        Note::new(self.pitch, self.start_tick, self.duration_ticks, self.velocity).sung(self.lyric)
    }

    pub(crate) fn played_as(self, note: Note) -> Self {
        TimelineNote {
            pitch: note.pitch,
            start_tick: note.start_tick,
            duration_ticks: note.duration_ticks,
            velocity: note.velocity,
            lyric: note.lyric,
            ..self
        }
    }

    pub(crate) fn timeline_order(&self) -> (u64, u8) {
        (self.start_tick, self.pitch)
    }

    fn later_by(self, ticks: u64) -> Self {
        TimelineNote { start_tick: self.start_tick + ticks, ..self }
    }
}

fn is_heard(note: &Note, clip: &Clip, placement: &ClipPlacement, project_end: u64) -> bool {
    placement.clip_ticks(clip.length_ticks).contains(&note.start_tick) && placement.to_timeline(note.start_tick) < project_end
}

fn played_once<'a>(track: &'a Track, placement: &'a ClipPlacement, clip: &'a Clip, project_end: u64) -> impl Iterator<Item = TimelineNote> + 'a {
    track.sound().into_iter().flat_map(move |sound| {
        clip.notes()
            .iter()
            .filter(move |(_, n)| is_heard(n, clip, placement, project_end))
            .map(move |(id, n)| TimelineNote::placed(track, sound, placement, *id, n))
    })
}

fn played_with_repeats<'a>(track: &'a Track, placement: &'a ClipPlacement, clip: &'a Clip, project_end: u64) -> impl Iterator<Item = HeardNote> + 'a {
    let heard_until = placement.ticks_covered(clip.length_ticks).end.min(project_end);
    let once: Vec<TimelineNote> = played_once(track, placement, clip, project_end).collect();
    placement.shifts_of_each_time_through(clip.length_ticks, heard_until).flat_map(move |shift| {
        once
            .clone()
            .into_iter()
            .map(move |note| note.later_by(shift))
            .filter(move |note| note.start_tick < heard_until)
            .map(move |note| HeardNote { note, repeat: shift > 0 })
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    tempo_bpm: f64,
    time_signature: TimeSignature,
    clips: Vec<(ClipId, Clip)>,
    clip_places: HashMap<ClipId, usize>,
    tracks: Vec<Track>,
    buses: Vec<Bus>,
    length_bars: u32,
    loop_range: (u64, u64),
    cycling: Cycling,
    key: Option<Key>,
    others_shown: bool,
    clips_shown: bool,
    sound_menus: bool,
    grid: Grid,
    toolbar_hidden: Vec<ToolbarItem>,
    track_heads: TrackHeads,
    pane_widths: PaneWidths,
    song_map_height: u16,
    record_input: RecordInput,
    key_snap: bool,
    metronome: Metronome,
    count_in: CountInSwitch,
    record_snap: bool,
    lens: Option<ProjectLens>,
    tone: Option<Tone>,
    song_stresses: word_stresses::WordStresses,
    stress_overrides: stress_overrides::StressOverrides,
    syllable_splits: syllable_splits::SyllableSplits,
    word_ways: word_ways::WordWays,
    place_stresses: place_stresses::PlaceStresses,
    master_volume: u8,
    master_volume_curve: Curve,
    master: Strip,
    sections: Sections,
    next_id: u32,
}

impl Project {
    pub fn new(tempo_bpm: f64, time_signature: TimeSignature) -> Self {
        let project = Self {
            tempo_bpm,
            time_signature,
            clips: Vec::new(),
            clip_places: HashMap::new(),
            tracks: Vec::new(),
            buses: Vec::new(),
            length_bars: DEFAULT_BARS as u32,
            loop_range: (0, 0),
            cycling: Cycling::On,
            key: None,
            others_shown: true,
            clips_shown: false,
            sound_menus: false,
            grid: Grid::Sixteenth,
            toolbar_hidden: Vec::new(),
            track_heads: TrackHeads::ALL_SHOWN,
            pane_widths: PaneWidths::DEFAULT,
            song_map_height: SONG_MAP_HEIGHT_AS_BUILT,
            record_input: RecordInput::Keys,
            key_snap: false,
            metronome: Metronome::Off,
            count_in: CountInSwitch::On,
            record_snap: false,
            lens: None,
            tone: None,
            song_stresses: word_stresses::WordStresses::default(),
            stress_overrides: stress_overrides::StressOverrides::default(),
            syllable_splits: syllable_splits::SyllableSplits::default(),
            word_ways: word_ways::WordWays::default(),
            place_stresses: place_stresses::PlaceStresses::default(),
            master_volume: MASTER_AT_REST,
            master_volume_curve: Curve::EMPTY,
            master: Strip::AT_REST,
            sections: Sections::default(),
            next_id: 1,
        };
        Self { loop_range: project.whole_project_cycle(), ..project }
    }

    fn whole_project_cycle(&self) -> (u64, u64) {
        (0, self.length_ticks())
    }

    pub fn tempo_bpm(&self) -> f64 {
        self.tempo_bpm
    }

    pub fn time_signature(&self) -> TimeSignature {
        self.time_signature
    }

    pub fn key(&self) -> Option<Key> {
        self.key
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub fn length_bars(&self) -> u32 {
        self.length_bars
    }

    pub fn length_ticks(&self) -> u64 {
        self.length_bars as u64 * self.time_signature.ticks_per_bar()
    }

    pub fn loop_range(&self) -> (u64, u64) {
        self.loop_range
    }

    pub fn cycling(&self) -> Cycling {
        self.cycling
    }

    pub fn set_loop(&mut self, start_tick: u64, end_tick: u64) {
        let end_tick = end_tick.min(self.length_ticks());
        if self.time_signature.holds_a_beat((start_tick, end_tick)) {
            self.loop_range = (start_tick, end_tick);
        }
    }

    pub(crate) fn ids_left(&self) -> u32 {
        MAX_COUNTER.saturating_sub(self.next_id)
    }

    fn fresh_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add_clip(&mut self, clip: Clip) -> ClipId {
        let id = ClipId(self.fresh_id());
        self.clip_places.insert(id, self.clips.len());
        self.clips.push((id, clip));
        id
    }

    pub fn add_track(&mut self, name: &str) -> TrackId {
        self.add_track_playing(name, Sound::Synth)
    }

    pub fn add_track_playing(&mut self, name: &str, sound: Sound) -> TrackId {
        self.add_track_of_kind(name, TrackKind::Instrument(sound))
    }

    pub fn add_track_of_kind(&mut self, name: &str, kind: TrackKind) -> TrackId {
        let id = TrackId(self.fresh_id());
        self.tracks.push(Track::new(id, name, kind, self.next_track_colour()));
        id
    }

    fn next_track_colour(&self) -> TrackColour {
        self.tracks.last().map_or(TrackColour::FIRST, |last| last.colour.after())
    }

    pub(crate) fn track_with(&self, id: TrackId) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    pub(crate) fn with_bars_rewritten(&self, earlier: Part, later: Part) -> Part {
        let bars_taken = session::stretches_joined(&earlier.bars_taken, &later.bars_taken);
        let rewritten = later.start_tick..later.end_tick;
        let rewritten_notes = self.notes_starting_within(&rewritten);
        let mut removed: Vec<NoteRef> = earlier.removed.into_iter().filter(|r| !rewritten_notes.contains(r)).collect();
        removed.extend(later.removed);
        let mut added: Vec<Note> = earlier.added.into_iter().filter(|n| !rewritten.contains(&n.start_tick)).collect();
        added.extend(later.added);
        added.sort_by_key(|n| (n.start_tick, n.pitch));
        let still_paired = |(old, new): &(NoteRef, Note)| !rewritten_notes.contains(old) && !rewritten.contains(&new.start_tick);
        let paired: Vec<(NoteRef, Note)> = earlier.paired.iter().filter(|pair| still_paired(pair)).chain(&later.paired).copied().collect();
        let taken = self.first_heard(&removed);
        let summary = session::summary_after(earlier.summary.clone(), later.summary);
        Part {
            summary,
            start_tick: earlier.start_tick.min(later.start_tick),
            end_tick: earlier.end_tick.max(later.end_tick),
            takes: Takes::Bars,
            bars_taken,
            removed,
            added,
            paired,
            ..earlier
        }
        .retallied(&taken)
    }

    fn first_heard(&self, notes: &[NoteRef]) -> Vec<TimelineNote> {
        let mut heard: HashMap<NoteRef, TimelineNote> = HashMap::new();
        self.timeline_notes().into_iter().for_each(|note| {
            heard.entry(note.id).or_insert(note);
        });
        notes.iter().filter_map(|note| heard.get(note).copied()).collect()
    }

    fn notes_starting_within(&self, ticks: &std::ops::Range<u64>) -> std::collections::HashSet<NoteRef> {
        self.timeline_notes().into_iter().filter(|n| ticks.contains(&n.start_tick)).map(|n| n.id).collect()
    }

    pub(crate) fn track_called(&self, name: &str) -> Result<&Track, TrackNamesInUse> {
        self.tracks.iter().find(|t| t.name == name).ok_or_else(|| self.track_names())
    }

    fn track_names(&self) -> TrackNamesInUse {
        self.tracks.iter().map(|t| t.name.clone()).collect()
    }

    pub fn next_track_name(&self, kind: &str) -> String {
        self.next_free_track_name(kind, "")
    }

    pub fn name_for_added_track(&self) -> String {
        numbered_track_name(self.tracks.len() + 1, |name| self.tracks.iter().any(|t| t.name == name))
    }

    pub fn next_copy_name(&self, of: &str) -> String {
        self.next_free_track_name(original_of_copy(of), COPY_SUFFIX)
    }

    fn next_free_track_name(&self, start: &str, ending: &str) -> String {
        first_free_track_name(start, ending, |name| self.tracks.iter().any(|t| t.name == name))
    }

    pub fn clip(&self, id: ClipId) -> Option<&Clip> {
        self.clip_places.get(&id).map(|place| &self.clips[*place].1)
    }

    fn clip_mut(&mut self, id: ClipId) -> Option<&mut Clip> {
        self.clip_places.get(&id).map(|place| &mut self.clips[*place].1)
    }

    pub(crate) fn place_of_clip(&self, id: ClipId) -> Option<usize> {
        self.clip_places.get(&id).copied()
    }

    fn put_clip_at(&mut self, index: usize, id: ClipId, clip: Clip) {
        self.clips.insert(index, (id, clip));
        self.clip_places = places_of(&self.clips);
    }

    fn take_clips_at(&mut self, places: &[usize]) -> Vec<ClipAt> {
        let wanted: HashSet<usize> = places.iter().copied().collect();
        let (taken, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.clips).into_iter().enumerate().partition(|(place, _)| wanted.contains(place));
        self.clips = kept.into_iter().map(|(_, clip)| clip).collect();
        self.clip_places = places_of(&self.clips);
        taken.into_iter().map(|(place, (id, clip))| (place, id, clip)).collect()
    }

    fn put_clips_back(&mut self, clips: Vec<ClipAt>) {
        if !in_place_order(&clips) {
            for (place, id, clip) in clips {
                self.put_clip_at(place, id, clip);
            }
            return;
        }
        let kept = std::mem::take(&mut self.clips);
        self.clips = slotted_in_at_their_places(kept, clips);
        self.clip_places = places_of(&self.clips);
    }

    pub fn place_clip(&mut self, track: TrackId, clip: ClipId, start_tick: u64) {
        self.place(track, ClipPlacement::at(clip, start_tick));
    }

    pub fn place(&mut self, track: TrackId, placement: ClipPlacement) {
        if let Some(t) = self.tracks.iter_mut().find(|t| t.id == track) {
            t.placements.push(placement);
        }
    }

    pub fn timeline_notes(&self) -> Vec<TimelineNote> {
        let project_end = self.length_ticks();
        let mut notes: Vec<TimelineNote> = self.placed_clips().flat_map(|(track, placement, clip)| played_once(track, placement, clip, project_end)).collect();
        notes.sort_by_key(TimelineNote::timeline_order);
        notes
    }

    pub fn notes_heard_at_most(&self) -> u64 {
        let project_end = self.length_ticks();
        self.placed_clips()
            .map(|(_, placement, clip)| (clip.notes().len() as u64).saturating_mul(placement.times_through(clip.length_ticks, project_end)))
            .fold(0, u64::saturating_add)
    }

    pub(crate) fn notes_heard_past_reach(&self) -> Option<u64> {
        let heard = self.notes_heard_at_most();
        (heard > MAX_HEARD_NOTES).then_some(heard)
    }

    pub fn audio_times_through(&self) -> u64 {
        let project_end = self.length_ticks();
        self.placed_clips()
            .filter(|(_, _, clip)| clip.is_audio())
            .map(|(_, placement, clip)| placement.first_time_and_repeats_heard(clip.length_ticks, project_end))
            .fold(0, u64::saturating_add)
    }

    pub(crate) fn audio_times_through_past_reach(&self) -> Option<u64> {
        let times = self.audio_times_through();
        (times > MAX_AUDIO_TIMES_THROUGH).then_some(times)
    }

    pub fn heard_notes(&self) -> Vec<HeardNote> {
        let project_end = self.length_ticks();
        let mut heard: Vec<HeardNote> = self.tracks.iter().flat_map(|track| self.heard_on(track, project_end)).collect();
        heard.sort_by_key(|heard| heard.note.timeline_order());
        heard
    }

    pub(crate) fn heard_notes_on<'a>(&'a self, track: &'a Track) -> impl Iterator<Item = HeardNote> + 'a {
        self.heard_on(track, self.length_ticks())
    }

    fn heard_on<'a>(&'a self, track: &'a Track, project_end: u64) -> impl Iterator<Item = HeardNote> + 'a {
        self.clips_placed_on(track).flat_map(move |(placement, clip)| played_with_repeats(track, placement, clip, project_end))
    }

    pub fn clips_on<'a>(&'a self, track: &'a Track) -> Vec<ClipOnTimeline<'a>> {
        let project_end = self.length_ticks();
        let mut clips: Vec<ClipOnTimeline> = self
            .clips_placed_on(track)
            .map(|(placement, clip)| ClipOnTimeline {
                placement: *placement,
                clip,
                heard: placement.heard_within(clip.length_ticks, project_end),
                repeats_heard: placement.repeats_heard(clip.length_ticks, project_end),
                rings_out_until: placement.heard_within(clip.length_ticks, self.rings_out_until(placement, clip, project_end)).end,
            })
            .collect();
        clips.sort_by_key(|on| on.placement.start_tick);
        clips
    }

    fn clips_placed_on<'a>(&'a self, track: &'a Track) -> impl Iterator<Item = (&'a ClipPlacement, &'a Clip)> + 'a {
        track.placements.iter().filter_map(move |placement| Some((placement, self.clip(placement.clip)?)))
    }

    fn placed_clips(&self) -> impl Iterator<Item = (&Track, &ClipPlacement, &Clip)> + '_ {
        self.tracks.iter().flat_map(move |track| self.clips_placed_on(track).map(move |(placement, clip)| (track, placement, clip)))
    }

    pub fn tick_at(&self, position: Position) -> Result<u64, PositionRefused> {
        self.time_signature.tick_at(position)
    }

    pub fn clock(&self, sample_rate: u32) -> FrameClock {
        FrameClock::new(self.tempo_bpm, sample_rate)
    }

    pub fn frames_per_tick(&self, sample_rate: u32) -> f64 {
        self.clock(sample_rate).frames_per_tick()
    }

    pub fn frame_at_tick(&self, tick: u64, sample_rate: u32) -> u64 {
        self.clock(sample_rate).frame_at(tick)
    }

    pub fn tick_at_frame(&self, frame: u64, sample_rate: u32) -> u64 {
        self.clock(sample_rate).tick_at(frame)
    }
}

fn merged_in_id_order(a: Vec<(NoteId, Note)>, b: Vec<(NoteId, Note)>) -> Vec<(NoteId, Note)> {
    let mut merged = Vec::with_capacity(a.len() + b.len());
    let (mut a, mut b) = (a.into_iter().peekable(), b.into_iter().peekable());
    while let (Some((x, _)), Some((y, _))) = (a.peek(), b.peek()) {
        let next = if x < y { a.next() } else { b.next() };
        merged.extend(next);
    }
    merged.extend(a);
    merged.extend(b);
    merged
}

pub(crate) type ClipAt = (usize, ClipId, Clip);

fn in_place_order(clips: &[ClipAt]) -> bool {
    clips.windows(2).all(|pair| pair[0].0 < pair[1].0)
}

fn slotted_in_at_their_places(kept: Vec<(ClipId, Clip)>, back: Vec<ClipAt>) -> Vec<(ClipId, Clip)> {
    let mut slotted = Vec::with_capacity(kept.len() + back.len());
    let (mut kept, mut back) = (kept.into_iter(), back.into_iter().peekable());
    while let Some(next) = back.next_if(|(place, _, _)| *place == slotted.len()).map(without_its_place).or_else(|| kept.next()) {
        slotted.push(next);
    }
    slotted.extend(back.map(without_its_place));
    slotted
}

fn without_its_place((_, id, clip): ClipAt) -> (ClipId, Clip) {
    (id, clip)
}

pub(crate) fn places_of(clips: &[(ClipId, Clip)]) -> HashMap<ClipId, usize> {
    clips.iter().enumerate().map(|(place, (id, _))| (*id, place)).collect()
}

pub(crate) fn clip_spans(placements: &[ClipPlacement], length_of: impl Fn(ClipId) -> Option<u64>) -> Vec<Range<u64>> {
    placements.iter().filter_map(|p| Some(p.ticks_covered(length_of(p.clip)?))).collect()
}

pub(crate) fn in_order(mut spans: Vec<Range<u64>>) -> Vec<Range<u64>> {
    spans.sort_unstable_by_key(|span| (span.start, span.end));
    spans
}

pub(crate) fn any_overlap(in_order: &[Range<u64>]) -> bool {
    in_order.windows(2).any(|pair| pair[1].start < pair[0].end)
}

const COPY_SUFFIX: &str = " copy";

fn without_copy_number(name: &str) -> &str {
    name.rsplit_once(' ').filter(|(_, number)| number.parse::<u32>().is_ok()).map_or(name, |(rest, _)| rest)
}

fn original_of_copy(name: &str) -> &str {
    without_copy_number(name).strip_suffix(COPY_SUFFIX).filter(|rest| !rest.is_empty()).unwrap_or(name)
}

pub const MIDI_MAX: u8 = 127;

mod audio_import;
mod audio_on_its_bars;
mod automation;
mod bars_and_beats;
mod bounce;
mod base64;
mod beatbox;
mod beatboxed;
mod buses;
mod bring_back;
mod change;
mod claudes_curves;
mod clips_placed;
mod clock;
mod commands;
mod cut;
mod demo;
mod drag;
mod effect_kind;
mod effects_asked;
pub mod export;
mod glide;
mod grid;
mod history;
mod hummed;
mod midi_file;
mod missing_audio;
mod mix;
mod named_notes;
mod pan;
mod reverb_left_behind;
mod sound;
mod sound_settings;
mod sound_settings_asked;
mod track_colour;
mod notation;
mod outside_agent;
mod outside_work;
mod picks;
mod proposer;
mod pitches_named;
mod plugin;
mod plugin_controls;
mod plugin_sound;
mod plugins_not_running;
mod key_snap;
mod knob_scale;
mod layout;
mod lenient_read;
mod locks;
mod lens;
mod tone;
mod lyric;
mod words_by_language;
mod syllable_splits;
mod quantise;
mod cycling;
mod metronome;
mod count_in;
mod record_snap;
mod record_input;
mod recorded;
mod repeats;
mod scale;
mod sections;
mod sends;
mod session;
mod some_bars;
mod pieces;
pub mod singer;
mod saved_set_aside;
mod set_aside;
mod stress_overrides;
mod syllables;
mod word_stresses;
mod word_ways;
mod place_stresses;
mod words_onto_notes;
mod words_put_on;
pub mod storage;
mod strip;
pub mod tool_input;
mod toolbar;
mod time_signature_change;
pub use time_signature_change::OFFERED_TIME_SIGNATURES;
mod transform;

pub use audio_import::{AudioOnto, PickedAudio};
pub use bounce::{BounceSource, NothingToBounce};
pub use automation::{Automated, AutomationPoint, ControlId, Curve, CurveEdit, CurveRefusal, KNOB_RANGE, KnobCurve, MAX_AUTOMATION_POINTS, MAX_AUTOMATION_TICK, TrackAutomation, Which, BEND_RANGE, STRAIGHT, is_straight, ramp_value};
pub use bars_and_beats::{BarsAndBeats, BeatRefused};
pub use beatbox::{
    Example, HeardAt, HeardSound, HitSound, Matched, MatchedTake, RecordingRemoved, TaughtSound, TaughtSoundId, TaughtSounds, colour_free, drum_band, matched_take, sounds_heard, starting_guess,
};
pub use bring_back::{BringBackError, BroughtBack};
pub use change::{Changed, KINDS_OF_CHANGE, KindCount, KindOfChange};
pub use claudes_curves::{CardedCurveEdit, CurveAskRefusal, CurveSetting, LAST_BAR_OF_A_CURVE, PointAsked, ValueAsked, WholeSetting};
pub(crate) use claudes_curves::{CurveAsked, CurveUnits};
pub use clock::FrameClock;
pub use cycling::Cycling;
pub use quantise::{SWING_PERCENTS, SWING_STEPS, SwingRefusal, swing_step_names};
pub use lens::{LONGEST_BLEND_NAME, LONGEST_LENS_ID, LensBlend, LensId, MOST_BLEND_PARTS, ProjectLens};
pub use tone::{DrumShares, DrumsAtEachTempo, DrumsReading, Fold, KeyGroup, LensAccepted, MOST_EXAMPLES, OCTAVE_BANDS, Spread, StepShare, SwingGroup, TONE_MEASURED_WITH, TempoChoice, Tone, ToneAccepted, ToneExample, ToneKey, ToneReading, ToneSwing};
pub use syllable_splits::{MOST_SPLIT_WORDS, SyllableSplit, SyllableSplits};
pub use stress_overrides::{MOST_STRESS_OVERRIDES, StressOverride, StressOverrides};
pub use word_ways::{MOST_CHOSEN_WAYS, WordWay, WordWays};
pub use place_stresses::{MOST_PLACE_STRESSES, Place, PlaceMark, PlaceStress, PlaceStresses};
pub use word_stresses::{LONGEST_STRESSED_WORD, MOST_KEPT_WORD_STRESSES, MOST_STRESSED_SYLLABLES, StressesToKeep, WordStressChange, WordStresses};
pub use metronome::{CLICK_LENGTHS_MS, CLICK_SEMITONES, CLICK_VOLUMES, ClickSound, Metronome};
pub use count_in::CountInSwitch;
pub use commands::{BarSpan, Command, CommandError, CrossfadeJoin, CrossfadeTooLong, NoNotesOnAudio, NoteTimes, TrackJoins};
pub use drag::LiveSetting;
pub use glide::{GlideTime, MAX_GLIDE_MS};
pub use pan::{HARD_SIDE, Pan};
pub use strip::{EffectSlot, EffectSlotId, MAX_CURVES_ON_AN_EFFECT, MAX_EFFECTS, Strip, StripKey, StripSetting};
pub use buses::{Bus, BusId, MAX_BUSES, Output};
pub use sections::{MAX_SECTION_NAME_CHARS, MAX_SECTIONS, Section, SectionId, SectionKind, SectionRefusal, Sections};
pub use sends::{LOUDEST_SEND, Send, SendAmount, SendRefusal, TakenSend};
pub use reverb_left_behind::{ReverbLeftBehind, SentToTheReverb, StripSending};
pub use history::History;
pub use lyric::{Lyric, LyricRefused, MAX_LYRIC_BYTES};
pub use syllables::{Syllable, syllables_of};
pub use words_onto_notes::{HELD_ON, Step, TimedNote, matched, sung_words};
pub use words_put_on::{WordsError, WordsLeft};
pub use beatboxed::{BeatboxedPass, LandedBeatbox, PlacedHit, beatboxed_pass};
pub use hummed::{PlacedSungNote, heard_note, hummed_pass};
pub use midi_file::{midi_file, track_midi_file};
pub use missing_audio::{MissingAudio, missing_audio_in_bounce_notice, missing_audio_in_export_notice, missing_audio_in_song_wav_notice, missing_audio_notice};
pub use track_colour::TrackColour;
pub use locks::{KeptOut, Locks};
pub use mix::{level_of_the_fader, level_of_the_master, VOLUME_RANGE, MASTER_AT_REST, MASTER_RANGE, REST_VOLUME, TrackSetting};
pub use named_notes::{MAX_NAMED_NOTE_LINES, NamedNotesError};
pub use sound::{AUDIO_WORD, DrumBand, PADS, PADS_BEFORE_THE_RIM_AND_CYMBALS, Pad, SOUNDS, Sound, TrackKind};
pub use sound_settings::{SINE_HARMONICS, SoundSettings, Wave, WaveKind};
pub use sound_settings_asked::{
    SoundSetting, SoundSettingAsked, SoundSettingDiffers, SoundSettingsRefusal, sound_setting_ranges_in_words, sound_settings_applied,
    sound_settings_asked, sound_settings_differing,
};
pub use effect_kind::EffectKind;
pub use picks::Picks;
pub use plugin_sound::plugin_sound_name;
pub use plugins_not_running::{NotRunning, PluginAt, PluginsNotRunning, StripRunning, plugins_to_restart};
pub use plugin_controls::{ControlSet, ControlsAsked, ControlsChanged, ControlsNotSet, ControlsOf, ControlsSetRefused, ControlsToSet, controls_card, controls_set_asked, ON_OR_OFF, PluginControl, PluginControls, PluginControlsRefused, PluginPlace, HeldIn, says_what_it_does};
pub(crate) use plugin_controls::{KnobAsked, PluginsOn};
pub use plugin::{AudioUnitId, FourCharCode, PluginFormat, PluginFound, PluginId, PluginLabel, PluginIdRefused, PluginNotPlayable, PluginRef, PluginRole, PluginsFound};
pub use pitches_named::{BadName, NoPitchesThere, NotesStartingInError};
pub use notation::{BadLine, NOTE_NAMES, NotesError, RegionError, quoted_name};
pub use record_input::RecordInput;
pub use grid::Grid;
pub use layout::{Arrangement, CHAT_WIDTHS, Layout, LayoutRefused, PaneWidths, SONG_MAP_HEIGHT_AS_BUILT, SONG_MAP_HEIGHTS, SavedLayout, TRACK_LIST_WIDTHS, TrackHeads, layout_named, layout_names, ready_made, saved_layouts_readable, with_layout_saved_as, with_layout_updated, without_layout};
pub use knob_scale::KnobScale;
pub use lenient_read::read_or_default;
pub use toolbar::{ToolbarItem, known_items_only};
pub use recorded::{LeftOut, PassJoined};
pub use repeats::RepeatsHeard;
pub use scale::{Key, NoSuchKey, SCALES, Scale};
pub use transform::{ClipEdge, MAX_TRANSFORM_OPERATIONS, Transform, TransformError, TransformTarget, within_the_operations_cap};
pub use session::{
    BarsCopied, BarsCopy, ClipChange, ClipChangeError, FadeEnd, CopyError, CycleAsked, NotesCopy, HandStep, Hearing, KeyChange, MAX_NOTES_GAINED, MAX_VARIATIONS, MixChange, NO_PLUGINS_RUNNING, CHANGED_WHILE_SET, MixDone, MixError, NotesTransform, NotesWrite, PickError, Picked, PickedRow, ProjectSettings, Proposal, BARS_COUNTED_AFRESH, SavePoint, Session, SettingsChange, SettingsError,
    Part, Takes, TrackChange, TrackChangeError, TrackPlaying, Variation, WriteError,
};
pub use outside_agent::{AppChange, OutsideAgent};
pub use outside_work::{OutsideWork, SteppedChange, WorkMark};
pub use proposer::{Became, LastProposal, Proposer};
pub use set_aside::{KeptNow, MAX_SET_ASIDE, MAX_SET_ASIDE_NOTES, SetAside, WhySetAside, open_proposal_set_aside_in_words};

#[cfg(test)]
mod tests {
    use super::{Clip, ClipId, ClipPlacement, Command, Key, Lyric, MAX_CLIP_NAME_CHARS, Note, NoteId, PPQ, Project, TimeSignature, TrackId, any_overlap, clip_name, clip_spans, in_order, in_place_order, slotted_in_at_their_places};

    const BAR: u64 = 4 * PPQ;
    const BEAT: u64 = PPQ;
    const C4: u8 = 60;
    const D4: u8 = 62;
    const E4: u8 = 64;

    fn note(pitch: u8, start_tick: u64) -> Note {
        Note::new(pitch, start_tick, PPQ / 4, 100)
    }

    #[test]
    fn a_clip_tick_maps_to_the_timeline_from_where_the_clip_starts() {
        let placed = ClipPlacement::at(ClipId(1), 3 * BAR);

        assert_eq!(placed.to_timeline(0), 3 * BAR);
        assert_eq!(placed.to_timeline(BEAT), 3 * BAR + BEAT);
    }

    #[test]
    fn a_timeline_tick_maps_back_to_the_clip_only_inside_it() {
        let placed = ClipPlacement::at(ClipId(1), 3 * BAR);
        let length = 2 * BAR;

        assert_eq!(placed.to_clip(3 * BAR, length), Some(0));
        assert_eq!(placed.to_clip(5 * BAR - 1, length), Some(2 * BAR - 1));
        assert_eq!(placed.to_clip(3 * BAR - 1, length), None, "before the clip starts");
        assert_eq!(placed.to_clip(5 * BAR, length), None, "at the clip's end");
    }

    #[test]
    fn a_clip_at_tick_zero_maps_ticks_as_they_are() {
        let placed = ClipPlacement::at(ClipId(1), 0);

        assert_eq!(placed.to_timeline(BEAT), BEAT);
        assert_eq!(placed.to_clip(BEAT, BAR), Some(BEAT));
    }

    #[test]
    fn a_timeline_tick_maps_into_the_clip_as_far_as_any_reach_given_even_past_its_end() {
        let placed = ClipPlacement::at(ClipId(1), 3 * BAR);

        assert_eq!(placed.to_clip(13 * BAR, u64::MAX), Some(10 * BAR));
        assert_eq!(placed.to_clip(3 * BAR - 1, u64::MAX), None, "before the clip starts");
    }

    #[test]
    fn a_placement_played_from_further_into_its_clip_maps_that_clip_tick_to_where_it_starts() {
        let placed = ClipPlacement { offset_ticks: 2 * BAR, ..ClipPlacement::at(ClipId(1), 10 * BAR) };
        let length = 4 * BAR;

        assert_eq!(placed.to_timeline(2 * BAR), 10 * BAR);
        assert_eq!(placed.to_timeline(3 * BAR + BEAT), 11 * BAR + BEAT);
        assert_eq!(placed.to_clip(10 * BAR, length), Some(2 * BAR));
        assert_eq!(placed.to_clip(14 * BAR - 1, length), Some(6 * BAR - 1));
        assert_eq!(placed.to_clip(14 * BAR, length), None, "at the end of what it plays");
        assert_eq!(placed.clip_ticks(length), 2 * BAR..6 * BAR);
        assert_eq!(placed.ticks_played(length), 10 * BAR..14 * BAR);
    }

    #[test]
    fn a_looping_placement_covers_its_loop_from_where_it_starts_and_repeats_from_where_it_first_ends() {
        let looped = ClipPlacement::at(ClipId(1), 3 * BAR).looping_over(8 * BAR);

        assert_eq!(looped.ticks_played(BAR), 3 * BAR..4 * BAR);
        assert_eq!(looped.ticks_covered(BAR), 3 * BAR..11 * BAR);
        assert_eq!(looped.repeats(BAR), 4 * BAR..11 * BAR);
        assert_eq!(looped.shifts_of_each_time_through(BAR, u64::MAX).collect::<Vec<_>>(), (0..8).map(|time| time * BAR).collect::<Vec<_>>());
    }

    #[test]
    fn the_shifts_of_a_loop_stop_where_it_stops_being_heard() {
        let looped = ClipPlacement::at(ClipId(1), 3 * BAR).looping_over(1 << 40);

        assert_eq!(looped.shifts_of_each_time_through(BAR, 6 * BAR).collect::<Vec<_>>(), [0, BAR, 2 * BAR]);
        assert_eq!(looped.shifts_of_each_time_through(BAR, BAR).collect::<Vec<_>>(), [0], "a placement starting after it stops being heard is played through once");
    }

    #[test]
    fn a_placement_whose_loop_is_no_longer_than_its_clip_covers_the_clip_once_and_repeats_nowhere() {
        for loop_ticks in [0, BEAT, BAR] {
            let placed = ClipPlacement::at(ClipId(1), 3 * BAR).looping_over(loop_ticks);

            assert_eq!(placed.ticks_covered(BAR), 3 * BAR..4 * BAR);
            assert!(placed.repeats(BAR).is_empty());
        }
    }

    #[test]
    fn the_times_a_placement_plays_through_are_the_shifts_it_is_heard_at() {
        let starts = [0, 3 * BAR, 3 * BAR + BEAT];
        let loops = [0, BEAT, BAR, 5 * BAR + 1, 1 << 40];
        let ends = [0, 3 * BAR, 6 * BAR, 6 * BAR + 1, 999 * BAR];
        for (start, loop_ticks, end) in starts.into_iter().flat_map(|s| loops.into_iter().flat_map(move |l| ends.into_iter().map(move |e| (s, l, e)))) {
            let placed = ClipPlacement::at(ClipId(1), start).looping_over(loop_ticks);
            for length in [0, BEAT, BAR, BAR + 7] {
                let heard_until = placed.ticks_covered(length).end.min(end);
                let shifts = placed.shifts_of_each_time_through(length, heard_until).count() as u64;

                assert_eq!(placed.times_through(length, end), shifts, "{placed:?} over {length} ticks, heard until {end}");
            }
        }
    }

    #[test]
    fn a_project_plays_at_most_the_notes_of_each_clip_times_the_times_it_plays_through() {
        let mut p = Project::new(120.0, TimeSignature::new(4, 4));
        p.apply(Command::SetLength { bars: 16 }).unwrap();
        let track = p.add_track("Keys");
        let riff = p.add_clip(Clip::midi(BAR, vec![Note::new(C4, 0, BEAT, 100), Note::new(E4, 3 * BEAT, BEAT, 100)]));
        let chord = p.add_clip(Clip::midi(BAR, vec![Note::new(C4, 0, BEAT, 100), Note::new(D4, 0, BEAT, 100), Note::new(E4, 0, BEAT, 100)]));
        p.place(track, ClipPlacement::at(riff, 2 * BAR).looping_over(8 * BAR));
        p.place_clip(track, chord, 12 * BAR);

        assert_eq!(p.notes_heard_at_most(), 2 * 8 + 3);
        assert_eq!(p.notes_heard_at_most(), p.heard_notes().len() as u64);
    }

    #[test]
    fn a_loop_of_a_clip_with_no_length_goes_through_it_once() {
        let placed = ClipPlacement::at(ClipId(1), 0).looping_over(BAR);

        assert_eq!(placed.shifts_of_each_time_through(0, u64::MAX).collect::<Vec<_>>(), [0]);
    }

    #[test]
    fn a_placement_trimmed_to_a_clip_tick_starts_where_that_tick_sounds_and_plays_from_it() {
        let placed = ClipPlacement { offset_ticks: BAR, ..ClipPlacement::at(ClipId(1), 8 * BAR) };

        let trimmed = placed.trimmed_to(3 * BAR);

        assert_eq!(trimmed, ClipPlacement { offset_ticks: 3 * BAR, ..ClipPlacement::at(ClipId(1), 10 * BAR) });
        assert_eq!(trimmed.to_timeline(4 * BAR), placed.to_timeline(4 * BAR));
    }

    #[test]
    fn a_clip_name_is_kept_up_to_the_cap_and_cut_there_on_a_character() {
        let at_the_cap = "a".repeat(MAX_CLIP_NAME_CHARS);
        let cut_inside_a_long_name = "é".repeat(MAX_CLIP_NAME_CHARS);

        assert_eq!(clip_name("Verse"), "Verse");
        assert_eq!(clip_name(&at_the_cap), at_the_cap);
        assert_eq!(clip_name(&format!("{at_the_cap}b")), at_the_cap);
        assert_eq!(clip_name(&format!("{cut_inside_a_long_name}é")), cut_inside_a_long_name);
    }

    #[test]
    fn a_clip_is_made_with_no_name_and_named_up_to_the_cap() {
        let long = "x".repeat(MAX_CLIP_NAME_CHARS + 10);

        assert_eq!(Clip::midi(BAR, vec![]).name(), "");
        assert_eq!(Clip::midi(BAR, vec![]).named("Verse").name(), "Verse");
        assert_eq!(Clip::midi(BAR, vec![]).named(&long).name(), clip_name(&long));
    }

    #[test]
    fn notes_are_a_midi_clips_notes_in_id_order() {
        let clip = Clip::midi(BAR, vec![note(C4, 0), note(E4, BEAT)]);

        assert_eq!(clip.notes(), &[(NoteId(1), note(C4, 0)), (NoteId(2), note(E4, BEAT))]);
    }

    #[test]
    fn a_change_through_notes_mut_is_what_notes_shows() {
        let mut clip = Clip::midi(BAR, vec![note(C4, 0), note(E4, BEAT)]);

        clip.notes_mut().expect("a clip of notes")[0].1.pitch = D4;
        clip.notes_mut().expect("a clip of notes").retain(|(id, _)| *id != NoteId(2));

        assert_eq!(clip.notes(), &[(NoteId(1), note(D4, 0))]);
    }

    #[test]
    fn an_audio_clip_takes_no_notes_and_keeps_its_note_counter() {
        let source = super::AudioSource::new("take.wav", 0, 48_000, 48_000);
        let mut clip = Clip::audio(BAR, source.clone());

        assert_eq!(clip.insert_note(note(C4, 0)), None);
        clip.restore_notes(vec![(NoteId(5), note(C4, 0))]);

        assert!(clip.notes().is_empty());
        assert_eq!(clip, Clip::audio(BAR, source));
    }

    #[test]
    fn a_note_added_after_one_is_restored_gets_an_id_above_it() {
        let mut clip = Clip::midi(BAR, vec![note(C4, 0), note(E4, BEAT)]);

        clip.restore_notes(vec![(NoteId(5), note(D4, 2 * BEAT))]);

        assert_eq!(clip.insert_note(note(C4, 3 * BEAT)), Some(NoteId(6)));
    }

    fn four_four() -> Project {
        Project::new(120.0, TimeSignature::new(4, 4))
    }

    fn track_holding(p: &mut Project, name: &str, notes: Vec<Note>) -> TrackId {
        let clip = p.add_clip(Clip::midi(BAR, notes));
        let track = p.add_track(name);
        p.place_clip(track, clip, 0);
        track
    }

    #[test]
    fn timeline_notes_are_ordered_by_start_then_pitch_and_then_by_track_order() {
        let mut p = four_four();
        let first = track_holding(&mut p, "First", vec![note(E4, 0), note(C4, BEAT), note(D4, 0)]);
        let second = track_holding(&mut p, "Second", vec![note(C4, 0), note(C4, BEAT)]);

        let order: Vec<(TrackId, u8, u64)> = p.timeline_notes().iter().map(|n| (n.track, n.pitch, n.start_tick)).collect();

        assert_eq!(
            order,
            vec![(second, C4, 0), (first, D4, 0), (first, E4, 0), (first, C4, BEAT), (second, C4, BEAT)]
        );
    }

    #[test]
    fn placing_a_clip_on_a_track_that_is_not_there_changes_nothing() {
        let mut p = four_four();
        let clip = p.add_clip(Clip::midi(BAR, vec![note(C4, 0)]));
        let before = p.clone();

        p.place_clip(TrackId(99), clip, 0);

        assert_eq!(p, before);
    }

    #[test]
    fn an_empty_or_reversed_loop_set_directly_leaves_the_loop_as_it_was() {
        let mut p = four_four();
        let before = p.loop_range();

        p.set_loop(BAR, BAR);
        p.set_loop(2 * BAR, BAR);

        assert_eq!(p.loop_range(), before);
    }

    #[test]
    fn a_note_outside_the_key_is_not_refused() {
        let mut p = four_four();
        let track = track_holding(&mut p, "Synth", vec![]);
        let c_major = Key::new(0, "major").expect("C major is a key");
        p.apply(Command::SetKey { key: Some(c_major) }).unwrap();
        let c_sharp = C4 + 1;

        let added = p.apply(Command::AddNote { track, pitch: c_sharp, start_tick: 0, duration_ticks: BEAT, velocity: 100, lyric: Lyric::NONE });

        assert!(added.is_ok(), "{added:?}");
        assert_eq!(p.timeline_notes()[0].pitch, c_sharp);
    }

    #[test]
    fn a_clips_span_runs_from_where_it_is_placed_for_its_length_and_a_clip_not_found_has_none() {
        let placements = [ClipPlacement::at(ClipId(1), BAR), ClipPlacement::at(ClipId(2), 0)];
        let length_of = |clip: ClipId| (clip == ClipId(1)).then_some(2 * BAR);

        assert_eq!(clip_spans(&placements, length_of), vec![BAR..3 * BAR]);
    }

    #[test]
    fn a_looping_clips_span_reaches_the_end_of_its_repeats() {
        let placements = [ClipPlacement::at(ClipId(1), BAR).looping_over(8 * BAR)];

        assert_eq!(clip_spans(&placements, |_| Some(2 * BAR)), vec![BAR..9 * BAR]);
    }

    #[test]
    fn a_clip_is_heard_up_to_the_projects_end_and_one_placed_past_it_is_heard_nowhere() {
        let mut p = four_four();
        let end = p.length_ticks();
        let track = p.add_track("Synth");
        for start_tick in [0, end - BAR, end + BAR] {
            let clip = p.add_clip(Clip::midi(2 * BAR, Vec::new()));
            p.place_clip(track, clip, start_tick);
        }

        let heard: Vec<_> = p.clips_on(&p.tracks()[0]).into_iter().map(|on| on.heard).collect();

        assert_eq!(heard, vec![0..2 * BAR, end - BAR..end, end + BAR..end + BAR]);
    }

    #[test]
    fn spans_in_order_are_by_start_then_end() {
        assert_eq!(in_order(vec![BAR..2 * BAR, 0..BAR, 0..BEAT]), vec![0..BEAT, 0..BAR, BAR..2 * BAR]);
    }

    #[test]
    fn spans_overlap_when_one_starts_before_the_one_before_it_ends() {
        assert!(!any_overlap(&[0..BAR, BAR..2 * BAR]));
        assert!(any_overlap(&[0..BAR, BAR - 1..2 * BAR]));
        assert!(any_overlap(&[0..2 * BAR, BEAT..BAR]));
        assert!(!any_overlap(&[]));
    }

    fn ids_once_slotted(kept: &[u32], back: &[(usize, u32)]) -> Vec<u32> {
        let room = || Clip::midi(BAR, Vec::new());
        let kept = kept.iter().map(|id| (ClipId(*id), room())).collect();
        let back = back.iter().map(|(place, id)| (*place, ClipId(*id), room())).collect();
        slotted_in_at_their_places(kept, back).into_iter().map(|(id, _)| id.0).collect()
    }

    #[test]
    fn clips_handed_back_in_place_order_are_slotted_in_among_the_kept_ones_each_at_its_place() {
        assert_eq!(ids_once_slotted(&[1, 2, 3], &[(0, 10), (2, 11), (5, 12)]), [10, 1, 11, 2, 3, 12]);
        assert_eq!(ids_once_slotted(&[1, 2], &[]), [1, 2]);
        assert_eq!(ids_once_slotted(&[], &[(0, 10), (1, 11)]), [10, 11]);
    }

    #[test]
    fn clips_handed_back_at_places_past_the_end_follow_the_kept_ones_in_their_order() {
        assert_eq!(ids_once_slotted(&[1], &[(3, 10), (7, 11)]), [1, 10, 11]);
    }

    #[test]
    fn clips_are_in_place_order_only_when_each_place_is_past_the_one_before() {
        let at = |places: &[usize]| places.iter().map(|place| (*place, ClipId(1), Clip::midi(BAR, Vec::new()))).collect::<Vec<_>>();
        assert!(in_place_order(&at(&[])));
        assert!(in_place_order(&at(&[4])));
        assert!(in_place_order(&at(&[0, 2, 5])));
        assert!(!in_place_order(&at(&[0, 0])));
        assert!(!in_place_order(&at(&[2, 1])));
    }
}

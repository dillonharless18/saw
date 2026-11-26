//! SAW core: the authoritative project model, command API, undo history and
//! proposals. Pure Rust — no audio, no Tauri — so it stays fast to test-drive.

/// Ticks per quarter note.
pub const PPQ: u64 = 960;

/// How many bars a new project spans.
pub const DEFAULT_BARS: u64 = 4;

/// The longest a project can be, in bars.
pub const MAX_BARS: u32 = 999;
/// No tick count in a project may be larger than this: where a clip is
/// placed, its length, and where a note starts in its clip or how long it
/// lasts. Far beyond the longest project, and small enough that sums of them
/// cannot overflow. It bounds a note hidden past its clip's end, which the
/// clip no longer does, and a saved file holding more is damaged.
pub(crate) const MAX_TICKS: u64 = 1 << 40;
/// The tempo a new project starts at, in beats a minute.
pub const DEFAULT_TEMPO: f64 = 120.0;
/// The slowest and fastest a project can play, in beats a minute.
pub const MIN_TEMPO: f64 = 20.0;
pub const MAX_TEMPO: f64 = 300.0;

/// A time signature, e.g. 4/4 or 6/8. A beat is one `denominator` note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

/// A time signature the app cannot count in.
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

/// The most beats a bar can have.
const MAX_BEATS_IN_A_BAR: u8 = 32;
/// The note values a beat can be: half, quarter, eighth, sixteenth.
const BEAT_NOTE_VALUES: [u8; 4] = [2, 4, 8, 16];

impl TimeSignature {
    /// A time signature known to be one the app can count in (see `try_new`
    /// for one that came from outside).
    pub fn new(numerator: u8, denominator: u8) -> Self {
        Self {
            numerator,
            denominator,
        }
    }

    /// A time signature chosen by someone: refused unless a bar has 1 to
    /// `MAX_BEATS_IN_A_BAR` beats and the beat is one of `BEAT_NOTE_VALUES`.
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

    pub fn ticks_per_bar(&self) -> u64 {
        self.ticks_per_beat() * self.numerator as u64
    }
}

/// A musical position: 1-based bar and beat, plus ticks into the beat.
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
}

/// A MIDI note inside a clip; `start_tick` is relative to the clip start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

impl Note {
    pub fn new(pitch: u8, start_tick: u64, duration_ticks: u64, velocity: u8) -> Self {
        Self {
            pitch,
            start_tick,
            duration_ticks,
            velocity,
        }
    }
}

/// Identifies a note within its clip. Never reused, so a reference held by
/// the UI (a selection) can't silently come to mean a different note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NoteId(pub u32);

/// Addresses one note anywhere in the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NoteRef {
    pub clip: ClipId,
    pub note: NoteId,
}

/// What a clip holds. Audio clips will be another variant.
#[derive(Debug, Clone, PartialEq)]
pub enum ClipContent {
    Midi { notes: Vec<(NoteId, Note)> },
}

/// A clip exists independently of where (or whether) it sits on the timeline,
/// so a future clip launcher can reference it too.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub length_ticks: u64,
    pub content: ClipContent,
    next_note_id: u32,
}

impl Clip {
    pub fn midi(length_ticks: u64, notes: Vec<Note>) -> Self {
        let notes: Vec<(NoteId, Note)> = notes
            .into_iter()
            .enumerate()
            .map(|(i, n)| (NoteId(i as u32 + 1), n))
            .collect();
        Self {
            length_ticks,
            next_note_id: notes.len() as u32 + 1,
            content: ClipContent::Midi { notes },
        }
    }

    /// The clip's notes, in id order. With `notes_mut`, the only code that
    /// looks inside `content` for them.
    pub fn notes(&self) -> &[(NoteId, Note)] {
        match &self.content {
            ClipContent::Midi { notes } => notes,
        }
    }

    /// Change the clip's notes. Private to the core: code that adds a note
    /// must also keep `next_note_id` above every note's id, as `insert_note`
    /// and `restore_note` do.
    fn notes_mut(&mut self) -> &mut Vec<(NoteId, Note)> {
        match &mut self.content {
            ClipContent::Midi { notes } => notes,
        }
    }

    fn insert_note(&mut self, note: Note) -> NoteId {
        let id = NoteId(self.next_note_id);
        self.next_note_id += 1;
        self.notes_mut().push((id, note));
        id
    }

    fn remove_note(&mut self, id: NoteId) {
        self.notes_mut().retain(|(other, _)| *other != id);
    }

    /// Put a removed note back under its old id. Notes stay in id order, so
    /// the clip ends up exactly as it was before the note was removed.
    fn restore_note(&mut self, id: NoteId, note: Note) {
        self.next_note_id = self.next_note_id.max(id.0 + 1);
        let notes = self.notes_mut();
        let at = notes.partition_point(|(other, _)| *other < id);
        notes.insert(at, (id, note));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClipId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TrackId(pub u32);

/// A clip placed on a track's timeline at an absolute tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipPlacement {
    pub clip: ClipId,
    pub start_tick: u64,
}

impl ClipPlacement {
    /// The timeline tick at which the clip's tick `clip_tick` falls. Every
    /// clip-to-timeline conversion goes through here and `to_clip`.
    pub(crate) fn to_timeline(&self, clip_tick: u64) -> u64 {
        self.start_tick + clip_tick
    }

    /// The clip's tick at which timeline tick `tick` falls, for a clip
    /// `reach_ticks` long (or, where a caller has no clip end, a bound
    /// it gives): `None` if `tick` is before the clip starts or at or past
    /// that bound.
    pub(crate) fn to_clip(&self, tick: u64, reach_ticks: u64) -> Option<u64> {
        let clip_tick = tick.checked_sub(self.start_tick)?;
        (clip_tick < reach_ticks).then_some(clip_tick)
    }
}

/// What a synth track is called until the user says otherwise: the one a
/// project starts with, and each one added ("Synth 2").
pub const SYNTH_TRACK_NAME: &str = "Synth";

#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub id: TrackId,
    pub name: String,
    /// What its notes are played with.
    pub sound: Sound,
    pub placements: Vec<ClipPlacement>,
    // How it is heard and shown: saved with the project, not undo steps (see `mix`).
    /// Silent, whatever else.
    pub muted: bool,
    /// Heard alone: while any track is soloed, those that are not are silent.
    pub soloed: bool,
    /// The fader's position, 0 (silent) to `REST_VOLUME` at its top.
    pub volume: f32,
    /// Whether its notes are drawn behind the other tracks.
    pub shown_on_others: bool,
    /// Whether the other tracks' notes are drawn behind it.
    pub shows_others: bool,
}

impl Track {
    /// A track with no clips on it, heard and shown as a new track is.
    pub(crate) fn new(id: TrackId, name: &str, sound: Sound) -> Track {
        Track {
            id,
            name: name.to_string(),
            sound,
            placements: Vec::new(),
            muted: false,
            soloed: false,
            volume: REST_VOLUME,
            shown_on_others: true,
            shows_others: true,
        }
    }
}

/// A note resolved to its absolute position on the timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineNote {
    pub id: NoteRef,
    pub track: TrackId,
    /// What the note is played with: its track's sound.
    pub sound: Sound,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

pub(crate) type TrackNamesInUse = Vec<String>;

impl TimelineNote {
    fn placed(track: &Track, placement: &ClipPlacement, id: NoteId, note: &Note) -> Self {
        TimelineNote {
            id: NoteRef {
                clip: placement.clip,
                note: id,
            },
            track: track.id,
            sound: track.sound,
            pitch: note.pitch,
            start_tick: placement.to_timeline(note.start_tick),
            duration_ticks: note.duration_ticks,
            velocity: note.velocity,
        }
    }

    fn timeline_order(&self) -> (u64, u8) {
        (self.start_tick, self.pitch)
    }
}

fn is_heard(note: &Note, clip: &Clip, placement: &ClipPlacement, project_end: u64) -> bool {
    note.start_tick < clip.length_ticks && placement.to_timeline(note.start_tick) < project_end
}

/// The whole project. Owns tempo and meter; all musical-time conversions
/// go through it so a tempo map can replace the single tempo later.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    tempo_bpm: f64,
    time_signature: TimeSignature,
    clips: Vec<(ClipId, Clip)>,
    tracks: Vec<Track>,
    /// How long the project is. Notes that start at or beyond the end are
    /// kept in their clips but take no part: not shown, played or listed.
    length_bars: u32,
    /// Loop (cycle) region as [start, end) ticks.
    loop_range: (u64, u64),
    /// The key the piece is in, if it has been given one. A guide: no note
    /// is refused for being outside it.
    key: Option<Key>,
    /// Whether any track's notes are drawn behind another's at all. Saved
    /// with the project, not an undo step (see `mix`).
    others_shown: bool,
    next_id: u32,
}

impl Project {
    pub fn new(tempo_bpm: f64, time_signature: TimeSignature) -> Self {
        let project = Self {
            tempo_bpm,
            time_signature,
            clips: Vec::new(),
            tracks: Vec::new(),
            length_bars: DEFAULT_BARS as u32,
            loop_range: (0, 0),
            key: None,
            others_shown: true,
            next_id: 1,
        };
        Self { loop_range: project.whole_project_loop(), ..project }
    }

    fn whole_project_loop(&self) -> (u64, u64) {
        (0, self.length_ticks())
    }

    pub fn tempo_bpm(&self) -> f64 {
        self.tempo_bpm
    }

    pub fn time_signature(&self) -> TimeSignature {
        self.time_signature
    }

    /// The key the project is in, if it has one.
    pub fn key(&self) -> Option<Key> {
        self.key
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// The project's length in bars.
    pub fn length_bars(&self) -> u32 {
        self.length_bars
    }

    /// The tick at which the project ends.
    pub fn length_ticks(&self) -> u64 {
        self.length_bars as u64 * self.time_signature.ticks_per_bar()
    }

    /// The loop region as [start, end) ticks.
    pub fn loop_range(&self) -> (u64, u64) {
        self.loop_range
    }

    /// Set the loop region to [start, end) ticks, its end pulled back to
    /// the project's end. Ranges that are empty, reversed or wholly beyond
    /// the project are ignored.
    pub fn set_loop(&mut self, start_tick: u64, end_tick: u64) {
        let end_tick = end_tick.min(self.length_ticks());
        if end_tick > start_tick {
            self.loop_range = (start_tick, end_tick);
        }
    }

    fn fresh_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add_clip(&mut self, clip: Clip) -> ClipId {
        let id = ClipId(self.fresh_id());
        self.clips.push((id, clip));
        id
    }

    /// Add a synth track.
    pub fn add_track(&mut self, name: &str) -> TrackId {
        self.add_track_playing(name, Sound::Synth)
    }

    /// Add a track that plays its notes with `sound`.
    pub fn add_track_playing(&mut self, name: &str, sound: Sound) -> TrackId {
        let id = TrackId(self.fresh_id());
        self.tracks.push(Track::new(id, name, sound));
        id
    }

    /// One track's part of a proposal after a further write for the same
    /// track: `later` has its bars, and what `earlier` proposed for other
    /// bars stays. So the notes `earlier` would take away or put in that
    /// start within `later`'s bars give way to `later`'s.
    pub(crate) fn with_bars_rewritten(&self, earlier: Part, later: Part) -> Part {
        let rewritten = later.start_tick..later.end_tick;
        let rewritten_notes = self.notes_starting_within(&rewritten);
        let mut removed: Vec<NoteRef> = earlier.removed.into_iter().filter(|r| !rewritten_notes.contains(r)).collect();
        removed.extend(later.removed);
        let mut added: Vec<Note> = earlier.added.into_iter().filter(|n| !rewritten.contains(&n.start_tick)).collect();
        added.extend(later.added);
        added.sort_by_key(|n| (n.start_tick, n.pitch));
        Part {
            track: later.track,
            start_tick: earlier.start_tick.min(later.start_tick),
            end_tick: earlier.end_tick.max(later.end_tick),
            removed,
            added,
        }
    }

    fn notes_starting_within(&self, ticks: &std::ops::Range<u64>) -> std::collections::HashSet<NoteRef> {
        self.timeline_notes().into_iter().filter(|n| ticks.contains(&n.start_tick)).map(|n| n.id).collect()
    }

    /// The track called `name`, as the model names one; or, if there is
    /// none, the names of the tracks there are, to say so with.
    pub(crate) fn track_called(&self, name: &str) -> Result<&Track, TrackNamesInUse> {
        self.tracks.iter().find(|t| t.name == name).ok_or_else(|| self.track_names())
    }

    fn track_names(&self) -> TrackNamesInUse {
        self.tracks.iter().map(|t| t.name.clone()).collect()
    }

    /// A name for a new track of the kind `kind` ("Synth"): the kind itself
    /// if no track has it, or else the kind with the first number from 2
    /// that no track has ("Synth 2").
    pub fn next_track_name(&self, kind: &str) -> String {
        let taken = |name: &str| self.tracks.iter().any(|t| t.name == name);
        if !taken(kind) {
            return kind.to_string();
        }
        (2u32..)
            .map(|n| format!("{kind} {n}"))
            .find(|name| !taken(name))
            .expect("there are more numbers than tracks")
    }

    /// A name for a copy of the track called `of`: "Bass copy", or with a
    /// number from 2 if that is taken ("Bass copy 2"). A copy of a copy is
    /// named as a further copy of the first ("Bass copy 2", not "Bass copy
    /// copy").
    pub fn next_copy_name(&self, of: &str) -> String {
        self.next_track_name(&format!("{}{COPY_SUFFIX}", original_of_copy(of)))
    }

    pub fn clip(&self, id: ClipId) -> Option<&Clip> {
        self.clips.iter().find(|(cid, _)| *cid == id).map(|(_, c)| c)
    }

    fn clip_mut(&mut self, id: ClipId) -> Option<&mut Clip> {
        self.clips.iter_mut().find(|(cid, _)| *cid == id).map(|(_, c)| c)
    }

    /// Take the clip at `index` of the clip list out of the project. The
    /// caller checks that the index is there.
    fn take_clip_at(&mut self, index: usize) -> (ClipId, Clip) {
        self.clips.remove(index)
    }

    /// Put a clip back in the clip list at `index`, so that it keeps its
    /// place among the clips. The caller checks that the index is in range.
    fn put_clip_at(&mut self, index: usize, id: ClipId, clip: Clip) {
        self.clips.insert(index, (id, clip));
    }

    /// Place `clip` on `track` starting at absolute `start_tick`.
    /// Unknown track ids are ignored.
    pub fn place_clip(&mut self, track: TrackId, clip: ClipId, start_tick: u64) {
        if let Some(t) = self.tracks.iter_mut().find(|t| t.id == track) {
            t.placements.push(ClipPlacement { clip, start_tick });
        }
    }

    /// Every note heard on the timeline, at its absolute position, ordered
    /// by start. A note is heard if it starts before its clip's end and
    /// before the project's end; the rest are kept in their clips but left
    /// out. A heard note keeps its whole length, even ringing past either end.
    pub fn timeline_notes(&self) -> Vec<TimelineNote> {
        let project_end = self.length_ticks();
        let mut notes: Vec<TimelineNote> = self
            .placed_clips()
            .flat_map(|(track, placement, clip)| {
                clip.notes()
                    .iter()
                    .filter(move |(_, n)| is_heard(n, clip, placement, project_end))
                    .map(move |(id, n)| TimelineNote::placed(track, placement, *id, n))
            })
            .collect();
        notes.sort_by_key(TimelineNote::timeline_order);
        notes
    }

    fn placed_clips(&self) -> impl Iterator<Item = (&Track, &ClipPlacement, &Clip)> + '_ {
        self.tracks.iter().flat_map(move |track| {
            track.placements.iter().filter_map(move |placement| self.clip(placement.clip).map(|clip| (track, placement, clip)))
        })
    }

    /// Absolute tick of a bar/beat position.
    pub fn tick_at(&self, position: Position) -> u64 {
        let ts = self.time_signature;
        (position.bar as u64 - 1) * ts.ticks_per_bar()
            + (position.beat as u64 - 1) * ts.ticks_per_beat()
            + position.tick
    }

    /// Sample frame at which `tick` falls, at `sample_rate` frames per second.
    /// How many sample frames one tick lasts. With a single tempo this is
    /// the same everywhere; a tempo map will make it depend on where.
    pub fn frames_per_tick(&self, sample_rate: u32) -> f64 {
        sample_rate as f64 * 60.0 / (self.tempo_bpm * PPQ as f64)
    }

    pub fn frame_at_tick(&self, tick: u64, sample_rate: u32) -> u64 {
        let seconds = tick as f64 / PPQ as f64 * 60.0 / self.tempo_bpm;
        (seconds * sample_rate as f64).round() as u64
    }

    /// Tick at sample `frame`, rounding partial ticks down.
    pub fn tick_at_frame(&self, frame: u64, sample_rate: u32) -> u64 {
        let seconds = frame as f64 / sample_rate as f64;
        (seconds * self.tempo_bpm / 60.0 * PPQ as f64).floor() as u64
    }
}

const COPY_SUFFIX: &str = " copy";

fn without_copy_number(name: &str) -> &str {
    name.rsplit_once(' ').filter(|(_, number)| number.parse::<u32>().is_ok()).map_or(name, |(rest, _)| rest)
}

fn original_of_copy(name: &str) -> &str {
    without_copy_number(name).strip_suffix(COPY_SUFFIX).filter(|rest| !rest.is_empty()).unwrap_or(name)
}

/// The highest MIDI pitch and velocity.
pub(crate) const MIDI_MAX: u8 = 127;

mod commands;
mod demo;
mod history;
mod mix;
mod sound;
mod notation;
mod scale;
mod session;
pub mod storage;
mod transform;

pub use commands::{Command, CommandError};
pub use history::History;
pub use mix::{REST_VOLUME, TrackSetting};
pub use sound::{PADS, Pad, SOUNDS, Sound};
pub use notation::{BadLine, NotesError, RegionError};
pub use scale::{Key, NoSuchKey, SCALES, Scale};
pub use transform::{Transform, TransformError, TransformTarget};
pub use session::{
    BarsCopied, BarsCopy, CopyError, Hearing, KeyChange, MAX_VARIATIONS, MixChange, MixError, NotesWrite, ProjectSettings, Proposal, SavePoint, Session, SettingsChange, SettingsError,
    Part, TrackChange, TrackChangeError, Variation, WriteError,
};

#[cfg(test)]
mod tests {
    use super::{Clip, ClipId, ClipPlacement, Command, Key, Note, NoteId, PPQ, Project, TimeSignature, TrackId};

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
        let placed = ClipPlacement { clip: ClipId(1), start_tick: 3 * BAR };

        assert_eq!(placed.to_timeline(0), 3 * BAR);
        assert_eq!(placed.to_timeline(BEAT), 3 * BAR + BEAT);
    }

    #[test]
    fn a_timeline_tick_maps_back_to_the_clip_only_inside_it() {
        let placed = ClipPlacement { clip: ClipId(1), start_tick: 3 * BAR };
        let length = 2 * BAR;

        assert_eq!(placed.to_clip(3 * BAR, length), Some(0));
        assert_eq!(placed.to_clip(5 * BAR - 1, length), Some(2 * BAR - 1));
        assert_eq!(placed.to_clip(3 * BAR - 1, length), None, "before the clip starts");
        assert_eq!(placed.to_clip(5 * BAR, length), None, "at the clip's end");
    }

    #[test]
    fn a_clip_at_tick_zero_maps_ticks_as_they_are() {
        let placed = ClipPlacement { clip: ClipId(1), start_tick: 0 };

        assert_eq!(placed.to_timeline(BEAT), BEAT);
        assert_eq!(placed.to_clip(BEAT, BAR), Some(BEAT));
    }

    #[test]
    fn a_timeline_tick_maps_into_the_clip_as_far_as_any_reach_given_even_past_its_end() {
        let placed = ClipPlacement { clip: ClipId(1), start_tick: 3 * BAR };

        assert_eq!(placed.to_clip(13 * BAR, u64::MAX), Some(10 * BAR));
        assert_eq!(placed.to_clip(3 * BAR - 1, u64::MAX), None, "before the clip starts");
    }

    #[test]
    fn notes_are_a_midi_clips_notes_in_id_order() {
        let clip = Clip::midi(BAR, vec![note(C4, 0), note(E4, BEAT)]);

        assert_eq!(clip.notes(), &[(NoteId(1), note(C4, 0)), (NoteId(2), note(E4, BEAT))]);
    }

    #[test]
    fn a_change_through_notes_mut_is_what_notes_shows() {
        let mut clip = Clip::midi(BAR, vec![note(C4, 0), note(E4, BEAT)]);

        clip.notes_mut()[0].1.pitch = D4;
        clip.notes_mut().retain(|(id, _)| *id != NoteId(2));

        assert_eq!(clip.notes(), &[(NoteId(1), note(D4, 0))]);
    }

    #[test]
    fn a_note_added_after_one_is_restored_gets_an_id_above_it() {
        let mut clip = Clip::midi(BAR, vec![note(C4, 0), note(E4, BEAT)]);

        clip.restore_note(NoteId(5), note(D4, 2 * BEAT));

        assert_eq!(clip.insert_note(note(C4, 3 * BEAT)), NoteId(6));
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

        let added = p.apply(Command::AddNote { track, pitch: c_sharp, start_tick: 0, duration_ticks: BEAT, velocity: 100 });

        assert!(added.is_ok(), "{added:?}");
        assert_eq!(p.timeline_notes()[0].pitch, c_sharp);
    }
}

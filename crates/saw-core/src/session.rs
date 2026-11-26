//! A working session: the project, its undo history and the one pending
//! proposal. Everything that changes the music goes through here, which is
//! what lets a proposal stay an overlay until it is accepted.

use std::fmt;

use crate::notation::{SettingInWords, bars};
use crate::{
    Command, CommandError, History, Key, MAX_BARS, Note, NoteRef, NotesError, Project, RegionError, SOUNDS, Sound,
    REST_VOLUME, TimelineNote, Track, TrackId,
    TrackSetting, Transform, TransformError, TransformTarget,
};

/// The most variations one proposal holds: one for each of the keys 1 to 9.
pub const MAX_VARIATIONS: usize = 9;

/// What a variation would do to one track: on `track`, the notes `removed`
/// go and `added` come, all within `[start_tick, end_tick)`. (A write
/// replaces every note that starts there; a transform, only the notes it
/// was given.)
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub track: TrackId,
    pub start_tick: u64,
    pub end_tick: u64,
    /// The notes it would take away.
    pub removed: Vec<NoteRef>,
    /// The notes it would put in, at absolute start ticks.
    pub added: Vec<Note>,
}

impl Part {
    /// This track's share of the edit, as commands.
    fn commands(&self) -> Vec<Command> {
        let mut commands = Vec::new();
        if !self.removed.is_empty() {
            commands.push(Command::DeleteNotes {
                notes: self.removed.clone(),
            });
        }
        commands.extend(self.added.iter().map(|n| Command::AddNote {
            track: self.track,
            pitch: n.pitch,
            start_tick: n.start_tick,
            duration_ticks: n.duration_ticks,
            velocity: n.velocity,
        }));
        commands
    }
}

/// One way a proposal could go: what it would do to each track it changes.
/// Nothing here says who or what produced it.
#[derive(Debug, Clone, PartialEq)]
pub struct Variation {
    /// A short name to tell the variations apart.
    pub label: String,
    /// What it would do, track by track: never empty, and no track twice.
    pub parts: Vec<Part>,
}

impl Variation {
    /// A variation that changes one track.
    pub(crate) fn of(label: String, part: Part) -> Variation {
        Variation { label, parts: vec![part] }
    }

    /// The edit as commands: one batch, so one undo step.
    fn commands(&self) -> Vec<Command> {
        self.parts.iter().flat_map(Part::commands).collect()
    }
}

/// An edit an AI has proposed and nobody has accepted yet: one or more
/// variations, of which one is selected. The selected one is what is shown,
/// heard and applied on accept.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    /// Distinct for every proposal in a session.
    pub id: u32,
    /// Never empty.
    pub variations: Vec<Variation>,
    /// Index into `variations`.
    pub selected: usize,
}

impl Proposal {
    /// The selected variation.
    pub fn chosen(&self) -> &Variation {
        &self.variations[self.selected]
    }

    fn position_of(&self, label: &str) -> Option<usize> {
        self.variations.iter().position(|v| v.label == label)
    }

    fn is_full(&self) -> bool {
        self.variations.len() >= MAX_VARIATIONS
    }
}

/// A request to write notes: replace the notes on the track named `track`
/// that start in bars `start_bar..=end_bar` with those in `notes` (text, one
/// per line, as `read_region` lists them).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotesWrite<'a> {
    pub track: &'a str,
    pub start_bar: u32,
    pub end_bar: u32,
    pub notes: &'a str,
    /// A label, when this is one of several alternatives. Without one (or
    /// with a blank one) the write is a proposal on its own.
    pub variation: Option<&'a str>,
    /// The proposal a labelled write should join, if it is still open.
    pub into: Option<u32>,
}

impl<'a> NotesWrite<'a> {
    /// A plain write: a proposal on its own, with no alternatives.
    pub fn new(track: &'a str, start_bar: u32, end_bar: u32, notes: &'a str) -> Self {
        Self {
            track,
            start_bar,
            end_bar,
            notes,
            variation: None,
            into: None,
        }
    }
}

const PLAIN: &str = "";

fn given_label(variation: Option<&str>) -> Option<&str> {
    variation.map(str::trim).filter(|label| !label.is_empty())
}

enum KindMismatch {
    PlainAmongVariations { labels: Vec<String> },
    LabelledBesidePlain,
}

fn of_a_kind(open: &Proposal, label: &str) -> Result<(), KindMismatch> {
    let labels: Vec<String> = open.variations.iter().map(|v| v.label.clone()).filter(|label| label != PLAIN).collect();
    match (label == PLAIN, labels.is_empty()) {
        (true, false) => Err(KindMismatch::PlainAmongVariations { labels }),
        (false, true) => Err(KindMismatch::LabelledBesidePlain),
        _ => Ok(()),
    }
}

impl From<KindMismatch> for WriteError {
    fn from(mismatch: KindMismatch) -> Self {
        match mismatch {
            KindMismatch::PlainAmongVariations { labels } => WriteError::PlainAmongVariations { labels },
            KindMismatch::LabelledBesidePlain => WriteError::VariationBesidePlain,
        }
    }
}

impl From<KindMismatch> for CopyError {
    fn from(mismatch: KindMismatch) -> Self {
        match mismatch {
            KindMismatch::PlainAmongVariations { labels } => CopyError::AmongVariations { labels },
            KindMismatch::LabelledBesidePlain => CopyError::BesidePlain,
        }
    }
}

struct Refusal {
    position: String,
    reason: CommandError,
}

impl From<Refusal> for WriteError {
    fn from(Refusal { position, reason }: Refusal) -> Self {
        WriteError::Refused { position, reason }
    }
}

impl From<Refusal> for TransformError {
    fn from(Refusal { position, reason }: Refusal) -> Self {
        TransformError::Refused { position, reason }
    }
}

/// Which side of an open proposal is being heard: the A/B of auditioning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hearing {
    /// A: the project as it is.
    Original,
    /// B: the project as it would be if the proposal were accepted.
    Proposal,
}

const NOTHING_CHANGED: &str = "nothing was changed: ";

fn quoted(names: &[String]) -> String {
    names.iter().map(|name| format!("\"{name}\"")).collect::<Vec<_>>().join(", ")
}

fn bars_long(length_bars: u32) -> String {
    match length_bars {
        1 => "1 bar".to_string(),
        many => format!("{many} bars"),
    }
}

fn on_which_track(track: Option<&str>) -> String {
    track.map_or("on any track".to_string(), |name| format!("on the track \"{name}\""))
}

fn muted_in_words(muted: bool) -> &'static str {
    if muted { "muted" } else { "not muted" }
}

fn soloed_in_words(soloed: bool) -> &'static str {
    if soloed { "soloed" } else { "not soloed" }
}

fn sounds_in_words() -> String {
    SOUNDS.iter().map(|sound| format!("{} ({})", sound.id(), sound.track_name())).collect::<Vec<_>>().join(", ")
}

/// Why notes could not be written as a proposal. Messages are written for
/// the model, so it can correct the call and try again.
#[derive(Debug, Clone, PartialEq)]
pub enum WriteError {
    UnknownTrack { name: String, known: Vec<String> },
    Region(RegionError),
    Notes(NotesError),
    /// Notes (as positions) that start outside the bars being replaced.
    OutsideBars { positions: Vec<String>, bars: String },
    /// The project would refuse the note at `position`.
    Refused { position: String, reason: CommandError },
    /// The bars reach beyond the end of the project.
    BeyondProject { bars: String, length_bars: u32 },
    /// No notes were given and none start in those bars: there is nothing to propose.
    NothingToChange { bars: String },
    /// The proposal already holds as many variations as it can.
    TooManyVariations { max: usize },
    /// A write with no label was to join an open set of variations, which
    /// have these `labels`.
    PlainAmongVariations { labels: Vec<String> },
    /// A write with a label was to join an open proposal that is a single
    /// change, with no variations.
    VariationBesidePlain,
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WriteError::UnknownTrack { name, known } => write!(f, "there is no track named \"{name}\". Tracks: {}.", quoted(known)),
            WriteError::Region(e) => write!(f, "{e}"),
            WriteError::Notes(e) => write!(f, "{e}"),
            WriteError::OutsideBars { positions, bars } => write!(
                f,
                "nothing was written: every note must start in {bars}, the bars being replaced, \
                 but these do not: {}. Widen the range or move the notes.",
                positions.join(", ")
            ),
            WriteError::Refused { position, reason } => write!(
                f,
                "nothing was written: the note at {position} cannot be placed ({reason}). \
                 Notes can only go where the track has a clip."
            ),
            WriteError::BeyondProject { bars, length_bars } => write!(
                f,
                "nothing was written: {bars} reaches beyond the end of the project, which is {} long. \
                 Write within it, or make the project longer first.",
                bars_long(*length_bars)
            ),
            WriteError::PlainAmongVariations { labels } => write!(
                f,
                "nothing was written: the open proposal offers variations ({}), and this write has no variation \
                 label. To add to them, give it the label of the variation it belongs to (write it once for each \
                 variation that should have it), or a new label for one more variation. To replace them all with a \
                 single change, call again with extend false as the first write of your answer.",
                quoted(labels)
            ),
            WriteError::VariationBesidePlain => write!(
                f,
                "nothing was written: the open proposal is a single change with no variations, and this write has a \
                 variation label. To add to it, write with variation null. To offer variations in its place, start \
                 again: label every write, the first of them with extend false as the first write of your answer."
            ),
            WriteError::TooManyVariations { max } => write!(
                f,
                "nothing was written: the proposal already has {max} variations, the most it can hold. \
                 Reuse an existing label to replace one of them."
            ),
            WriteError::NothingToChange { bars } => write!(
                f,
                "nothing was written: no notes were given and no notes start in {bars}, so there is nothing to change."
            ),
        }
    }
}

impl std::error::Error for WriteError {}

/// Project settings to change in one go (the AI's `set_project` tool).
/// `None` leaves a setting as it is.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ProjectSettings {
    pub length_bars: Option<u32>,
    /// The first and last bar to loop, counted from 1, the last included.
    pub loop_bars: Option<(u32, u32)>,
    pub tempo_bpm: Option<f64>,
    pub key: Option<KeyChange>,
}

impl ProjectSettings {
    fn asks_nothing(&self) -> bool {
        self.length_bars.is_none() && self.loop_bars.is_none() && self.tempo_bpm.is_none() && self.key.is_none()
    }
}

/// What to do about the project's key: put it in one, or in none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyChange {
    Set(Key),
    Clear,
}

impl KeyChange {
    fn key(self) -> Option<Key> {
        match self {
            KeyChange::Set(key) => Some(key),
            KeyChange::Clear => None,
        }
    }
}

const ROOM_MADE_TO_WRITE: &str = "Room made to write up to the end of the project";

fn length_that_will_stand(bars: u32) -> Result<Command, SettingsError> {
    if !(1..=MAX_BARS).contains(&bars) {
        return Err(SettingsError::Refused(CommandError::BadLength { bars }));
    }
    Ok(Command::SetLength { bars })
}

fn is_run_of_bars_within(first: u32, last: u32, length_bars: u32) -> bool {
    1 <= first && first <= last && last <= length_bars
}

/// What a settings change did.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsChange {
    /// The undo step it made (see `Session::undo_step`).
    pub step: u64,
    /// Each setting that is different now, as "before → after", for people to read.
    pub changes: Vec<String>,
    /// Whether an open proposal had to go because it reached past the new end.
    pub proposal_discarded: bool,
}

/// Why settings were not changed. Worded for the model that asked.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsError {
    /// No setting was given at all.
    NothingAsked,
    /// The loop is not a run of bars inside a project `length_bars` long.
    BadLoopBars { first: u32, last: u32, length_bars: u32 },
    /// A value is outside what the project allows.
    Refused(CommandError),
    /// The project already has every setting asked for.
    AlreadySo,
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(NOTHING_CHANGED)?;
        match self {
            SettingsError::NothingAsked => write!(f, "give at least one of the length, the loop, the tempo and the key"),
            SettingsError::BadLoopBars { first, last, length_bars } => write!(
                f,
                "the loop must run from one bar to the same or a later bar, within bars 1 to {length_bars} \
                 (got {first} to {last}). Make the project longer in the same call if the loop should reach further."
            ),
            SettingsError::Refused(reason) => write!(f, "{reason}"),
            SettingsError::AlreadySo => write!(f, "the project already has those settings"),
        }
    }
}

impl std::error::Error for SettingsError {}

/// A request to copy bars: the notes that start in bars
/// `from_start_bar..=from_end_bar` are put again from `to_start_bar` on,
/// `times` times back to back, in place of what starts there. On the track
/// named `track`, or with none named on every track. What Duplicate and
/// copy and paste are to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarsCopy<'a> {
    pub track: Option<&'a str>,
    pub from_start_bar: u32,
    pub from_end_bar: u32,
    pub to_start_bar: u32,
    pub times: u32,
    /// A label, when the copy belongs to one of several alternatives (see `NotesWrite`).
    pub variation: Option<&'a str>,
    /// The proposal the copy should join, if it is still open. Its notes
    /// (those of the variation named) can then be copied as if they were
    /// already in the music.
    pub into: Option<u32>,
}

/// What a copy of bars came to, for telling the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarsCopied {
    /// The proposal it is in.
    pub id: u32,
    /// The bars copied to, in words: "bars 5 to 16".
    pub to: String,
    /// Each track that had notes to copy, by name, with how many notes were put there.
    pub filled: Vec<(String, usize)>,
    /// The tracks, by name, with nothing to copy but notes where the copy went: those bars are cleared.
    pub cleared: Vec<String>,
    /// How many notes, in the music or only proposed, give way to the copy.
    pub replaced: usize,
}

/// Why bars were not copied. Worded for the model that asked.
#[derive(Debug, Clone, PartialEq)]
pub enum CopyError {
    UnknownTrack { name: String, known: Vec<String> },
    Region(RegionError),
    /// `times` was 0.
    NoTimes,
    /// The copies would land on the bars being copied: `from` and `to` are those bars, in words.
    OntoItself { from: String, to: String },
    /// The copies would reach beyond the end of the project.
    BeyondProject { to: String, length_bars: u32 },
    /// The bars to copy reach beyond the end of the project.
    FromBeyondProject { from: String, length_bars: u32 },
    /// No notes start in the bars to copy, and none where they would go, on
    /// `track` (on any track, for none).
    NothingToCopy { from: String, to: String, track: Option<String> },
    /// A copy with no label was to join an open set of variations, which have these `labels`.
    AmongVariations { labels: Vec<String> },
    /// A copy with a label was to join an open proposal that is a single change.
    BesidePlain,
    /// The proposal could not take it (see `WriteError`).
    Proposal(WriteError),
}

impl fmt::Display for CopyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CopyError::UnknownTrack { name, known } => {
                write!(f, "nothing was copied: there is no track named \"{name}\". The tracks are: {}.", quoted(known))
            }
            CopyError::Region(e) => write!(f, "nothing was copied: {e}"),
            CopyError::NoTimes => write!(f, "nothing was copied: times must be at least 1 (copy the bars at least once)"),
            CopyError::OntoItself { from, to } => write!(
                f,
                "nothing was copied: the copies would land on the bars being copied ({from} copied to {to}). Copy to \
                 bars that start after the last bar copied, or end before the first."
            ),
            CopyError::BeyondProject { to, length_bars } => write!(
                f,
                "nothing was copied: the copies would fill {to}, but the project is {} long. Make it \
                 longer with set_project first, or copy fewer times.",
                bars_long(*length_bars)
            ),
            CopyError::FromBeyondProject { from, length_bars } => write!(
                f,
                "nothing was copied: {from} cannot be copied, because the project is {} long. Copy \
                 bars that are in the project.",
                bars_long(*length_bars)
            ),
            CopyError::NothingToCopy { from, to, track } => write!(
                f,
                "nothing was copied: no notes start in {from} {}, and none in {to} where they would go, so \
                 there is nothing to copy or to clear. (Notes that are only proposed are copied by a call that \
                 joins their proposal: one made in the same answer, or with extend true.)",
                on_which_track(track.as_deref())
            ),
            CopyError::AmongVariations { labels } => write!(
                f,
                "nothing was copied: the open proposal offers variations ({}), and this copy has no variation label. \
                 Give it the label of the variation whose notes it should copy (copy once for each variation that \
                 should have it).",
                quoted(labels)
            ),
            CopyError::BesidePlain => write!(
                f,
                "nothing was copied: the open proposal is a single change with no variations, and this copy has a \
                 variation label. Copy with variation null to add to it."
            ),
            CopyError::Proposal(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for CopyError {}

struct CopySpan {
    from_ticks: (u64, u64),
    to_ticks: (u64, u64),
    from: String,
    to: String,
    times: u32,
}

impl CopySpan {
    fn copies_of(&self, notes: &[TimelineNote]) -> Vec<Note> {
        let (from_start, from_end) = self.from_ticks;
        let stretch = from_end - from_start;
        (0..u64::from(self.times))
            .flat_map(|time| {
                let shift = self.to_ticks.0 + time * stretch;
                notes.iter().map(move |n| Note::new(n.pitch, n.start_tick - from_start + shift, n.duration_ticks, n.velocity))
            })
            .collect()
    }
}

struct CopiedPart {
    part: Part,
    name: String,
    replaced: usize,
}

impl CopiedPart {
    fn filled(&self) -> Option<(String, usize)> {
        (!self.part.added.is_empty()).then(|| (self.name.clone(), self.part.added.len()))
    }
}

fn last_bar_copied_to(copy: &BarsCopy) -> u32 {
    let bars_each = copy.from_end_bar - copy.from_start_bar + 1;
    copy.to_start_bar.saturating_add(bars_each.saturating_mul(copy.times)).saturating_sub(1)
}

fn spans_overlap((a_start, a_end): (u64, u64), (b_start, b_end): (u64, u64)) -> bool {
    a_start < b_end && b_start < a_end
}

fn notes_starting_in(notes: &[TimelineNote], track: TrackId, (start, end): (u64, u64)) -> Vec<TimelineNote> {
    notes.iter().filter(|n| n.track == track && (start..end).contains(&n.start_tick)).copied().collect()
}

/// A change to how a track is heard, as the model asks for one: the track
/// by its name, and any of its mute, solo and volume (none for one left as
/// it is). The volume is a percentage of the fader: 100 is its top, where
/// the track plays as written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MixChange<'a> {
    pub track: &'a str,
    pub muted: Option<bool>,
    pub soloed: Option<bool>,
    pub volume_percent: Option<u8>,
}

const FADER_TOP_PERCENT: u8 = 100;

impl MixChange<'_> {
    fn asks_nothing(&self) -> bool {
        self.muted.is_none() && self.soloed.is_none() && self.volume_percent.is_none()
    }

    fn too_loud(&self) -> Option<u8> {
        self.volume_percent.filter(|percent| *percent > FADER_TOP_PERCENT)
    }
}

fn mix_settings(change: &MixChange, was_percent: u8) -> Vec<(TrackSetting, String)> {
    [
        change.muted.map(|on| (TrackSetting::Muted(on), mute_said(on).to_string())),
        change.soloed.map(|on| (TrackSetting::Soloed(on), solo_said(on).to_string())),
        change
            .volume_percent
            .filter(|percent| *percent != was_percent)
            .map(|percent| (volume_setting(percent), format!("volume {was_percent}% → {percent}%"))),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn mute_said(on: bool) -> &'static str {
    if on { "muted" } else { "unmuted" }
}

fn solo_said(on: bool) -> &'static str {
    if on { "soloed" } else { "no longer soloed" }
}

fn volume_setting(percent: u8) -> TrackSetting {
    TrackSetting::Volume(f32::from(percent) / f32::from(FADER_TOP_PERCENT) * REST_VOLUME)
}

/// Why a track's mix was not changed. Worded for the model that asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MixError {
    UnknownTrack { name: String, known: Vec<String> },
    /// None of mute, solo and volume was given.
    NothingAsked,
    /// The volume is more than the top of the fader.
    BadVolume { percent: u8 },
    /// The track is already set as asked: this is how it is set.
    AlreadySo { muted: bool, soloed: bool, volume_percent: u8 },
}

impl fmt::Display for MixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(NOTHING_CHANGED)?;
        match self {
            MixError::UnknownTrack { name, known } => {
                write!(f, "there is no track named \"{name}\". The tracks are: {}.", quoted(known))
            }
            MixError::NothingAsked => write!(f, "give at least one of muted, soloed and volume"),
            MixError::BadVolume { percent } => write!(
                f,
                "a track's volume is from 0 (silent) to 100 (the top of its fader, where it plays as written), not \
                 {percent}. A track cannot be made louder than written: turn the others down."
            ),
            MixError::AlreadySo {
                muted,
                soloed,
                volume_percent,
            } => write!(
                f,
                "the track is already set that way: it is {}, {}, at volume {volume_percent}. (If it cannot be heard \
                 and is not muted, another track is soloed.)",
                muted_in_words(*muted),
                soloed_in_words(*soloed)
            ),
        }
    }
}

impl std::error::Error for MixError {}

/// A change to the tracks as the model asks for one: a track by its name,
/// a sound by its word ("bass"), as the model is given them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrackChange<'a> {
    /// Add a track that plays `sound`, called `name`, or with none given
    /// named for its sound as a track added by hand is ("Bass", "Bass 2").
    Add { name: Option<&'a str>, sound: &'a str },
    /// Copy the track `track`, notes and all, as a track straight after
    /// it called `name`, or with none given named after the original
    /// ("Bass copy", "Bass copy 2").
    Duplicate { track: &'a str, name: Option<&'a str> },
    /// Call the track `track` `name`.
    Rename { track: &'a str, name: &'a str },
    /// Take the track `track` away, with its notes.
    Delete { track: &'a str },
    /// Have the track `track` play `sound`.
    SetSound { track: &'a str, sound: &'a str },
}

/// Why the tracks were not changed. Worded for the model that asked, with
/// what there is to choose from.
#[derive(Debug, Clone, PartialEq)]
pub enum TrackChangeError {
    /// There is no track called `name`; `known` are the tracks there are.
    UnknownTrack { name: String, known: Vec<String> },
    /// There is no sound whose word is `word`.
    UnknownSound { word: String },
    /// Another track is called `name` already; `known` are the tracks there are.
    NameTaken { name: String, known: Vec<String> },
    /// The track to delete, `name`, is the only one.
    LastTrack { name: String },
    /// The track has notes, and the sound asked for is the drum kit, or
    /// the track's own is: its notes would mean something else.
    HasNotes,
    /// The project refused it for another reason.
    Refused(CommandError),
    /// The track is already as asked.
    AlreadySo,
}

impl fmt::Display for TrackChangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(NOTHING_CHANGED)?;
        match self {
            TrackChangeError::UnknownTrack { name, known } => {
                write!(f, "there is no track named \"{name}\". The tracks are: {}.", quoted(known))
            }
            TrackChangeError::UnknownSound { word } => {
                write!(f, "there is no sound \"{word}\". The sounds are: {}.", sounds_in_words())
            }
            TrackChangeError::NameTaken { name, known } => write!(
                f,
                "there is already a track called \"{name}\". The tracks are: {}. Choose a name none of them has.",
                quoted(known)
            ),
            TrackChangeError::LastTrack { name } => write!(
                f,
                "\"{name}\" is the only track, and a project keeps at least one. Add the track that is wanted first, \
                 or change what this one plays."
            ),
            TrackChangeError::HasNotes => write!(
                f,
                "a track that has notes cannot be changed to or from the drum kit: its notes would mean something \
                 else. Add a new track with the sound that is wanted, and leave this one as it is."
            ),
            TrackChangeError::Refused(reason) => write!(f, "{reason}"),
            TrackChangeError::AlreadySo => write!(f, "the track is already as asked"),
        }
    }
}

impl std::error::Error for TrackChangeError {}

struct TrackStep {
    command: Command,
    card: String,
}

fn sound_called(word: &str) -> Result<Sound, TrackChangeError> {
    Sound::with_id(word).ok_or_else(|| TrackChangeError::UnknownSound { word: word.to_string() })
}

fn all_notes_on(project: &Project, track: &Track) -> usize {
    track
        .placements
        .iter()
        .filter_map(|placed| project.clip(placed.clip))
        .map(|clip| clip.notes().len())
        .sum()
}

fn duplicated_with(notes: usize) -> String {
    match notes {
        0 => "it has no notes".to_string(),
        1 => "with its 1 note".to_string(),
        many => format!("with its {many} notes"),
    }
}

fn deleted_card(name: &str, notes: usize) -> String {
    match notes {
        0 => format!("Deleted the track \"{name}\", which had no notes"),
        1 => format!("Deleted the track \"{name}\" and its 1 note"),
        many => format!("Deleted the track \"{name}\" and its {many} notes"),
    }
}

#[derive(Debug)]
pub struct Session {
    project: Project,
    history: History,
    proposal: Option<Proposal>,
    /// The side being heard while `proposal` is open; `Original` otherwise.
    hearing: Hearing,
    next_proposal_id: u32,
    /// Where the undo history stood when the project was last saved, opened or made.
    saved_at: SavePoint,
    /// How many times a setting that is not an undo step has been changed.
    settings_changes: u64,
}

/// How a session's project stood at some moment, as far as saving goes: the
/// undo step that was the latest one (none, before the first), and how many
/// times a setting that is not an undo step had been changed. Step ids are
/// never reused and that count only grows, so a session is back at a point
/// exactly when its latest step is that one again and no such setting has
/// changed since.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavePoint {
    step: Option<u64>,
    settings_changes: u64,
}

impl Session {
    pub fn new(project: Project) -> Self {
        Self {
            project,
            history: History::new(),
            proposal: None,
            hearing: Hearing::Original,
            next_proposal_id: 1,
            saved_at: SavePoint {
                step: None,
                settings_changes: 0,
            },
            settings_changes: 0,
        }
    }

    /// Where the undo history stands now. Taken together with the copy of
    /// the project that is about to be written to disk.
    pub fn save_point(&self) -> SavePoint {
        SavePoint {
            step: self.history.undo_step_id(),
            settings_changes: self.settings_changes,
        }
    }

    /// Give `track` a setting of how it is heard or shown (see `mix`): at
    /// once, round the undo history, and without touching an open proposal.
    /// Returns whether it changed anything; if it did, the project has a
    /// change to save that undo cannot take back.
    pub fn set_track_setting(&mut self, track: TrackId, setting: TrackSetting) -> Result<bool, CommandError> {
        let changed = self.project.set_track_setting(track, setting)?;
        self.settings_changes += u64::from(changed);
        Ok(changed)
    }

    /// Set a track's mute, solo and volume as the model asks (see
    /// `MixChange`): all of what is asked, or none of it. As when the user
    /// sets them, it takes effect at once, is saved with the project, and is
    /// not an undo step. Returns what changed, a line for each.
    pub fn mix_track(&mut self, change: MixChange) -> Result<Vec<String>, MixError> {
        let track = self.track_or(change.track, |name, known| MixError::UnknownTrack { name, known })?;
        let (id, was_percent) = (track.id, track.volume_percent());
        let as_it_is = MixError::AlreadySo {
            muted: track.muted,
            soloed: track.soloed,
            volume_percent: was_percent,
        };
        if change.asks_nothing() {
            return Err(MixError::NothingAsked);
        }
        if let Some(percent) = change.too_loud() {
            return Err(MixError::BadVolume { percent });
        }
        let done = self.apply_mix(id, change.track, mix_settings(&change, was_percent));
        if done.is_empty() { Err(as_it_is) } else { Ok(done) }
    }

    fn apply_mix(&mut self, id: TrackId, name: &str, settings: Vec<(TrackSetting, String)>) -> Vec<String> {
        settings
            .into_iter()
            .filter_map(|(setting, said)| {
                let changed = self.set_track_setting(id, setting).expect("the track is there and the volume is one a fader has");
                changed.then(|| format!("\"{name}\" {said}"))
            })
            .collect()
    }

    /// Set whether any track's notes are drawn behind another's, as
    /// `set_track_setting` sets a track's. Returns whether it changed anything.
    pub fn set_others_shown(&mut self, shown: bool) -> bool {
        let changed = self.project.set_others_shown(shown);
        self.settings_changes += u64::from(changed);
        changed
    }

    /// Record that the project as it stood at `point` is what is on disk.
    /// The point is taken before the write and marked after it, so an edit
    /// made in between stays unsaved.
    pub fn mark_saved(&mut self, point: SavePoint) {
        self.saved_at = point;
    }

    /// Whether the project differs from what was last saved (or, if it never
    /// was, from how it was opened or made). It follows the undo history:
    /// undoing or redoing back to the saved step is being saved again,
    /// unless a setting that is not an undo step has changed since. An open
    /// proposal is not part of the project and does not count.
    pub fn has_unsaved_changes(&self) -> bool {
        self.save_point() != self.saved_at
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// The proposal waiting to be accepted or rejected, if any.
    pub fn proposal(&self) -> Option<&Proposal> {
        self.proposal.as_ref()
    }

    /// What the model is told alongside each question: the project facts,
    /// the selected notes, the tracks, and any proposal of its own that is
    /// still open, so it can add to it or replace it knowingly.
    ///
    /// `showing` is the track the user has in the editor, if the app says.
    pub fn chat_context(&self, selection: &[NoteRef], showing: Option<TrackId>) -> String {
        let mut text = self.project.describe_selection(selection);
        text.push_str(&self.project.tracks_in_words(showing));
        let Some(proposal) = &self.proposal else {
            return text;
        };
        text.push_str("A change you proposed is still open: it has not been accepted or rejected, and the music is unchanged.");
        let changed: Vec<String> = proposal
            .chosen()
            .parts
            .iter()
            .filter_map(|part| self.project.tracks().iter().find(|t| t.id == part.track))
            .map(|track| format!("\"{}\"", track.name))
            .collect();
        match changed.as_slice() {
            [] => {}
            [only] => text.push_str(&format!(" It changes the track {only}.")),
            [first @ .., last] => text.push_str(&format!(" It changes the tracks {} and {last}.", first.join(", "))),
        }
        if proposal.variations.iter().all(|v| !v.label.is_empty()) {
            let labels: Vec<String> = proposal.variations.iter().map(|v| format!("\"{}\"", v.label)).collect();
            text.push_str(&format!(
                " It offers variations {}; the user has selected \"{}\".",
                labels.join(", "),
                proposal.chosen().label
            ));
        }
        text.push('\n');
        text
    }

    /// Which side is being heard. Always the original with no proposal open.
    pub fn hearing(&self) -> Hearing {
        self.hearing
    }

    /// Choose which side to hear, and return the side now heard. Changes
    /// neither the project nor the undo history. With no proposal open there
    /// is only the original, whatever is asked for.
    pub fn hear(&mut self, side: Hearing) -> Hearing {
        if self.proposal.is_some() {
            self.hearing = side;
        }
        self.hearing
    }

    /// Flip between hearing the original and the proposal, and return the
    /// side now heard. Like `hear`, it changes nothing else.
    pub fn toggle_hearing(&mut self) -> Hearing {
        self.hear(match self.hearing {
            Hearing::Original => Hearing::Proposal,
            Hearing::Proposal => Hearing::Original,
        })
    }

    /// What should sound: the project, or, while the proposal is being
    /// heard, the project as the proposal would leave it. The engine plays
    /// this, so an audition goes through the same path as everything else.
    pub fn audible(&self) -> Project {
        let mut audible = self.project.clone();
        if let (Hearing::Proposal, Some(proposal)) = (self.hearing, &self.proposal) {
            for command in proposal.chosen().commands() {
                // Checked when the variation was written; if the project has
                // somehow moved on, the original is the honest thing to play.
                if audible.apply(command).is_err() {
                    return self.project.clone();
                }
            }
        }
        audible
    }

    /// Drop the open proposal, and with it the audition.
    fn close_proposal(&mut self) -> Option<Proposal> {
        self.hearing = Hearing::Original;
        self.proposal.take()
    }

    /// Reject the open proposal ahead of a step made of `commands`: it was
    /// written against the notes as they were. A step that only changes the
    /// project's settings (loop, tempo, length, key, a track's name) leaves them alone, so the
    /// proposal stays: looping a few bars is how a proposal is auditioned.
    /// (A new length may still cut it off: `close_proposal_if_cut_off`.)
    fn close_proposal_unless_the_notes_are_left_alone(&mut self, commands: Option<&[Command]>) {
        let notes_left_alone = commands.is_some_and(|c| !c.is_empty() && c.iter().all(Command::leaves_the_notes_alone));
        if !notes_left_alone {
            self.close_proposal();
        }
    }

    /// Reject the open proposal if the project no longer reaches the end of
    /// the bars it was written for (the project was shortened under it).
    /// Returns whether it did.
    fn close_proposal_if_cut_off(&mut self) -> bool {
        let end = self.project.length_ticks();
        let cut_off = self
            .proposal
            .as_ref()
            .is_some_and(|p| p.variations.iter().flat_map(|v| &v.parts).any(|part| part.end_tick > end));
        if cut_off {
            self.close_proposal();
        }
        cut_off
    }

    /// Apply a hand edit as one undo step. An open proposal is rejected
    /// first, unless the edit only changes settings and the proposal still
    /// fits in the project afterwards.
    pub fn edit(&mut self, commands: Vec<Command>) -> Result<Vec<NoteRef>, CommandError> {
        self.close_proposal_unless_the_notes_are_left_alone(Some(&commands));
        let touched = self.history.apply(&mut self.project, commands)?;
        self.close_proposal_if_cut_off();
        Ok(touched)
    }

    /// Undo the latest step. An open proposal is treated as `edit` treats it.
    pub fn undo(&mut self) -> Result<Option<Vec<NoteRef>>, CommandError> {
        let step = self.history.next_undo().map(<[Command]>::to_vec);
        self.close_proposal_unless_the_notes_are_left_alone(step.as_deref());
        let undone = self.history.undo(&mut self.project)?;
        self.close_proposal_if_cut_off();
        Ok(undone)
    }

    /// Redo the step undone last. An open proposal is treated as `edit` treats it.
    pub fn redo(&mut self) -> Result<Option<Vec<NoteRef>>, CommandError> {
        let step = self.history.next_redo().map(<[Command]>::to_vec);
        self.close_proposal_unless_the_notes_are_left_alone(step.as_deref());
        let redone = self.history.redo(&mut self.project)?;
        self.close_proposal_if_cut_off();
        Ok(redone)
    }

    /// The ids of the steps in effect (made and not undone), oldest first.
    /// The last is the one the next undo would undo.
    pub fn done_step_ids(&self) -> Vec<u64> {
        self.history.done_step_ids()
    }

    /// The id of the step the next redo would bring back, if there is one.
    pub fn redo_step_id(&self) -> Option<u64> {
        self.history.redo_step_id()
    }

    /// Undo step `id`, if it is the latest step. Returns whether it was:
    /// when something else has been done since (or it is already undone),
    /// nothing happens, so the caller never undoes someone else's work.
    pub fn undo_step(&mut self, id: u64) -> Result<bool, CommandError> {
        if self.history.undo_step_id() != Some(id) {
            return Ok(false);
        }
        self.undo().map(|undone| undone.is_some())
    }

    /// Change the length, the loop, the tempo and the key together, as one
    /// undo step, all or nothing. They are applied in that order, so a loop
    /// may name bars that only exist at the new length.
    ///
    /// An open proposal stays unless the new length cuts it off, as for a
    /// change of settings made by hand.
    pub fn set_project(&mut self, settings: ProjectSettings) -> Result<SettingsChange, SettingsError> {
        if settings.asks_nothing() {
            return Err(SettingsError::NothingAsked);
        }
        let commands = self.settings_commands(settings)?;
        let before = self.project.settings_in_words();
        let step = self.apply_as_new_step(commands)?;
        let proposal_discarded = self.close_proposal_if_cut_off();
        Ok(SettingsChange {
            step,
            changes: self.settings_changed_since(before),
            proposal_discarded,
        })
    }

    fn settings_commands(&self, settings: ProjectSettings) -> Result<Vec<Command>, SettingsError> {
        let length = settings.length_bars.map(length_that_will_stand).transpose()?;
        let length_after = settings.length_bars.unwrap_or(self.project.length_bars());
        let looping = settings.loop_bars.map(|bars| self.loop_command(bars, length_after)).transpose()?;
        let tempo = settings.tempo_bpm.map(|bpm| Command::SetTempo { bpm });
        let key = settings.key.map(|change| Command::SetKey { key: change.key() });
        Ok([length, looping, tempo, key].into_iter().flatten().collect())
    }

    fn loop_command(&self, (first, last): (u32, u32), length_bars: u32) -> Result<Command, SettingsError> {
        if !is_run_of_bars_within(first, last, length_bars) {
            return Err(SettingsError::BadLoopBars { first, last, length_bars });
        }
        let bar = self.project.time_signature().ticks_per_bar();
        Ok(Command::SetLoop {
            start_tick: (first as u64 - 1) * bar,
            end_tick: last as u64 * bar,
        })
    }

    fn apply_as_new_step(&mut self, commands: Vec<Command>) -> Result<u64, SettingsError> {
        let step_before = self.history.undo_step_id();
        self.history
            .apply(&mut self.project, commands)
            .map_err(SettingsError::Refused)?;
        match self.history.undo_step_id() {
            Some(step) if Some(step) != step_before => Ok(step),
            _ => Err(SettingsError::AlreadySo),
        }
    }

    fn settings_changed_since(&self, before: [SettingInWords; 4]) -> Vec<String> {
        let changes: Vec<String> = before
            .into_iter()
            .zip(self.project.settings_in_words())
            .filter(|(was, is)| was != is)
            .map(|(was, is)| was.changed_to(&is))
            .collect();
        if changes.is_empty() { vec![ROOM_MADE_TO_WRITE.to_string()] } else { changes }
    }

    /// Change the tracks as the model asks: at once, as one undo step, as
    /// the same change made by hand is. So an open proposal is rejected
    /// first, unless the change is only of a track's name.
    pub fn change_track(&mut self, change: TrackChange) -> Result<SettingsChange, TrackChangeError> {
        let step = self.track_step(change)?;
        self.check_on_a_copy(&step.command)?;
        self.make_track_step(step)
    }

    fn track_step(&self, change: TrackChange) -> Result<TrackStep, TrackChangeError> {
        match change {
            TrackChange::Add { name, sound } => self.adding_track(name, sound),
            TrackChange::Duplicate { track, name } => self.duplicating_track(track, name),
            TrackChange::Rename { track, name } => self.renaming_track(track, name),
            TrackChange::Delete { track } => self.deleting_track(track),
            TrackChange::SetSound { track, sound } => self.setting_sound(track, sound),
        }
    }

    fn adding_track(&self, name: Option<&str>, word: &str) -> Result<TrackStep, TrackChangeError> {
        let sound = sound_called(word)?;
        let name = name.map_or_else(|| self.project.next_track_name(sound.track_name()), |name| name.trim().to_string());
        let card = format!("Added the track \"{name}\" ({})", sound.track_name());
        Ok(TrackStep {
            command: Command::AddTrack { name, sound },
            card,
        })
    }

    fn duplicating_track(&self, of: &str, name: Option<&str>) -> Result<TrackStep, TrackChangeError> {
        let original = self.track_for_change(of)?;
        let name = name.map_or_else(|| self.project.next_copy_name(of), |name| name.trim().to_string());
        let with = duplicated_with(all_notes_on(&self.project, original));
        let card = format!("Duplicated the track \"{of}\" as \"{name}\" ({with})");
        Ok(TrackStep {
            command: Command::DuplicateTrack { track: original.id, name },
            card,
        })
    }

    fn renaming_track(&self, old: &str, name: &str) -> Result<TrackStep, TrackChangeError> {
        let track = self.track_for_change(old)?.id;
        Ok(TrackStep {
            command: Command::RenameTrack {
                track,
                name: name.to_string(),
            },
            card: format!("Renamed the track \"{old}\" to \"{}\"", name.trim()),
        })
    }

    fn deleting_track(&self, name: &str) -> Result<TrackStep, TrackChangeError> {
        let doomed = self.track_for_change(name)?;
        if self.project.tracks().len() == 1 {
            return Err(TrackChangeError::LastTrack { name: name.to_string() });
        }
        Ok(TrackStep {
            command: Command::RemoveTrack { track: doomed.id },
            card: deleted_card(name, all_notes_on(&self.project, doomed)),
        })
    }

    fn setting_sound(&self, name: &str, word: &str) -> Result<TrackStep, TrackChangeError> {
        let was = self.track_for_change(name)?;
        let now = sound_called(word)?;
        Ok(TrackStep {
            command: Command::SetTrackSound { track: was.id, sound: now },
            card: format!("The track \"{name}\" plays {} (it played {})", now.track_name(), was.sound.track_name()),
        })
    }

    fn track_or<E>(&self, name: &str, unknown: impl FnOnce(String, Vec<String>) -> E) -> Result<&Track, E> {
        self.project.track_called(name).map_err(|known| unknown(name.to_string(), known))
    }

    fn track_for_change(&self, name: &str) -> Result<&Track, TrackChangeError> {
        self.track_or(name, |name, known| TrackChangeError::UnknownTrack { name, known })
    }

    fn check_on_a_copy(&self, command: &Command) -> Result<(), TrackChangeError> {
        self.project.clone().apply(command.clone()).map_err(|reason| self.track_change_refusal(reason))?;
        if self.project.changes_nothing(command) {
            return Err(TrackChangeError::AlreadySo);
        }
        Ok(())
    }

    fn track_change_refusal(&self, reason: CommandError) -> TrackChangeError {
        match reason {
            CommandError::BadTrackName { name } if !name.trim().is_empty() => TrackChangeError::NameTaken {
                name: name.trim().to_string(),
                known: self.project.tracks().iter().map(|t| t.name.clone()).collect(),
            },
            CommandError::SoundChangeNeedsNoNotes { .. } => TrackChangeError::HasNotes,
            other => TrackChangeError::Refused(other),
        }
    }

    fn make_track_step(&mut self, step: TrackStep) -> Result<SettingsChange, TrackChangeError> {
        let had_proposal = self.proposal.is_some();
        self.edit(vec![step.command]).map_err(TrackChangeError::Refused)?;
        let undo_step = self.history.undo_step_id().ok_or(TrackChangeError::AlreadySo)?;
        Ok(SettingsChange {
            step: undo_step,
            changes: vec![step.card],
            proposal_discarded: had_proposal && self.proposal.is_none(),
        })
    }

    /// Propose what `write` asks for. The project is not changed.
    ///
    /// A write whose `into` names the open proposal joins it. A plain write
    /// joins a plain proposal (a transform's is one) as its part for the
    /// write's track, so that one proposal can change several tracks. A
    /// write with a `variation` label joins a set of labelled variations
    /// the same way within the variation of that label, or as a further
    /// variation if the label is new. Where the variation already has a
    /// part for that track the two become one: the new write has its bars,
    /// and what was proposed for other bars stays (so a long part can be
    /// written a stretch at a time). A plain write is not put among
    /// labelled variations, nor a labelled one beside a plain change: that
    /// is refused, with what to do. A write that names no open proposal
    /// starts a new one, in place of an open one, and that is the side
    /// then heard. A write that fails leaves everything, an open proposal
    /// included, as it was.
    pub fn write_notes(&mut self, write: NotesWrite) -> Result<&Proposal, WriteError> {
        let write = NotesWrite {
            variation: given_label(write.variation),
            ..write
        };
        let variation = self.variation_for(&write)?;
        self.propose(variation, write.into)
    }

    /// Propose what `copy` asks for (see `BarsCopy`), and say what it came
    /// to. The project is not changed. It joins the proposal `into` names as
    /// a write does, and a copy that cannot be made leaves everything as it
    /// was.
    pub fn copy_bars(&mut self, copy: BarsCopy) -> Result<BarsCopied, CopyError> {
        let label = given_label(copy.variation).unwrap_or(PLAIN);
        let tracks = self.tracks_to_copy(copy.track)?;
        let span = self.copy_span(&copy)?;
        let open = self.open_to_join(copy.into);
        if let Some(open) = open {
            of_a_kind(open, label)?;
        }
        let joined = open.and_then(|open| open.variations.iter().find(|v| v.label == label));
        let as_proposed = match joined {
            Some(variation) => self.with_variation_applied(variation).map_err(|reason| {
                CopyError::Proposal(WriteError::Refused {
                    position: String::new(),
                    reason,
                })
            })?,
            None => self.project.clone(),
        };
        let (proposed, there_now) = (as_proposed.timeline_notes(), self.project.timeline_notes());
        let copied: Vec<CopiedPart> = tracks
            .into_iter()
            .filter_map(|track| self.copied_part(track, &span, &proposed, &there_now))
            .collect();
        if copied.is_empty() {
            return Err(CopyError::NothingToCopy {
                from: span.from,
                to: span.to,
                track: copy.track.map(str::to_string),
            });
        }
        let replaced = copied.iter().map(|copied| copied.replaced).sum();
        let filled = copied.iter().filter_map(CopiedPart::filled).collect();
        let cleared = copied.iter().filter(|copied| copied.part.added.is_empty()).map(|copied| copied.name.clone()).collect();
        let parts = copied.into_iter().map(|copied| copied.part).collect();
        let variation = self
            .tried(Variation {
                label: label.to_string(),
                parts,
            })
            .map_err(|refusal| CopyError::Proposal(refusal.into()))?;
        let id = self.propose(variation, copy.into).map_err(CopyError::Proposal)?.id;
        Ok(BarsCopied {
            id,
            to: span.to,
            filled,
            cleared,
            replaced,
        })
    }

    fn tracks_to_copy(&self, track: Option<&str>) -> Result<Vec<TrackId>, CopyError> {
        let Some(name) = track else {
            return Ok(self.project.tracks().iter().map(|t| t.id).collect());
        };
        let named = self.track_or(name, |name, known| CopyError::UnknownTrack { name, known })?;
        Ok(vec![named.id])
    }

    fn copy_span(&self, copy: &BarsCopy) -> Result<CopySpan, CopyError> {
        if copy.times == 0 {
            return Err(CopyError::NoTimes);
        }
        let length_bars = self.project.length_bars();
        let from_ticks = self.project.bar_range(copy.from_start_bar, copy.from_end_bar).map_err(CopyError::Region)?;
        let from = bars(copy.from_start_bar, copy.from_end_bar);
        if copy.from_end_bar > length_bars {
            return Err(CopyError::FromBeyondProject { from, length_bars });
        }
        let to_end_bar = last_bar_copied_to(copy);
        let to_ticks = self.project.bar_range(copy.to_start_bar, to_end_bar).map_err(CopyError::Region)?;
        let to = bars(copy.to_start_bar, to_end_bar);
        if spans_overlap(from_ticks, to_ticks) {
            return Err(CopyError::OntoItself { from, to });
        }
        if to_end_bar > length_bars {
            return Err(CopyError::BeyondProject { to, length_bars });
        }
        Ok(CopySpan {
            from_ticks,
            to_ticks,
            from,
            to,
            times: copy.times,
        })
    }

    fn with_variation_applied(&self, variation: &Variation) -> Result<Project, CommandError> {
        let mut applied = self.project.clone();
        for command in variation.commands() {
            applied.apply(command)?;
        }
        Ok(applied)
    }

    fn copied_part(&self, track: TrackId, span: &CopySpan, proposed: &[TimelineNote], there_now: &[TimelineNote]) -> Option<CopiedPart> {
        let added = span.copies_of(&notes_starting_in(proposed, track, span.from_ticks));
        let removed: Vec<NoteRef> = notes_starting_in(there_now, track, span.to_ticks).iter().map(|n| n.id).collect();
        let giving_way_as_proposed = notes_starting_in(proposed, track, span.to_ticks).len();
        if added.is_empty() && giving_way_as_proposed == 0 && removed.is_empty() {
            return None;
        }
        let (start_tick, end_tick) = span.to_ticks;
        Some(CopiedPart {
            name: self.track_name(track),
            replaced: giving_way_as_proposed.max(removed.len()),
            part: Part {
                track,
                start_tick,
                end_tick,
                removed,
                added,
            },
        })
    }

    fn track_name(&self, id: TrackId) -> String {
        self.project.tracks().iter().find(|t| t.id == id).map_or(String::new(), |t| t.name.clone())
    }

    fn open_to_join(&self, into: Option<u32>) -> Option<&Proposal> {
        self.proposal.as_ref().filter(|open| Some(open.id) == into)
    }

    /// Put `variation` to the user: into the open proposal if `into` names
    /// it (see `write_notes` for how it joins), as a new proposal otherwise.
    /// A variation with no label is a plain change.
    fn propose(&mut self, variation: Variation, into: Option<u32>) -> Result<&Proposal, WriteError> {
        let Some(open) = self.open_to_join(into) else {
            return Ok(self.open_proposal(variation));
        };
        of_a_kind(open, &variation.label)?;
        let place = open.position_of(&variation.label);
        let to_place = self.variation_to_place(open, place, variation)?;
        Ok(self.place_variation(place, to_place))
    }

    fn variation_to_place(&self, open: &Proposal, place: Option<usize>, variation: Variation) -> Result<Variation, WriteError> {
        match place {
            Some(same_label) => Ok(self.tried(self.merged(open.variations[same_label].clone(), variation))?),
            None if open.is_full() => Err(WriteError::TooManyVariations { max: MAX_VARIATIONS }),
            None => Ok(variation),
        }
    }

    fn merged(&self, mut earlier: Variation, later: Variation) -> Variation {
        for part in later.parts {
            match earlier.parts.iter().position(|p| p.track == part.track) {
                Some(same_track) => {
                    let earlier_part = earlier.parts[same_track].clone();
                    earlier.parts[same_track] = self.project.with_bars_rewritten(earlier_part, part);
                }
                None => earlier.parts.push(part),
            }
        }
        earlier
    }

    fn place_variation(&mut self, place: Option<usize>, variation: Variation) -> &Proposal {
        let open = self.proposal.as_mut().expect("the proposal joined is open");
        match place {
            Some(same_label) => open.variations[same_label] = variation,
            None => open.variations.push(variation),
        }
        open
    }

    /// Open a new proposal holding just `variation`, in place of any that is
    /// open. It is heard straight away: it is what was asked for.
    fn open_proposal(&mut self, variation: Variation) -> &Proposal {
        let id = self.next_proposal_id;
        self.next_proposal_id += 1;
        self.hearing = Hearing::Proposal;
        self.proposal.insert(Proposal {
            id,
            variations: vec![variation],
            selected: 0,
        })
    }

    /// Propose `transform` over the notes `target` names: a proposal of its
    /// own, in place of one that is open, made of the notes it would change.
    /// The project is not changed. A transform that cannot be made leaves
    /// everything, an open proposal included, as it was.
    pub fn transform_notes(&mut self, target: TransformTarget, transform: Transform) -> Result<&Proposal, TransformError> {
        let variation = self.project.transformed(target, transform)?;
        let variation = self.tried(variation)?;
        Ok(self.open_proposal(variation))
    }

    /// Check `write` against the project and turn it into a variation.
    fn variation_for(&self, write: &NotesWrite) -> Result<Variation, WriteError> {
        let NotesWrite {
            track,
            start_bar,
            end_bar,
            notes: text,
            ..
        } = *write;
        let track = self.track_or(track, |name, known| WriteError::UnknownTrack { name, known })?;
        let ticks = self.bars_in_project(start_bar, end_bar)?;
        let added = self.project.parse_notes_for(text, track.sound).map_err(WriteError::Notes)?;
        let bars_in_words = bars(start_bar, end_bar);
        let outside = self.positions_outside(&added, ticks);
        if !outside.is_empty() {
            return Err(WriteError::OutsideBars {
                positions: outside,
                bars: bars_in_words,
            });
        }
        let removed: Vec<NoteRef> = notes_starting_in(&self.project.timeline_notes(), track.id, ticks).iter().map(|n| n.id).collect();
        if removed.is_empty() && added.is_empty() {
            return Err(WriteError::NothingToChange { bars: bars_in_words });
        }
        let (start_tick, end_tick) = ticks;
        let part = Part {
            track: track.id,
            start_tick,
            end_tick,
            removed,
            added,
        };
        let variation = Variation::of(write.variation.unwrap_or(PLAIN).to_string(), part);
        Ok(self.tried(variation)?)
    }

    fn bars_in_project(&self, start_bar: u32, end_bar: u32) -> Result<(u64, u64), WriteError> {
        let ticks = self.project.bar_range(start_bar, end_bar).map_err(WriteError::Region)?;
        let length_bars = self.project.length_bars();
        if end_bar > length_bars {
            return Err(WriteError::BeyondProject {
                bars: bars(start_bar, end_bar),
                length_bars,
            });
        }
        Ok(ticks)
    }

    fn positions_outside(&self, notes: &[Note], (start, end): (u64, u64)) -> Vec<String> {
        notes
            .iter()
            .filter(|n| !(start..end).contains(&n.start_tick))
            .map(|n| self.project.position_at(n.start_tick).to_string())
            .collect()
    }

    fn tried(&self, variation: Variation) -> Result<Variation, Refusal> {
        let mut trial = self.project.clone();
        for command in variation.commands() {
            let position = self.position_of_note_added(&command);
            trial.apply(command).map_err(|reason| Refusal { position, reason })?;
        }
        Ok(variation)
    }

    fn position_of_note_added(&self, command: &Command) -> String {
        match command {
            Command::AddNote { start_tick, .. } => self.project.position_at(*start_tick).to_string(),
            _ => String::new(),
        }
    }

    /// Choose which variation of proposal `id` is shown, heard and applied on
    /// accept; picking one also switches to hearing the proposal. Returns
    /// false, and changes nothing, unless that proposal is the open one and
    /// has a variation at `index`.
    pub fn select_variation(&mut self, id: u32, index: usize) -> bool {
        match &mut self.proposal {
            Some(proposal) if proposal.id == id && index < proposal.variations.len() => {
                proposal.selected = index;
                self.hearing = Hearing::Proposal;
                true
            }
            _ => false,
        }
    }

    /// Apply the open proposal's selected variation as one undo step and
    /// return the notes it added. `None`, and nothing changes, unless the open proposal is the
    /// one with this `id`: the caller accepts what it was shown, not whatever
    /// has replaced it since.
    pub fn accept(&mut self, id: u32) -> Result<Option<Vec<NoteRef>>, CommandError> {
        if self.proposal.as_ref().map(|p| p.id) != Some(id) {
            return Ok(None);
        }
        let Some(proposal) = self.close_proposal() else {
            return Ok(None);
        };
        self.history.apply(&mut self.project, proposal.chosen().commands()).map(Some)
    }

    /// Drop the open proposal. Returns whether there was one.
    pub fn reject(&mut self) -> bool {
        self.close_proposal().is_some()
    }
}

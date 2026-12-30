use std::collections::{HashMap, HashSet};
use std::fmt;
use std::ops::Range;

use crate::{
    AudioOnto, Bus, BusId, Clip, ClipAt, ClipId, ClipOnTimeline, ClipPlacement, Cycling, Fades, Key, ProjectLens, Lyric, MAX_AUDIO_TIMES_THROUGH, MAX_BARS, MAX_HEARD_NOTES, MAX_TEMPO, MAX_TICKS, MAX_TRACKS, MIDI_MAX, MIN_TEMPO, Note, NoteId, NoteRef, Output, Part, PluginRef, Project, Sound, TimeSignature, Tone, Track, TrackColour, TrackId, TrackKind,
    SplitParts, SoundSettings, StripKey, any_overlap, clip_name, clip_spans, in_order, places_of, track_name,
};
use crate::buses::bad_bus_name_words;
use crate::sends::{LOUDEST_SEND, Send, SendRefusal, TakenSend};
use crate::strip::{EffectSlot, EffectSlotId, PlacedEffect, Strip, no_effect_there};
use crate::glide::{GlideTime, MAX_GLIDE_MS};
use crate::pan::{HARD_SIDE, Pan};
use crate::automation::{Automated, CurveEdit, CurveRefusal, KnobCurve};
use crate::mix::{MASTER_AT_REST, TrackSetting};
use crate::cut::{Cut, LoopCut, cuts_over, cuts_under, loops_cut_short, parts_added};
use crate::repeats::RepeatsHeard;
use crate::notation::{its_notes, join_with_and, pads_with_pitches, quoted_name};
use crate::sound::{kit_pitches, pad_stepped};
use crate::sound_settings::tweak_kept;
use crate::quantise::{SnapGrid, SwingRefusal, length_keeping_its_end, nearest_within, snapped_length, swung_grid};
use crate::clips_placed::ClipsPlaced;
use crate::sections::{MAX_SECTION_NAME_CHARS, MAX_SECTIONS, Section, SectionId, SectionRefusal};

mod clip_order;
mod crossfades;
pub use crossfades::{CrossfadeJoin, TrackJoins};
use clip_order::{ClipOrder, clip_order_after, clips_after};

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    AddNote {
        track: TrackId,
        pitch: u8,
        start_tick: u64,
        duration_ticks: u64,
        velocity: u8,
        lyric: Lyric,
    },
    MoveNotes {
        notes: Vec<NoteRef>,
        delta_ticks: i64,
        delta_pitch: i32,
    },
    ResizeNotes {
        notes: Vec<NoteRef>,
        delta_ticks: i64,
    },
    DeleteNotes {
        notes: Vec<NoteRef>,
    },
    QuantiseNotes {
        notes: Vec<NoteRef>,
        step_ticks: u64,
    },
    RestoreStarts {
        notes: Vec<(NoteRef, u64)>,
    },
    SnapNoteEnds {
        notes: Vec<NoteRef>,
        step_ticks: u64,
    },
    SwingNotes {
        notes: Vec<NoteRef>,
        step_ticks: u64,
        percent: u32,
    },
    RestoreTimes {
        notes: Vec<(NoteRef, NoteTimes)>,
    },
    SetVelocities {
        notes: Vec<(NoteRef, u8)>,
    },
    SetLyrics {
        notes: Vec<(NoteRef, Lyric)>,
    },
    SetLength {
        bars: u32,
    },
    SetTempo {
        bpm: f64,
    },
    SetTimeSignature {
        time_signature: TimeSignature,
    },
    RestoreTimeSignature {
        time_signature: TimeSignature,
        bars: u32,
    },
    SetMasterVolume {
        percent: u8,
    },
    AddTrack {
        name: String,
        kind: TrackKind,
    },
    DuplicateTrack {
        track: TrackId,
        name: String,
    },
    RenameTrack {
        track: TrackId,
        name: String,
    },
    SetTrackColour {
        track: TrackId,
        colour: TrackColour,
    },
    SetTrackLocked {
        track: TrackId,
        locked: bool,
    },
    SetTrackSound {
        track: TrackId,
        sound: Sound,
    },
    RestoreTrackSound {
        track: TrackId,
        sound: Sound,
        settings_tweaked: Option<SoundSettings>,
    },
    SetSoundSettings {
        track: TrackId,
        settings: Option<SoundSettings>,
    },
    SetTrackPan {
        track: TrackId,
        pan: i8,
    },
    SetTrackInstrument {
        track: TrackId,
        instrument: Option<PluginRef>,
    },
    AddEffect {
        strip: StripKey,
        effect: PluginRef,
    },
    RemoveEffect {
        strip: StripKey,
        place: usize,
    },
    RestoreEffect {
        strip: StripKey,
        place: usize,
        effect: PluginRef,
        on: bool,
        slot: EffectSlot,
    },
    ReplaceEffect {
        strip: StripKey,
        place: usize,
        effect: PluginRef,
        curves: Vec<KnobCurve>,
    },
    SetEffect {
        strip: StripKey,
        place: usize,
        effect: PluginRef,
    },
    MoveEffect {
        strip: StripKey,
        place: usize,
        to_strip: StripKey,
        to_place: usize,
    },
    SwitchEffect {
        strip: StripKey,
        place: usize,
        on: bool,
    },
    SetTrackSetting {
        track: TrackId,
        setting: TrackSetting,
    },
    SetGlideTime {
        track: TrackId,
        ms: u64,
    },
    RemoveTrack {
        track: TrackId,
    },
    MoveTrack {
        track: TrackId,
        place: usize,
    },
    RestoreTrack {
        index: usize,
        track: Track,
        clips: Vec<(usize, ClipId, Clip)>,
    },
    RestoreClips {
        tracks: Vec<(TrackId, Vec<ClipPlacement>)>,
        clips: Vec<(usize, ClipId, Option<Clip>)>,
    },
    SetKey {
        key: Option<Key>,
    },
    SetTone {
        tone: Option<Tone>,
    },
    SetLens {
        lens: Option<ProjectLens>,
    },
    SetLoop {
        start_tick: u64,
        end_tick: u64,
    },
    SetCycling {
        cycling: Cycling,
    },
    RestoreExtent {
        bars: u32,
        loop_range: (u64, u64),
        clip_lengths: Vec<(ClipId, u64)>,
    },
    RestoreNotes {
        notes: Vec<(NoteRef, Note)>,
    },
    SplitClip {
        clip: ClipId,
        bar: u32,
    },
    RenameClip {
        clip: ClipId,
        name: String,
    },
    FadeClip {
        clip: ClipId,
        fades: Fades,
    },
    RestoreFades {
        clip: ClipId,
        fades: Fades,
    },
    CrossfadeClips {
        clip: ClipId,
        frames: u64,
    },
    RestoreClipName {
        clip: ClipId,
        name: String,
    },
    DeleteClip {
        clip: ClipId,
    },
    MoveClip {
        clip: ClipId,
        start_tick: u64,
        to_track: Option<TrackId>,
    },
    DuplicateClip {
        clip: ClipId,
        start_tick: u64,
        to_track: Option<TrackId>,
    },
    ResizeClip {
        clip: ClipId,
        start_tick: u64,
        end_tick: u64,
    },
    LoopClip {
        clip: ClipId,
        end_tick: u64,
    },
    CreateClip {
        track: TrackId,
        start_tick: u64,
        end_tick: u64,
        name: String,
    },
    FillGaps {
        track: TrackId,
        start_tick: u64,
        end_tick: u64,
    },
    PlaceAudio {
        onto: AudioOnto,
        start_tick: u64,
        clip: Clip,
    },
    PlaceBounce {
        of: TrackId,
        name: String,
        clip: Clip,
    },
    EditCurve {
        of: Automated,
        edit: CurveEdit,
    },
    AddBus {
        name: String,
    },
    RenameBus {
        bus: BusId,
        name: String,
    },
    RestoreBusName {
        bus: BusId,
        name: String,
    },
    RemoveBus {
        bus: BusId,
    },
    RestoreBus {
        index: usize,
        bus: Bus,
        routed: Vec<TrackId>,
        sends: Vec<TakenSend>,
    },
    RouteTrack {
        track: TrackId,
        output: Output,
    },
    SetBusPan {
        bus: BusId,
        pan: i8,
    },
    AddSend {
        strip: StripKey,
        place: usize,
        bus: BusId,
        amount: u8,
    },
    RemoveSend {
        strip: StripKey,
        bus: BusId,
    },
    RestoreSend {
        strip: StripKey,
        place: usize,
        send: Send,
    },
    SetSend {
        strip: StripKey,
        bus: BusId,
        amount: u8,
    },
    AddSection {
        name: String,
        start_tick: u64,
        end_tick: u64,
    },
    RenameSection {
        section: SectionId,
        name: String,
    },
    SetSectionRange {
        section: SectionId,
        start_tick: u64,
        end_tick: u64,
    },
    RemoveSection {
        section: SectionId,
    },
    RestoreSection {
        section: Section,
    },
}

impl Command {
    pub fn add_note(track: TrackId, note: Note) -> Command {
        Command::AddNote { track, pitch: note.pitch, start_tick: note.start_tick, duration_ticks: note.duration_ticks, velocity: note.velocity, lyric: note.lyric }
    }

    pub(crate) fn leaves_the_notes_alone(&self, project: &Project) -> bool {
        match self {
            Command::SetLoop { .. }
            | Command::SetCycling { .. }
            | Command::SetTempo { .. }
            | Command::SetMasterVolume { .. }
            | Command::SetLength { .. }
            | Command::SetTimeSignature { .. }
            | Command::RestoreTimeSignature { .. }
            | Command::RestoreExtent { .. }
            | Command::SetKey { .. }
            | Command::SetTone { .. }
            | Command::SetLens { .. }
            | Command::RenameTrack { .. }
            | Command::SetTrackColour { .. }
            | Command::SetTrackLocked { .. }
            | Command::RenameClip { .. }
            | Command::RestoreClipName { .. }
            | Command::FadeClip { .. }
            | Command::RestoreFades { .. }
            | Command::CrossfadeClips { .. }
            | Command::SetTrackSound { .. }
            | Command::RestoreTrackSound { .. }
            | Command::SetSoundSettings { .. }
            | Command::SetGlideTime { .. }
            | Command::SetTrackPan { .. }
            | Command::SetTrackInstrument { .. }
            | Command::AddEffect { .. }
            | Command::RemoveEffect { .. }
            | Command::RestoreEffect { .. }
            | Command::ReplaceEffect { .. }
            | Command::SetEffect { .. }
            | Command::MoveEffect { .. }
            | Command::SwitchEffect { .. }
            | Command::SetTrackSetting { .. }
            | Command::EditCurve { .. }
            | Command::MoveTrack { .. }
            | Command::DuplicateTrack { .. }
            | Command::AddBus { .. }
            | Command::RenameBus { .. }
            | Command::RestoreBusName { .. }
            | Command::RemoveBus { .. }
            | Command::RestoreBus { .. }
            | Command::RouteTrack { .. }
            | Command::SetBusPan { .. }
            | Command::AddSend { .. }
            | Command::RemoveSend { .. }
            | Command::RestoreSend { .. }
            | Command::SetSend { .. }
            | Command::AddSection { .. }
            | Command::RenameSection { .. }
            | Command::SetSectionRange { .. }
            | Command::RemoveSection { .. }
            | Command::RestoreSection { .. } => true,
            Command::DeleteClip { clip }
            | Command::MoveClip { clip, .. }
            | Command::DuplicateClip { clip, .. }
            | Command::SplitClip { clip, .. }
            | Command::ResizeClip { clip, .. }
            | Command::LoopClip { clip, .. } => project.is_audio_clip(*clip),
            Command::RestoreClips { tracks, clips } => project.restores_audio_alone(tracks, clips),
            Command::AddNote { .. }
            | Command::MoveNotes { .. }
            | Command::ResizeNotes { .. }
            | Command::DeleteNotes { .. }
            | Command::QuantiseNotes { .. }
            | Command::RestoreStarts { .. }
            | Command::SnapNoteEnds { .. }
            | Command::SwingNotes { .. }
            | Command::RestoreTimes { .. }
            | Command::SetVelocities { .. }
            | Command::SetLyrics { .. }
            | Command::AddTrack { .. }
            | Command::RemoveTrack { .. }
            | Command::RestoreTrack { .. }
            | Command::RestoreNotes { .. }
            | Command::CreateClip { .. }
            | Command::FillGaps { .. }
            | Command::PlaceAudio { .. }
            | Command::PlaceBounce { .. } => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarSpan {
    pub first: u32,
    pub last: u32,
}

impl BarSpan {
    pub(crate) fn of(ticks: Range<u64>, ticks_per_bar: u64) -> BarSpan {
        let last_tick = ticks.end.saturating_sub(1).max(ticks.start);
        BarSpan {
            first: bar_number(ticks.start, ticks_per_bar),
            last: bar_number(last_tick, ticks_per_bar),
        }
    }

    fn is_one_bar(&self) -> bool {
        self.first == self.last
    }
}

pub(crate) fn bar_number(tick: u64, ticks_per_bar: u64) -> u32 {
    (tick / ticks_per_bar + 1) as u32
}

fn tracks_restored_by(inverse: &Command) -> Vec<TrackId> {
    match inverse {
        Command::RestoreClips { tracks, .. } => tracks.iter().map(|(track, _)| *track).collect(),
        _ => Vec::new(),
    }
}

fn audio_trims_in_frames(tracks: Vec<TrackPlacements>, mut clips: Vec<MaybeClipAt>, frames_at: impl Fn(u64, u32) -> u64) -> (Vec<TrackPlacements>, Vec<MaybeClipAt>) {
    let mut trim = |placed: ClipPlacement| {
        let Some(clip) = clips.iter_mut().find(|(_, id, clip)| *id == placed.clip && clip.is_some()).and_then(|(_, _, clip)| clip.as_mut()) else {
            return placed;
        };
        let Some((placed, trimmed)) = clip.with_its_audio_trimmed_from(placed, &frames_at) else { return placed };
        *clip = trimmed;
        placed
    };
    let tracks = tracks.into_iter().map(|(track, placements)| (track, placements.into_iter().map(&mut trim).collect())).collect();
    (tracks, clips)
}

fn with_fades_fitted(clips: Vec<MaybeClipAt>, frames_at: impl Fn(u64, u32) -> u64) -> Vec<MaybeClipAt> {
    clips.into_iter().map(|(place, id, clip)| (place, id, clip.map(|clip| clip.with_fades_fitted(&frames_at)))).collect()
}

pub(crate) fn seconds_words(frames: u64, rate: u32) -> String {
    let seconds = frames as f64 / f64::from(rate.max(1));
    let shown = format!("{seconds:.2}");
    let shown = shown.trim_end_matches('0').trim_end_matches('.');
    if shown == "1" { "1 second".to_string() } else { format!("{shown} seconds") }
}

fn start_within_what_it_plays(from: ClipPlacement, start_tick: u64) -> (u64, u64) {
    match (from.offset_ticks + start_tick).checked_sub(from.start_tick) {
        Some(offset_ticks) => (offset_ticks, 0),
        None => (0, from.start_tick - start_tick - from.offset_ticks),
    }
}

fn with_lengths(placements: &[ClipPlacement], length_of: impl Fn(ClipId) -> Option<u64>) -> Vec<(ClipPlacement, u64)> {
    placements.iter().map(|placed| (*placed, length_of(placed.clip).unwrap_or(0))).collect()
}

fn gap_around(tick: u64, clip_spans: &[Range<u64>], project_end: u64) -> Range<u64> {
    let start = clip_spans.iter().map(|span| span.end).filter(|end| *end <= tick).max().unwrap_or(0);
    let end = clip_spans
        .iter()
        .map(|span| span.start)
        .filter(|start| *start > tick)
        .min()
        .unwrap_or(project_end.max(tick + 1));
    start..end
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossfadeTooLong {
    pub first: String,
    pub second: String,
    pub track: String,
    pub longest: String,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    NoClipAt {
        track: TrackId,
        name: String,
        gap: BarSpan,
        clips: Vec<BarSpan>,
    },
    InRepeats {
        track: TrackId,
        name: String,
        bar: u32,
    },
    SplitsALoop(RepeatsHeard),
    UnknownNote(NoteRef),
    UnknownClip(ClipId),
    NotASplitPoint {
        clip: String,
        track: String,
        bar: u32,
        plays: BarSpan,
    },
    StartsPastTheEnd {
        bar: u32,
        length_bars: u32,
    },
    EndsPastTheEnd {
        bar: u32,
        length_bars: u32,
    },
    NoClipSpan,
    CoversItself {
        clip: String,
        track: String,
        to: BarSpan,
        also_plays: Vec<BarSpan>,
    },
    NoteExists(NoteRef),
    OutOfRange(Option<NoteRef>),
    TooShort(Option<NoteRef>),
    TooLong(Option<NoteRef>),
    DrumNotesHaveNoLength(NoteRef),
    BadLength { bars: u32 },
    BadTempo,
    BadTimeSignature(crate::BadTimeSignature),
    TooManyBarsIn { time_signature: TimeSignature, bars: u64 },
    CycleShorterThanABeatOf { time_signature: TimeSignature },
    NoStep,
    BadSwing(SwingRefusal),
    BadTrackName { name: String },
    NoClipName,
    UnknownTrack(TrackId),
    UnknownBus(BusId),
    BusExists(BusId),
    NoBusPlace { place: usize, buses: usize },
    BadBusName { name: String },
    TooManyBuses { max: usize },
    SendRefused(SendRefusal),
    BadSendAmount { amount: u8 },
    NoSendPlace { name: String, place: usize },
    NoSendTo { name: String, bus: String },
    NoTrackPlace { place: usize, tracks: usize },
    TrackExists(TrackId),
    ClipsDoNotFit,
    ClipsWouldOverlap { track: String },
    NoClipLength { clip: String },
    LastTrack,
    TooManyTracks { max: usize },
    TooManyEffects { max: usize },
    TooManyKnobCurves { max: usize },
    NoIdsLeft,
    TooManyNotesHeard { heard: u64 },
    TooManyAudioTimesThrough { times: u64 },
    LoopShorterThanABeat { clip: String },
    BeyondReach { clip: String },
    NoProposalNumbersLeft,
    SoundChangeNeedsNoNotes { track: TrackId },
    BadVolume,
    BadMasterVolume,
    NotAPad(Option<NoteRef>),
    BadLoop {
        start_tick: u64,
        end_tick: u64,
        length_ticks: u64,
    },
    CycleShorterThanABeat {
        start_tick: u64,
        end_tick: u64,
        ticks_per_beat: u64,
    },
    NothingPicked,
    EveryTrackLeftOut,
    KeptOut(crate::KeptOut),
    NothingInTheBars,
    AudioTrack(NoNotesOnAudio),
    NotesOnAudio { clip: String, track: String },
    NotesOffTheKit { clip: String, track: String },
    AudioOnAnInstrument { clip: String, track: String },
    StartsBeforeItsAudio { clip: String, plays: BarSpan, track: String },
    PastItsAudio { clip: String, plays: BarSpan, track: String, last_bar: u32 },
    NotesHaveNoFades { clip: String, track: String },
    FadesLongerThanTheClip { clip: String, track: String, fades: String, clip_lasts: String },
    NotesDoNotCrossfade { clip: String, track: String },
    NothingToCrossfadeWith { clip: String, track: String },
    NoAudioAfterItsEnd { clip: String },
    NoAudioBeforeItsStart { clip: String },
    CrossfadeTooLong(Box<CrossfadeTooLong>),
    FadeWhereItCrossfades { clip: String, track: String, with: String, edge: &'static str },
    AudioTrackHasNoSound { name: String },
    AudioTrackHasNoInstrument { name: String },
    NoPluginId,
    NoEffectThere { name: String, place: usize },
    AnotherEffectThere { name: String, place: usize, there: String, given: String },
    SameEffectThere { name: String, place: usize, id: String },
    NoEffectSlot { strip: StripKey, slot: EffectSlotId },
    EffectsOutOfStep { name: String },
    NoGlide { name: String, plays: Option<Sound> },
    NoSoundSettings { name: String, plays: Option<Sound> },
    BadSoundSetting { said: String },
    BadGlideTime { ms: u64 },
    BadPan { pan: i8 },
    Automation(CurveRefusal),
    Section(SectionRefusal),
    SectionInTheWay { name: String, bars: BarSpan },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoNotesOnAudio {
    pub track: String,
}

impl fmt::Display for NoNotesOnAudio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is an audio track: it holds no notes, so it stays empty until audio is imported", quoted_name(&self.track))
    }
}

impl CommandError {
    pub(crate) fn names_no_note(&self) -> bool {
        matches!(self, CommandError::TooManyNotesHeard { .. } | CommandError::TooManyAudioTimesThrough { .. } | CommandError::LoopShorterThanABeat { .. } | CommandError::BeyondReach { .. } | CommandError::NoProposalNumbersLeft | CommandError::KeptOut(_))
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommandError::NoClipAt { name, gap, clips, .. } => f.write_str(&no_clip_words(name, gap, clips)),
            CommandError::SplitsALoop(repeats) => {
                write!(f, "{repeats}, and a looped clip cannot be split: unloop {} first", quoted_name(&repeats.clip))
            }
            CommandError::InRepeats { name, bar, .. } => write!(f, "bar {bar} of {} is a repeat of a looped clip, and a repeat cannot be written into", quoted_name(name)),
            CommandError::UnknownNote(r) => write!(f, "no note {} in clip {}", r.note.0, r.clip.0),
            CommandError::UnknownClip(clip) => write!(f, "there is no clip {}", clip.0),
            CommandError::NotASplitPoint { clip, track, bar, plays } => f.write_str(&not_a_split_point_words(clip, track, *bar, plays)),
            CommandError::StartsPastTheEnd { bar, length_bars } => {
                write!(f, "the project is {length_bars} bars long, so a clip cannot start at bar {bar}; start it at bar {length_bars} or earlier")
            }
            CommandError::EndsPastTheEnd { bar, length_bars } => {
                write!(f, "the project is {length_bars} bars long, so a clip cannot end at bar {bar}; end it at bar {length_bars} or earlier")
            }
            CommandError::NoClipSpan => f.write_str("a clip must end after it starts; make it at least one bar long"),
            CommandError::CoversItself { clip, track, to, also_plays } => f.write_str(&covers_itself_words(clip, track, to, also_plays)),
            CommandError::NoteExists(r) => write!(f, "note {} already exists in clip {}", r.note.0, r.clip.0),
            CommandError::OutOfRange(r) => f.write_str(&out_of_range_words(r)),
            CommandError::TooShort(r) => write!(f, "{} would be shorter than one tick", describe(r)),
            CommandError::TooLong(r) => write!(f, "{} would be longer than {MAX_TICKS} ticks", describe(r)),
            CommandError::DrumNotesHaveNoLength(r) => write!(f, "{} is on a drum track, whose notes have no length to snap", describe(&Some(*r))),
            CommandError::BadLength { bars } => write!(f, "a project must be 1 to {MAX_BARS} bars long (got {bars})"),
            CommandError::BadTimeSignature(bad) => write!(f, "{bad}"),
            CommandError::TooManyBarsIn { time_signature: ts, bars } => write!(
                f,
                "in {}/{} the song would be {bars} bars long, and a song is at most {MAX_BARS} bars: shorten it first",
                ts.numerator, ts.denominator
            ),
            CommandError::CycleShorterThanABeatOf { time_signature: ts } => write!(
                f,
                "the cycle is shorter than a beat of {}/{}, and a cycle lasts a beat at least: lengthen the cycle first",
                ts.numerator, ts.denominator
            ),
            CommandError::NoStep => f.write_str("notes cannot be quantised to a step of no length"),
            CommandError::BadSwing(refusal) => write!(f, "{refusal}"),
            CommandError::ClipsDoNotFit => f.write_str(CLIPS_DO_NOT_FIT),
            CommandError::ClipsWouldOverlap { track } => write!(f, "clips on {} would then overlap", quoted_name(track)),
            CommandError::NoClipLength { clip } => write!(f, "{} would then last no time at all", quoted_name(clip)),
            CommandError::BadTrackName { name } => f.write_str(&bad_track_name_words(name)),
            CommandError::NoClipName => f.write_str("a clip needs a name"),
            CommandError::UnknownTrack(track) => write!(f, "there is no track {}", track.0),
            CommandError::UnknownBus(bus) => write!(f, "there is no bus {}", bus.0),
            CommandError::BusExists(bus) => write!(f, "bus {} is already in the project", bus.0),
            CommandError::NoBusPlace { place, buses } => write!(f, "there is no place {} among the {buses} buses", place + 1),
            CommandError::BadBusName { name } => f.write_str(&bad_bus_name_words(name)),
            CommandError::TooManyBuses { max } => write!(f, "a project holds at most {max} buses; delete one before adding another"),
            CommandError::SendRefused(refusal) => refusal.fmt(f),
            CommandError::BadSendAmount { amount } => write!(f, "a send is a whole number from 0 (nothing sent) to {LOUDEST_SEND} (got {amount})"),
            CommandError::NoSendPlace { name, place } => write!(f, "{} has no send at place {}", quoted_name(name), place + 1),
            CommandError::NoSendTo { name, bus } => write!(f, "{} sends nothing to {}", quoted_name(name), quoted_name(bus)),
            CommandError::NoTrackPlace { place, tracks } => write!(f, "there is no place {} among the {tracks} tracks", place + 1),
            CommandError::TrackExists(track) => write!(f, "track {} is already there", track.0),
            CommandError::LastTrack => f.write_str("a project keeps at least one track"),
            CommandError::TooManyTracks { max } => write!(f, "a project holds at most {max} tracks; delete one before adding another"),
            CommandError::TooManyEffects { max } => write!(f, "a project holds at most {max} effects; remove one before adding another"),
            CommandError::TooManyKnobCurves { max } => write!(f, "an effect holds curves on at most {max} of its knobs; clear one before drawing another"),
            CommandError::NoIdsLeft => f.write_str(NO_IDS_LEFT),
            CommandError::NoProposalNumbersLeft => {
                f.write_str("every number SAW gives a proposal has been given out in this song's chat, so SAW proposes nothing more in it; tell the user, who can still edit the song by hand")
            }
            CommandError::TooManyNotesHeard { heard } => write!(
                f,
                "the project would play {heard} notes, counting every repeat of a looped clip, and a project plays at most {MAX_HEARD_NOTES}; remove notes from a looped clip, or shorten a loop or the project"
            ),
            CommandError::TooManyAudioTimesThrough { times } => write!(
                f,
                "the project would play its audio clips through {times} times, counting every repeat of a looped clip, and a project plays audio clips through at most {MAX_AUDIO_TIMES_THROUGH} times; shorten a loop or the project, or remove a looped audio clip"
            ),
            CommandError::LoopShorterThanABeat { clip } => {
                write!(f, "{} is shorter than a beat, and a clip loops only if it lasts a beat at least: lengthen it first", quoted_name(clip))
            }
            CommandError::BeyondReach { clip } => write!(f, "{} would then reach further than a project can hold", quoted_name(clip)),
            CommandError::SoundChangeNeedsNoNotes { .. } => f.write_str(SOUND_CHANGE_NEEDS_NO_NOTES),
            CommandError::BadVolume => f.write_str("a track's volume is from 0 (silent) to 1"),
            CommandError::BadMasterVolume => write!(
                f,
                "the master volume is from 0 (silent) to {MASTER_AT_REST} (as written): it turns the whole song down and cannot make it louder"
            ),
            CommandError::NotAPad(r) => f.write_str(&not_a_pad_words(r)),
            CommandError::BadTempo => write!(f, "the tempo must be {MIN_TEMPO} to {MAX_TEMPO} bpm"),
            CommandError::BadLoop {
                start_tick,
                end_tick,
                length_ticks,
            } => f.write_str(&bad_cycle_words(*start_tick, *end_tick, *length_ticks)),
            CommandError::CycleShorterThanABeat {
                start_tick,
                end_tick,
                ticks_per_beat,
            } => write!(f, "a cycle must be at least one beat ({ticks_per_beat} ticks) long; got {start_tick} to {end_tick}"),
            CommandError::NothingPicked => f.write_str(
                "every track is picked from a variation that leaves it as it is, so accepting would change nothing; pick a variation that changes a track",
            ),
            CommandError::EveryTrackLeftOut => f.write_str("every track is left out, so accepting would change nothing; take a track back in"),
            CommandError::KeptOut(kept_out) => write!(f, "{kept_out}"),
            CommandError::NothingInTheBars => f.write_str("the proposal changes nothing in the bars marked, so accepting them would change nothing; mark other bars, or every bar"),
            CommandError::AudioTrack(refusal) => write!(f, "{refusal}"),
            CommandError::NotesOnAudio { clip, track } => write!(
                f,
                "the clip {} holds notes, and {} is an audio track, which holds audio alone; put it on a track that plays notes",
                quoted_name(clip),
                quoted_name(track)
            ),
            CommandError::AudioOnAnInstrument { clip, track } => write!(
                f,
                "the clip {} is audio, and {} is an instrument track, which holds notes alone; put it on an audio track",
                quoted_name(clip),
                quoted_name(track)
            ),
            CommandError::StartsBeforeItsAudio { clip, plays, track } => write!(
                f,
                "the audio clip {} ({}) on {} cannot start before its audio does",
                quoted_name(clip),
                span_words(plays),
                quoted_name(track)
            ),
            CommandError::NotesHaveNoFades { clip, track } => write!(
                f,
                "the clip {} on {} holds notes, and only an audio clip fades in and out",
                quoted_name(clip),
                quoted_name(track)
            ),
            CommandError::NotesDoNotCrossfade { clip, track } => {
                write!(f, "the clip {} on {} holds notes, and only audio clips crossfade", quoted_name(clip), quoted_name(track))
            }
            CommandError::NothingToCrossfadeWith { clip, track } => write!(
                f,
                "no audio clip starts where {} on {} ends, so there is nothing to crossfade it with",
                quoted_name(clip),
                quoted_name(track)
            ),
            CommandError::NoAudioAfterItsEnd { clip } => write!(f, "{} has no more audio after its end to crossfade with", quoted_name(clip)),
            CommandError::NoAudioBeforeItsStart { clip } => write!(f, "{} has no audio before its start to crossfade with", quoted_name(clip)),
            CommandError::CrossfadeTooLong(too_long) => write!(
                f,
                "a crossfade between {} and {} on {} can last at most {}: {}",
                quoted_name(&too_long.first),
                quoted_name(&too_long.second),
                quoted_name(&too_long.track),
                too_long.longest,
                too_long.why
            ),
            CommandError::FadeWhereItCrossfades { clip, track, with, edge } => write!(
                f,
                "{} on {} crossfades with {} at its {edge}; take the crossfade off first",
                quoted_name(clip),
                quoted_name(track),
                quoted_name(with)
            ),
            CommandError::FadesLongerThanTheClip { clip, track, fades, clip_lasts } => write!(
                f,
                "the fades on the audio clip {} on {} come to {fades}, longer than the clip's {clip_lasts}; a fade in and a fade out cannot overlap",
                quoted_name(clip),
                quoted_name(track)
            ),
            CommandError::PastItsAudio { clip, plays, track, last_bar } => write!(
                f,
                "the audio clip {} ({}) on {} cannot end after bar {last_bar}, where its audio file ends",
                quoted_name(clip),
                span_words(plays),
                quoted_name(track)
            ),
            CommandError::NotesOffTheKit { clip, track } => write!(
                f,
                "the clip {} holds notes that are not among the drum kit's pads, counting those hidden past its end, so it cannot go on \
                 the drum track {}, which takes only hits on its pads: {}. Put it on a track that plays pitches",
                quoted_name(clip),
                quoted_name(track),
                pads_with_pitches()
            ),
            CommandError::AudioTrackHasNoSound { name } => write!(f, "{} is an audio track, so it has no sound to change", quoted_name(name)),
            CommandError::AudioTrackHasNoInstrument { name } => write!(f, "{} is an audio track, so it plays no plugin instrument", quoted_name(name)),
            CommandError::NoPluginId => f.write_str("a plugin needs an id"),
            CommandError::NoEffectThere { name, place } => write!(f, "{} has no effect in place {}", quoted_name(name), place + 1),
            CommandError::AnotherEffectThere { name, place, there, given } => {
                write!(f, "the effect in place {} on {} is {}, not {}", place + 1, quoted_name(name), quoted_name(there), quoted_name(given))
            }
            CommandError::SameEffectThere { name, place, id } => {
                write!(f, "the effect in place {} on {} is already {}", place + 1, quoted_name(name), quoted_name(id))
            }
            CommandError::NoEffectSlot { strip, slot } => write!(f, "{strip} holds no effect {slot}"),
            CommandError::EffectsOutOfStep { name } => {
                write!(f, "{} does not have one switch and one slot for each of its effects", quoted_name(name))
            }
            CommandError::NoGlide { name, plays } => f.write_str(&no_glide_words(name, *plays)),
            CommandError::NoSoundSettings { name, plays } => f.write_str(&no_sound_settings_words(name, *plays)),
            CommandError::BadSoundSetting { said } => f.write_str(said),
            CommandError::BadPan { pan } => write!(
                f,
                "a pan is a whole number from -{HARD_SIDE} (hard left) to {HARD_SIDE} (hard right), 0 at the centre (got {pan})"
            ),
            CommandError::Automation(refusal) => refusal.fmt(f),
            CommandError::Section(refusal) => f.write_str(&section_refusal_words(refusal)),
            CommandError::SectionInTheWay { name, bars } => write!(
                f,
                "the section {} is at {}, and sections never overlap; pick a stretch outside it, or shorten it first",
                quoted_name(name),
                span_words(bars)
            ),
            CommandError::BadGlideTime { ms } => {
                write!(f, "a glide time is a whole number of milliseconds from 0 to {MAX_GLIDE_MS} (got {ms})")
            }
        }
    }
}

fn no_glide_words(name: &str, plays: Option<Sound>) -> String {
    match plays {
        Some(sound) => format!(
            "{} plays {}, which does not play one note at a time, so it has no glide time to set",
            quoted_name(name),
            sound.track_name()
        ),
        None => format!("{} is an audio track, so it has no glide time to set", quoted_name(name)),
    }
}

fn no_sound_settings_words(name: &str, plays: Option<Sound>) -> String {
    match plays {
        Some(sound) => format!("{} plays {}, which has no sound settings", quoted_name(name), sound.track_name()),
        None => format!("{} is an audio track, so it has no sound settings", quoted_name(name)),
    }
}

const CLIPS_DO_NOT_FIT: &str =
    "the clips do not fit the project: a track would play a clip that is not there, or a clip would go past the end of the clips";

const NO_IDS_LEFT: &str =
    "there are no ids left to number it with: the clip has numbered as many notes as it can, or the project as many tracks and clips";

const SOUND_CHANGE_NEEDS_NO_NOTES: &str = "a track's sound can only be changed to or from the drum kit while the track has no notes: \
     its notes would mean something else. Delete its notes first, or add a new track";

fn out_of_range_words(r: &Option<NoteRef>) -> String {
    format!(
        "{} would start outside its clip or the project, or leave MIDI's 0–127 pitch/velocity range",
        describe(r)
    )
}

pub(crate) fn section_refusal_words(refusal: &SectionRefusal) -> String {
    match refusal {
        SectionRefusal::Unknown(id) => format!("there is no section {}", id.0),
        SectionRefusal::BadName(name) if name.trim().is_empty() => "a section needs a name".to_string(),
        SectionRefusal::BadName(name) => {
            format!("{} cannot name a section: a name is at most {MAX_SECTION_NAME_CHARS} characters on one line", quoted_name(name))
        }
        SectionRefusal::NoLength => "a section must end after it starts".to_string(),
        SectionRefusal::PastTheLimit => format!("a section must end within {MAX_BARS} bars"),
        SectionRefusal::TooMany => format!("a song holds at most {MAX_SECTIONS} sections; remove one before adding another"),
        SectionRefusal::Overlaps(section) => format!("the section {} is in the way, and sections never overlap", quoted_name(&section.name)),
        SectionRefusal::OutOfOrder => "the sections are not in song order".to_string(),
    }
}

fn bad_track_name_words(name: &str) -> String {
    let wanted = track_name(name.trim());
    if wanted.is_empty() {
        return "a track needs a name".to_string();
    }
    format!("there is already a track called {}", quoted_name(&wanted))
}

fn not_a_pad_words(r: &Option<NoteRef>) -> String {
    format!("{} would be on a drum track, which takes only hits on its pads: {}", describe(r), pads_with_pitches())
}

fn bad_cycle_words(start_tick: u64, end_tick: u64, length_ticks: u64) -> String {
    format!(
        "a cycle must have its end after its start and lie inside the project \
         (ticks 0 to {length_ticks}); got {start_tick} to {end_tick}"
    )
}

impl std::error::Error for CommandError {}

fn no_clip_words(name: &str, gap: &BarSpan, clips: &[BarSpan]) -> String {
    if clips.is_empty() {
        return format!("{} has no clips.", quoted_name(name));
    }
    let (verb, noun) = if clips.len() == 1 { ("is", "clip") } else { ("are", "clips") };
    format!(
        "{} has no clip at {}. Its {noun} {verb} {}.",
        quoted_name(name),
        span_words(gap),
        bars_words(clips)
    )
}

fn not_a_split_point_words(clip: &str, track: &str, bar: u32, plays: &BarSpan) -> String {
    let the_clip = format!("the clip {} on {}", quoted_name(clip), quoted_name(track));
    if plays.is_one_bar() {
        return format!("{the_clip} is one bar long (bar {}), so it cannot be split.", plays.first);
    }
    let where_it_can_be = format!("Split it at a bar from {} to {}.", plays.first + 1, plays.last);
    if bar == plays.first {
        return format!("{the_clip} starts at bar {bar}, so it cannot be split there. {where_it_can_be}");
    }
    format!("bar {bar} is not in {the_clip}, which plays {}. {where_it_can_be}", span_words(plays))
}

fn covers_itself_words(clip: &str, track: &str, to: &BarSpan, also_plays: &[BarSpan]) -> String {
    format!(
        "the clip {} on {} cannot move to {}: it would cover itself, where the same clip also plays in {}",
        quoted_name(clip),
        quoted_name(track),
        span_words(to),
        bars_words(also_plays)
    )
}

struct Shortened {
    to: BarSpan,
    hidden_in: BarSpan,
    hidden: usize,
}

fn shortened_words(clip: &Clip, plays: &BarSpan, shortened: &Shortened) -> String {
    let in_bars = bars_without_the_word(&shortened.hidden_in);
    let hidden = if clip.is_audio() {
        audio_hidden_words(&in_bars)
    } else {
        hidden_words(shortened.hidden, &in_bars, ", not deleted")
    };
    format!("It cut {} ({}) to {}; {hidden}", clip_words(clip), span_words(plays), span_words(&shortened.to))
}

struct Trimmed {
    starts_at_bar: u32,
    hidden_in: BarSpan,
    hidden: usize,
}

fn trimmed_words(clip: &Clip, trimmed: &Trimmed) -> String {
    let in_bars = span_words(&trimmed.hidden_in);
    let hidden = if clip.is_audio() { audio_hidden_words(&in_bars) } else { hidden_words(trimmed.hidden, &in_bars, "") };
    format!("It trimmed {} to start at bar {}; {hidden}", clip_words(clip), trimmed.starts_at_bar)
}

fn hidden_words(hidden: usize, in_bars: &str, ending: &str) -> String {
    match hidden {
        0 => format!("it had no notes in {in_bars}"),
        1 => format!("{} in {in_bars} is hidden{ending}", its_notes(1)),
        many => format!("{} in {in_bars} are hidden{ending}", its_notes(many)),
    }
}

fn heard_again_words(notes: usize, in_bars: &str) -> String {
    let verb = if notes == 1 { "is" } else { "are" };
    format!("{} in {in_bars} {verb} heard again", its_notes(notes))
}

fn audio_hidden_words(in_bars: &str) -> String {
    format!("its audio in {in_bars} is hidden, not deleted")
}

fn audio_heard_words(in_bars: &str) -> String {
    format!("; its audio in {in_bars} is heard")
}

fn heard_again_or_nothing(notes: usize, in_bars: &str) -> String {
    if notes == 0 { String::new() } else { format!("; {}", heard_again_words(notes, in_bars)) }
}

fn bars_without_the_word(span: &BarSpan) -> String {
    if span.is_one_bar() { format!("bar {}", span.first) } else { format!("{} to {}", span.first, span.last) }
}

fn taken_out_words(clip: &Clip, plays: &BarSpan) -> String {
    let notes = clip.notes().len();
    let with = if clip.is_audio() {
        FILE_STAYS.to_string()
    } else if notes == 0 {
        ", which had no notes".to_string()
    } else {
        format!(" with {}", its_notes(notes))
    };
    format!("It took out {} ({}){with}", clip_words(clip), span_words(plays))
}

fn split_around_words(clip: &Clip, plays: &BarSpan, before: &BarSpan, after: &BarSpan) -> String {
    format!("It split {} {}", clip_words(clip), into_parts_words(plays, before, after))
}

pub(crate) fn split_in_words(plays: &BarSpan, at_bar: u32) -> String {
    let first = BarSpan { first: plays.first, last: at_bar - 1 };
    let second = BarSpan { first: at_bar, last: plays.last };
    into_parts_words(plays, &first, &second)
}

fn into_parts_words(plays: &BarSpan, first: &BarSpan, second: &BarSpan) -> String {
    let parts = if first.is_one_bar() || second.is_one_bar() {
        format!("{} and {}", span_words(first), span_words(second))
    } else {
        bars_words(&[first.clone(), second.clone()])
    };
    format!("({}) into {parts}", span_words(plays))
}

pub(crate) const FILE_STAYS: &str = "; its file stays in the project folder";

pub(crate) fn clip_words(clip: &Clip) -> String {
    if clip.is_audio() { format!("the audio clip {}", quoted_name(clip.name())) } else { quoted_name(clip.name()) }
}

fn refused_by_kind(moving: &Clip, on: &Track) -> Option<CommandError> {
    let names = || (moving.name().to_string(), on.name.clone());
    match (moving.is_audio(), on.sound()) {
        (true, None) => None,
        (true, Some(_)) => {
            let (clip, track) = names();
            Some(CommandError::AudioOnAnInstrument { clip, track })
        }
        (false, None) => {
            let (clip, track) = names();
            Some(CommandError::NotesOnAudio { clip, track })
        }
        (false, Some(sound)) => (!moving.notes().iter().all(|(_, note)| sound.plays(note.pitch))).then(|| {
            let (clip, track) = names();
            CommandError::NotesOffTheKit { clip, track }
        }),
    }
}

pub(crate) fn clip_at_bars_words(plays: &BarSpan, track: &str) -> String {
    format!("the clip at {} of {}", span_words(plays), quoted_name(track))
}

pub(crate) fn clip_name_as_given(name: &str) -> String {
    clip_name(name.trim())
}

fn usable_clip_name(name: &str) -> Result<String, CommandError> {
    let wanted = clip_name_as_given(name);
    if wanted.is_empty() {
        return Err(CommandError::NoClipName);
    }
    Ok(wanted)
}

fn with_part_after(placements: &[ClipPlacement], first: ClipId, second: ClipPlacement) -> Vec<ClipPlacement> {
    placements
        .iter()
        .flat_map(|placed| if placed.clip == first { vec![*placed, second] } else { vec![*placed] })
        .collect()
}

fn two_parts_in_the_list(place: usize, (before_id, before): (ClipId, Clip), (after_id, after): (ClipId, Clip)) -> [MaybeClipAt; 2] {
    [(place, before_id, Some(before)), (place + 1, after_id, Some(after))]
}

fn in_the_order_to_apply(mut clips: Vec<MaybeClipAt>, new: &[ClipId]) -> Vec<MaybeClipAt> {
    clips.sort_by_key(|(place, id, _)| (std::cmp::Reverse(*place), new.contains(id)));
    clips
}

fn with_placements_in_order(placements: &[ClipPlacement], added: &[ClipPlacement]) -> Vec<ClipPlacement> {
    let mut all = placements.to_vec();
    for placed in added {
        let before = all.iter().position(|other| other.start_tick > placed.start_tick).unwrap_or(all.len());
        all.insert(before, *placed);
    }
    all
}

pub(crate) fn gaps_to_fill(clips: &[Range<u64>], wanted: Range<u64>, ticks_per_bar: u64, project_end: u64) -> Vec<Range<u64>> {
    let end = wanted.end.next_multiple_of(ticks_per_bar).min(project_end);
    let mut from = wanted.start - wanted.start % ticks_per_bar;
    let mut gaps = Vec::new();
    for clip in in_order(clips.to_vec()) {
        if clip.start >= end {
            break;
        }
        gaps.extend(whole_bars_within(from..clip.start, ticks_per_bar));
        from = from.max(clip.end);
    }
    gaps.extend(whole_bars_within(from..end, ticks_per_bar));
    gaps
}

fn whole_bars_within(span: Range<u64>, ticks_per_bar: u64) -> Option<Range<u64>> {
    let start = span.start.next_multiple_of(ticks_per_bar);
    let end = span.end - span.end % ticks_per_bar;
    (start < end).then_some(start..end)
}

fn without_placement(placements: &[ClipPlacement], gone: ClipPlacement) -> Vec<ClipPlacement> {
    let at = placements.iter().position(|placed| *placed == gone);
    placements.iter().enumerate().filter(|(n, _)| Some(*n) != at).map(|(_, placed)| *placed).collect()
}

fn without_clip(placements: &[ClipPlacement], clip: ClipId) -> Vec<ClipPlacement> {
    placements.iter().filter(|placed| placed.clip != clip).copied().collect()
}

pub(crate) fn span_words(span: &BarSpan) -> String {
    bars_words(std::slice::from_ref(span))
}

fn bars_words(spans: &[BarSpan]) -> String {
    let word = match spans {
        [only] if only.is_one_bar() => "bar",
        _ => "bars",
    };
    let parts: Vec<String> = spans
        .iter()
        .map(|span| if span.is_one_bar() { span.first.to_string() } else { format!("{} to {}", span.first, span.last) })
        .collect();
    format!("{word} {}", join_with_and(&parts))
}

fn describe(r: &Option<NoteRef>) -> String {
    match r {
        Some(r) => format!("note {} in clip {}", r.note.0, r.clip.0),
        None => "the new note".to_string(),
    }
}

fn ids_for_a_track_with(clips: usize) -> usize {
    let the_tracks_own = 1;
    the_tracks_own + clips
}

fn distinct_clips(placements: &[ClipPlacement]) -> usize {
    placements.iter().map(|p| p.clip).collect::<HashSet<ClipId>>().len()
}

fn crosses_the_kit(was: Sound, now: Sound) -> bool {
    was.is_kit() != now.is_kit()
}

fn placements_once_set<'a>(track: &'a Track, tracks: &'a [TrackPlacements]) -> &'a [ClipPlacement] {
    tracks.iter().rev().find(|(id, _)| *id == track.id).map_or(&track.placements, |(_, p)| p)
}

fn moved(r: NoteRef, note: Note, delta_ticks: i64, rows: i32, kit: Option<&[u8]>) -> Result<Note, CommandError> {
    let start_tick = note.start_tick.checked_add_signed(delta_ticks).ok_or(CommandError::OutOfRange(Some(r)))?;
    let pitch = match kit {
        Some(kit) => pad_stepped(kit, note.pitch, rows).ok_or(CommandError::NotAPad(Some(r)))?,
        None => shifted_pitch(note.pitch, rows).ok_or(CommandError::OutOfRange(Some(r)))?,
    };
    Ok(Note { start_tick, pitch, ..note })
}

fn shifted_pitch(pitch: u8, delta: i32) -> Option<u8> {
    (pitch as i32).checked_add(delta).and_then(|p| u8::try_from(p).ok())
}

fn resized(r: NoteRef, note: Note, delta_ticks: i64) -> Result<Note, CommandError> {
    let duration_ticks = note
        .duration_ticks
        .checked_add_signed(delta_ticks)
        .ok_or(CommandError::TooShort(Some(r)))?;
    Ok(Note { duration_ticks, ..note })
}

fn once_per_note<T>(entries: Vec<(NoteRef, T)>) -> Vec<(NoteRef, T)> {
    let mut seen = HashSet::with_capacity(entries.len());
    entries.into_iter().filter(|(r, _)| seen.insert(*r)).collect()
}

fn by_clip<T>(entries: impl IntoIterator<Item = (NoteRef, T)>) -> HashMap<ClipId, Vec<(NoteId, T)>> {
    let mut grouped: HashMap<ClipId, Vec<(NoteId, T)>> = HashMap::new();
    for (r, value) in entries {
        grouped.entry(r.clip).or_default().push((r.note, value));
    }
    grouped
}

fn keep_note_rules(note: Note, clip_ticks: &Range<u64>, sound: Sound, named: Option<NoteRef>, change: NoteChange) -> Result<Note, CommandError> {
    if !starts_where_allowed(note.start_tick, clip_ticks, change) || !within_midi(&note) {
        return Err(CommandError::OutOfRange(named));
    }
    if !sound.plays(note.pitch) {
        return Err(CommandError::NotAPad(named));
    }
    if note.duration_ticks < 1 {
        return Err(CommandError::TooShort(named));
    }
    if note.duration_ticks > MAX_TICKS {
        return Err(CommandError::TooLong(named));
    }
    Ok(note)
}

fn starts_where_allowed(start_tick: u64, clip_ticks: &Range<u64>, change: NoteChange) -> bool {
    clip_ticks.contains(&start_tick) || (change.may_be_hidden(clip_ticks) && start_tick <= MAX_TICKS)
}

fn within_midi(note: &Note) -> bool {
    note.pitch <= MIDI_MAX && note.velocity <= MIDI_MAX
}

fn reach_in_clip(clip_start: u64, clip_ticks: &Range<u64>) -> u64 {
    let hidden_past_its_clip = clip_start >= clip_ticks.end;
    if hidden_past_its_clip { MAX_TICKS + 1 } else { clip_ticks.end }
}

fn snapped_times(placed: &ClipsPlaced, r: NoteRef, note: Note, step_ticks: u64) -> NoteTimes {
    let start_on_the_timeline = placed.first_placement(r.clip).to_timeline(note.start_tick);
    NoteTimes { start_tick: note.start_tick, duration_ticks: snapped_length(start_on_the_timeline, note.duration_ticks, step_ticks) }
}

fn quantise_end(start: u64, clip_end: u64, project_end: u64) -> u64 {
    let hidden_past_the_project = start >= project_end;
    if hidden_past_the_project { clip_end } else { clip_end.min(project_end) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteTimes {
    pub start_tick: u64,
    pub duration_ticks: u64,
}

impl NoteTimes {
    fn of(note: Note) -> Self {
        NoteTimes { start_tick: note.start_tick, duration_ticks: note.duration_ticks }
    }

    fn on(self, note: Note) -> Note {
        Note { start_tick: self.start_tick, duration_ticks: self.duration_ticks, ..note }
    }
}

#[derive(Debug, Clone, Copy)]
enum NoteChange {
    Add,
    Edit { was: Note },
    PutBack,
}

impl NoteChange {
    fn may_be_hidden(self, clip_ticks: &Range<u64>) -> bool {
        match self {
            NoteChange::Add => false,
            NoteChange::Edit { was } => !clip_ticks.contains(&was.start_tick),
            NoteChange::PutBack => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Landing {
    leaves: TrackId,
    track: TrackId,
    from: ClipPlacement,
    to: ClipPlacement,
    pub(crate) cuts: Vec<Cut>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Making {
    span: Range<u64>,
    pub(crate) name: String,
    pub(crate) cuts: Vec<Cut>,
}

struct TrackCut {
    new_ids: Vec<ClipId>,
    parts_after: Vec<ClipId>,
    placements: Vec<ClipPlacement>,
    clips: Vec<MaybeClipAt>,
}

#[derive(Debug)]
pub(crate) struct Looping {
    pub(crate) track: TrackId,
    pub(crate) from: ClipPlacement,
    pub(crate) to: ClipPlacement,
    pub(crate) stopped_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Resizing {
    track: TrackId,
    pub(crate) from: ClipPlacement,
    pub(crate) played: Range<u64>,
    pub(crate) to: Range<u64>,
    pub(crate) cuts: Vec<Cut>,
    offset_ticks: u64,
    shifted: Clip,
}

#[derive(Debug)]
pub(crate) struct ClipLookup {
    by_start: HashMap<TrackId, Option<SpansInOrder>>,
    placed: ClipsPlaced,
}

impl ClipLookup {
    fn of(project: &Project) -> ClipLookup {
        let mut by_start = HashMap::with_capacity(project.tracks.len());
        for track in &project.tracks {
            by_start.entry(track.id).or_insert_with(|| placements_by_start(project, track));
        }
        ClipLookup {
            by_start,
            placed: project.clips_placed(project.clips.iter().map(|(id, _)| *id)),
        }
    }

    fn placement_at(&self, track: TrackId, tick: u64) -> Option<ClipPlacement> {
        let spans = self.by_start.get(&track)?.as_ref()?;
        let up_to_tick = spans.partition_point(|(span, _)| span.start <= tick);
        let (span, placement) = spans[..up_to_tick].last()?;
        span.contains(&tick).then_some(*placement)
    }

    fn sound_of(&self, clip: ClipId) -> Sound {
        self.placed.sound_of(clip)
    }
}

fn placements_by_start(project: &Project, track: &Track) -> Option<SpansInOrder> {
    let mut spans = Vec::with_capacity(track.placements.len());
    for placed in &track.placements {
        let Some(clip) = project.clip(placed.clip) else { continue };
        placed.start_tick.checked_add(clip.length_ticks)?;
        let span = placed.ticks_played(clip.length_ticks);
        if !span.is_empty() {
            spans.push((span, *placed));
        }
    }
    spans.sort_unstable_by_key(|(span, _)| span.start);
    let overlapping = spans.windows(2).any(|pair| pair[1].0.start < pair[0].0.end);
    (!overlapping).then_some(spans)
}

type SpansInOrder = Vec<(Range<u64>, ClipPlacement)>;
pub(crate) type Applied = (Vec<NoteRef>, Command);
type MaybeClipAt = (usize, ClipId, Option<Clip>);
type TrackPlacements = (TrackId, Vec<ClipPlacement>);

impl Project {
    pub fn apply(&mut self, command: Command) -> Result<Vec<NoteRef>, CommandError> {
        self.apply_invertibly(command).map(|(touched, _)| touched)
    }

    pub(crate) fn apply_invertibly(&mut self, command: Command) -> Result<Applied, CommandError> {
        self.apply_cutting_loops(command).map(|(applied, _)| applied)
    }

    fn apply_cutting_loops(&mut self, command: Command) -> Result<(Applied, Vec<(TrackId, LoopCut)>), CommandError> {
        let (touched, inverse) = self.giving_ids_back_on_refusal(|project| project.applied(command))?;
        let cut = self.cut_loops_short_on(&tracks_restored_by(&inverse));
        Ok(((touched, inverse), cut))
    }

    fn cut_loops_short_on(&mut self, tracks: &[TrackId]) -> Vec<(TrackId, LoopCut)> {
        let cut: Vec<(TrackId, LoopCut)> = tracks
            .iter()
            .filter_map(|id| self.track_with(*id))
            .flat_map(|track| loops_cut_short(&self.placed_on(track)).into_iter().map(|cut| (track.id, cut)))
            .collect();
        for (track, LoopCut { from, to }) in &cut {
            let index = self.track_index(*track).expect("a track just cut is in the project");
            for placed in self.tracks[index].placements.iter_mut().filter(|placed| **placed == *from) {
                *placed = *to;
            }
        }
        cut
    }

    pub(crate) fn loops_cut_in_words_by(&self, command: &Command) -> Vec<String> {
        let mut trial = self.clone();
        let cut = trial.apply_cutting_loops(command.clone()).map(|(_, cut)| cut).unwrap_or_default();
        cut.iter().map(|(track, cut)| trial.loop_cut_in_words(*track, cut)).collect()
    }

    fn loop_cut_in_words(&self, track: TrackId, LoopCut { to, .. }: &LoopCut) -> String {
        let track = self.track_with(track).map_or_else(String::new, |track| track.name.clone());
        let (clip, track) = (quoted_name(&self.clip_name(to.clip)), quoted_name(&track));
        if to.loop_ticks == 0 {
            return format!("It ended the loop of {clip} on {track}");
        }
        let last = self.bars_of(to.start_tick..to.start_tick + to.loop_ticks).last;
        format!("It shortened the loop of {clip} on {track} to end at bar {last}")
    }

    fn giving_ids_back_on_refusal<T>(&mut self, apply: impl FnOnce(&mut Project) -> Result<T, CommandError>) -> Result<T, CommandError> {
        let ids_given_before = self.next_id;
        apply(self).inspect_err(|_| self.next_id = ids_given_before)
    }

    fn applied(&mut self, command: Command) -> Result<Applied, CommandError> {
        match command {
            Command::AddNote {
                track,
                pitch,
                start_tick,
                duration_ticks,
                velocity,
                lyric,
            } => self.add_note(track, Note::new(pitch, start_tick, duration_ticks, velocity).sung(lyric)),
            Command::MoveNotes {
                notes,
                delta_ticks,
                delta_pitch,
            } => self.move_notes(notes, delta_ticks, delta_pitch),
            Command::ResizeNotes { notes, delta_ticks } => self.resize_notes(notes, delta_ticks),
            Command::QuantiseNotes { notes, step_ticks } => self.quantise_notes(notes, step_ticks),
            Command::SnapNoteEnds { notes, step_ticks } => self.snap_note_ends(notes, step_ticks),
            Command::RestoreStarts { notes } => self.restore_starts(notes),
            Command::SwingNotes { notes, step_ticks, percent } => self.swing_notes(notes, step_ticks, percent),
            Command::RestoreTimes { notes } => self.restore_times(notes),
            Command::SetVelocities { notes } => self.set_velocities(notes),
            Command::SetLyrics { notes } => self.set_lyrics(notes),
            Command::SetLength { bars } => self.set_length(bars),
            Command::SetTempo { bpm } => self.set_tempo(bpm),
            Command::SetTimeSignature { time_signature } => self.set_time_signature(time_signature),
            Command::RestoreTimeSignature { time_signature, bars } => self.restore_time_signature(time_signature, bars),
            Command::SetMasterVolume { percent } => self.set_master_volume(percent),
            Command::AddTrack { name, kind } => self.add_track_of(name, kind),
            Command::DuplicateTrack { track, name } => self.duplicate_track(track, name),
            Command::RenameTrack { track, name } => self.rename_track(track, name),
            Command::SetTrackColour { track, colour } => self.replace_track_colour(track, colour),
            Command::SetTrackLocked { track, locked } => self.replace_track_locked(track, locked),
            Command::SetTrackSound { track, sound } => self.set_track_sound(track, sound),
            Command::RestoreTrackSound { track, sound, settings_tweaked } => self.restore_track_sound(track, sound, settings_tweaked),
            Command::SetSoundSettings { track, settings } => self.set_sound_settings(track, settings),
            Command::SetGlideTime { track, ms } => self.set_glide_time(track, ms),
            Command::SetTrackPan { track, pan } => self.set_track_pan(track, pan),
            Command::SetTrackInstrument { track, instrument } => self.set_track_instrument(track, instrument),
            Command::AddEffect { strip, effect } => self.add_effect(strip, effect),
            Command::RemoveEffect { strip, place } => self.remove_effect(strip, place),
            Command::RestoreEffect { strip, place, effect, on, slot } => self.restore_effect(strip, place, PlacedEffect { effect, on, slot }),
            Command::ReplaceEffect { strip, place, effect, curves } => self.replace_effect(strip, place, effect, curves),
            Command::SetEffect { strip, place, effect } => self.set_effect(strip, place, effect),
            Command::MoveEffect { strip, place, to_strip, to_place } => self.move_effect(strip, place, to_strip, to_place),
            Command::SwitchEffect { strip, place, on } => self.switch_effect(strip, place, on),
            Command::SetTrackSetting { track, setting } => self.replace_track_setting(track, setting),
            Command::RemoveTrack { track } => self.remove_track(track),
            Command::MoveTrack { track, place } => self.move_track(track, place),
            Command::RestoreTrack { index, track, clips } => self.restore_track(index, track, clips),
            Command::RestoreClips { tracks, clips } => self.restore_clips_as_they_were(tracks, clips),
            Command::SetKey { key } => self.set_key(key),
            Command::SetTone { tone } => Ok((Vec::new(), Command::SetTone { tone: self.replace_tone(tone) })),
            Command::SetLens { lens } => Ok((Vec::new(), Command::SetLens { lens: self.replace_lens(lens) })),
            Command::SetLoop { start_tick, end_tick } => self.change_cycle(start_tick, end_tick),
            Command::SetCycling { cycling } => Ok((Vec::new(), self.set_cycling(cycling))),
            Command::RestoreExtent { bars, loop_range, clip_lengths } => self.restore_extent(bars, loop_range, clip_lengths),
            Command::DeleteNotes { notes } => self.delete_notes(notes),
            Command::RestoreNotes { notes } => self.restore_notes(notes),
            Command::SplitClip { clip, bar } => self.split_clip(clip, bar),
            Command::RenameClip { clip, name } => self.rename_clip(clip, &name),
            Command::FadeClip { clip, fades } => self.fade_clip(clip, fades),
            Command::RestoreFades { clip, fades } => self.restore_fades(clip, fades),
            Command::CrossfadeClips { clip, frames } => self.crossfade_clips(clip, frames),
            Command::RestoreClipName { clip, name } => self.restore_clip_name(clip, name),
            Command::DeleteClip { clip } => self.delete_clip(clip),
            Command::MoveClip { clip, start_tick, to_track } => self.move_clip(clip, start_tick, to_track),
            Command::DuplicateClip { clip, start_tick, to_track } => self.duplicate_clip(clip, start_tick, to_track),
            Command::ResizeClip { clip, start_tick, end_tick } => self.resize_clip(clip, start_tick..end_tick),
            Command::LoopClip { clip, end_tick } => self.loop_clip(clip, end_tick),
            Command::CreateClip { track, start_tick, end_tick, name } => self.create_clip(track, start_tick..end_tick, &name),
            Command::FillGaps { track, start_tick, end_tick } => self.fill_gaps(track, start_tick..end_tick),
            Command::PlaceAudio { onto, start_tick, clip } => self.place_audio(onto, start_tick, clip),
            Command::PlaceBounce { of, name, clip } => self.place_bounce(of, name, clip),
            Command::EditCurve { of, edit } => self.edit_curve(of, edit),
            Command::AddBus { name } => self.add_bus(name),
            Command::RenameBus { bus, name } => self.rename_bus(bus, name),
            Command::RestoreBusName { bus, name } => self.restore_bus_name(bus, name),
            Command::RemoveBus { bus } => self.remove_bus(bus),
            Command::RestoreBus { index, bus, routed, sends } => self.restore_bus(index, bus, routed, sends),
            Command::RouteTrack { track, output } => self.route_track(track, output),
            Command::SetBusPan { bus, pan } => self.set_bus_pan(bus, pan),
            Command::AddSend { strip, place, bus, amount } => self.add_send(strip, place, bus, amount),
            Command::RemoveSend { strip, bus } => self.remove_send(strip, bus),
            Command::RestoreSend { strip, place, send } => self.restore_send(strip, place, send),
            Command::SetSend { strip, bus, amount } => self.set_send(strip, bus, amount),
            Command::AddSection { name, start_tick, end_tick } => self.add_section(&name, start_tick..end_tick),
            Command::RenameSection { section, name } => self.rename_section(section, &name),
            Command::SetSectionRange { section, start_tick, end_tick } => self.set_section_range(section, start_tick..end_tick),
            Command::RemoveSection { section } => self.remove_section(section),
            Command::RestoreSection { section } => self.restore_section(section),
        }
    }

    fn set_length(&mut self, bars: u32) -> Result<Applied, CommandError> {
        check_length(bars)?;
        let cycle = self.cycle_for_length(bars);
        Ok((Vec::new(), self.set_extent(bars, cycle, Vec::new())))
    }

    fn restore_extent(&mut self, bars: u32, loop_range: (u64, u64), clip_lengths: Vec<(ClipId, u64)>) -> Result<Applied, CommandError> {
        check_length(bars)?;
        check_cycle(self.time_signature, loop_range, u64::from(bars) * self.time_signature.ticks_per_bar())?;
        check_clip_lengths(&self.tracks, &self.clips, &clip_lengths)?;
        Ok((Vec::new(), self.set_extent(bars, loop_range, clip_lengths)))
    }

    fn set_tempo(&mut self, bpm: f64) -> Result<Applied, CommandError> {
        if !(MIN_TEMPO..=MAX_TEMPO).contains(&bpm) {
            return Err(CommandError::BadTempo);
        }
        let was = std::mem::replace(&mut self.tempo_bpm, bpm);
        Ok((Vec::new(), Command::SetTempo { bpm: was }))
    }

    fn set_master_volume(&mut self, percent: u8) -> Result<Applied, CommandError> {
        let was = self.replace_master_volume(percent)?;
        Ok((Vec::new(), Command::SetMasterVolume { percent: was }))
    }

    fn add_track_of(&mut self, name: String, kind: TrackKind) -> Result<Applied, CommandError> {
        self.check_room_for_a_track()?;
        let wanted = self.usable_track_name(&name, None)?;
        let track = match kind {
            TrackKind::Instrument(sound) => self.add_track_with_room(&wanted, sound)?,
            TrackKind::Audio => self.add_empty_audio_track(&wanted)?,
        };
        Ok((Vec::new(), Command::RemoveTrack { track }))
    }

    pub(crate) fn add_empty_audio_track_named(&mut self, name: &str) -> Result<TrackId, CommandError> {
        self.check_room_for_a_track()?;
        let wanted = self.usable_track_name(name, None)?;
        let one_clip = 1;
        self.check_ids_left(ids_for_a_track_with(one_clip))?;
        Ok(self.add_track_of_kind(&wanted, TrackKind::Audio))
    }

    fn add_empty_audio_track(&mut self, name: &str) -> Result<TrackId, CommandError> {
        let no_clips = 0;
        self.check_ids_left(ids_for_a_track_with(no_clips))?;
        Ok(self.add_track_of_kind(name, TrackKind::Audio))
    }

    fn add_track_with_room(&mut self, name: &str, sound: Sound) -> Result<TrackId, CommandError> {
        let room_clips = 1;
        self.check_ids_left(ids_for_a_track_with(room_clips))?;
        let room = Clip::midi(self.length_ticks(), Vec::new());
        Ok(self.add_track_holding(name, sound, room))
    }

    fn duplicate_track(&mut self, track: TrackId, name: String) -> Result<Applied, CommandError> {
        let index = self.track_index(track)?;
        self.check_room_for_a_track()?;
        let wanted = self.usable_track_name(&name, None)?;
        let original = self.tracks[index].clone();
        self.check_room_for_effects(original.strip.effects.len())?;
        self.check_ids_left(ids_for_a_track_with(distinct_clips(&original.placements)) + original.strip.effect_slots.len())?;
        let placements = self.copy_clips_for(&original.placements);
        let id = TrackId(self.fresh_id());
        let effect_slots = original.strip.effect_slots.iter().map(|slot| EffectSlot { id: EffectSlotId(self.fresh_id()), ..slot.clone() }).collect();
        let copy = Track {
            id,
            name: wanted,
            placements,
            strip: Strip { effect_slots, ..original.strip },
            ..original
        };
        self.tracks.insert(index + 1, copy);
        Ok((Vec::new(), Command::RemoveTrack { track: id }))
    }

    pub(crate) fn check_room_for_a_track(&self) -> Result<(), CommandError> {
        if self.tracks.len() >= MAX_TRACKS {
            return Err(CommandError::TooManyTracks { max: MAX_TRACKS });
        }
        Ok(())
    }

    pub(crate) fn check_ids_left(&self, needed: usize) -> Result<(), CommandError> {
        if (self.ids_left() as usize) < needed {
            return Err(CommandError::NoIdsLeft);
        }
        Ok(())
    }

    fn copy_clips_for(&mut self, placements: &[ClipPlacement]) -> Vec<ClipPlacement> {
        let mut copies: HashMap<ClipId, ClipId> = HashMap::new();
        let mut copied = Vec::with_capacity(placements.len());
        for placed in placements {
            let copy = match copies.get(&placed.clip) {
                Some(copy) => *copy,
                None => {
                    let Some(clip) = self.clip(placed.clip).cloned() else {
                        continue;
                    };
                    let copy = self.add_clip(clip);
                    copies.insert(placed.clip, copy);
                    copy
                }
            };
            copied.push(ClipPlacement { clip: copy, ..*placed });
        }
        copied
    }

    fn rename_track(&mut self, track: TrackId, name: String) -> Result<Applied, CommandError> {
        let index = self.track_index(track)?;
        let wanted = self.usable_track_name(&name, Some(track))?;
        let was = std::mem::replace(&mut self.tracks[index].name, wanted);
        Ok((Vec::new(), Command::RenameTrack { track, name: was }))
    }

    fn replace_track_colour(&mut self, track: TrackId, colour: TrackColour) -> Result<Applied, CommandError> {
        let index = self.track_index(track)?;
        let was = std::mem::replace(&mut self.tracks[index].colour, colour);
        Ok((Vec::new(), Command::SetTrackColour { track, colour: was }))
    }

    fn replace_track_locked(&mut self, track: TrackId, locked: bool) -> Result<Applied, CommandError> {
        let index = self.track_index(track)?;
        let was = std::mem::replace(&mut self.tracks[index].locked, locked);
        Ok((Vec::new(), Command::SetTrackLocked { track, locked: was }))
    }

    fn usable_track_name(&self, name: &str, renaming: Option<TrackId>) -> Result<String, CommandError> {
        let wanted = track_name(name.trim());
        let taken = self.tracks.iter().any(|t| Some(t.id) != renaming && t.name == wanted);
        if wanted.is_empty() || taken {
            return Err(CommandError::BadTrackName { name: name.to_string() });
        }
        Ok(wanted)
    }

    fn set_track_sound(&mut self, track: TrackId, sound: Sound) -> Result<Applied, CommandError> {
        let index = self.track_index(track)?;
        let Some(was) = self.tracks[index].sound() else {
            return Err(CommandError::AudioTrackHasNoSound { name: self.tracks[index].name.clone() });
        };
        if crosses_the_kit(was, sound) && self.track_holds_notes(index) {
            return Err(CommandError::SoundChangeNeedsNoNotes { track });
        }
        let it = &mut self.tracks[index];
        it.kind = TrackKind::Instrument(sound);
        let settings_tweaked = it.settings_tweaked.take();
        Ok((Vec::new(), Command::RestoreTrackSound { track, sound: was, settings_tweaked }))
    }

    fn restore_track_sound(&mut self, track: TrackId, sound: Sound, settings_tweaked: Option<SoundSettings>) -> Result<Applied, CommandError> {
        let (_, undone) = self.set_track_sound(track, sound)?;
        let index = self.track_index(track)?;
        self.tracks[index].settings_tweaked = settings_tweaked;
        Ok((Vec::new(), undone))
    }

    fn set_sound_settings(&mut self, track: TrackId, settings: Option<SoundSettings>) -> Result<Applied, CommandError> {
        let index = self.track_index(track)?;
        let it = &mut self.tracks[index];
        let tweak = tweak_kept(&it.name, it.sound(), settings)?;
        let was = std::mem::replace(&mut it.settings_tweaked, tweak);
        Ok((Vec::new(), Command::SetSoundSettings { track, settings: was }))
    }

    fn set_glide_time(&mut self, track: TrackId, ms: u64) -> Result<Applied, CommandError> {
        let index = self.track_index(track)?;
        let it = &self.tracks[index];
        if !it.sound().is_some_and(Sound::plays_one_note_at_a_time) {
            return Err(CommandError::NoGlide { name: it.name.clone(), plays: it.sound() });
        }
        let glide = GlideTime::of_ms(ms).ok_or(CommandError::BadGlideTime { ms })?;
        let was = std::mem::replace(&mut self.tracks[index].glide_time, glide);
        Ok((Vec::new(), Command::SetGlideTime { track, ms: u64::from(was.ms()) }))
    }

    fn set_track_pan(&mut self, track: TrackId, pan: i8) -> Result<Applied, CommandError> {
        let index = self.track_index(track)?;
        let pan = Pan::of(pan).ok_or(CommandError::BadPan { pan })?;
        let was = std::mem::replace(&mut self.tracks[index].strip.pan, pan);
        Ok((Vec::new(), Command::SetTrackPan { track, pan: was.towards_the_right() }))
    }

    fn set_track_instrument(&mut self, track: TrackId, instrument: Option<PluginRef>) -> Result<Applied, CommandError> {
        let index = self.track_index(track)?;
        if !self.tracks[index].takes_notes() {
            return Err(CommandError::AudioTrackHasNoInstrument { name: self.tracks[index].name.clone() });
        }
        if instrument.as_ref().is_some_and(PluginRef::has_no_id) {
            return Err(CommandError::NoPluginId);
        }
        let was = std::mem::replace(&mut self.tracks[index].instrument, instrument);
        Ok((Vec::new(), Command::SetTrackInstrument { track, instrument: was }))
    }

    fn add_effect(&mut self, strip: StripKey, effect: PluginRef) -> Result<Applied, CommandError> {
        let place = self.strip_mut(strip)?.1.effects.len();
        self.check_room_for_effects(1)?;
        self.check_ids_left(1)?;
        let slot = EffectSlot::new(EffectSlotId(self.fresh_id()));
        self.put_effect_on(strip, place, PlacedEffect { effect, on: true, slot })
    }

    fn restore_effect(&mut self, strip: StripKey, place: usize, placed: PlacedEffect) -> Result<Applied, CommandError> {
        self.check_room_for_effects(1)?;
        self.put_effect_on(strip, place, placed)
    }

    fn put_effect_on(&mut self, strip: StripKey, place: usize, placed: PlacedEffect) -> Result<Applied, CommandError> {
        let (name, on_the_strip) = self.strip_mut(strip)?;
        on_the_strip.put_effect_back(name, place, placed)?;
        Ok((Vec::new(), Command::RemoveEffect { strip, place }))
    }

    fn remove_effect(&mut self, strip: StripKey, place: usize) -> Result<Applied, CommandError> {
        let (name, on_the_strip) = self.strip_mut(strip)?;
        let (place, PlacedEffect { effect, on, slot }) = on_the_strip.take_effect(name, place)?;
        Ok((Vec::new(), Command::RestoreEffect { strip, place, effect, on, slot }))
    }

    fn replace_effect(&mut self, strip: StripKey, place: usize, effect: PluginRef, curves: Vec<KnobCurve>) -> Result<Applied, CommandError> {
        let (name, on_the_strip) = self.strip_mut(strip)?;
        let (effect, curves) = on_the_strip.replace_effect(name, place, effect, curves)?;
        Ok((Vec::new(), Command::ReplaceEffect { strip, place, effect, curves }))
    }

    fn set_effect(&mut self, strip: StripKey, place: usize, effect: PluginRef) -> Result<Applied, CommandError> {
        let (name, on_the_strip) = self.strip_mut(strip)?;
        let was = on_the_strip.set_effect(name, place, effect)?;
        Ok((Vec::new(), Command::SetEffect { strip, place, effect: was }))
    }

    fn move_effect(&mut self, strip: StripKey, place: usize, to_strip: StripKey, to_place: usize) -> Result<Applied, CommandError> {
        let place = {
            let (name, from) = self.strip_mut(strip)?;
            from.effect_place(name, place)?
        };
        let (name, to) = self.strip_mut(to_strip)?;
        let room = to.effects.len() - usize::from(strip == to_strip);
        if to_place > room {
            return Err(no_effect_there(name, to_place));
        }
        let moving = self.strip_mut(strip)?.1.took_effect(place);
        self.strip_mut(to_strip)?.1.put_effect(to_place, moving);
        Ok((Vec::new(), Command::MoveEffect { strip: to_strip, place: to_place, to_strip: strip, to_place: place }))
    }

    fn switch_effect(&mut self, strip: StripKey, place: usize, on: bool) -> Result<Applied, CommandError> {
        let (name, on_the_strip) = self.strip_mut(strip)?;
        let was = on_the_strip.switch_effect(name, place, on)?;
        Ok((Vec::new(), Command::SwitchEffect { strip, place, on: was }))
    }

    fn replace_track_setting(&mut self, track: TrackId, setting: TrackSetting) -> Result<Applied, CommandError> {
        let was = self.track_with(track).ok_or(CommandError::UnknownTrack(track))?.setting_like(setting);
        self.set_track_setting(track, setting)?;
        Ok((Vec::new(), Command::SetTrackSetting { track, setting: was }))
    }

    fn track_holds_notes(&self, index: usize) -> bool {
        self.tracks[index].placements.iter().any(|placed| {
            self.clip(placed.clip).is_some_and(|clip| !clip.notes().is_empty())
        })
    }

    fn remove_track(&mut self, track: TrackId) -> Result<Applied, CommandError> {
        let index = self.track_index(track)?;
        if self.tracks.len() == 1 {
            return Err(CommandError::LastTrack);
        }
        let removed = self.tracks.remove(index);
        let gone = self.clips_only_it_played(&removed);
        let clips = self.take_clips_at(&gone);
        Ok((
            Vec::new(),
            Command::RestoreTrack {
                index,
                track: removed,
                clips,
            },
        ))
    }

    fn move_track(&mut self, track: TrackId, place: usize) -> Result<Applied, CommandError> {
        let was = self.track_index(track)?;
        if place >= self.tracks.len() {
            return Err(CommandError::NoTrackPlace { place, tracks: self.tracks.len() });
        }
        let moving = self.tracks.remove(was);
        self.tracks.insert(place, moving);
        Ok((Vec::new(), Command::MoveTrack { track, place: was }))
    }

    fn clips_only_it_played(&self, removed: &Track) -> Vec<usize> {
        let its_clips: HashSet<ClipId> = removed.placements.iter().map(|p| p.clip).collect();
        let still_placed: HashSet<ClipId> = self.tracks.iter().flat_map(|t| &t.placements).map(|p| p.clip).collect();
        let its_own = |clip: &ClipId| its_clips.contains(clip) && !still_placed.contains(clip);
        (0..self.clips.len()).filter(|i| its_own(&self.clips[*i].0)).collect()
    }

    fn restore_track(&mut self, index: usize, track: Track, clips: Vec<ClipAt>) -> Result<Applied, CommandError> {
        self.check_track_can_be_restored(index, &track, &clips)?;
        let id = track.id;
        let output = self.output_still_there(track.output);
        self.tracks.insert(index, Track { output, ..track });
        self.put_clips_back(clips);
        Ok((self.notes_on_track(id), Command::RemoveTrack { track: id }))
    }

    fn check_track_can_be_restored(&self, index: usize, track: &Track, clips: &[ClipAt]) -> Result<(), CommandError> {
        if self.already_there_on_restore(track, clips) {
            return Err(CommandError::TrackExists(track.id));
        }
        if index > self.tracks.len() {
            return Err(CommandError::NoTrackPlace { place: index, tracks: self.tracks.len() });
        }
        if !self.clip_places_fit_on_restore(clips) {
            return Err(CommandError::ClipsDoNotFit);
        }
        track.strip.check_effects_in_step(&track.name)?;
        self.check_room_for_effects(track.strip.effects.len())
    }

    fn already_there_on_restore(&self, track: &Track, clips: &[ClipAt]) -> bool {
        self.tracks.iter().any(|t| t.id == track.id || t.name == track.name)
            || clips.iter().any(|(_, id, _)| self.clip(*id).is_some())
    }

    fn clip_places_fit_on_restore(&self, clips: &[ClipAt]) -> bool {
        clips.iter().enumerate().all(|(n, (place, _, _))| *place <= self.clips.len() + n)
    }

    fn notes_on_track(&self, id: TrackId) -> Vec<NoteRef> {
        self.timeline_notes().iter().filter(|n| n.track == id).map(|n| n.id).collect()
    }

    fn restore_clips(&mut self, tracks: Vec<TrackPlacements>, clips: Vec<MaybeClipAt>) -> Result<Applied, CommandError> {
        let frames_at = |ticks, rate| self.frame_at_tick(ticks, rate);
        let (tracks, clips) = audio_trims_in_frames(tracks, clips, frames_at);
        let clips = self.with_crossfades_kept_where_they_join(&tracks, with_fades_fitted(clips, frames_at));
        self.restore_clips_as_they_were(tracks, clips)
    }

    fn restore_clips_as_they_were(&mut self, tracks: Vec<TrackPlacements>, clips: Vec<MaybeClipAt>) -> Result<Applied, CommandError> {
        let (tracks, clips) = audio_trims_in_frames(tracks, clips, |ticks, rate| self.frame_at_tick(ticks, rate));
        let order = clip_order_after(self.clips.iter().map(|(id, _)| *id).collect(), &clips)?;
        for (track, _) in &tracks {
            self.track_index(*track)?;
        }
        if self.plays_a_gone_clip(&tracks, order.ids()) {
            return Err(CommandError::ClipsDoNotFit);
        }
        let previous_clips = self.replace_clips(clips, order);
        let previous_tracks = self.replace_placements(tracks);
        debug_assert!(self.every_audio_placement_plays_from_its_clips_start(), "an audio clip's trim is held in frames of its file (ADR 52)");
        Ok((
            Vec::new(),
            Command::RestoreClips {
                tracks: previous_tracks,
                clips: previous_clips,
            },
        ))
    }

    fn rename_clip(&mut self, clip: ClipId, name: &str) -> Result<Applied, CommandError> {
        let wanted = usable_clip_name(name)?;
        self.restore_clip_name(clip, wanted)
    }

    fn restore_clip_name(&mut self, clip: ClipId, name: String) -> Result<Applied, CommandError> {
        let renamed = self.clip_mut(clip).ok_or(CommandError::UnknownClip(clip))?;
        let was = renamed.replace_name(name);
        Ok((Vec::new(), Command::RestoreClipName { clip, name: was }))
    }

    fn fade_clip(&mut self, clip: ClipId, fades: Fades) -> Result<Applied, CommandError> {
        let (track_id, placement) = self.placed_where(clip).ok_or(CommandError::UnknownClip(clip))?;
        let track = self.track_with(track_id).map_or_else(String::new, |on| on.name.clone());
        let faded = self.clip(clip).expect("a placed clip is in the list");
        let name = faded.name().to_string();
        let Some(source) = faded.audio_source() else {
            return Err(CommandError::NotesHaveNoFades { clip: name, track });
        };
        let clip_frames = source.fade_room(self.frame_at_tick(faded.length_ticks, source.rate));
        if !self.fade_edges_used(track_id, placement, fades)?.fit_in(clip_frames) {
            return Err(CommandError::FadesLongerThanTheClip {
                clip: name,
                track,
                fades: seconds_words(fades.in_frames.saturating_add(fades.out_frames), source.rate),
                clip_lasts: seconds_words(clip_frames, source.rate),
            });
        }
        self.restore_fades(clip, fades)
    }

    fn restore_fades(&mut self, clip: ClipId, fades: Fades) -> Result<Applied, CommandError> {
        let was = self.clip_mut(clip).ok_or(CommandError::UnknownClip(clip))?.replace_fades(fades).ok_or(CommandError::UnknownClip(clip))?;
        Ok((Vec::new(), Command::RestoreFades { clip, fades: was }))
    }

    fn split_clip(&mut self, clip: ClipId, bar: u32) -> Result<Applied, CommandError> {
        let (track, placement) = self.placed_where(clip).ok_or(CommandError::UnknownClip(clip))?;
        self.not_a_loop_split(track, placement)?;
        let whole = self.clip(clip).expect("a placed clip is in the list").clone();
        let clip_tick = self
            .split_point_in(placement, whole.length_ticks, bar)
            .ok_or_else(|| self.not_a_split_point(track, placement, bar))?;
        self.check_ids_left(1)?;
        let parts = whole.split_at(placement.clip_ticks(whole.length_ticks), clip_tick);
        self.put_in_two_parts(track, placement, parts, clip_tick)
    }

    fn not_a_loop_split(&self, track: TrackId, placement: ClipPlacement) -> Result<(), CommandError> {
        let Some(on) = self.track_with(track) else { return Ok(()) };
        match self.repeats_on(on).into_iter().find(|repeating| repeating.placement == placement) {
            Some(repeating) => Err(CommandError::SplitsALoop(self.repeats_heard(on, &repeating))),
            None => Ok(()),
        }
    }

    fn delete_clip(&mut self, clip: ClipId) -> Result<Applied, CommandError> {
        let place = self.place_of_clip(clip).ok_or(CommandError::UnknownClip(clip))?;
        self.restore_clips(self.placements_without(clip), vec![(place, clip, None)])
    }

    fn move_clip(&mut self, clip: ClipId, start_tick: u64, to_track: Option<TrackId>) -> Result<Applied, CommandError> {
        let landing = self.landing(clip, start_tick, to_track)?;
        let cut = self.cut_on(landing.track, &landing.cuts, 0)?;
        let landed = (landing.track, with_placements_in_order(&without_placement(&cut.placements, landing.from), &[landing.to]));
        let left = (landing.leaves != landing.track).then(|| self.track_left(landing.leaves, landing.from)).transpose()?;
        self.restore_clips(left.into_iter().chain([landed]).collect(), cut.clips)
    }

    fn track_left(&self, track: TrackId, from: ClipPlacement) -> Result<TrackPlacements, CommandError> {
        Ok((track, without_placement(&self.tracks[self.track_index(track)?].placements, from)))
    }

    pub(crate) fn landing(&self, clip: ClipId, start_tick: u64, to_track: Option<TrackId>) -> Result<Landing, CommandError> {
        let (leaves, from, to) = self.placed_again_at(clip, start_tick)?;
        let on = self.track_landed_on(clip, leaves, to_track)?;
        self.landing_on(leaves.id, on, from, to)
    }

    fn track_landed_on<'a>(&'a self, clip: ClipId, leaves: &'a Track, to_track: Option<TrackId>) -> Result<&'a Track, CommandError> {
        match to_track {
            Some(other) if other != leaves.id => self.track_that_can_hold(clip, other),
            _ => Ok(leaves),
        }
    }

    fn track_that_can_hold(&self, clip: ClipId, track: TrackId) -> Result<&Track, CommandError> {
        let on = &self.tracks[self.track_index(track)?];
        let moving = self.clip(clip).ok_or(CommandError::UnknownClip(clip))?;
        refused_by_kind(moving, on).map_or(Ok(on), Err)
    }

    fn landing_on(&self, leaves: TrackId, on: &Track, from: ClipPlacement, to: ClipPlacement) -> Result<Landing, CommandError> {
        let cuts = cuts_under(&self.placed_on(on), self.ticks_played_by(to), from)
            .map_err(|its_own| self.covers_itself(on, from, to, its_own))?;
        Ok(Landing { leaves, track: on.id, from, to, cuts })
    }

    pub(crate) fn landing_of_a_copy(&self, clip: ClipId, start_tick: u64, to_track: Option<TrackId>) -> Result<Landing, CommandError> {
        let (leaves, from, to) = self.placed_again_at(clip, start_tick)?;
        let on = self.track_landed_on(clip, leaves, to_track)?;
        let cuts = cuts_over(&self.placed_on(on), self.ticks_played_by(to));
        Ok(Landing { leaves: leaves.id, track: on.id, from, to, cuts })
    }

    fn placed_again_at(&self, clip: ClipId, start_tick: u64) -> Result<(&Track, ClipPlacement, ClipPlacement), CommandError> {
        let (track, from) = self.placed_where(clip).ok_or(CommandError::UnknownClip(clip))?;
        if start_tick >= self.length_ticks() {
            return Err(self.starts_past_the_end(start_tick));
        }
        Ok((&self.tracks[self.track_index(track)?], from, ClipPlacement { start_tick, ..from }))
    }

    fn duplicate_clip(&mut self, clip: ClipId, start_tick: u64, to_track: Option<TrackId>) -> Result<Applied, CommandError> {
        let landing = self.landing_of_a_copy(clip, start_tick, to_track)?;
        let copied = self.clip(clip).expect("a placed clip is in the list").clone();
        self.place_new_clip(landing.track, &landing.cuts, copied, |copy| ClipPlacement { clip: copy, ..landing.to })
    }

    pub(crate) fn place_new_clip(&mut self, track: TrackId, cuts: &[Cut], new: Clip, placed: impl FnOnce(ClipId) -> ClipPlacement) -> Result<Applied, CommandError> {
        let cut = self.cut_on(track, cuts, 1)?;
        let id = cut.new_ids[0];
        let at_the_end_of_the_list = self.clips.len();
        let new_before_the_cuts = std::iter::once((at_the_end_of_the_list, id, Some(new))).chain(cut.clips).collect();
        let placements = with_placements_in_order(&cut.placements, &[placed(id)]);
        self.restore_clips(vec![(track, placements)], new_before_the_cuts)
    }

    fn resize_clip(&mut self, clip: ClipId, to: Range<u64>) -> Result<Applied, CommandError> {
        let resizing = self.resizing(clip, to)?;
        let cut = self.cut_on(resizing.track, &resizing.cuts, 0)?;
        let (placed, resized) = self.resized(&resizing);
        let placements = with_placements_in_order(&without_placement(&cut.placements, resizing.from), &[placed]);
        let clips = in_the_order_to_apply(std::iter::once(resized).chain(cut.clips).collect(), &cut.parts_after);
        self.restore_clips(vec![(resizing.track, placements)], clips)
    }

    fn resized(&self, resizing: &Resizing) -> (ClipPlacement, MaybeClipAt) {
        let Resizing { from, to, offset_ticks, shifted, .. } = resizing;
        let place = self.place_of_clip(from.clip).expect("a placed clip is in the list");
        let loop_ends = from.start_tick + from.loop_ticks;
        let loop_ticks = if from.loop_ticks == 0 || loop_ends <= to.end { 0 } else { loop_ends - to.start };
        let placed = ClipPlacement { start_tick: to.start, offset_ticks: *offset_ticks, loop_ticks, ..*from };
        let resized = Clip { length_ticks: to.end - to.start, ..shifted.clone() };
        (placed, (place, from.clip, Some(resized)))
    }

    pub(crate) fn resizing(&self, clip: ClipId, to: Range<u64>) -> Result<Resizing, CommandError> {
        let (track, from) = self.placed_where(clip).ok_or(CommandError::UnknownClip(clip))?;
        let played = self.ticks_played_by(from);
        if to.end <= to.start {
            return Err(CommandError::NoClipSpan);
        }
        if to.end > played.end && to.end > self.length_ticks() {
            return Err(CommandError::EndsPastTheEnd { bar: self.bars_of(to.clone()).last, length_bars: self.length_bars });
        }
        if to.start != played.start && to.start >= self.length_ticks() {
            return Err(self.starts_past_the_end(to.start));
        }
        let on = &self.tracks[self.track_index(track)?];
        let (offset_ticks, earlier_by) = start_within_what_it_plays(from, to.start);
        let (_, clip) = self.place_and_clip(from.clip);
        let shifted = clip.started_earlier_by(earlier_by, |ticks, rate| self.frame_at_tick(ticks, rate)).ok_or_else(|| self.starts_before_its_audio_refused(on, from))?;
        if let Some(reach) = self.end_its_audio_reaches(from).filter(|reach| to.end > played.end && to.end > *reach) {
            return Err(self.past_its_audio_refused(on, from, reach));
        }
        let cuts = cuts_under(&self.placed_on(on), to.clone(), from).map_err(|its_own| self.covers_itself(on, from, from, its_own))?;
        Ok(Resizing { track, from, played, to, cuts, offset_ticks, shifted })
    }

    fn loop_clip(&mut self, clip: ClipId, end_tick: u64) -> Result<Applied, CommandError> {
        let looping = self.looping(clip, end_tick)?;
        let on = &self.tracks[self.track_index(looping.track)?];
        let placements = on.placements.iter().map(|placed| if *placed == looping.from { looping.to } else { *placed }).collect();
        self.restore_clips(vec![(looping.track, placements)], Vec::new())
    }

    pub(crate) fn looping(&self, clip: ClipId, end_tick: u64) -> Result<Looping, CommandError> {
        let (track, from) = self.placed_where(clip).ok_or(CommandError::UnknownClip(clip))?;
        let played = self.ticks_played_by(from);
        let next = self.next_clip_after(track, from, played.end);
        let (end, stopped_by) = match next {
            Some((starts, name)) if starts < end_tick => (starts, Some(name)),
            _ => (end_tick, None),
        };
        if end > played.end && end > self.length_ticks() {
            return Err(CommandError::EndsPastTheEnd { bar: self.bars_of(played.start..end).last, length_bars: self.length_bars });
        }
        let loop_ticks = if end > played.end { end - from.start_tick } else { 0 };
        Ok(Looping { track, from, to: from.looping_over(loop_ticks), stopped_by })
    }

    fn next_clip_after(&self, track: TrackId, from: ClipPlacement, played_until: u64) -> Option<(u64, String)> {
        let on = self.track_with(track)?;
        let next = on.placements.iter().filter(|placed| **placed != from && placed.start_tick >= played_until).min_by_key(|placed| placed.start_tick)?;
        Some((next.start_tick, self.clip_name(next.clip)))
    }

    fn create_clip(&mut self, track: TrackId, span: Range<u64>, name: &str) -> Result<Applied, CommandError> {
        let making = self.making(track, span, name)?;
        let empty = Clip::midi(making.span.end - making.span.start, Vec::new()).named(&making.name);
        self.place_new_clip(track, &making.cuts, empty, |made| ClipPlacement::at(made, making.span.start))
    }

    pub(crate) fn making(&self, track: TrackId, span: Range<u64>, name: &str) -> Result<Making, CommandError> {
        let (on, _) = self.track_taking_notes(track)?;
        if span.end <= span.start {
            return Err(CommandError::NoClipSpan);
        }
        if span.start >= self.length_ticks() {
            return Err(self.starts_past_the_end(span.start));
        }
        if span.end > self.length_ticks() {
            return Err(CommandError::EndsPastTheEnd { bar: self.bars_of(span.clone()).last, length_bars: self.length_bars });
        }
        let given = clip_name_as_given(name);
        let name = if given.is_empty() { clip_name(&on.name) } else { given };
        let cuts = cuts_over(&self.placed_on(on), span.clone());
        Ok(Making { span, name, cuts })
    }

    fn starts_past_the_end(&self, start_tick: u64) -> CommandError {
        CommandError::StartsPastTheEnd {
            bar: bar_number(start_tick, self.time_signature.ticks_per_bar()),
            length_bars: self.length_bars,
        }
    }

    pub(crate) fn placed_on(&self, track: &Track) -> Vec<(ClipPlacement, u64)> {
        with_lengths(&track.placements, |clip| self.length_of(clip))
    }

    fn fresh_clip_ids(&mut self, count: usize) -> Result<Vec<ClipId>, CommandError> {
        self.check_ids_left(count)?;
        Ok((0..count).map(|_| ClipId(self.fresh_id())).collect())
    }

    fn cut_on(&mut self, track: TrackId, cuts: &[Cut], new_clip_count: usize) -> Result<TrackCut, CommandError> {
        let index = self.track_index(track)?;
        let mut new_ids = self.fresh_clip_ids(new_clip_count + parts_added(cuts))?;
        let parts_after = new_ids.split_off(new_clip_count);
        let (placements, clips) = self.after_cuts(&self.tracks[index], cuts, parts_after.clone());
        Ok(TrackCut { new_ids, parts_after, placements, clips })
    }

    fn after_cuts(&self, track: &Track, cuts: &[Cut], parts_after: Vec<ClipId>) -> (Vec<ClipPlacement>, Vec<MaybeClipAt>) {
        let mut placements = track.placements.clone();
        let mut changed = Vec::new();
        let mut taken_out = Vec::new();
        let mut ids_after = parts_after.iter().copied();
        for cut in cuts {
            match *cut {
                Cut::Shortened { placement, ends_at } => changed.push(self.played_over(placement, |played| played.start..ends_at)),
                Cut::TakenOut { placement } => {
                    placements = without_placement(&placements, placement);
                    taken_out.push(placement.clip);
                }
                Cut::Split { placement, ends_at, after_starts } => {
                    let after_id = ids_after.next().expect("an id is drawn for each part after");
                    let (place, clip) = self.place_and_clip(placement.clip);
                    let played = placement.clip_ticks(clip.length_ticks);
                    let parts = clip.split_at(played.clone(), after_starts);
                    let before = Clip { length_ticks: ends_at - played.start, ..parts.before };
                    let after_placed = placement.part_after(after_id, after_starts, parts.after_plays_from);
                    changed.extend(two_parts_in_the_list(place, (placement.clip, before), (after_id, parts.after)));
                    placements = with_placements_in_order(&placements, &[after_placed]);
                }
                Cut::Trimmed { placement, starts_at } => {
                    changed.push(self.played_over(placement, |played| starts_at..played.end));
                    placements = with_placements_in_order(&without_placement(&placements, placement), &[placement.trimmed_to(starts_at)]);
                }
            }
        }
        let gone = taken_out
            .into_iter()
            .filter(|clip| !self.still_placed(*clip, track.id, &placements))
            .filter_map(|clip| self.place_of_clip(clip).map(|place| (place, clip, None)));
        let clips = in_the_order_to_apply(changed.into_iter().chain(gone).collect(), &parts_after);
        (placements, clips)
    }

    fn every_audio_placement_plays_from_its_clips_start(&self) -> bool {
        self.tracks.iter().flat_map(|track| &track.placements).all(|placed| placed.offset_ticks == 0 || !self.is_audio_clip(placed.clip))
    }

    pub(crate) fn is_audio_clip(&self, clip: ClipId) -> bool {
        self.clip(clip).is_some_and(Clip::is_audio)
    }

    pub(crate) fn restores_audio_alone(&self, tracks: &[TrackPlacements], clips: &[MaybeClipAt]) -> bool {
        let on_an_audio_track = |track: &TrackId| self.track_with(*track).is_some_and(|on| on.sound().is_none());
        let audio_or_none = |clip: Option<&Clip>| clip.is_none_or(Clip::is_audio);
        tracks.iter().all(|(track, _)| on_an_audio_track(track)) && clips.iter().all(|(_, id, clip)| audio_or_none(self.clip(*id)) && audio_or_none(clip.as_ref()))
    }

    pub fn end_its_audio_reaches(&self, placement: ClipPlacement) -> Option<u64> {
        let runs_out = self.tick_its_audio_runs_out(placement)?;
        Some(self.time_signature.bars_holding(runs_out).saturating_mul(self.time_signature.ticks_per_bar()))
    }

    pub fn tick_its_sound_stops(&self, on: &ClipOnTimeline) -> Option<u64> {
        let source = on.clip.audio_source()?;
        let heard_until = if on.repeats_heard.is_empty() { on.heard.end } else { on.repeats_heard.end };
        let times_through_before = heard_until.saturating_sub(1).saturating_sub(on.placement.start_tick) / on.clip.length_ticks.max(1);
        let last_starts = on.placement.start_tick + times_through_before * on.clip.length_ticks;
        let last_time_through = ClipPlacement { start_tick: last_starts, ..on.placement };
        Some(heard_until.min(last_time_through.to_timeline(self.ticks_reaching_frame(source.frames_heard(), source.rate))))
    }

    pub(crate) fn tick_its_audio_runs_out(&self, placement: ClipPlacement) -> Option<u64> {
        let source = self.clip(placement.clip)?.audio_source()?;
        Some(placement.to_timeline(self.ticks_reaching_frame(source.frames_heard(), source.rate)))
    }

    fn past_its_audio_refused(&self, on: &Track, placement: ClipPlacement, reach: u64) -> CommandError {
        CommandError::PastItsAudio {
            clip: self.clip_name(placement.clip),
            plays: self.bars_played_by(placement),
            track: on.name.clone(),
            last_bar: bar_number(reach.saturating_sub(1), self.time_signature.ticks_per_bar()),
        }
    }

    fn starts_before_its_audio_refused(&self, on: &Track, placement: ClipPlacement) -> CommandError {
        CommandError::StartsBeforeItsAudio { clip: self.clip_name(placement.clip), plays: self.bars_played_by(placement), track: on.name.clone() }
    }

    fn place_and_clip(&self, clip: ClipId) -> (usize, &Clip) {
        let place = self.place_of_clip(clip).expect("a placed clip is in the list");
        (place, self.clip(clip).expect("a placed clip is in the list"))
    }

    fn played_over(&self, placement: ClipPlacement, kept: impl FnOnce(Range<u64>) -> Range<u64>) -> MaybeClipAt {
        let (place, clip) = self.place_and_clip(placement.clip);
        let ticks_kept = kept(placement.clip_ticks(clip.length_ticks));
        (place, placement.clip, Some(Clip { length_ticks: ticks_kept.end - ticks_kept.start, ..clip.clone() }))
    }

    fn still_placed(&self, clip: ClipId, track: TrackId, its_placements: &[ClipPlacement]) -> bool {
        let elsewhere = self.tracks.iter().filter(|t| t.id != track).flat_map(|t| &t.placements);
        its_placements.iter().chain(elsewhere).any(|placed| placed.clip == clip)
    }

    pub(crate) fn cut_in_words(&self, cut: &Cut) -> String {
        let placement = cut.placement();
        let Some(clip) = self.clip(placement.clip) else { return String::new() };
        let plays = self.bars_played_by(placement);
        let played = placement.clip_ticks(clip.length_ticks);
        match *cut {
            Cut::Shortened { ends_at, .. } => {
                let hidden = clip.notes_starting_within(ends_at..played.end);
                let shortened = Shortened {
                    to: self.bars_within(placement, played.start..ends_at),
                    hidden_in: self.bars_within(placement, ends_at..played.end),
                    hidden,
                };
                shortened_words(clip, &plays, &shortened)
            }
            Cut::TakenOut { .. } => taken_out_words(clip, &plays),
            Cut::Split { ends_at, after_starts, .. } => {
                let before = self.bars_within(placement, played.start..ends_at);
                let after = self.bars_within(placement, after_starts..played.end);
                split_around_words(clip, &plays, &before, &after)
            }
            Cut::Trimmed { starts_at, .. } => {
                let trimmed = Trimmed {
                    starts_at_bar: self.bars_within(placement, starts_at..played.end).first,
                    hidden_in: self.bars_within(placement, played.start..starts_at),
                    hidden: clip.notes_starting_within(played.start..starts_at),
                };
                trimmed_words(clip, &trimmed)
            }
        }
    }

    pub(crate) fn resized_in_words(&self, resizing: &Resizing, track: &str) -> Vec<String> {
        let Some(clip) = self.clip(resizing.from.clip) else { return Vec::new() };
        let Resizing { from, played, to, .. } = resizing;
        let named = format!("{} on {}", clip_words(clip), quoted_name(track));
        let hidden_in = |ticks| self.hidden_by_a_resize(clip, *from, ticks);
        let heard_in = |ticks| self.heard_again_by_a_resize(clip, *from, ticks);
        let start_line = (to.start != played.start).then(|| {
            let start_bar = self.bars_of(to.clone()).first;
            if to.start > played.start {
                format!("Trimmed {named} to start at bar {start_bar}; {}", hidden_in(played.start..to.start.min(played.end)))
            } else {
                format!("Extended {named} to start at bar {start_bar}{}", heard_in(to.start..played.start.min(to.end)))
            }
        });
        let end_line = (to.end != played.end).then(|| {
            let to_words = span_words(&self.bars_of(to.clone()));
            if to.end < played.end {
                format!("Shortened {named} to {to_words}; {}", hidden_in(to.end.max(played.start)..played.end))
            } else {
                format!("Lengthened {named} to {to_words}{}", heard_in(played.end.max(to.start)..to.end))
            }
        });
        start_line.into_iter().chain(end_line).collect()
    }

    fn notes_and_bars_in(&self, clip: &Clip, from: ClipPlacement, ticks: Range<u64>) -> (usize, String) {
        (clip.notes_starting_within(from.clip_ticks_over(ticks.clone())), span_words(&self.bars_of(ticks)))
    }

    fn hidden_by_a_resize(&self, clip: &Clip, from: ClipPlacement, ticks: Range<u64>) -> String {
        let (notes, bars) = self.notes_and_bars_in(clip, from, ticks);
        if clip.is_audio() { audio_hidden_words(&bars) } else { hidden_words(notes, &bars, ", not deleted") }
    }

    fn heard_again_by_a_resize(&self, clip: &Clip, from: ClipPlacement, ticks: Range<u64>) -> String {
        let (notes, bars) = self.notes_and_bars_in(clip, from, ticks);
        if clip.is_audio() { audio_heard_words(&bars) } else { heard_again_or_nothing(notes, &bars) }
    }

    fn bars_within(&self, placement: ClipPlacement, clip_ticks: Range<u64>) -> BarSpan {
        self.bars_of(placement.to_timeline(clip_ticks.start)..placement.to_timeline(clip_ticks.end))
    }

    fn covers_itself(&self, track: &Track, moving: ClipPlacement, moved: ClipPlacement, its_own: Vec<ClipPlacement>) -> CommandError {
        CommandError::CoversItself {
            clip: self.clip_name(moving.clip),
            track: track.name.clone(),
            to: self.bars_played_by(moved),
            also_plays: its_own.into_iter().map(|placed| self.bars_played_by(placed)).collect(),
        }
    }

    fn fill_gaps(&mut self, track: TrackId, wanted: Range<u64>) -> Result<Applied, CommandError> {
        self.track_taking_notes(track)?;
        let index = self.track_index(track)?;
        let gaps = self.gaps_on(index, wanted);
        self.check_ids_left(gaps.len())?;
        let name = self.tracks[index].name.clone();
        let first_place = self.clips.len();
        let (placed, clips): (Vec<ClipPlacement>, Vec<MaybeClipAt>) = gaps
            .into_iter()
            .enumerate()
            .map(|(n, gap)| {
                let clip = ClipId(self.fresh_id());
                let empty = Clip::midi(gap.end - gap.start, Vec::new()).named(&name);
                (ClipPlacement::at(clip, gap.start), (first_place + n, clip, Some(empty)))
            })
            .unzip();
        let placements = with_placements_in_order(&self.tracks[index].placements, &placed);
        self.restore_clips(vec![(track, placements)], clips)
    }

    pub fn clips_made_by(&self, part: &Part) -> Vec<Range<u64>> {
        let Some(track) = self.track_with(part.track) else {
            return Vec::new();
        };
        part.clips_made(self.spans_on(track), self.time_signature.ticks_per_bar(), self.length_ticks())
    }

    fn gaps_on(&self, index: usize, wanted: Range<u64>) -> Vec<Range<u64>> {
        let spans = self.spans_on(&self.tracks[index]);
        gaps_to_fill(&spans, wanted, self.time_signature.ticks_per_bar(), self.length_ticks())
    }

    fn placements_without(&self, clip: ClipId) -> Vec<TrackPlacements> {
        self.tracks
            .iter()
            .filter(|t| t.placements.iter().any(|placed| placed.clip == clip))
            .map(|t| (t.id, without_clip(&t.placements, clip)))
            .collect()
    }

    fn split_point_in(&self, placement: ClipPlacement, length_ticks: u64, bar: u32) -> Option<u64> {
        let clip_tick = placement.to_clip(self.tick_of_bar(bar)?, length_ticks)?;
        let after_its_start = clip_tick > placement.clip_ticks(length_ticks).start;
        after_its_start.then_some(clip_tick)
    }

    fn put_in_two_parts(&mut self, track: TrackId, placement: ClipPlacement, parts: SplitParts, clip_tick: u64) -> Result<Applied, CommandError> {
        let clip = placement.clip;
        let place = self.place_of_clip(clip).expect("a placed clip is in the list");
        let second_part = placement.part_after(ClipId(self.fresh_id()), clip_tick, parts.after_plays_from);
        let placements = with_part_after(&self.tracks[self.track_index(track)?].placements, clip, second_part);
        self.restore_clips(vec![(track, placements)], two_parts_in_the_list(place, (clip, parts.before), (second_part.clip, parts.after)).to_vec())
    }

    pub(crate) fn within_what_saves(&self) -> Result<(), CommandError> {
        if let Some(heard) = self.notes_heard_past_reach() {
            return Err(CommandError::TooManyNotesHeard { heard });
        }
        if let Some(times) = self.audio_times_through_past_reach() {
            return Err(CommandError::TooManyAudioTimesThrough { times });
        }
        if let Some(clip) = looped_clip_shorter_than_a_beat(&self.tracks, &self.clips, self.time_signature) {
            return Err(CommandError::LoopShorterThanABeat { clip: self.clip_name(clip) });
        }
        if let Some(clip) = clip_beyond_reach(&self.tracks, &self.clips) {
            return Err(CommandError::BeyondReach { clip: self.clip_name(clip) });
        }
        Ok(())
    }

    pub(crate) fn tick_of_bar(&self, bar: u32) -> Option<u64> {
        bar.checked_sub(1).map(|before| u64::from(before) * self.time_signature.ticks_per_bar())
    }

    pub(crate) fn ticks_of_bars(&self, first: u32, last: u32) -> Option<Range<u64>> {
        let start = self.tick_of_bar(first)?;
        let end = self.tick_of_bar(last)? + self.time_signature.ticks_per_bar();
        Some(start..end)
    }

    pub(crate) fn placed_where(&self, clip: ClipId) -> Option<(TrackId, ClipPlacement)> {
        self.tracks.iter().find_map(|t| t.placements.iter().find(|p| p.clip == clip).map(|p| (t.id, *p)))
    }

    pub(crate) fn clip_name(&self, clip: ClipId) -> String {
        self.clip(clip).map_or_else(String::new, |clip| clip.name().to_string())
    }

    pub(crate) fn bars_played_by(&self, placement: ClipPlacement) -> BarSpan {
        self.bars_of(self.ticks_played_by(placement))
    }

    pub(crate) fn ticks_covered_by(&self, placement: ClipPlacement) -> Range<u64> {
        placement.ticks_covered(self.length_of(placement.clip).unwrap_or(0))
    }

    pub(crate) fn ticks_played_by(&self, placement: ClipPlacement) -> Range<u64> {
        let length = self.length_of(placement.clip).unwrap_or(0);
        placement.ticks_played(length)
    }

    pub(crate) fn length_of(&self, clip: ClipId) -> Option<u64> {
        Some(self.clip(clip)?.length_ticks)
    }

    fn spans_on(&self, track: &Track) -> Vec<Range<u64>> {
        clip_spans(&track.placements, |clip| self.length_of(clip))
    }

    pub(crate) fn bars_of(&self, ticks: Range<u64>) -> BarSpan {
        BarSpan::of(ticks, self.time_signature.ticks_per_bar())
    }

    fn not_a_split_point(&self, track: TrackId, placement: ClipPlacement, bar: u32) -> CommandError {
        CommandError::NotASplitPoint {
            clip: self.clip_name(placement.clip),
            track: self.track_with(track).map_or_else(String::new, |t| t.name.clone()),
            bar,
            plays: self.bars_played_by(placement),
        }
    }

    fn plays_a_gone_clip(&self, tracks: &[TrackPlacements], ids: &[ClipId]) -> bool {
        let ids: HashSet<ClipId> = ids.iter().copied().collect();
        self.tracks
            .iter()
            .any(|t| placements_once_set(t, tracks).iter().any(|p| !ids.contains(&p.clip)))
    }

    fn replace_clips(&mut self, clips: Vec<MaybeClipAt>, order: ClipOrder) -> Vec<MaybeClipAt> {
        let (list, previous_clips) = clips_after(std::mem::take(&mut self.clips), clips, order);
        self.clips = list;
        self.clip_places = places_of(&self.clips);
        previous_clips
    }

    fn replace_placements(&mut self, tracks: Vec<TrackPlacements>) -> Vec<TrackPlacements> {
        let mut previous_tracks: Vec<TrackPlacements> = Vec::with_capacity(tracks.len());
        for (track, placements) in tracks {
            let index = self.track_index(track).expect("restore_clips checked every track");
            let was = std::mem::replace(&mut self.tracks[index].placements, placements);
            previous_tracks.push((track, was));
        }
        previous_tracks.reverse();
        previous_tracks
    }

    fn set_key(&mut self, key: Option<Key>) -> Result<Applied, CommandError> {
        let was = std::mem::replace(&mut self.key, key);
        Ok((Vec::new(), Command::SetKey { key: was }))
    }

    fn change_cycle(&mut self, start_tick: u64, end_tick: u64) -> Result<Applied, CommandError> {
        check_cycle(self.time_signature, (start_tick, end_tick), self.length_ticks())?;
        let (was_start, was_end) = std::mem::replace(&mut self.loop_range, (start_tick, end_tick));
        let inverse = Command::SetLoop {
            start_tick: was_start,
            end_tick: was_end,
        };
        Ok((Vec::new(), inverse))
    }

    pub(crate) fn with_the_cycle_on_when_its_range_is_set(&self, mut commands: Vec<Command>) -> Vec<Command> {
        let sets_the_range = commands.iter().any(|c| matches!(c, Command::SetLoop { .. }));
        let names_the_switch = commands.iter().any(|c| matches!(c, Command::SetCycling { .. }));
        if sets_the_range && !names_the_switch && !self.cycling.is_on() {
            commands.push(Command::SetCycling { cycling: Cycling::On });
        }
        commands
    }

    fn set_cycling(&mut self, cycling: Cycling) -> Command {
        let was = std::mem::replace(&mut self.cycling, cycling);
        Command::SetCycling { cycling: was }
    }

    pub(crate) fn apply_in_a_run(&mut self, command: Command, lookup: &mut Option<ClipLookup>) -> Result<Applied, CommandError> {
        match command {
            Command::AddNote {
                track,
                pitch,
                start_tick,
                duration_ticks,
                velocity,
                lyric,
            } => {
                let lookup = lookup.get_or_insert_with(|| ClipLookup::of(self));
                let placement = match lookup.placement_at(track, start_tick) {
                    Some(placement) => placement,
                    None => self.clip_for_a_note(track, start_tick)?,
                };
                let sound = lookup.sound_of(placement.clip);
                self.add_note_in(placement, sound, Note::new(pitch, start_tick, duration_ticks, velocity).sung(lyric))
            }
            command @ Command::DeleteNotes { .. } => self.apply_invertibly(command),
            command => {
                *lookup = None;
                self.apply_invertibly(command)
            }
        }
    }

    fn add_note(&mut self, track: TrackId, on_timeline: Note) -> Result<Applied, CommandError> {
        let placement = self.clip_for_a_note(track, on_timeline.start_tick)?;
        let sound = self.sound_of_clip(placement.clip);
        self.add_note_in(placement, sound, on_timeline)
    }

    fn add_note_in(&mut self, placement: ClipPlacement, sound: Sound, on_timeline: Note) -> Result<Applied, CommandError> {
        if on_timeline.start_tick >= self.length_ticks() {
            return Err(CommandError::OutOfRange(None));
        }
        let clip = self.clip_mut(placement.clip).expect("placement found its clip");
        if !clip.has_a_note_id_left() {
            return Err(CommandError::NoIdsLeft);
        }
        let clip_start = placement.to_clip(on_timeline.start_tick, clip.length_ticks).expect("clip_at found the tick inside its clip");
        let note = Note { start_tick: clip_start, ..on_timeline };
        let kept = keep_note_rules(note, &placement.clip_ticks(clip.length_ticks), sound, None, NoteChange::Add)?;
        let id = clip.insert_note(kept).expect("a clip on a track that plays notes holds notes");
        let added = vec![NoteRef {
            clip: placement.clip,
            note: id,
        }];
        Ok((added.clone(), Command::DeleteNotes { notes: added }))
    }

    fn move_notes(&mut self, notes: Vec<NoteRef>, delta_ticks: i64, delta_pitch: i32) -> Result<Applied, CommandError> {
        let inverse = Command::MoveNotes {
            notes: notes.clone(),
            delta_ticks: delta_ticks.wrapping_neg(),
            delta_pitch: delta_pitch.wrapping_neg(),
        };
        let kit = kit_pitches();
        let moved = self.edit_notes(notes, |r, n, sound| moved(r, n, delta_ticks, delta_pitch, sound.is_kit().then_some(&kit[..])))?;
        Ok((moved, inverse))
    }

    fn resize_notes(&mut self, notes: Vec<NoteRef>, delta_ticks: i64) -> Result<Applied, CommandError> {
        let inverse = Command::ResizeNotes {
            notes: notes.clone(),
            delta_ticks: delta_ticks.wrapping_neg(),
        };
        let resized = self.edit_notes(notes, |r, n, _| resized(r, n, delta_ticks))?;
        Ok((resized, inverse))
    }

    fn quantise_notes(&mut self, notes: Vec<NoteRef>, step_ticks: u64) -> Result<Applied, CommandError> {
        if step_ticks == 0 {
            return Err(CommandError::NoStep);
        }
        let placed = self.clips_placed(notes.iter().map(|r| r.clip));
        let mut quantised = Vec::with_capacity(notes.len());
        for r in &notes {
            let note = self.note(*r).ok_or(CommandError::UnknownNote(*r))?;
            let start_tick = self.quantised_start(&placed, *r, note.start_tick, SnapGrid::Straight { step: step_ticks });
            self.check_note(&placed, *r, Note { start_tick, ..note }, NoteChange::Edit { was: note })?;
            quantised.push((*r, start_tick));
        }
        let previous = self.set_starts(quantised);
        Ok((notes, Command::RestoreStarts { notes: previous }))
    }

    fn snap_note_ends(&mut self, notes: Vec<NoteRef>, step_ticks: u64) -> Result<Applied, CommandError> {
        if step_ticks == 0 {
            return Err(CommandError::NoStep);
        }
        let placed = self.clips_placed(notes.iter().map(|r| r.clip));
        let mut snapped = Vec::with_capacity(notes.len());
        for r in &notes {
            let note = self.note(*r).ok_or(CommandError::UnknownNote(*r))?;
            if placed.sound_of(r.clip).is_kit() {
                return Err(CommandError::DrumNotesHaveNoLength(*r));
            }
            let times = snapped_times(&placed, *r, note, step_ticks);
            self.check_note(&placed, *r, times.on(note), NoteChange::Edit { was: note })?;
            snapped.push((*r, times));
        }
        let previous = self.set_times(snapped);
        Ok((notes, Command::RestoreTimes { notes: previous }))
    }

    fn swing_notes(&mut self, notes: Vec<NoteRef>, step_ticks: u64, percent: u32) -> Result<Applied, CommandError> {
        let grid = swung_grid(step_ticks, percent, self.time_signature().ticks_per_bar()).map_err(CommandError::BadSwing)?;
        let placed = self.clips_placed(notes.iter().map(|r| r.clip));
        let mut swung = Vec::with_capacity(notes.len());
        for r in &notes {
            let note = self.note(*r).ok_or(CommandError::UnknownNote(*r))?;
            let times = self.swung_times(&placed, *r, note, grid);
            self.check_note(&placed, *r, times.on(note), NoteChange::Edit { was: note })?;
            swung.push((*r, times));
        }
        let previous = self.set_times(swung);
        Ok((notes, Command::RestoreTimes { notes: previous }))
    }

    fn swung_times(&self, placed: &ClipsPlaced, r: NoteRef, note: Note, grid: SnapGrid) -> NoteTimes {
        let start_tick = self.quantised_start(placed, r, note.start_tick, grid);
        NoteTimes { start_tick, duration_ticks: length_keeping_its_end(note.start_tick, note.duration_ticks, start_tick) }
    }

    fn restore_times(&mut self, notes: Vec<(NoteRef, NoteTimes)>) -> Result<Applied, CommandError> {
        let placed = self.clips_placed(notes.iter().map(|(r, _)| r.clip));
        for (r, times) in &notes {
            let note = self.note(*r).ok_or(CommandError::UnknownNote(*r))?;
            self.check_note(&placed, *r, times.on(note), NoteChange::PutBack)?;
        }
        let restored = notes.iter().map(|(r, _)| *r).collect();
        let previous = self.set_times(notes);
        Ok((restored, Command::RestoreTimes { notes: previous }))
    }

    fn set_times(&mut self, notes: Vec<(NoteRef, NoteTimes)>) -> Vec<(NoteRef, NoteTimes)> {
        let had = notes.iter().map(|(r, _)| (*r, NoteTimes::of(self.note(*r).expect("the caller checked the note exists")))).collect();
        let previous = once_per_note(had);
        for (r, times) in notes {
            let note = self.note_mut(r).expect("the caller checked the note exists");
            note.start_tick = times.start_tick;
            note.duration_ticks = times.duration_ticks;
        }
        previous
    }

    fn restore_starts(&mut self, notes: Vec<(NoteRef, u64)>) -> Result<Applied, CommandError> {
        let placed = self.clips_placed(notes.iter().map(|(r, _)| r.clip));
        for (r, start_tick) in &notes {
            let note = self.note(*r).ok_or(CommandError::UnknownNote(*r))?;
            self.check_note(&placed, *r, Note { start_tick: *start_tick, ..note }, NoteChange::PutBack)?;
        }
        let restored = notes.iter().map(|(r, _)| *r).collect();
        let previous = self.set_starts(notes);
        Ok((restored, Command::RestoreStarts { notes: previous }))
    }

    fn set_velocities(&mut self, notes: Vec<(NoteRef, u8)>) -> Result<Applied, CommandError> {
        let mut had = Vec::with_capacity(notes.len());
        for (r, velocity) in &notes {
            let note = self.note(*r).ok_or(CommandError::UnknownNote(*r))?;
            if *velocity > MIDI_MAX {
                return Err(CommandError::OutOfRange(Some(*r)));
            }
            had.push((*r, note.velocity));
        }
        let previous = once_per_note(had);
        for (r, velocity) in notes {
            self.note_mut(r).expect("checked above").velocity = velocity;
        }
        let changed = previous.iter().map(|(r, _)| *r).collect();
        Ok((changed, Command::SetVelocities { notes: previous }))
    }

    fn set_lyrics(&mut self, notes: Vec<(NoteRef, Lyric)>) -> Result<Applied, CommandError> {
        let had = notes
            .iter()
            .map(|(r, _)| self.note(*r).map(|note| (*r, note.lyric)).ok_or(CommandError::UnknownNote(*r)))
            .collect::<Result<Vec<_>, _>>()?;
        let previous = once_per_note(had);
        for (r, lyric) in notes {
            self.note_mut(r).expect("checked above").lyric = lyric;
        }
        let changed = previous.iter().map(|(r, _)| *r).collect();
        Ok((changed, Command::SetLyrics { notes: previous }))
    }

    fn delete_notes(&mut self, notes: Vec<NoteRef>) -> Result<Applied, CommandError> {
        let mut found = Vec::with_capacity(notes.len());
        for r in notes {
            let note = self.note(r).ok_or(CommandError::UnknownNote(r))?;
            found.push((r, note));
        }
        let deleted = once_per_note(found);
        let mut ids_in: HashMap<ClipId, HashSet<NoteId>> = HashMap::new();
        for (r, _) in &deleted {
            ids_in.entry(r.clip).or_default().insert(r.note);
        }
        for (clip, ids) in ids_in {
            self.clip_mut(clip).expect("checked above").remove_notes(&ids);
        }
        Ok((Vec::new(), Command::RestoreNotes { notes: deleted }))
    }

    fn restore_notes(&mut self, notes: Vec<(NoteRef, Note)>) -> Result<Applied, CommandError> {
        let placed = self.clips_placed(notes.iter().map(|(r, _)| r.clip));
        let mut earlier = HashSet::with_capacity(notes.len());
        for (r, note) in &notes {
            self.clip(r.clip).ok_or(CommandError::UnknownNote(*r))?;
            let repeated = !earlier.insert(*r);
            if repeated || self.note(*r).is_some() {
                return Err(CommandError::NoteExists(*r));
            }
            self.check_note(&placed, *r, *note, NoteChange::PutBack)?;
        }
        let restored: Vec<NoteRef> = notes.iter().map(|(r, _)| *r).collect();
        for (clip, notes) in by_clip(notes) {
            self.clip_mut(clip).expect("checked above").restore_notes(notes);
        }
        Ok((restored.clone(), Command::DeleteNotes { notes: restored }))
    }

    fn quantised_start(&self, clips_placed: &ClipsPlaced, r: NoteRef, clip_start: u64, grid: SnapGrid) -> u64 {
        let placed = clips_placed.first_placement(r.clip);
        let clip_ticks = self.clip_ticks_of(clips_placed, r.clip);
        if clip_start < clip_ticks.start {
            return clip_start;
        }
        let reach = reach_in_clip(clip_start, &clip_ticks);
        let start = placed.to_timeline(clip_start);
        let end = quantise_end(start, placed.to_timeline(reach), self.length_ticks());
        let target = nearest_within(start, grid, placed.start_tick..end);
        placed.to_clip(target, u64::MAX).expect("the target lies after the clip's start")
    }

    pub(crate) fn quantise_shift(&self, r: NoteRef, moved_since: i64, grid: SnapGrid) -> Option<i64> {
        let start_in_clip = self.note(r)?.start_tick.checked_add_signed(moved_since)?;
        let quantised = self.quantised_start(&self.clips_placed([r.clip]), r, start_in_clip, grid);
        Some(quantised as i64 - start_in_clip as i64)
    }

    fn set_starts(&mut self, notes: Vec<(NoteRef, u64)>) -> Vec<(NoteRef, u64)> {
        let had = notes.iter().map(|(r, _)| (*r, self.note(*r).expect("the caller checked the note exists").start_tick)).collect();
        let previous = once_per_note(had);
        for (r, start_tick) in notes {
            self.note_mut(r).expect("the caller checked the note exists").start_tick = start_tick;
        }
        previous
    }

    pub(crate) fn clips_placed(&self, clips: impl IntoIterator<Item = ClipId>) -> ClipsPlaced {
        ClipsPlaced::of(&self.tracks, clips)
    }

    fn set_extent(&mut self, bars: u32, loop_range: (u64, u64), clip_lengths: Vec<(ClipId, u64)>) -> Command {
        let inverse = Command::RestoreExtent {
            bars: self.length_bars,
            loop_range: self.loop_range,
            clip_lengths: self.swap_clip_lengths(clip_lengths),
        };
        self.length_bars = bars;
        self.loop_range = loop_range;
        inverse
    }

    fn swap_clip_lengths(&mut self, clip_lengths: Vec<(ClipId, u64)>) -> Vec<(ClipId, u64)> {
        let replaced = clip_lengths
            .iter()
            .filter_map(|(id, _)| Some((*id, self.length_of(*id)?)))
            .collect();
        for (id, length_ticks) in clip_lengths {
            if let Some(clip) = self.clip_mut(id) {
                clip.length_ticks = length_ticks;
            }
        }
        replaced
    }

    fn cycle_for_length(&self, bars: u32) -> (u64, u64) {
        let end = bars as u64 * self.time_signature.ticks_per_bar();
        let (start, cycle_end) = self.loop_range;
        let whole_project = self.loop_range == (0, self.length_ticks());
        let kept = (start, cycle_end.min(end));
        if whole_project || !self.time_signature.holds_a_beat(kept) { (0, end) } else { kept }
    }

    pub(crate) fn track_index(&self, track: TrackId) -> Result<usize, CommandError> {
        self.tracks.iter().position(|t| t.id == track).ok_or(CommandError::UnknownTrack(track))
    }

    pub(crate) fn track_taking_notes(&self, track: TrackId) -> Result<(&Track, Sound), CommandError> {
        let found = self.track_with(track).ok_or(CommandError::UnknownTrack(track))?;
        let sound = found.sound_of_notes().map_err(CommandError::AudioTrack)?;
        Ok((found, sound))
    }

    pub(crate) fn sound_change_crosses_the_kit(&self, track: TrackId, sound: Sound) -> bool {
        self.tracks.iter().any(|t| t.id == track && t.sound().is_some_and(|was| crosses_the_kit(was, sound)))
    }

    pub(crate) fn changes_nothing(&self, command: &Command) -> bool {
        match command {
            Command::SetLength { bars } => *bars == self.length_bars,
            Command::SetLoop { start_tick, end_tick } => (*start_tick, *end_tick) == self.loop_range,
            Command::SetCycling { cycling } => *cycling == self.cycling,
            Command::SetTempo { bpm } => *bpm == self.tempo_bpm,
            Command::SetTimeSignature { time_signature } => *time_signature == self.time_signature,
            Command::RestoreTimeSignature { time_signature, bars } => *time_signature == self.time_signature && *bars == self.length_bars,
            Command::SetMasterVolume { percent } => *percent == self.master_volume(),
            Command::SetKey { key } => *key == self.key,
            Command::SetTone { tone } => *tone == self.tone,
            Command::SetLens { lens } => *lens == self.lens,
            Command::RenameTrack { track, name } => {
                self.track_with(*track).is_some_and(|t| t.name == track_name(name.trim()))
            }
            Command::SetTrackColour { track, colour } => self.track_with(*track).is_some_and(|t| t.colour == *colour),
            Command::SetTrackLocked { track, locked } => self.track_with(*track).is_some_and(|t| t.locked == *locked),
            Command::SetTrackSound { track, sound } => self.track_with(*track).is_some_and(|t| t.sound() == Some(*sound)),
            Command::MoveTrack { track, place } => self.track_index(*track) == Ok(*place),
            Command::RestoreTrackSound { track, sound, settings_tweaked } => {
                self.track_with(*track).is_some_and(|t| t.sound() == Some(*sound) && t.settings_tweaked == *settings_tweaked)
            }
            Command::SetSoundSettings { track, settings } => self
                .track_with(*track)
                .is_some_and(|t| tweak_kept(&t.name, t.sound(), *settings).is_ok_and(|tweak| tweak == t.settings_tweaked)),
            Command::SetGlideTime { track, ms } => self.track_with(*track).is_some_and(|t| u64::from(t.glide_time.ms()) == *ms),
            Command::SetTrackPan { track, pan } => self.track_with(*track).is_some_and(|t| t.strip.pan.towards_the_right() == *pan),
            Command::SetTrackInstrument { track, instrument } => self.track_with(*track).is_some_and(|t| t.instrument == *instrument),
            Command::SetEffect { strip, place, effect } => self.strip(*strip).is_some_and(|s| s.effects.get(*place) == Some(effect)),
            Command::MoveEffect { strip, place, to_strip, to_place } => {
                strip == to_strip && place == to_place && self.strip(*strip).is_some_and(|s| *place < s.effects.len())
            }
            Command::SwitchEffect { strip, place, on } => self.strip(*strip).is_some_and(|s| s.effects_on.get(*place) == Some(on)),
            Command::SetSend { strip, bus, amount } => self.send_changes_nothing(*strip, *bus, *amount),
            Command::RenameSection { section, name } => self.section_named_already(*section, name),
            Command::SetSectionRange { section, start_tick, end_tick } => self.section_over_already(*section, *start_tick..*end_tick),
            Command::EditCurve { of, edit } => self.curve_edit_changes_nothing(*of, edit),
            Command::SetTrackSetting { track, setting } => self.track_with(*track).is_some_and(|t| t.setting_like(*setting) == *setting),
            Command::RenameClip { clip, name } => self.clip(*clip).is_some_and(|c| c.name() == clip_name_as_given(name)),
            Command::RestoreClipName { clip, name } => self.clip(*clip).is_some_and(|c| c.name() == name),
            Command::FadeClip { clip, fades } | Command::RestoreFades { clip, fades } => {
                self.clip(*clip).and_then(Clip::audio_source).is_some_and(|source| source.fades == *fades)
            }
            Command::CrossfadeClips { clip, frames } => self.clip(*clip).and_then(Clip::audio_source).is_some_and(|source| source.crossfade_frames == *frames),
            Command::MoveClip { clip, start_tick, to_track } => self
                .placed_where(*clip)
                .is_some_and(|(on, placed)| placed.start_tick == *start_tick && to_track.is_none_or(|to| to == on)),
            Command::ResizeClip { clip, start_tick, end_tick } => {
                self.placed_where(*clip).is_some_and(|(_, placed)| self.ticks_played_by(placed) == (*start_tick..*end_tick))
            }
            Command::LoopClip { clip, end_tick } => self.looping(*clip, *end_tick).is_ok_and(|looping| {
                let length = self.length_of(*clip).unwrap_or(0);
                looping.to.ticks_covered(length) == looping.from.ticks_covered(length)
            }),
            Command::FillGaps { track, start_tick, end_tick } => {
                self.track_index(*track).is_ok_and(|index| self.gaps_on(index, *start_tick..*end_tick).is_empty())
            }
            Command::QuantiseNotes { notes, step_ticks } => {
                let placed = self.clips_placed(notes.iter().map(|r| r.clip));
                *step_ticks != 0
                    && notes.iter().all(|r| {
                        self.note(*r)
                            .is_some_and(|n| self.quantised_start(&placed, *r, n.start_tick, SnapGrid::Straight { step: *step_ticks }) == n.start_tick)
                    })
            }
            Command::SnapNoteEnds { notes, step_ticks } => {
                let placed = self.clips_placed(notes.iter().map(|r| r.clip));
                *step_ticks != 0
                    && notes.iter().all(|r| self.note(*r).is_some_and(|n| snapped_times(&placed, *r, n, *step_ticks) == NoteTimes::of(n)))
            }
            Command::SwingNotes { notes, step_ticks, percent } => {
                let placed = self.clips_placed(notes.iter().map(|r| r.clip));
                swung_grid(*step_ticks, *percent, self.time_signature().ticks_per_bar()).is_ok_and(|grid| {
                    notes.iter().all(|r| self.note(*r).is_some_and(|n| self.swung_times(&placed, *r, n, grid) == NoteTimes::of(n)))
                })
            }
            Command::SetVelocities { notes } => notes
                .iter()
                .all(|(r, velocity)| self.note(*r).is_some_and(|n| n.velocity == *velocity)),
            Command::SetLyrics { notes } => notes.iter().all(|(r, lyric)| self.note(*r).is_some_and(|n| n.lyric == *lyric)),
            _ => self.bus_command_changes_nothing(command),
        }
    }

    fn clip_for_a_note(&self, track: TrackId, tick: u64) -> Result<ClipPlacement, CommandError> {
        self.track_taking_notes(track)?;
        self.clip_at(track, tick)
    }

    pub fn clip_at(&self, track: TrackId, tick: u64) -> Result<ClipPlacement, CommandError> {
        let track = self.track_with(track).ok_or(CommandError::UnknownTrack(track))?;
        let playing_at = |placement: &ClipPlacement, length_ticks: u64| placement.to_clip(tick, length_ticks).is_some();
        if let Some(found) = self.placement_where(track, playing_at) {
            return Ok(found);
        }
        let repeating_at = |placement: &ClipPlacement, length_ticks: u64| placement.repeats(length_ticks).contains(&tick);
        match self.placement_where(track, repeating_at) {
            Some(_) => Err(self.in_repeats(track, tick)),
            None => Err(self.no_clip_at(track, tick)),
        }
    }

    pub(crate) fn placement_where(&self, track: &Track, wanted: impl Fn(&ClipPlacement, u64) -> bool) -> Option<ClipPlacement> {
        track.placements.iter().find(|placed| self.length_of(placed.clip).is_some_and(|length_ticks| wanted(placed, length_ticks))).copied()
    }

    fn in_repeats(&self, track: &Track, tick: u64) -> CommandError {
        CommandError::InRepeats {
            track: track.id,
            name: track.name.clone(),
            bar: bar_number(tick, self.time_signature.ticks_per_bar()),
        }
    }

    fn no_clip_at(&self, track: &Track, tick: u64) -> CommandError {
        let spans = self.spans_on(track);
        let gap = gap_around(tick, &spans, self.length_ticks());
        let ticks_per_bar = self.time_signature.ticks_per_bar();
        CommandError::NoClipAt {
            track: track.id,
            name: track.name.clone(),
            gap: BarSpan::of(gap, ticks_per_bar),
            clips: in_order(spans).into_iter().map(|span| BarSpan::of(span, ticks_per_bar)).collect(),
        }
    }

    fn edit_notes(
        &mut self,
        refs: Vec<NoteRef>,
        edit: impl Fn(NoteRef, Note, Sound) -> Result<Note, CommandError>,
    ) -> Result<Vec<NoteRef>, CommandError> {
        let placed = self.clips_placed(refs.iter().map(|r| r.clip));
        let mut edited = Vec::with_capacity(refs.len());
        for r in &refs {
            let note = self.note(*r).ok_or(CommandError::UnknownNote(*r))?;
            let edited_note = self.check_note(&placed, *r, edit(*r, note, placed.sound_of(r.clip))?, NoteChange::Edit { was: note })?;
            if self.carries_out_of_the_project(placed.first_placement(r.clip), note, edited_note) {
                return Err(CommandError::OutOfRange(Some(*r)));
            }
            edited.push((*r, edited_note));
        }
        for (r, note) in edited {
            *self.note_mut(r).expect("checked above") = note;
        }
        Ok(refs)
    }

    fn carries_out_of_the_project(&self, placed: ClipPlacement, was: Note, now: Note) -> bool {
        let end = self.length_ticks();
        placed.to_timeline(now.start_tick) >= end && placed.to_timeline(was.start_tick) < end
    }

    fn check_note(&self, placed: &ClipsPlaced, r: NoteRef, note: Note, change: NoteChange) -> Result<Note, CommandError> {
        keep_note_rules(note, &self.clip_ticks_of(placed, r.clip), placed.sound_of(r.clip), Some(r), change)
    }

    fn clip_ticks_of(&self, placed: &ClipsPlaced, clip: ClipId) -> Range<u64> {
        let length = self.clip(clip).expect("the note's clip exists").length_ticks;
        placed.first_placement(clip).clip_ticks(length)
    }

    pub(crate) fn note_ids_in(&self, clip: ClipId) -> HashSet<NoteId> {
        self.clip(clip).map_or_else(HashSet::new, |clip| clip.notes().iter().map(|(id, _)| *id).collect())
    }

    pub(crate) fn note(&self, r: NoteRef) -> Option<Note> {
        self.clip(r.clip)?.note(r.note).copied()
    }

    fn note_mut(&mut self, r: NoteRef) -> Option<&mut Note> {
        self.clip_mut(r.clip)?.note_mut(r.note)
    }
}

pub(crate) fn looped_clip_shorter_than_a_beat(tracks: &[Track], clips: &[(ClipId, Clip)], time_signature: TimeSignature) -> Option<ClipId> {
    let lengths = clip_lengths(clips);
    let beat = time_signature.ticks_per_beat();
    let mut looped = tracks.iter().flat_map(|track| &track.placements).filter(|placed| placed.loop_ticks > 0);
    looped.find(|placed| lengths.get(&placed.clip).is_some_and(|length| *length < beat)).map(|placed| placed.clip)
}

fn clip_beyond_reach(tracks: &[Track], clips: &[(ClipId, Clip)]) -> Option<ClipId> {
    let placed_beyond = |placed: &&ClipPlacement| [placed.start_tick, placed.offset_ticks, placed.loop_ticks].into_iter().any(|ticks| ticks > MAX_TICKS);
    let placed = tracks.iter().flat_map(|track| &track.placements).find(placed_beyond).map(|placed| placed.clip);
    placed.or_else(|| clips.iter().find(|(_, clip)| clip.length_ticks > MAX_TICKS).map(|(id, _)| *id))
}

pub(crate) fn check_length(bars: u32) -> Result<(), CommandError> {
    if !(1..=MAX_BARS).contains(&bars) {
        return Err(CommandError::BadLength { bars });
    }
    Ok(())
}

pub(crate) fn check_cycle(time_signature: TimeSignature, (start_tick, end_tick): (u64, u64), length_ticks: u64) -> Result<(), CommandError> {
    if start_tick >= end_tick || end_tick > length_ticks {
        return Err(CommandError::BadLoop { start_tick, end_tick, length_ticks });
    }
    if !time_signature.holds_a_beat((start_tick, end_tick)) {
        return Err(CommandError::CycleShorterThanABeat { start_tick, end_tick, ticks_per_beat: time_signature.ticks_per_beat() });
    }
    Ok(())
}

fn check_clip_lengths(tracks: &[Track], clips: &[(ClipId, Clip)], restored: &[(ClipId, u64)]) -> Result<(), CommandError> {
    let mut lengths = clip_lengths(clips);
    for (id, length_ticks) in restored {
        let clip = name_of_clip_in(clips, *id).ok_or(CommandError::UnknownClip(*id))?;
        if *length_ticks == 0 {
            return Err(CommandError::NoClipLength { clip });
        }
        if *length_ticks > MAX_TICKS {
            return Err(CommandError::BeyondReach { clip });
        }
    }
    lengths.extend(restored.iter().copied());
    match tracks.iter().find(|track| clips_overlap_on(track, &lengths)) {
        Some(track) => Err(CommandError::ClipsWouldOverlap { track: track.name.clone() }),
        None => Ok(()),
    }
}

fn name_of_clip_in(clips: &[(ClipId, Clip)], id: ClipId) -> Option<String> {
    clips.iter().find(|(each, _)| *each == id).map(|(_, clip)| clip.name().to_string())
}

pub(crate) fn clips_overlap_on(track: &Track, lengths: &HashMap<ClipId, u64>) -> bool {
    any_overlap(&in_order(clip_spans(&track.placements, |clip| lengths.get(&clip).copied())))
}

pub(crate) fn clip_lengths(clips: &[(ClipId, Clip)]) -> HashMap<ClipId, u64> {
    clips.iter().map(|(id, clip)| (*id, clip.length_ticks)).collect()
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::{BarSpan, CommandError, gap_around, gaps_to_fill, in_the_order_to_apply, moved};
    use crate::{Clip, ClipId, Note, NoteId, NoteRef};

    const BAR: u64 = 3840;
    const BAR_1: Range<u64> = 0..BAR;
    const BAR_3: Range<u64> = 2 * BAR..3 * BAR;

    const THIS_FILE: &str = include_str!("commands.rs");

    #[test]
    fn clip_list_entries_apply_from_the_highest_place_down_a_new_part_after_the_clip_already_at_its_place() {
        let new = ClipId(9);
        let entries = vec![(1, ClipId(1), Some(Clip::midi(BAR, Vec::new()))), (2, new, Some(Clip::midi(BAR, Vec::new()))), (2, ClipId(2), None), (4, ClipId(4), None)];

        let order: Vec<(usize, ClipId)> = in_the_order_to_apply(entries, &[new]).into_iter().map(|(place, id, _)| (place, id)).collect();

        assert_eq!(order, vec![(4, ClipId(4)), (2, ClipId(2)), (2, new), (1, ClipId(1))]);
    }

    fn text_between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let from = text.find(start).expect("the start is in the file") + start.len();
        let to = text[from..].find(end).expect("the end follows the start");
        &text[from..from + to]
    }

    fn every_command_variant() -> Vec<&'static str> {
        text_between(THIS_FILE, "pub enum Command {\n", "\n}\n")
            .lines()
            .filter_map(|line| line.strip_prefix("    "))
            .filter(|line| line.starts_with(|c: char| c.is_ascii_uppercase()))
            .map(|line| line.split([' ', '{', '(', ',']).next().expect("a variant has a name"))
            .collect()
    }

    #[test]
    fn whether_a_command_leaves_the_notes_alone_is_said_for_each_command_with_no_catch_all() {
        let answer = text_between(THIS_FILE, "pub(crate) fn leaves_the_notes_alone(&self, project: &Project) -> bool {", "\n    }\n");
        let variants = every_command_variant();

        let arms = answer.lines().map(str::trim).filter(|line| !line.is_empty() && *line != "}");

        assert!(variants.len() > 20, "the enum's variants were read: {variants:?}");
        assert!(answer.trim_start().starts_with("match self {"), "it is a match");
        for arm in arms.skip(1) {
            assert!(arm.starts_with("Command::") || arm.starts_with("| Command::"), "no arm catches what it does not name: {arm}");
        }
        for variant in variants {
            assert!(answer.contains(&format!("Command::{variant} ")), "Command::{variant} is not named");
        }
    }

    #[test]
    fn a_gap_runs_from_the_end_of_the_clip_before_to_the_start_of_the_clip_after() {
        assert_eq!(gap_around(5 * BAR, &[8 * BAR..9 * BAR, 0..2 * BAR], 16 * BAR), 2 * BAR..8 * BAR);
    }

    #[test]
    fn a_gap_with_no_clip_after_runs_to_the_project_end_or_just_past_the_tick() {
        assert_eq!(gap_around(2 * BAR, &[BAR_1], 4 * BAR), BAR..4 * BAR);
        assert_eq!(gap_around(4 * BAR, &[BAR_1], 4 * BAR), BAR..4 * BAR + 1);
    }

    #[test]
    fn a_gap_with_no_clip_before_runs_from_the_start() {
        assert_eq!(gap_around(0, &[BAR_3], 4 * BAR), 0..2 * BAR);
    }

    #[test]
    fn the_gaps_to_fill_skip_clips_before_the_range_and_clips_overlapping_its_start() {
        let clips = [0..2 * BAR, 3 * BAR..5 * BAR];

        assert_eq!(gaps_to_fill(&clips, 4 * BAR..7 * BAR, BAR, 16 * BAR), vec![5 * BAR..7 * BAR]);
    }

    #[test]
    fn a_range_with_no_ticks_on_a_bar_line_has_no_gap_to_fill() {
        assert_eq!(gaps_to_fill(&[], 2 * BAR..2 * BAR, BAR, 16 * BAR), Vec::<Range<u64>>::new());
    }

    #[test]
    fn a_span_of_ticks_is_the_bars_from_its_first_tick_to_its_last() {
        assert_eq!(BarSpan::of(0..BAR, BAR), BarSpan { first: 1, last: 1 });
        assert_eq!(BarSpan::of(BAR..BAR + 1, BAR), BarSpan { first: 2, last: 2 });
        assert_eq!(BarSpan::of(2 * BAR..8 * BAR, BAR), BarSpan { first: 3, last: 8 });
    }

    #[test]
    fn a_span_with_no_ticks_is_the_bar_it_starts_in() {
        assert_eq!(BarSpan::of(BAR..BAR, BAR), BarSpan { first: 2, last: 2 });
    }

    const CLOSED_HAT: u8 = 42;
    const KICK: u8 = 36;
    const CRASH: u8 = 49;
    const SNARE: u8 = 38;
    const SCATTERED_KIT: [u8; 4] = [CLOSED_HAT, KICK, CRASH, SNARE];
    const A_NOTE: NoteRef = NoteRef { clip: ClipId(1), note: NoteId(1) };
    const C4: u8 = 60;

    fn note_at(pitch: u8) -> Note {
        Note::new(pitch, BAR, BAR / 16, 100)
    }

    fn pitch_once_moved(pitch: u8, rows: i32, kit: Option<&[u8]>) -> Result<u8, CommandError> {
        moved(A_NOTE, note_at(pitch), 0, rows, kit).map(|note| note.pitch)
    }

    #[test]
    fn a_hit_moves_along_its_kits_list_of_pads_and_not_by_the_pitch_delta() {
        let kit = Some(&SCATTERED_KIT[..]);
        let each_hit_one_pad_up: Vec<u8> =
            [CLOSED_HAT, KICK, CRASH].into_iter().map(|pad| pitch_once_moved(pad, 1, kit).unwrap()).collect();

        assert_eq!(each_hit_one_pad_up, [KICK, CRASH, SNARE], "6 down, 13 up and 11 down: one pad each, by no one pitch delta");
        assert_eq!(pitch_once_moved(SNARE, -2, kit), Ok(KICK));
    }

    #[test]
    fn a_hit_moved_off_either_end_of_its_kit_is_not_a_pad() {
        let kit = Some(&SCATTERED_KIT[..]);

        assert_eq!(pitch_once_moved(SNARE, 1, kit), Err(CommandError::NotAPad(Some(A_NOTE))));
        assert_eq!(pitch_once_moved(CLOSED_HAT, -1, kit), Err(CommandError::NotAPad(Some(A_NOTE))));
        assert_eq!(pitch_once_moved(KICK, i32::MIN, kit), Err(CommandError::NotAPad(Some(A_NOTE))));
    }

    #[test]
    fn a_note_with_no_kit_moves_by_semitones_and_keeps_its_time_and_length() {
        let moved_up = moved(A_NOTE, note_at(C4), BAR as i64, 5, None).unwrap();

        assert_eq!(moved_up, Note::new(C4 + 5, 2 * BAR, BAR / 16, 100));
        assert_eq!(pitch_once_moved(KICK, 1, None), Ok(KICK + 1), "a kit's pitch on a pitched track is just a pitch");
        assert_eq!(pitch_once_moved(C4, -i32::from(C4) - 1, None), Err(CommandError::OutOfRange(Some(A_NOTE))));
    }
}

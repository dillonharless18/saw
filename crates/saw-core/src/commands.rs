//! The command API: every edit to the project, by hand or by the AI, is a
//! `Command` applied here. A command that fails leaves the project unchanged.

use std::fmt;

use crate::{
    Clip, ClipId, ClipPlacement, Key, MAX_BARS, MAX_TEMPO, MAX_TICKS, MIDI_MAX, MIN_TEMPO, Note, NoteRef, Project, Sound, Track, TrackId,
};
use crate::notation::pads_with_pitches;

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Add a note at an absolute `start_tick`, into the clip placed on `track` there.
    AddNote {
        track: TrackId,
        pitch: u8,
        start_tick: u64,
        duration_ticks: u64,
        velocity: u8,
    },
    /// Shift notes by the same amount in time and pitch.
    MoveNotes {
        notes: Vec<NoteRef>,
        delta_ticks: i64,
        delta_pitch: i32,
    },
    /// Lengthen (or, with a negative delta, shorten) notes by the same amount.
    ResizeNotes {
        notes: Vec<NoteRef>,
        delta_ticks: i64,
    },
    DeleteNotes {
        notes: Vec<NoteRef>,
    },
    /// Move each note's start to the nearest multiple of `step_ticks` on the
    /// project's timeline (halfway goes to the later one). Lengths are kept.
    /// A note that would land outside its clip, or beyond the end of the
    /// project, goes to the step before instead.
    QuantiseNotes {
        notes: Vec<NoteRef>,
        step_ticks: u64,
    },
    /// Put each listed note's start (in its clip) back exactly: the inverse
    /// of `QuantiseNotes`, which moves every note by its own amount.
    RestoreStarts {
        notes: Vec<(NoteRef, u64)>,
    },
    /// Give each listed note the velocity beside it, 0 to 127 as anywhere
    /// else a note is checked. A value for every note: whatever asks
    /// decides the values (and may be stricter) and this only sets them.
    SetVelocities {
        notes: Vec<(NoteRef, u8)>,
    },
    /// Make the project `bars` long. Notes beyond a nearer end are hidden,
    /// not deleted, and the loop is kept inside the project. Each track's
    /// last clip grows to reach a further end, so there is room to write.
    SetLength {
        bars: u32,
    },
    /// Play at `bpm` beats a minute (`MIN_TEMPO` to `MAX_TEMPO`). Notes
    /// keep their places in bars and beats.
    SetTempo {
        bpm: f64,
    },
    /// Add a track called `name` (kept without the space around it), last
    /// in the list, holding one empty clip from bar 1 as long as the
    /// project: somewhere to write, anywhere in it.
    AddTrack {
        name: String,
        /// What the track plays its notes with.
        sound: Sound,
    },
    /// Copy a track: a new track straight after it in the list, called
    /// `name` (by a new track's rule), with a copy of each of its clips, so
    /// that its notes are its own, and the same sound and settings.
    DuplicateTrack {
        track: TrackId,
        name: String,
    },
    /// Call a track `name` (kept without the space around it). The rule is
    /// a new track's: something, and not another track's name.
    RenameTrack {
        track: TrackId,
        name: String,
    },
    /// Play a track's notes with `sound`. Not to or from the drum kit while
    /// the track has notes: a pitch would become a hit, or a hit a pitch.
    SetTrackSound {
        track: TrackId,
        sound: Sound,
    },
    /// Take a track away, with its clips and their notes. Not the last one.
    RemoveTrack {
        track: TrackId,
    },
    /// Put a removed track back exactly: itself at `index` in the list, and
    /// each of its clips at the place it had among the clips. The inverse of
    /// `RemoveTrack`, which is how undo keeps a track's identity.
    RestoreTrack {
        index: usize,
        track: Track,
        clips: Vec<(usize, ClipId, Clip)>,
    },
    /// Set clips exactly, whatever a clip change did to them, keeping their
    /// ids: the inverse of such a change, and the change itself. Each track
    /// in `tracks` gets exactly the placements listed. Each entry of `clips`
    /// is applied in turn: the clip with that id is taken out of the clip
    /// list if it is there, and with `Some` put in at `index`, its place in
    /// the list as it stands at that point. With `None` the index is ignored.
    /// A clip a track places must still be there at the end.
    RestoreClips {
        tracks: Vec<(TrackId, Vec<ClipPlacement>)>,
        clips: Vec<(usize, ClipId, Option<Clip>)>,
    },
    /// Put the project in `key`, or with `None` in no key. No note changes.
    SetKey {
        key: Option<Key>,
    },
    /// Loop [start_tick, end_tick). The range must not be empty and must lie
    /// inside the project.
    SetLoop {
        start_tick: u64,
        end_tick: u64,
    },
    /// Put the length, the loop and the lengths of the clips that were
    /// grown back exactly: the inverse of `SetLength`.
    RestoreExtent {
        bars: u32,
        loop_range: (u64, u64),
        clip_lengths: Vec<(ClipId, u64)>,
    },
    /// Put deleted notes back under their original references: the inverse
    /// of `DeleteNotes`, which is how undo keeps a note's identity.
    RestoreNotes {
        notes: Vec<(NoteRef, Note)>,
    },
}

impl Command {
    /// Whether this command changes only the project's settings (its loop,
    /// tempo, length or key, or a track's name) and not a single note. A change of length can still
    /// hide the bars a proposal was written for; see `Session`.
    pub(crate) fn leaves_the_notes_alone(&self) -> bool {
        matches!(
            self,
            Command::SetLoop { .. }
                | Command::SetTempo { .. }
                | Command::SetLength { .. }
                | Command::RestoreExtent { .. }
                | Command::SetKey { .. }
                // A proposal names its track by id, so the track's name is nothing to it.
                | Command::RenameTrack { .. }
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    /// No clip is placed on the track at that tick.
    NoClipAt { track: TrackId, tick: u64 },
    /// The note doesn't exist (any more).
    UnknownNote(NoteRef),
    /// A note to restore is already there.
    NoteExists(NoteRef),
    /// The note would start outside its clip (a note already hidden past its
    /// end may stay there, up to `MAX_TICKS`), or have a pitch or velocity
    /// outside MIDI's 0–127. `None` is a note being added.
    OutOfRange(Option<NoteRef>),
    /// The note would be shorter than one tick. `None` is a note being added.
    TooShort(Option<NoteRef>),
    /// A project can't be that many bars long.
    BadLength { bars: u32 },
    /// The tempo is outside `MIN_TEMPO` to `MAX_TEMPO`, or not a number.
    BadTempo,
    /// Notes were to be quantised to a step of no length.
    NoStep,
    /// A track cannot be called that: it is no name at all, or another track has it.
    BadTrackName { name: String },
    /// There is no such track (any more).
    UnknownTrack(TrackId),
    /// A track to restore, or one of its clips, is already there.
    TrackExists(TrackId),
    /// The clips to set do not fit the project: a track would play a clip
    /// that is not there, or a clip would go past the end of the clip list.
    ClipsDoNotFit,
    /// A project keeps at least one track.
    LastTrack,
    /// The track has notes, and the change of sound asked for is to or from
    /// the drum kit: its notes would mean something else.
    SoundChangeNeedsNoNotes { track: TrackId },
    /// A track's volume is a fader position from 0 to 1.
    BadVolume,
    /// The note is on a drum track and its pitch is none of the kit's pads.
    /// `None` is a note being added.
    NotAPad(Option<NoteRef>),
    /// The loop would be empty, backwards or reach outside the project,
    /// which is `length_ticks` long.
    BadLoop {
        start_tick: u64,
        end_tick: u64,
        length_ticks: u64,
    },
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommandError::NoClipAt { track, tick } => {
                write!(f, "no clip on track {} at tick {tick}", track.0)
            }
            CommandError::UnknownNote(r) => {
                write!(f, "no note {} in clip {}", r.note.0, r.clip.0)
            }
            CommandError::NoteExists(r) => {
                write!(f, "note {} already exists in clip {}", r.note.0, r.clip.0)
            }
            CommandError::OutOfRange(r) => write!(
                f,
                "{} would start outside its clip or the project, or leave MIDI's 0–127 pitch/velocity range",
                describe(r)
            ),
            CommandError::TooShort(r) => {
                write!(f, "{} would be shorter than one tick", describe(r))
            }
            CommandError::BadLength { bars } => {
                write!(f, "a project must be 1 to {MAX_BARS} bars long (got {bars})")
            }
            CommandError::NoStep => write!(f, "notes cannot be quantised to a step of no length"),
            CommandError::ClipsDoNotFit => write!(
                f,
                "the clips do not fit the project: a track would play a clip that is not there, or a clip would go past the end of the clips"
            ),
            CommandError::BadTrackName { name } if name.trim().is_empty() => write!(f, "a track needs a name"),
            CommandError::BadTrackName { name } => {
                write!(f, "there is already a track called \"{}\"", name.trim())
            }
            CommandError::UnknownTrack(track) => write!(f, "there is no track {}", track.0),
            CommandError::TrackExists(track) => write!(f, "track {} is already there", track.0),
            CommandError::LastTrack => write!(f, "a project keeps at least one track"),
            CommandError::SoundChangeNeedsNoNotes { .. } => write!(
                f,
                "a track's sound can only be changed to or from the drum kit while the track has no notes: \
                 its notes would mean something else. Delete its notes first, or add a new track"
            ),
            CommandError::BadVolume => write!(f, "a track's volume is from 0 (silent) to 1"),
            CommandError::NotAPad(r) => write!(
                f,
                "{} would be on a drum track, which takes only hits on its pads: {}",
                describe(r),
                pads_with_pitches()
            ),
            CommandError::BadTempo => write!(f, "the tempo must be {MIN_TEMPO} to {MAX_TEMPO} bpm"),
            CommandError::BadLoop {
                start_tick,
                end_tick,
                length_ticks,
            } => write!(
                f,
                "a loop must have its end after its start and lie inside the project \
                 (ticks 0 to {length_ticks}); got {start_tick} to {end_tick}"
            ),
        }
    }
}

impl std::error::Error for CommandError {}

fn describe(r: &Option<NoteRef>) -> String {
    match r {
        Some(r) => format!("note {} in clip {}", r.note.0, r.clip.0),
        None => "the new note".to_string(),
    }
}

fn crosses_the_kit(was: Sound, now: Sound) -> bool {
    was.is_kit() != now.is_kit()
}

fn clip_ids_after(mut ids: Vec<ClipId>, clips: &[ClipEntry]) -> Result<Vec<ClipId>, CommandError> {
    for (index, id, clip) in clips {
        ids.retain(|other| other != id);
        if clip.is_some() {
            if *index > ids.len() {
                return Err(CommandError::ClipsDoNotFit);
            }
            ids.insert(*index, *id);
        }
    }
    Ok(ids)
}

fn placements_once_set<'a>(track: &'a Track, tracks: &'a [TrackPlacements]) -> &'a [ClipPlacement] {
    tracks.iter().rev().find(|(id, _)| *id == track.id).map_or(&track.placements, |(_, p)| p)
}

fn moved(r: NoteRef, note: Note, delta_ticks: i64, delta_pitch: i32) -> Result<Note, CommandError> {
    let start_tick = note.start_tick.checked_add_signed(delta_ticks);
    let pitch = shifted_pitch(note.pitch, delta_pitch);
    match (start_tick, pitch) {
        (Some(start_tick), Some(pitch)) => Ok(Note {
            start_tick,
            pitch,
            ..note
        }),
        _ => Err(CommandError::OutOfRange(Some(r))),
    }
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
    let mut once: Vec<(NoteRef, T)> = Vec::with_capacity(entries.len());
    for (r, value) in entries {
        if !once.iter().any(|(seen, _)| *seen == r) {
            once.push((r, value));
        }
    }
    once
}

/// The rules every note in a clip `clip_length` ticks long must keep. Every
/// command that creates or changes a note goes through here. `r` names the
/// note in the error (`None` for a note being added). The note starts inside
/// the clip, unless `change` lets it lie past the clip's end, hidden (kept
/// but not heard), as far as `MAX_TICKS`.
fn check(note: Note, clip_length: u64, sound: Sound, r: Option<NoteRef>, change: NoteChange) -> Result<Note, CommandError> {
    let may_be_hidden = match change {
        NoteChange::Add => false,
        NoteChange::Edit { was } => was.start_tick >= clip_length,
        NoteChange::PutBack => true,
    };
    let starts_inside = note.start_tick < clip_length || (may_be_hidden && note.start_tick <= MAX_TICKS);
    if !starts_inside || note.pitch > MIDI_MAX || note.velocity > MIDI_MAX {
        return Err(CommandError::OutOfRange(r));
    }
    if !sound.plays(note.pitch) {
        return Err(CommandError::NotAPad(r));
    }
    if note.duration_ticks < 1 {
        return Err(CommandError::TooShort(r));
    }
    Ok(note)
}

/// How a note being checked comes to be in its clip, which decides whether
/// it may start past the clip's end, hidden (see `check`). The rule is the
/// one the project's end has: a hidden note may stay hidden.
#[derive(Debug, Clone, Copy)]
enum NoteChange {
    /// It is new, and so is heard: it starts inside the clip.
    Add,
    /// It is edited from `was`. A heard note may not be carried past its
    /// clip's end; one hidden there already may stay hidden, or come back.
    Edit { was: Note },
    /// It is put back exactly as it was, by the inverse of a command, hidden
    /// or not.
    PutBack,
}

type Applied = (Vec<NoteRef>, Command);
type ClipEntry = (usize, ClipId, Option<Clip>);
type ClipAt = (usize, ClipId, Clip);
type TrackPlacements = (TrackId, Vec<ClipPlacement>);

impl Project {
    /// Apply one command. Returns the notes it created or changed.
    pub fn apply(&mut self, command: Command) -> Result<Vec<NoteRef>, CommandError> {
        self.apply_invertibly(command).map(|(touched, _)| touched)
    }

    /// Apply one command. Returns the notes it created or changed, and the
    /// command that undoes it exactly.
    pub(crate) fn apply_invertibly(&mut self, command: Command) -> Result<Applied, CommandError> {
        match command {
            Command::AddNote {
                track,
                pitch,
                start_tick,
                duration_ticks,
                velocity,
            } => self.add_note(track, pitch, start_tick, duration_ticks, velocity),
            Command::MoveNotes {
                notes,
                delta_ticks,
                delta_pitch,
            } => self.move_notes(notes, delta_ticks, delta_pitch),
            Command::ResizeNotes { notes, delta_ticks } => self.resize_notes(notes, delta_ticks),
            Command::QuantiseNotes { notes, step_ticks } => self.quantise_notes(notes, step_ticks),
            Command::RestoreStarts { notes } => self.restore_starts(notes),
            Command::SetVelocities { notes } => self.set_velocities(notes),
            Command::SetLength { bars } => self.set_length(bars),
            Command::SetTempo { bpm } => self.set_tempo(bpm),
            Command::AddTrack { name, sound } => self.add_track_with_room(name, sound),
            Command::DuplicateTrack { track, name } => self.duplicate_track(track, name),
            Command::RenameTrack { track, name } => self.rename_track(track, name),
            Command::SetTrackSound { track, sound } => self.set_track_sound(track, sound),
            Command::RemoveTrack { track } => self.remove_track(track),
            Command::RestoreTrack { index, track, clips } => self.restore_track(index, track, clips),
            Command::RestoreClips { tracks, clips } => self.restore_clips(tracks, clips),
            Command::SetKey { key } => self.set_key(key),
            Command::SetLoop { start_tick, end_tick } => self.change_loop(start_tick, end_tick),
            Command::RestoreExtent {
                bars,
                loop_range,
                clip_lengths,
            } => Ok((Vec::new(), self.set_extent(bars, loop_range, clip_lengths))),
            Command::DeleteNotes { notes } => self.delete_notes(notes),
            Command::RestoreNotes { notes } => self.restore_notes(notes),
        }
    }

    fn set_length(&mut self, bars: u32) -> Result<Applied, CommandError> {
        if !(1..=MAX_BARS).contains(&bars) {
            return Err(CommandError::BadLength { bars });
        }
        let loop_range = self.loop_for_length(bars);
        let grow = self.clips_to_grow(bars);
        Ok((Vec::new(), self.set_extent(bars, loop_range, grow)))
    }

    fn set_tempo(&mut self, bpm: f64) -> Result<Applied, CommandError> {
        // A NaN is in no range, so it is refused here too.
        if !(MIN_TEMPO..=MAX_TEMPO).contains(&bpm) {
            return Err(CommandError::BadTempo);
        }
        let was = std::mem::replace(&mut self.tempo_bpm, bpm);
        Ok((Vec::new(), Command::SetTempo { bpm: was }))
    }

    fn add_track_with_room(&mut self, name: String, sound: Sound) -> Result<Applied, CommandError> {
        let wanted = self.usable_track_name(&name, None)?;
        let room = Clip::midi(self.length_ticks(), Vec::new());
        let track = self.add_track_holding(wanted, sound, room);
        Ok((Vec::new(), Command::RemoveTrack { track }))
    }

    fn duplicate_track(&mut self, track: TrackId, name: String) -> Result<Applied, CommandError> {
        let index = self.track_index(track)?;
        let wanted = self.usable_track_name(&name, None)?;
        let original = self.tracks[index].clone();
        let placements = self.copy_clips_for(&original.placements);
        let id = TrackId(self.fresh_id());
        let copy = Track {
            id,
            name: wanted.to_string(),
            placements,
            ..original
        };
        self.tracks.insert(index + 1, copy);
        Ok((Vec::new(), Command::RemoveTrack { track: id }))
    }

    fn copy_clips_for(&mut self, placements: &[ClipPlacement]) -> Vec<ClipPlacement> {
        let mut copies: Vec<(ClipId, ClipId)> = Vec::new();
        let mut copied = Vec::with_capacity(placements.len());
        for placed in placements {
            let copy = match copies.iter().find(|(of, _)| *of == placed.clip) {
                Some((_, copy)) => *copy,
                None => {
                    let Some(clip) = self.clip(placed.clip).cloned() else {
                        continue;
                    };
                    let copy = self.add_clip(clip);
                    copies.push((placed.clip, copy));
                    copy
                }
            };
            copied.push(ClipPlacement {
                clip: copy,
                start_tick: placed.start_tick,
            });
        }
        copied
    }

    fn rename_track(&mut self, track: TrackId, name: String) -> Result<Applied, CommandError> {
        let index = self.track_index(track)?;
        let wanted = self.usable_track_name(&name, Some(track))?;
        let was = std::mem::replace(&mut self.tracks[index].name, wanted.to_string());
        Ok((Vec::new(), Command::RenameTrack { track, name: was }))
    }

    fn usable_track_name<'n>(&self, name: &'n str, renaming: Option<TrackId>) -> Result<&'n str, CommandError> {
        let wanted = name.trim();
        let taken = self.tracks.iter().any(|t| Some(t.id) != renaming && t.name == wanted);
        if wanted.is_empty() || taken {
            return Err(CommandError::BadTrackName { name: name.to_string() });
        }
        Ok(wanted)
    }

    fn set_track_sound(&mut self, track: TrackId, sound: Sound) -> Result<Applied, CommandError> {
        let index = self.track_index(track)?;
        let was = self.tracks[index].sound;
        if crosses_the_kit(was, sound) && self.track_holds_notes(index) {
            return Err(CommandError::SoundChangeNeedsNoNotes { track });
        }
        self.tracks[index].sound = sound;
        Ok((Vec::new(), Command::SetTrackSound { track, sound: was }))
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

    fn clips_only_it_played(&self, removed: &Track) -> Vec<usize> {
        let its_own = |clip: ClipId| {
            removed.placements.iter().any(|p| p.clip == clip) && self.placements_of(clip).next().is_none()
        };
        (0..self.clips.len()).filter(|i| its_own(self.clips[*i].0)).collect()
    }

    fn take_clips_at(&mut self, ascending: &[usize]) -> Vec<ClipAt> {
        let mut taken: Vec<ClipAt> = ascending
            .iter()
            .rev()
            .map(|i| {
                let (id, clip) = self.take_clip_at(*i);
                (*i, id, clip)
            })
            .collect();
        taken.reverse();
        taken
    }

    fn restore_track(&mut self, index: usize, track: Track, clips: Vec<ClipAt>) -> Result<Applied, CommandError> {
        if self.clashes_on_restore(index, &track, &clips) {
            return Err(CommandError::TrackExists(track.id));
        }
        let id = track.id;
        self.tracks.insert(index, track);
        for (place, clip_id, clip) in clips {
            self.put_clip_at(place, clip_id, clip);
        }
        Ok((self.notes_on_track(id), Command::RemoveTrack { track: id }))
    }

    fn clashes_on_restore(&self, index: usize, track: &Track, clips: &[ClipAt]) -> bool {
        self.tracks.iter().any(|t| t.id == track.id || t.name == track.name)
            || clips.iter().any(|(_, id, _)| self.clip(*id).is_some())
            || index > self.tracks.len()
            || clips.iter().enumerate().any(|(n, (place, _, _))| *place > self.clips.len() + n)
    }

    fn notes_on_track(&self, id: TrackId) -> Vec<NoteRef> {
        self.timeline_notes().iter().filter(|n| n.track == id).map(|n| n.id).collect()
    }

    fn restore_clips(&mut self, tracks: Vec<TrackPlacements>, clips: Vec<ClipEntry>) -> Result<Applied, CommandError> {
        let ids = clip_ids_after(self.clips.iter().map(|(id, _)| *id).collect(), &clips)?;
        for (track, _) in &tracks {
            self.track_index(*track)?;
        }
        if self.plays_a_gone_clip(&tracks, &ids) {
            return Err(CommandError::ClipsDoNotFit);
        }
        let previous_clips = self.replace_clips(clips);
        let previous_tracks = self.replace_placements(tracks);
        Ok((
            Vec::new(),
            Command::RestoreClips {
                tracks: previous_tracks,
                clips: previous_clips,
            },
        ))
    }

    fn plays_a_gone_clip(&self, tracks: &[TrackPlacements], ids: &[ClipId]) -> bool {
        self.tracks
            .iter()
            .any(|t| placements_once_set(t, tracks).iter().any(|p| !ids.contains(&p.clip)))
    }

    fn replace_clips(&mut self, clips: Vec<ClipEntry>) -> Vec<ClipEntry> {
        let mut previous_clips: Vec<ClipEntry> = Vec::with_capacity(clips.len());
        for (index, id, clip) in clips {
            let at = self.clips.iter().position(|(other, _)| *other == id);
            let previous = match at {
                Some(at) => (at, Some(self.take_clip_at(at).1)),
                None => (index, None),
            };
            previous_clips.push((previous.0, id, previous.1));
            if let Some(clip) = clip {
                self.put_clip_at(index, id, clip);
            }
        }
        previous_clips.reverse();
        previous_clips
    }

    fn replace_placements(&mut self, tracks: Vec<TrackPlacements>) -> Vec<TrackPlacements> {
        let mut previous_tracks: Vec<TrackPlacements> = Vec::with_capacity(tracks.len());
        for (track, placements) in tracks {
            let index = self.track_index(track).expect("checked above");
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

    fn change_loop(&mut self, start_tick: u64, end_tick: u64) -> Result<Applied, CommandError> {
        let length_ticks = self.length_ticks();
        if start_tick >= end_tick || end_tick > length_ticks {
            return Err(CommandError::BadLoop {
                start_tick,
                end_tick,
                length_ticks,
            });
        }
        let (was_start, was_end) = std::mem::replace(&mut self.loop_range, (start_tick, end_tick));
        let inverse = Command::SetLoop {
            start_tick: was_start,
            end_tick: was_end,
        };
        Ok((Vec::new(), inverse))
    }

    fn add_note(&mut self, track: TrackId, pitch: u8, start_tick: u64, duration_ticks: u64, velocity: u8) -> Result<Applied, CommandError> {
        let placement = self.placement_at(track, start_tick).ok_or(CommandError::NoClipAt {
            track,
            tick: start_tick,
        })?;
        if start_tick >= self.length_ticks() {
            return Err(CommandError::OutOfRange(None));
        }
        let sound = self.sound_of_clip(placement.clip);
        let clip = self.clip_mut(placement.clip).expect("placement found its clip");
        let clip_start = placement.to_clip(start_tick, clip.length_ticks).expect("placement_at found the tick inside its clip");
        let note = Note::new(pitch, clip_start, duration_ticks, velocity);
        let id = clip.insert_note(check(note, clip.length_ticks, sound, None, NoteChange::Add)?);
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
        let moved = self.edit_notes(notes, |r, n| moved(r, n, delta_ticks, delta_pitch))?;
        Ok((moved, inverse))
    }

    fn resize_notes(&mut self, notes: Vec<NoteRef>, delta_ticks: i64) -> Result<Applied, CommandError> {
        let inverse = Command::ResizeNotes {
            notes: notes.clone(),
            delta_ticks: delta_ticks.wrapping_neg(),
        };
        let resized = self.edit_notes(notes, |r, n| resized(r, n, delta_ticks))?;
        Ok((resized, inverse))
    }

    fn quantise_notes(&mut self, notes: Vec<NoteRef>, step_ticks: u64) -> Result<Applied, CommandError> {
        if step_ticks == 0 {
            return Err(CommandError::NoStep);
        }
        let mut quantised = Vec::with_capacity(notes.len());
        for r in &notes {
            let note = self.note(*r).ok_or(CommandError::UnknownNote(*r))?;
            let start_tick = self.quantised_start(*r, note.start_tick, step_ticks);
            self.check_note(*r, Note { start_tick, ..note }, NoteChange::Edit { was: note })?;
            quantised.push((*r, start_tick));
        }
        let previous = self.set_starts(quantised);
        Ok((notes, Command::RestoreStarts { notes: previous }))
    }

    fn restore_starts(&mut self, notes: Vec<(NoteRef, u64)>) -> Result<Applied, CommandError> {
        for (r, start_tick) in &notes {
            let note = self.note(*r).ok_or(CommandError::UnknownNote(*r))?;
            self.check_note(*r, Note { start_tick: *start_tick, ..note }, NoteChange::PutBack)?;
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

    fn delete_notes(&mut self, notes: Vec<NoteRef>) -> Result<Applied, CommandError> {
        let mut found = Vec::with_capacity(notes.len());
        for r in notes {
            let note = self.note(r).ok_or(CommandError::UnknownNote(r))?;
            found.push((r, note));
        }
        let deleted = once_per_note(found);
        for (r, _) in &deleted {
            self.clip_mut(r.clip).expect("checked above").remove_note(r.note);
        }
        Ok((Vec::new(), Command::RestoreNotes { notes: deleted }))
    }

    fn restore_notes(&mut self, notes: Vec<(NoteRef, Note)>) -> Result<Applied, CommandError> {
        for (i, (r, note)) in notes.iter().enumerate() {
            self.clip(r.clip).ok_or(CommandError::UnknownNote(*r))?;
            let repeated = notes[..i].iter().any(|(earlier, _)| earlier == r);
            if repeated || self.note(*r).is_some() {
                return Err(CommandError::NoteExists(*r));
            }
            self.check_note(*r, *note, NoteChange::PutBack)?;
        }
        let restored: Vec<NoteRef> = notes.iter().map(|(r, _)| *r).collect();
        for (r, note) in notes {
            self.clip_mut(r.clip).expect("checked above").restore_note(r.note, note);
        }
        Ok((restored.clone(), Command::DeleteNotes { notes: restored }))
    }

    /// Where `QuantiseNotes` puts a note of `clip_start` (its start in its
    /// clip): the nearest multiple of `step` on the timeline, the later of
    /// two equally near. If that carries a heard note out of its clip, or a
    /// note inside the project beyond its end, the multiple on the other side
    /// is taken; if that will not do either, the note stays where it is.
    fn quantised_start(&self, r: NoteRef, clip_start: u64, step: u64) -> u64 {
        let placed = self.first_placement_of(r.clip);
        let clip_length = self.clip(r.clip).expect("the note's clip exists").length_ticks;
        // A note already hidden beyond its clip's end may stay beyond it, as far as any tick may reach.
        let reach = if clip_start < clip_length { clip_length } else { MAX_TICKS + 1 };
        let clip_end = placed.to_timeline(reach);
        let start = placed.to_timeline(clip_start);
        // A note already hidden beyond the end of the project may stay beyond it.
        let project_end = self.length_ticks();
        let end = if start < project_end { clip_end.min(project_end) } else { clip_end };
        let fits = |tick: u64| (placed.start_tick..end).contains(&tick);

        let before = start - start % step;
        let after = before + step;
        let (nearest, other) = if start - before < after - start { (before, after) } else { (after, before) };
        let target = if fits(nearest) {
            nearest
        } else if fits(other) {
            other
        } else {
            start
        };
        // The target lies in the note's reach: `start` does, and the others are checked against `end`, which is within
        // `clip_end`. So this is its clip tick.
        placed.to_clip(target, reach).expect("the target lies within the note's reach")
    }

    /// How far `QuantiseNotes` would move note `r` (see `quantised_start`):
    /// later if positive, earlier if negative. `None` if there is no such note.
    pub(crate) fn quantise_shift(&self, r: NoteRef, step: u64) -> Option<i64> {
        let note = self.note(r)?;
        let quantised = self.quantised_start(r, note.start_tick, step);
        // Both are starts in one clip, hidden or not: at most `MAX_TICKS`, far below what an i64 holds.
        Some(quantised as i64 - note.start_tick as i64)
    }

    /// Give each listed note the start beside it (in its clip), which the
    /// caller has checked. Returns what each had, once per note, to put back.
    fn set_starts(&mut self, notes: Vec<(NoteRef, u64)>) -> Vec<(NoteRef, u64)> {
        let had = notes.iter().map(|(r, _)| (*r, self.note(*r).expect("the caller checked the note exists").start_tick)).collect();
        let previous = once_per_note(had);
        for (r, start_tick) in notes {
            self.note_mut(r).expect("the caller checked the note exists").start_tick = start_tick;
        }
        previous
    }

    /// Where `clip` first plays: its earliest placement, or, if it is not
    /// placed, one at tick 0, so its notes are read as they would be there.
    fn first_placement_of(&self, clip: ClipId) -> ClipPlacement {
        self.placements_of(clip).min_by_key(|p| p.start_tick).copied().unwrap_or(ClipPlacement { clip, start_tick: 0 })
    }

    fn placements_of(&self, clip: ClipId) -> impl Iterator<Item = &ClipPlacement> {
        self.tracks.iter().flat_map(|t| &t.placements).filter(move |p| p.clip == clip)
    }

    /// The clips that would have to grow for a project `bars` long to be
    /// writable up to its end, with the length each would need: on each
    /// track, the clip placed last in time, if it is placed only once
    /// (growing a clip that plays in several places would make them overlap).
    fn clips_to_grow(&self, bars: u32) -> Vec<(ClipId, u64)> {
        let end = bars as u64 * self.time_signature.ticks_per_bar();
        self.tracks
            .iter()
            .filter_map(|t| t.placements.iter().max_by_key(|p| p.start_tick))
            .filter(|last| self.placements_of(last.clip).count() == 1)
            .filter_map(|last| {
                // The clip's tick at the project's end, with no bound: the clip is to grow to reach it. 0 if the end is before the clip.
                let needed = last.to_clip(end, u64::MAX).unwrap_or(0);
                let clip = self.clip(last.clip)?;
                (clip.length_ticks < needed).then_some((last.clip, needed))
            })
            .collect()
    }

    /// Set the length, the loop and the listed clips' lengths. Returns the
    /// command that puts all three back exactly.
    fn set_extent(&mut self, bars: u32, loop_range: (u64, u64), clip_lengths: Vec<(ClipId, u64)>) -> Command {
        let previous_lengths = clip_lengths
            .iter()
            .filter_map(|(id, _)| Some((*id, self.clip(*id)?.length_ticks)))
            .collect();
        let inverse = Command::RestoreExtent {
            bars: self.length_bars,
            loop_range: self.loop_range,
            clip_lengths: previous_lengths,
        };
        self.length_bars = bars;
        self.loop_range = loop_range;
        for (id, length_ticks) in clip_lengths {
            if let Some(clip) = self.clip_mut(id) {
                clip.length_ticks = length_ticks;
            }
        }
        inverse
    }

    /// The loop a project `bars` long should have, given the one it has now.
    fn loop_for_length(&self, bars: u32) -> (u64, u64) {
        let end = bars as u64 * self.time_signature.ticks_per_bar();
        let (start, loop_end) = self.loop_range;
        let whole_project = self.loop_range == (0, self.length_ticks());
        if whole_project || start >= end {
            (0, end)
        } else {
            (start, loop_end.min(end))
        }
    }

    /// Where `track` is in the list of tracks, or that there is no such track.
    fn track_index(&self, track: TrackId) -> Result<usize, CommandError> {
        self.tracks.iter().position(|t| t.id == track).ok_or(CommandError::UnknownTrack(track))
    }

    /// Whether applying `command` would leave the project exactly as it is.
    /// The undo history uses this so that a step that does nothing is not a step.
    pub(crate) fn changes_nothing(&self, command: &Command) -> bool {
        match command {
            Command::SetLength { bars } => *bars == self.length_bars && self.clips_to_grow(*bars).is_empty(),
            Command::SetLoop { start_tick, end_tick } => (*start_tick, *end_tick) == self.loop_range,
            Command::SetTempo { bpm } => *bpm == self.tempo_bpm,
            Command::SetKey { key } => *key == self.key,
            Command::RenameTrack { track, name } => {
                self.tracks.iter().any(|t| t.id == *track && t.name == name.trim())
            }
            Command::SetTrackSound { track, sound } => self.tracks.iter().any(|t| t.id == *track && t.sound == *sound),
            Command::QuantiseNotes { notes, step_ticks } => {
                *step_ticks != 0
                    && notes.iter().all(|r| {
                        self.note(*r)
                            .is_some_and(|n| self.quantised_start(*r, n.start_tick, *step_ticks) == n.start_tick)
                    })
            }
            Command::SetVelocities { notes } => notes
                .iter()
                .all(|(r, velocity)| self.note(*r).is_some_and(|n| n.velocity == *velocity)),
            _ => false,
        }
    }

    /// The clip placement on `track` that covers absolute `tick`, if any.
    fn placement_at(&self, track: TrackId, tick: u64) -> Option<ClipPlacement> {
        let track = self.tracks.iter().find(|t| t.id == track)?;
        track
            .placements
            .iter()
            .find(|pl| self.clip(pl.clip).is_some_and(|c| pl.to_clip(tick, c.length_ticks).is_some()))
            .copied()
    }

    /// Replace each referenced note with `edit(note)`, which must still keep
    /// the note rules. Every edit is checked before any is written, so one
    /// failure leaves the project unchanged.
    fn edit_notes(
        &mut self,
        refs: Vec<NoteRef>,
        edit: impl Fn(NoteRef, Note) -> Result<Note, CommandError>,
    ) -> Result<Vec<NoteRef>, CommandError> {
        let mut edited = Vec::with_capacity(refs.len());
        for r in &refs {
            let note = self.note(*r).ok_or(CommandError::UnknownNote(*r))?;
            let edited_note = self.check_note(*r, edit(*r, note)?, NoteChange::Edit { was: note })?;
            // An edit may not carry a note out of the project (one already hidden beyond the end may stay there).
            let placed = self.first_placement_of(r.clip);
            let end = self.length_ticks();
            if placed.to_timeline(edited_note.start_tick) >= end && placed.to_timeline(note.start_tick) < end {
                return Err(CommandError::OutOfRange(Some(*r)));
            }
            edited.push((*r, edited_note));
        }
        for (r, note) in edited {
            *self.note_mut(r).expect("checked above") = note;
        }
        Ok(refs)
    }

    /// `check` for `note` as note `r`, in `r`'s clip, which the caller has
    /// found is there.
    fn check_note(&self, r: NoteRef, note: Note, change: NoteChange) -> Result<Note, CommandError> {
        let clip_length = self.clip(r.clip).expect("the note's clip exists").length_ticks;
        check(note, clip_length, self.sound_of_clip(r.clip), Some(r), change)
    }

    pub(crate) fn has_note(&self, r: NoteRef) -> bool {
        self.note(r).is_some()
    }

    pub(crate) fn note(&self, r: NoteRef) -> Option<Note> {
        self.clip(r.clip)?.notes().iter().find(|(id, _)| *id == r.note).map(|(_, n)| *n)
    }

    fn note_mut(&mut self, r: NoteRef) -> Option<&mut Note> {
        self.clip_mut(r.clip)?.notes_mut().iter_mut().find(|(id, _)| *id == r.note).map(|(_, n)| n)
    }
}

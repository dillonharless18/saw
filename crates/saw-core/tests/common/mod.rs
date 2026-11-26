//! Fixtures shared by the core's integration tests.

// Each test binary uses its own subset.
#![allow(dead_code)]

use saw_core::{Clip, ClipId, Command, Note, NoteId, NoteRef, Project, TimeSignature, TrackId};

pub const C4: u8 = 60;
pub const E4: u8 = 64;
pub const G4: u8 = 67;
pub const C5: u8 = 72;
pub const BAR: u64 = 3_840;
/// A 1/16 note, the length most fixture notes have (and the usual grid step).
pub const SIXTEENTH: u64 = 240;
pub const EIGHTH: u64 = 480;
pub const QUARTER: u64 = 960;

pub const FIXTURE_CLIP_START: u64 = 2 * BAR;
pub const FIXTURE_CLIP_LENGTH: u64 = 2 * BAR;
pub const FIXTURE_CLIP_END: u64 = FIXTURE_CLIP_START + FIXTURE_CLIP_LENGTH;

pub fn four_four() -> Project {
    Project::new(120.0, TimeSignature::new(4, 4))
}

pub fn one_clip_project(clip: Clip, at_tick: u64) -> (Project, TrackId, ClipId) {
    let mut p = four_four();
    let clip = p.add_clip(clip);
    let track = p.add_track("Synth");
    p.place_clip(track, clip, at_tick);
    (p, track, clip)
}

/// 4/4 project with one track holding a 2-bar clip placed at bar 3 (tick 7_680),
/// so clip-relative and absolute ticks differ.
pub fn project_with(notes: Vec<Note>) -> (Project, TrackId) {
    let (p, track, _) = one_clip_project(Clip::midi(FIXTURE_CLIP_LENGTH, notes), FIXTURE_CLIP_START);
    (p, track)
}

pub fn add_sixteenth(track: TrackId, pitch: u8, start_tick: u64) -> Command {
    Command::AddNote { track, pitch, start_tick, duration_ticks: SIXTEENTH, velocity: 100 }
}

/// (pitch, absolute start, duration, velocity) of every note on the timeline.
pub fn summary(p: &Project) -> Vec<(u8, u64, u64, u8)> {
    p.timeline_notes()
        .iter()
        .map(|n| (n.pitch, n.start_tick, n.duration_ticks, n.velocity))
        .collect()
}

/// References of the timeline notes, in timeline order.
pub fn refs(p: &Project) -> Vec<NoteRef> {
    p.timeline_notes().iter().map(|n| n.id).collect()
}

pub fn refs_of<const N: usize>(p: &Project) -> [NoteRef; N] {
    refs(p).try_into().unwrap_or_else(|found: Vec<NoteRef>| panic!("expected {N} notes, found {}", found.len()))
}

pub fn a_note_not_in_the_clip_of(real: NoteRef) -> NoteRef {
    NoteRef { note: NoteId(99), ..real }
}

/// Make `clip` `ticks` long and nothing else, as a clip command that
/// shortens or lengthens a clip will. Through `RestoreExtent`, which sets
/// clip lengths exactly, keeping the project's own length and loop.
pub fn set_clip_length(p: &mut Project, clip: ClipId, ticks: u64) {
    let (bars, loop_range) = (p.length_bars(), p.loop_range());
    p.apply(Command::RestoreExtent { bars, loop_range, clip_lengths: vec![(clip, ticks)] })
        .expect("a clip can be given any length");
}

use saw_core::{Clip, Command, Note, Project, Sound, TimeSignature, TrackId, TrackSetting};

use crate::stereo::Stereo;
use crate::{AudioProcessor, Sequence, create_engine};

const SAMPLE_RATE: u32 = 16_000;
const HALF_A_SECOND: usize = SAMPLE_RATE as usize / 2;
const PAST_THE_FADE_IN: usize = SAMPLE_RATE as usize / 10;
const A_FEW_MS: usize = SAMPLE_RATE as usize / 200;
const TWO_BARS: u64 = 7_680;
const BEAT: u64 = 960;
const LOUD: u8 = 110;
const C4: u8 = 60;
const E4: u8 = 64;
const G4: u8 = 67;
const A1: u8 = 33;
const TURNED_DOWN: f32 = 0.6;
const ROUNDING: f32 = 1e-6;
const HEARD: f32 = 1e-3;
const FIRST: usize = 0;
const SECOND: usize = 1;

struct Frame {
    out: Stereo,
    strips: [Stereo; 2],
    leftover: Stereo,
}

fn notes_for(sound: Sound) -> Vec<Note> {
    match sound {
        Sound::Bass => vec![Note::new(A1, 0, BEAT, LOUD), Note::new(A1 + 7, BEAT / 2, BEAT, LOUD)],
        _ => vec![Note::new(C4, 0, TWO_BARS, LOUD), Note::new(E4, BEAT, BEAT, LOUD), Note::new(G4, BEAT / 2, BEAT, LOUD)],
    }
}

fn two_tracks(first: Sound, second: Sound) -> (Project, [TrackId; 2]) {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, TWO_BARS);
    let tracks = [first, second].map(|sound| {
        let clip = p.add_clip(Clip::midi(TWO_BARS, notes_for(sound)));
        let track = p.add_track_playing("Track", sound);
        p.place_clip(track, clip, 0);
        track
    });
    p.set_track_setting(tracks[SECOND], TrackSetting::Volume(TURNED_DOWN)).unwrap();
    (p, tracks)
}

fn with_muted(mut p: Project, track: TrackId) -> Project {
    p.set_track_setting(track, TrackSetting::Muted(true)).unwrap();
    p
}

fn playing(p: &Project) -> (crate::EngineHandle, AudioProcessor) {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.load(Sequence::from_project(p, SAMPLE_RATE));
    handle.play();
    processor.apply_pending_commands();
    (handle, processor)
}

fn frames(processor: &mut AudioProcessor, count: usize) -> Vec<Frame> {
    (0..count)
        .map(|_| {
            let out = processor.next_frame();
            let strips = &processor.strips;
            Frame { out, strips: [strips.heard(FIRST), strips.heard(SECOND)], leftover: strips.leftover() }
        })
        .collect()
}

fn played(p: &Project) -> Vec<Frame> {
    frames(&mut playing(p).1, HALF_A_SECOND)
}

fn apart(a: Stereo, b: Stereo) -> f32 {
    (a.left - b.left).abs().max((a.right - b.right).abs())
}

fn peak(sides: impl Iterator<Item = Stereo>) -> f32 {
    sides.fold(0.0, |m, s| m.max(s.left.abs()).max(s.right.abs()))
}

fn each_strip_is_its_track_alone(first: Sound, second: Sound) {
    let (p, tracks) = two_tracks(first, second);
    let both = played(&p);

    for (slot, other) in [(FIRST, tracks[SECOND]), (SECOND, tracks[FIRST])] {
        let alone = played(&with_muted(p.clone(), other));
        assert!(peak(alone.iter().map(|f| f.out)) > 0.05, "{first:?} and {second:?}: slot {slot} is heard alone");
        for (at, (both, alone)) in both.iter().zip(&alone).enumerate().skip(PAST_THE_FADE_IN) {
            assert_eq!(both.strips[slot], alone.out, "{first:?} and {second:?}: slot {slot} at frame {at}");
        }
    }
}

#[test]
fn with_two_synth_tracks_each_strip_carries_only_its_own_tracks_signal() {
    each_strip_is_its_track_alone(Sound::Synth, Sound::Strings);
}

#[test]
fn a_bass_tracks_one_note_voice_lands_only_in_its_own_strip() {
    each_strip_is_its_track_alone(Sound::Synth, Sound::Bass);
}

#[test]
fn the_strips_added_together_are_what_the_engine_plays_on_both_sides() {
    let (p, _) = two_tracks(Sound::Synth, Sound::Strings);

    for (at, frame) in played(&p).iter().enumerate().skip(PAST_THE_FADE_IN) {
        let added = frame.strips[FIRST] + frame.strips[SECOND] + frame.leftover;
        assert!(apart(added, frame.out) <= ROUNDING, "frame {at}: {added:?} against {:?}", frame.out);
    }
}

#[test]
fn a_deleted_tracks_voice_dies_away_on_the_leftover_path_not_through_the_track_now_in_its_slot() {
    let (p, tracks) = two_tracks(Sound::Synth, Sound::Strings);
    let mut p = with_muted(p, tracks[SECOND]);
    let (mut handle, mut processor) = playing(&p);
    frames(&mut processor, HALF_A_SECOND);

    p.apply(Command::RemoveTrack { track: tracks[FIRST] }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    processor.apply_pending_commands();
    let after = frames(&mut processor, A_FEW_MS);

    assert!(peak(after.iter().map(|f| f.leftover)) > HEARD, "it dies away on the leftover path");
    assert_eq!(peak(after.iter().map(|f| f.strips[FIRST])), 0.0, "the muted track now in its slot carries none of it");
    assert!(after.iter().all(|f| apart(f.leftover, f.out) <= ROUNDING), "the leftover is all that is heard");
}

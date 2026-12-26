use saw_core::{Clip, Command, Note, Pad, Project, Sound, TimeSignature, TrackId, TrackSetting};

use crate::stereo::Stereo;
use crate::{AudioProcessor, AudioRegion, EngineHandle, SampleBuffer, Sequence, create_engine};

pub(super) const SAMPLE_RATE: u32 = 16_000;
pub(super) const HALF_A_SECOND: usize = SAMPLE_RATE as usize / 2;
pub(super) const PAST_THE_FADE_IN: usize = SAMPLE_RATE as usize / 10;
pub(super) const A_FEW_MS: usize = SAMPLE_RATE as usize / 200;
const TWO_BARS: u64 = 7_680;
pub(super) const BEAT: u64 = 960;
pub(super) const LOUD: u8 = 110;
pub(super) const C4: u8 = 60;
pub(super) const E4: u8 = 64;
pub(super) const G4: u8 = 67;
pub(super) const A1: u8 = 33;
pub(super) const E2: u8 = 40;
pub(super) const TURNED_DOWN: f32 = 0.6;
pub(super) const ROUNDING: f32 = 1e-6;
pub(super) const HEARD: f32 = 1e-3;
pub(super) const CLEARLY_HEARD: f32 = 0.05;
pub(super) const FIRST: usize = 0;
pub(super) const SECOND: usize = 1;
pub(super) const SYNTH_AND_STRINGS_RENDERED_BEFORE_THE_STRIPS: &[u8] = include_bytes!("../tests/golden/two_tracks_before_the_strips.f32");
const DRUMS_TURNED_DOWN_RENDERED_BEFORE_THE_STRIPS: &[u8] = include_bytes!("../tests/golden/drums_turned_down_before_the_strips.f32");
pub(super) const SIXTEENTH: u64 = BEAT / 4;
pub(super) const A_QUARTER_SECOND: usize = SAMPLE_RATE as usize / 4;
const KICK_STRUCK_AGAIN_WHILE_THE_LEVEL_GLIDES: u64 = BEAT / 2 + SIXTEENTH / 24;
const TURNED_DOWN_FURTHER: f32 = 0.3;
const RAMP_FROM: f32 = 0.5;
const EACH_FRAME_APART: f32 = 1e-6;

pub(super) const TWO_CHANNELS: usize = 2;

pub(super) struct Frame {
    pub(super) out: Stereo,
    pub(super) strips: [Stereo; 2],
    pub(super) leftover: Stereo,
}

pub(super) fn notes_for(sound: Sound) -> Vec<Note> {
    match sound {
        Sound::Bass => vec![Note::new(A1, 0, BEAT, LOUD), Note::new(E2, BEAT / 2, BEAT, LOUD)],
        Sound::DrumKit => hits(&[(Pad::Kick, 0), (Pad::Snare, BEAT / 4), (Pad::ClosedHat, BEAT / 2), (Pad::LowTom, 3 * BEAT / 4)]),
        _ => vec![Note::new(C4, 0, TWO_BARS, LOUD), Note::new(E4, BEAT, BEAT, LOUD), Note::new(G4, BEAT / 2, BEAT, LOUD)],
    }
}

pub(super) fn hits(struck: &[(Pad, u64)]) -> Vec<Note> {
    struck.iter().map(|&(pad, start)| Note::new(pad.pitch(), start, SIXTEENTH, LOUD)).collect()
}

pub(super) fn looping_two_bars() -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, TWO_BARS);
    p
}

pub(super) fn add_track_playing(p: &mut Project, sound: Sound, notes: Vec<Note>) -> TrackId {
    let clip = p.add_clip(Clip::midi(TWO_BARS, notes));
    let track = p.add_track_playing("Track", sound);
    p.place_clip(track, clip, 0);
    track
}

pub(super) fn two_tracks(first: Sound, second: Sound) -> (Project, [TrackId; 2]) {
    let mut p = looping_two_bars();
    let tracks = [first, second].map(|sound| add_track_playing(&mut p, sound, notes_for(sound)));
    p.set_track_setting(tracks[SECOND], TrackSetting::Volume(TURNED_DOWN)).unwrap();
    (p, tracks)
}

pub(super) fn with_muted(mut p: Project, track: TrackId) -> Project {
    p.set_track_setting(track, TrackSetting::Muted(true)).unwrap();
    p
}

pub(super) fn playing(p: &Project) -> (EngineHandle, AudioProcessor) {
    playing_with_audio(p, &[])
}

pub(super) fn playing_with_audio(p: &Project, regions: &[AudioRegion]) -> (EngineHandle, AudioProcessor) {
    playing_sequence(Sequence::from_project_with_audio(p, SAMPLE_RATE, regions))
}

pub(super) fn sequence_of(p: &Project) -> Sequence {
    Sequence::from_project(p, SAMPLE_RATE)
}

pub(super) fn reloaded(handle: &mut EngineHandle, processor: &mut AudioProcessor, sequence: Sequence) {
    handle.load(sequence);
    processor.apply_pending_commands();
}

pub(super) fn the_few_ms_after_removing(p: &mut Project, track: TrackId, handle: &mut EngineHandle, processor: &mut AudioProcessor) -> Vec<Frame> {
    p.apply(Command::RemoveTrack { track }).unwrap();
    reloaded(handle, processor, sequence_of(p));
    frames(processor, A_FEW_MS)
}

pub(super) fn playing_sequence(sequence: Sequence) -> (EngineHandle, AudioProcessor) {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.load(sequence);
    handle.play();
    processor.apply_pending_commands();
    (handle, processor)
}

pub(super) fn frames(processor: &mut AudioProcessor, count: usize) -> Vec<Frame> {
    (0..count)
        .map(|_| {
            let out = processor.next_frame();
            let strips = &processor.strips;
            Frame { out, strips: [strips.heard(FIRST), strips.heard(SECOND)], leftover: strips.leftover() }
        })
        .collect()
}

pub(super) fn on_two_channels(processor: &mut AudioProcessor, count: usize) -> Vec<Stereo> {
    let mut out = vec![0.0; count * TWO_CHANNELS];
    processor.process(&mut out, TWO_CHANNELS);
    out.chunks(TWO_CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }).collect()
}

fn played(p: &Project) -> Vec<Frame> {
    frames(&mut playing(p).1, HALF_A_SECOND)
}

pub(super) fn apart(a: Stereo, b: Stereo) -> f32 {
    (a.left - b.left).abs().max((a.right - b.right).abs())
}

pub(super) fn left_side(s: Stereo) -> Stereo {
    Stereo { left: s.left, right: 0.0 }
}

pub(super) fn right_side(s: Stereo) -> Stereo {
    Stereo { left: 0.0, right: s.right }
}

pub(super) fn the_strips_summed(frame: &Frame) -> Stereo {
    frame.strips[FIRST] + frame.strips[SECOND] + frame.leftover
}

pub(super) fn peak(sides: impl Iterator<Item = Stereo>) -> f32 {
    sides.fold(0.0, |m, s| m.max(s.left.abs()).max(s.right.abs()))
}

pub(super) fn rendered_before_the_strips(recorded: &[u8]) -> Vec<Stereo> {
    recorded
        .as_chunks::<{ size_of::<f32>() }>()
        .0
        .iter()
        .map(|bytes| Stereo::centred(f32::from_le_bytes(*bytes)))
        .collect()
}

fn assert_each_strip_is_its_track_alone(both: &[Frame], p: &Project, tracks: [TrackId; 2], regions: &[AudioRegion], label: &str) {
    for (slot, other) in [(FIRST, tracks[SECOND]), (SECOND, tracks[FIRST])] {
        let alone = frames(&mut playing_with_audio(&with_muted(p.clone(), other), regions).1, HALF_A_SECOND);
        assert!(peak(alone.iter().map(|f| f.out)) > CLEARLY_HEARD, "{label}slot {slot} is heard alone");
        for (at, (both, alone)) in both.iter().zip(&alone).enumerate().skip(PAST_THE_FADE_IN) {
            assert_eq!(both.strips[slot], alone.out, "{label}slot {slot} at frame {at}");
        }
    }
}

fn each_strip_is_its_track_alone(first: Sound, second: Sound) {
    let (p, tracks) = two_tracks(first, second);
    let both = played(&p);
    assert_each_strip_is_its_track_alone(&both, &p, tracks, &[], &format!("{first:?} and {second:?}: "));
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
fn a_drum_tracks_hits_and_a_synth_tracks_voices_each_land_only_in_their_own_strip() {
    each_strip_is_its_track_alone(Sound::DrumKit, Sound::Synth);
}

fn sides_apart_and_never_still(frames: usize) -> SampleBuffer {
    let frame = |index: usize| {
        let left = RAMP_FROM + index as f32 * EACH_FRAME_APART;
        Stereo { left, right: -left / 2.0 }
    };
    SampleBuffer::new((0..frames).map(frame).collect::<Vec<Stereo>>())
}

pub(super) fn add_turned_down_audio_track(p: &mut Project) -> (TrackId, AudioRegion) {
    let audio = p.add_track("Audio");
    p.set_track_setting(audio, TrackSetting::Volume(TURNED_DOWN)).unwrap();
    let buffer = sides_apart_and_never_still(2 * HALF_A_SECOND);
    let region = AudioRegion {
        track: audio,
        start_tick: 0,
        end_tick: TWO_BARS,
        source_frames: buffer.frames().len(),
        buffer,
        source_start: 0,
        repeat: false,
        fades: crate::clip_fades::RegionFades::NONE,
    };
    (audio, region)
}

fn a_synth_track_and_a_turned_down_audio_track() -> (Project, [TrackId; 2], Vec<AudioRegion>) {
    let mut p = looping_two_bars();
    let synth = add_track_playing(&mut p, Sound::Synth, notes_for(Sound::Synth));
    let (audio, region) = add_turned_down_audio_track(&mut p);
    (p, [synth, audio], vec![region])
}

#[test]
fn an_audio_regions_left_and_right_land_only_in_its_own_tracks_strip_at_its_tracks_level() {
    let (p, tracks, regions) = a_synth_track_and_a_turned_down_audio_track();
    let (_handle, mut processor) = playing_with_audio(&p, &regions);
    let both = frames(&mut processor, HALF_A_SECOND);
    let its_gains = processor.strips.gains()[SECOND];
    let written = regions[0].buffer.frames();
    for (at, frame) in both.iter().enumerate().skip(PAST_THE_FADE_IN) {
        assert_eq!(frame.strips[SECOND], written[at] * its_gains, "written unscaled and heard once at its gains, frame {at}");
    }

    assert_each_strip_is_its_track_alone(&both, &p, tracks, &regions, "");
    let audio = both[PAST_THE_FADE_IN].strips[SECOND];
    assert!(apart(Stereo::centred(audio.left), audio) > CLEARLY_HEARD, "its sides stay apart: {audio:?}");
}

#[test]
fn the_strips_added_together_are_the_render_before_the_strips_and_what_the_engine_plays_on_both_sides() {
    let (p, _) = two_tracks(Sound::Synth, Sound::Strings);
    let before = rendered_before_the_strips(SYNTH_AND_STRINGS_RENDERED_BEFORE_THE_STRIPS);
    let now = played(&p);
    assert_eq!(before.len(), now.len());

    for (at, (frame, before)) in now.iter().zip(before).enumerate().skip(PAST_THE_FADE_IN) {
        let added = the_strips_summed(frame);
        assert!(apart(added, before) <= ROUNDING, "frame {at}: {added:?} against {before:?} before the strips");
        assert!(apart(added, frame.out) <= ROUNDING, "frame {at}: {added:?} against {:?} played", frame.out);
    }
}

fn a_deleted_tracks_voice_dies_away_on_the_leftover_path(deleted: Sound) {
    let (p, tracks) = two_tracks(deleted, Sound::Strings);
    let mut p = with_muted(p, tracks[SECOND]);
    let (mut handle, mut processor) = playing(&p);
    frames(&mut processor, HALF_A_SECOND);

    let after = the_few_ms_after_removing(&mut p, tracks[FIRST], &mut handle, &mut processor);

    assert!(peak(after.iter().map(|f| f.leftover)) > HEARD, "{deleted:?}: it dies away on the leftover path");
    assert_eq!(peak(after.iter().map(|f| f.strips[FIRST])), 0.0, "{deleted:?}: the muted track now in its slot carries none of it");
    assert!(after.iter().all(|f| apart(f.leftover, f.out) <= ROUNDING), "{deleted:?}: the leftover is all that is heard");
}

#[test]
fn a_deleted_tracks_voice_dies_away_on_the_leftover_path_not_through_the_track_now_in_its_slot() {
    a_deleted_tracks_voice_dies_away_on_the_leftover_path(Sound::Synth);
}

#[test]
fn a_deleted_bass_tracks_one_note_voice_dies_away_on_the_leftover_path_too() {
    a_deleted_tracks_voice_dies_away_on_the_leftover_path(Sound::Bass);
}

fn drums_struck_again_while_they_ring() -> (Project, TrackId) {
    let struck = hits(&[
        (Pad::Kick, 0),
        (Pad::OpenHat, 0),
        (Pad::Kick, SIXTEENTH),
        (Pad::OpenHat, SIXTEENTH),
        (Pad::Snare, SIXTEENTH),
        (Pad::Snare, 2 * SIXTEENTH),
        (Pad::ClosedHat, 3 * SIXTEENTH),
        (Pad::Kick, KICK_STRUCK_AGAIN_WHILE_THE_LEVEL_GLIDES),
        (Pad::OpenHat, 5 * SIXTEENTH / 2),
        (Pad::OpenHat, 3 * SIXTEENTH),
    ]);
    let mut p = looping_two_bars();
    let track = add_track_playing(&mut p, Sound::DrumKit, struck);
    p.set_track_setting(track, TrackSetting::Volume(TURNED_DOWN)).unwrap();
    (p, track)
}

fn drums_turned_down_and_down_again_while_they_ring() -> Vec<Frame> {
    let (mut p, track) = drums_struck_again_while_they_ring();
    let (mut handle, mut processor) = playing(&p);
    let mut played = frames(&mut processor, A_QUARTER_SECOND);
    p.set_track_setting(track, TrackSetting::Volume(TURNED_DOWN_FURTHER)).unwrap();
    reloaded(&mut handle, &mut processor, sequence_of(&p));
    played.extend(frames(&mut processor, A_QUARTER_SECOND));
    played
}

const THE_GLIDE_AFTER_THE_RELOAD: std::ops::Range<usize> = A_QUARTER_SECOND..A_QUARTER_SECOND + SAMPLE_RATE as usize / 50;
const A_FADE_GLIDED_WITH_ITS_STRIP: f32 = 2e-3;

#[test]
fn a_turned_down_drum_track_struck_again_while_it_rings_plays_as_it_did_before_the_strips_but_its_replaced_hits_fade_under_its_glide() {
    let before = rendered_before_the_strips(DRUMS_TURNED_DOWN_RENDERED_BEFORE_THE_STRIPS);
    let now = drums_turned_down_and_down_again_while_they_ring();
    assert_eq!(before.len(), now.len());

    for (at, (frame, before)) in now.iter().zip(before).enumerate() {
        let near = if THE_GLIDE_AFTER_THE_RELOAD.contains(&at) { A_FADE_GLIDED_WITH_ITS_STRIP } else { ROUNDING };
        assert!(apart(frame.out, before) <= near, "frame {at}: {:?} played against {before:?} before the strips", frame.out);
        if at >= PAST_THE_FADE_IN {
            let added = frame.strips[FIRST] + frame.leftover;
            assert!(apart(added, before) <= near, "frame {at}: {added:?} in the strip and leftover against {before:?}");
        }
    }
}

use std::f32::consts::SQRT_2;

use saw_core::{Command, Pad, Project, Sound, TrackId};

use crate::each_track_on_its_own_strip::{
    A_FEW_MS, A_QUARTER_SECOND, BEAT, FIRST, Frame, HALF_A_SECOND, HEARD, PAST_THE_FADE_IN, ROUNDING, SAMPLE_RATE,
    SECOND, SIXTEENTH, SYNTH_AND_STRINGS_RENDERED_BEFORE_THE_STRIPS, TURNED_DOWN, TWO_BARS, add_track_playing, apart, frames,
    hits, looping_two_bars, notes_for, peak, rendered_before_the_strips, sides_apart_and_never_still, two_tracks, with_muted,
};
use crate::gains::Gains;
use crate::pan::Pan;
use crate::stereo::Stereo;
use crate::{AudioProcessor, AudioRegion, EngineHandle, Sequence, create_engine};

const ONE_CHANNEL: usize = 1;
const TWO_CHANNELS: usize = 2;
const A_GLIDE: usize = SAMPLE_RATE as usize / 100;
const SETTLED_AFTER_THE_GLIDE: usize = 15 * A_GLIDE;
const A_GLIDES_SHARE_OF_THE_WAY_EACH_FRAME: f32 = 1.0 / A_GLIDE as f32;
const LEFT_AFTER_ONE_GLIDE: f32 = 0.367_879_44;
const ONE_GLIDE_ROUGHLY: f32 = 0.01;
const TOWARDS_THE_RIGHT: f32 = 0.5;

fn one_synth_track() -> (Project, TrackId) {
    let mut p = looping_two_bars();
    let track = add_track_playing(&mut p, Sound::Synth, notes_for(Sound::Synth));
    p.set_track_setting(track, saw_core::TrackSetting::Volume(TURNED_DOWN)).unwrap();
    (p, track)
}

fn playing_sequence(sequence: Sequence) -> (EngineHandle, AudioProcessor) {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.load(sequence);
    handle.play();
    processor.apply_pending_commands();
    (handle, processor)
}

fn played_panned(p: &Project, track: TrackId, pan: Pan) -> Vec<Frame> {
    let sequence = Sequence::from_project(p, SAMPLE_RATE).panned(track, pan);
    frames(&mut playing_sequence(sequence).1, HALF_A_SECOND)
}

fn outs(frames: &[Frame]) -> impl Iterator<Item = Stereo> + '_ {
    frames.iter().map(|frame| frame.out)
}

fn lefts(frames: &[Frame]) -> impl Iterator<Item = Stereo> + '_ {
    outs(frames).map(|out| Stereo { left: out.left, right: 0.0 })
}

fn rights(frames: &[Frame]) -> impl Iterator<Item = Stereo> + '_ {
    outs(frames).map(|out| Stereo { left: 0.0, right: out.right })
}

#[test]
fn an_instrument_track_panned_hard_left_is_silent_on_the_right_and_three_db_up_on_the_left() {
    let (p, track) = one_synth_track();
    let centre = played_panned(&p, track, Pan::CENTRE);
    let hard_left = played_panned(&p, track, Pan::HARD_LEFT);
    assert!(peak(outs(&centre)) * SQRT_2 < 1.0, "held within full scale even hard panned, so nothing is clamped");

    assert_eq!(peak(rights(&hard_left)), 0.0, "the right channel is silent");
    assert!(peak(lefts(&hard_left)) > HEARD, "the left channel is heard");
    for (at, (hard_left, centre)) in hard_left.iter().zip(&centre).enumerate() {
        assert!((hard_left.out.left - centre.out.left * SQRT_2).abs() <= ROUNDING, "frame {at}: {:?}", hard_left.out);
    }
}

#[test]
fn an_instrument_track_panned_hard_right_is_silent_on_the_left_and_three_db_up_on_the_right() {
    let (p, track) = one_synth_track();
    let centre = played_panned(&p, track, Pan::CENTRE);
    let hard_right = played_panned(&p, track, Pan::HARD_RIGHT);

    assert_eq!(peak(lefts(&hard_right)), 0.0, "the left channel is silent");
    assert!(peak(rights(&hard_right)) > HEARD, "the right channel is heard");
    for (at, (hard_right, centre)) in hard_right.iter().zip(&centre).enumerate() {
        assert!((hard_right.out.right - centre.out.right * SQRT_2).abs() <= ROUNDING, "frame {at}: {:?}", hard_right.out);
    }
}

#[test]
fn tracks_at_centre_sound_on_both_sides_alike_and_as_they_did_before_the_strips() {
    let (p, tracks) = two_tracks(Sound::Synth, Sound::Strings);
    let sequence = Sequence::from_project(&p, SAMPLE_RATE).panned(tracks[FIRST], Pan::CENTRE).panned(tracks[SECOND], Pan::CENTRE);
    let now = frames(&mut playing_sequence(sequence).1, HALF_A_SECOND);
    let before = rendered_before_the_strips(SYNTH_AND_STRINGS_RENDERED_BEFORE_THE_STRIPS);
    assert_eq!(before.len(), now.len());

    for (at, (frame, before)) in now.iter().zip(before).enumerate() {
        assert_eq!(frame.out.left, frame.out.right, "frame {at}: left and right are the same");
        assert!(apart(frame.out, before) <= ROUNDING, "frame {at}: {:?} against {before:?} before the strips", frame.out);
    }
}

#[test]
fn a_pan_change_during_a_held_note_glides_its_gains_over_the_glide_time_with_no_jump() {
    let (p, track) = one_synth_track();
    let (mut handle, mut processor) = playing_sequence(Sequence::from_project(&p, SAMPLE_RATE));
    frames(&mut processor, PAST_THE_FADE_IN);
    let at_centre = processor.strips.gains()[FIRST];

    handle.load(Sequence::from_project(&p, SAMPLE_RATE).panned(track, Pan::HARD_RIGHT));
    processor.apply_pending_commands();
    let gliding: Vec<Gains> = (0..SETTLED_AFTER_THE_GLIDE)
        .map(|_| {
            processor.next_frame();
            processor.strips.gains()[FIRST]
        })
        .collect();

    let steps = std::iter::once(at_centre).chain(gliding.iter().copied()).collect::<Vec<_>>();
    for (at, pair) in steps.windows(2).enumerate() {
        let moved = (pair[1].left - pair[0].left).abs().max((pair[1].right - pair[0].right).abs());
        assert!(moved <= A_GLIDES_SHARE_OF_THE_WAY_EACH_FRAME * at_centre.left, "frame {at}: moved {moved} in one frame");
    }
    let after_one_glide = gliding[A_GLIDE - 1].left / at_centre.left;
    assert!((after_one_glide - LEFT_AFTER_ONE_GLIDE).abs() < ONE_GLIDE_ROUGHLY, "left after one glide: {after_one_glide}");
    assert_eq!(gliding.last(), Some(&Gains { left: 0.0, right: SQRT_2 * at_centre.right }), "it arrives");
    assert!(peak(std::iter::once(processor.strips.heard(FIRST))) > HEARD, "the note still sounds");
}

fn an_audio_track_panned(pan: Pan) -> Vec<Frame> {
    let mut p = looping_two_bars();
    let audio = p.add_track("Audio");
    p.set_track_setting(audio, saw_core::TrackSetting::Volume(TURNED_DOWN)).unwrap();
    let buffer = sides_apart_and_never_still(2 * HALF_A_SECOND);
    let regions = vec![AudioRegion {
        track: audio,
        start_tick: 0,
        end_tick: TWO_BARS,
        source_frames: buffer.frames().len(),
        buffer,
        source_start: 0,
    }];
    let sequence = Sequence::from_project_with_audio(&p, SAMPLE_RATE, &regions).panned(audio, pan);
    frames(&mut playing_sequence(sequence).1, HALF_A_SECOND)
}

#[test]
fn a_stereo_region_on_an_audio_track_panned_right_keeps_its_right_side_as_recorded_and_turns_its_left_side_down() {
    let centre = an_audio_track_panned(Pan::CENTRE);
    let towards_the_right = an_audio_track_panned(Pan::new(TOWARDS_THE_RIGHT));
    let hard_right = an_audio_track_panned(Pan::HARD_RIGHT);
    let far_side = |frames: &[Frame]| frames[PAST_THE_FADE_IN].strips[FIRST].left / centre[PAST_THE_FADE_IN].strips[FIRST].left;
    assert!(0.0 < far_side(&towards_the_right) && far_side(&towards_the_right) < 1.0 - HEARD, "turned down part of the way");

    for (at, ((centre, towards), hard)) in centre.iter().zip(&towards_the_right).zip(&hard_right).enumerate().skip(PAST_THE_FADE_IN) {
        let (centre, towards) = (centre.strips[FIRST], towards.strips[FIRST]);
        assert!(apart(centre, Stereo::centred(centre.left)) > HEARD, "frame {at}: the region's sides differ");
        assert_eq!(towards.right, centre.right, "frame {at}: the right side as recorded");
        assert!((towards.left - centre.left * far_side(&towards_the_right)).abs() <= ROUNDING, "frame {at}: the left turned down");
        assert_eq!(hard.strips[FIRST], Stereo { left: 0.0, right: centre.right }, "frame {at}: hard right");
    }
}

#[test]
fn a_one_channel_output_gets_the_average_of_the_two_sides() {
    let (p, track) = one_synth_track();
    let panned = || Sequence::from_project(&p, SAMPLE_RATE).panned(track, Pan::new(-TOWARDS_THE_RIGHT));
    let mut one = vec![0.0; HALF_A_SECOND];
    let mut two = vec![0.0; HALF_A_SECOND * TWO_CHANNELS];
    playing_sequence(panned()).1.process(&mut one, ONE_CHANNEL);
    playing_sequence(panned()).1.process(&mut two, TWO_CHANNELS);

    let sides: Vec<Stereo> = two.chunks(TWO_CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }).collect();
    assert!(sides.iter().any(|side| (side.left - side.right).abs() > HEARD), "the two sides differ");
    for (at, (mono, side)) in one.iter().zip(&sides).enumerate() {
        assert_eq!(*mono, (side.left + side.right) / 2.0, "frame {at}");
    }
}

#[test]
fn a_hard_left_drum_track_struck_again_while_it_rings_never_sounds_on_the_right() {
    let struck = hits(&[(Pad::Kick, 0), (Pad::OpenHat, 0), (Pad::Kick, SIXTEENTH), (Pad::OpenHat, SIXTEENTH), (Pad::Snare, BEAT / 2)]);
    let mut p = looping_two_bars();
    let track = add_track_playing(&mut p, Sound::DrumKit, struck);
    let sequence = Sequence::from_project(&p, SAMPLE_RATE).panned(track, Pan::HARD_LEFT);
    let played = frames(&mut playing_sequence(sequence).1, A_QUARTER_SECOND);

    assert!(peak(played.iter().map(|f| f.leftover)) > HEARD, "a replaced hit fades out on the leftover path");
    assert_eq!(peak(rights(&played)), 0.0, "nothing on the right, the replaced hits' fade-outs included");
}

#[test]
fn a_deleted_hard_left_tracks_voice_dies_away_on_the_left_only() {
    let (p, tracks) = two_tracks(Sound::Synth, Sound::Strings);
    let mut p = with_muted(p, tracks[SECOND]);
    let (mut handle, mut processor) = playing_sequence(Sequence::from_project(&p, SAMPLE_RATE).panned(tracks[FIRST], Pan::HARD_LEFT));
    frames(&mut processor, HALF_A_SECOND);

    p.apply(Command::RemoveTrack { track: tracks[FIRST] }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    processor.apply_pending_commands();
    let after = frames(&mut processor, A_FEW_MS);

    assert!(peak(after.iter().map(|f| f.leftover)) > HEARD, "it dies away on the leftover path");
    assert_eq!(peak(rights(&after)), 0.0, "where it was panned, not at the centre");
}

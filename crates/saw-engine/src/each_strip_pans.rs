use std::f32::consts::SQRT_2;

use saw_core::{Pad, Project, Sound, TrackId};

use crate::each_track_on_its_own_strip::{
    A_QUARTER_SECOND, BEAT, FIRST, Frame, HALF_A_SECOND, HEARD, PAST_THE_FADE_IN, ROUNDING, SAMPLE_RATE,
    SECOND, SIXTEENTH, SYNTH_AND_STRINGS_RENDERED_BEFORE_THE_STRIPS, TURNED_DOWN, on_two_channels, add_track_playing, add_turned_down_audio_track, apart, frames,
    hits, left_side, looping_two_bars, notes_for, peak, playing_sequence, reloaded, rendered_before_the_strips, right_side, sequence_of,
    the_few_ms_after_removing, two_tracks, with_muted,
};
use crate::gains::Gains;
use crate::pan::Pan;
use crate::stereo::Stereo;
use crate::{AudioProcessor, Sequence};

const ONE_CHANNEL: usize = 1;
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

fn played_panned(p: &Project, track: TrackId, pan: Pan) -> Vec<Frame> {
    let sequence = sequence_of(p).panned(track, pan);
    frames(&mut playing_sequence(sequence).1, HALF_A_SECOND)
}

fn outs(frames: &[Frame]) -> impl Iterator<Item = Stereo> + '_ {
    frames.iter().map(|frame| frame.out)
}

fn lefts(frames: &[Frame]) -> impl Iterator<Item = Stereo> + '_ {
    outs(frames).map(left_side)
}

fn rights(frames: &[Frame]) -> impl Iterator<Item = Stereo> + '_ {
    outs(frames).map(right_side)
}

fn assert_three_db_up_on(own_side: impl Fn(Stereo) -> f32, panned: &[Frame], centre: &[Frame]) {
    for (at, (panned, centre)) in panned.iter().zip(centre).enumerate() {
        assert!((own_side(panned.out) - own_side(centre.out) * SQRT_2).abs() <= ROUNDING, "frame {at}: {:?}", panned.out);
    }
}

#[test]
fn an_instrument_track_panned_hard_left_is_silent_on_the_right_and_three_db_up_on_the_left() {
    let (p, track) = one_synth_track();
    let centre = played_panned(&p, track, Pan::CENTRE);
    let hard_left = played_panned(&p, track, Pan::HARD_LEFT);
    assert!(peak(outs(&centre)) * SQRT_2 < 1.0, "held within full scale even hard panned, so nothing is clamped");

    assert_eq!(peak(rights(&hard_left)), 0.0, "the right channel is silent");
    assert!(peak(lefts(&hard_left)) > HEARD, "the left channel is heard");
    assert_three_db_up_on(|out| out.left, &hard_left, &centre);
}

#[test]
fn an_instrument_track_panned_hard_right_is_silent_on_the_left_and_three_db_up_on_the_right() {
    let (p, track) = one_synth_track();
    let centre = played_panned(&p, track, Pan::CENTRE);
    let hard_right = played_panned(&p, track, Pan::HARD_RIGHT);

    assert_eq!(peak(lefts(&hard_right)), 0.0, "the left channel is silent");
    assert!(peak(rights(&hard_right)) > HEARD, "the right channel is heard");
    assert_three_db_up_on(|out| out.right, &hard_right, &centre);
}

#[test]
fn a_tracks_pan_in_the_project_is_what_its_strip_plays_at() {
    let (mut p, track) = one_synth_track();
    p.apply(saw_core::Command::SetTrackPan { track, pan: -100 }).unwrap();

    let from_the_project = frames(&mut playing_sequence(sequence_of(&p)).1, HALF_A_SECOND);

    assert_eq!(peak(rights(&from_the_project)), 0.0, "the right channel is silent");
    assert_eq!(outs(&from_the_project).collect::<Vec<_>>(), outs(&played_panned(&p, track, Pan::HARD_LEFT)).collect::<Vec<_>>());
}

#[test]
fn tracks_at_centre_sound_on_both_sides_alike_and_as_they_did_before_the_strips() {
    let (p, tracks) = two_tracks(Sound::Synth, Sound::Strings);
    let sequence = sequence_of(&p).panned(tracks[FIRST], Pan::CENTRE).panned(tracks[SECOND], Pan::CENTRE);
    let now = frames(&mut playing_sequence(sequence).1, HALF_A_SECOND);
    let before = rendered_before_the_strips(SYNTH_AND_STRINGS_RENDERED_BEFORE_THE_STRIPS);
    assert_eq!(before.len(), now.len());

    for (at, (frame, before)) in now.iter().zip(before).enumerate() {
        assert_eq!(frame.out.left, frame.out.right, "frame {at}: left and right are the same");
        assert!(apart(frame.out, before) <= ROUNDING, "frame {at}: {:?} against {before:?} before the strips", frame.out);
    }
}

fn first_strips_gains_each_frame(processor: &mut AudioProcessor, count: usize) -> Vec<Gains> {
    (0..count)
        .map(|_| {
            processor.next_frame();
            processor.strips.gains()[FIRST]
        })
        .collect()
}

fn largest_side_step(from: Gains, to: Gains) -> f32 {
    (to.left - from.left).abs().max((to.right - from.right).abs())
}

#[test]
fn a_pan_change_during_a_held_note_glides_its_gains_over_the_glide_time_with_no_jump() {
    let (p, track) = one_synth_track();
    let (mut handle, mut processor) = playing_sequence(sequence_of(&p));
    frames(&mut processor, PAST_THE_FADE_IN);
    let at_centre = processor.strips.gains()[FIRST];

    reloaded(&mut handle, &mut processor, sequence_of(&p).panned(track, Pan::HARD_RIGHT));
    let gliding = first_strips_gains_each_frame(&mut processor, SETTLED_AFTER_THE_GLIDE);

    let steps = std::iter::once(at_centre).chain(gliding.iter().copied()).collect::<Vec<_>>();
    for (at, pair) in steps.windows(2).enumerate() {
        let moved = largest_side_step(pair[0], pair[1]);
        assert!(moved <= A_GLIDES_SHARE_OF_THE_WAY_EACH_FRAME * at_centre.left, "frame {at}: moved {moved} in one frame");
    }
    let after_one_glide = gliding[A_GLIDE - 1].left / at_centre.left;
    assert!((after_one_glide - LEFT_AFTER_ONE_GLIDE).abs() < ONE_GLIDE_ROUGHLY, "left after one glide: {after_one_glide}");
    assert_eq!(gliding.last(), Some(&Gains { left: 0.0, right: SQRT_2 * at_centre.right }), "it arrives");
    assert!(peak(std::iter::once(processor.strips.heard(FIRST))) > HEARD, "the note still sounds");
}

fn an_audio_track_panned(pan: Pan) -> Vec<Frame> {
    let mut p = looping_two_bars();
    let (audio, region) = add_turned_down_audio_track(&mut p);
    let sequence = Sequence::from_project_with_audio(&p, SAMPLE_RATE, &[region]).panned(audio, pan);
    frames(&mut playing_sequence(sequence).1, HALF_A_SECOND)
}

#[test]
fn an_audio_tracks_pan_in_the_project_is_what_its_strip_plays_at() {
    let mut p = looping_two_bars();
    let (audio, region) = add_turned_down_audio_track(&mut p);
    p.apply(saw_core::Command::SetTrackPan { track: audio, pan: 100 }).unwrap();

    let from_the_project = frames(&mut playing_sequence(Sequence::from_project_with_audio(&p, SAMPLE_RATE, &[region])).1, HALF_A_SECOND);

    assert_eq!(peak(lefts(&from_the_project)), 0.0, "the left channel is silent");
    assert_eq!(outs(&from_the_project).collect::<Vec<_>>(), outs(&an_audio_track_panned(Pan::HARD_RIGHT)).collect::<Vec<_>>());
}

#[test]
fn a_stereo_region_on_an_audio_track_panned_right_keeps_its_right_side_as_recorded_and_turns_its_left_side_down() {
    let centre = an_audio_track_panned(Pan::CENTRE);
    let towards_the_right = an_audio_track_panned(Pan::new(TOWARDS_THE_RIGHT));
    let hard_right = an_audio_track_panned(Pan::HARD_RIGHT);
    let far_side = towards_the_right[PAST_THE_FADE_IN].strips[FIRST].left / centre[PAST_THE_FADE_IN].strips[FIRST].left;
    assert!(0.0 < far_side && far_side < 1.0 - HEARD, "turned down part of the way");

    for (at, ((centre, towards), hard)) in centre.iter().zip(&towards_the_right).zip(&hard_right).enumerate().skip(PAST_THE_FADE_IN) {
        let (centre, towards) = (centre.strips[FIRST], towards.strips[FIRST]);
        assert!(apart(centre, Stereo::centred(centre.left)) > HEARD, "frame {at}: the region's sides differ");
        assert_eq!(towards.right, centre.right, "frame {at}: the right side as recorded");
        assert!((towards.left - centre.left * far_side).abs() <= ROUNDING, "frame {at}: the left turned down");
        assert_eq!(hard.strips[FIRST], right_side(centre), "frame {at}: hard right");
    }
}

#[test]
fn a_one_channel_output_gets_the_average_of_the_two_sides() {
    let (p, track) = one_synth_track();
    let panned = || sequence_of(&p).panned(track, Pan::new(-TOWARDS_THE_RIGHT));
    let mut one = vec![0.0; HALF_A_SECOND];
    playing_sequence(panned()).1.process(&mut one, ONE_CHANNEL);
    let sides = on_two_channels(&mut playing_sequence(panned()).1, HALF_A_SECOND);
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
    let sequence = sequence_of(&p).panned(track, Pan::HARD_LEFT);
    let played = frames(&mut playing_sequence(sequence).1, A_QUARTER_SECOND);

    assert!(peak(played.iter().map(|f| f.leftover)) > HEARD, "a replaced hit fades out on the leftover path");
    assert_eq!(peak(rights(&played)), 0.0, "nothing on the right, the replaced hits' fade-outs included");
}

#[test]
fn a_deleted_hard_left_tracks_voice_dies_away_on_the_left_only() {
    let (p, tracks) = two_tracks(Sound::Synth, Sound::Strings);
    let mut p = with_muted(p, tracks[SECOND]);
    let (mut handle, mut processor) = playing_sequence(sequence_of(&p).panned(tracks[FIRST], Pan::HARD_LEFT));
    frames(&mut processor, HALF_A_SECOND);

    let after = the_few_ms_after_removing(&mut p, tracks[FIRST], &mut handle, &mut processor);

    assert!(peak(after.iter().map(|f| f.leftover)) > HEARD, "it dies away on the leftover path");
    assert_eq!(peak(rights(&after)), 0.0, "where it was panned, not at the centre");
}

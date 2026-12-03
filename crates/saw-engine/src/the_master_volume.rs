use saw_core::{Command, PADS, Pad, Project, Sound};

use crate::each_track_on_its_own_strip::{
    A_QUARTER_SECOND, Frame, HALF_A_SECOND, HEARD, ROUNDING, SAMPLE_RATE, frames, peak, playing, reloaded, sequence_of, the_strips_summed, two_tracks,
};
use crate::gains::{glided, level_glide};
use crate::stereo::Stereo;

const HALF_WAY: u8 = 50;
const HALF_WAY_LEVEL: f32 = 0.25;
const LOUDEST: u8 = 127;
const SETTLED_AFTER_THE_GLIDE: usize = 15 * SAMPLE_RATE as usize / 100;
const A_JUMP: f32 = 0.05;
const FULL_SCALE: f32 = 1.0;
const TIMES_STRUCK: usize = 8;

fn with_the_master_at(mut p: Project, percent: u8) -> Project {
    p.apply(Command::SetMasterVolume { percent }).unwrap();
    p
}

fn apart(a: Stereo, b: Stereo) -> f32 {
    (a.left - b.left).abs().max((a.right - b.right).abs())
}

#[test]
fn turning_the_master_down_mid_note_glides_to_its_level_with_no_jump() {
    let (p, _) = two_tracks(Sound::Synth, Sound::Strings);
    let (mut handle, mut processor) = playing(&p);
    frames(&mut processor, HALF_A_SECOND);

    reloaded(&mut handle, &mut processor, sequence_of(&with_the_master_at(p, HALF_WAY)));
    let after: Vec<Frame> = frames(&mut processor, SETTLED_AFTER_THE_GLIDE);

    let glide = level_glide(SAMPLE_RATE);
    let mut gain = 1.0;
    for (at, frame) in after.iter().enumerate() {
        gain = glided(gain, HALF_WAY_LEVEL, glide);
        assert!(apart(frame.out, the_strips_summed(frame) * gain) < ROUNDING, "frame {at}: the master's gain glides");
    }
    assert!(1.0 - glided(1.0, HALF_WAY_LEVEL, glide) < A_JUMP, "the first frame barely moves");
    assert!((gain - HALF_WAY_LEVEL).abs() < ROUNDING, "it arrives at the master's level");
    assert!(peak(after.iter().map(|f| f.out)) > HEARD, "the notes are still heard");
}

#[test]
fn with_the_master_half_way_down_a_pad_preview_is_turned_down_as_much_as_the_music() {
    let (p, _) = two_tracks(Sound::Synth, Sound::Strings);
    let (mut handle, mut processor) = playing(&with_the_master_at(p, HALF_WAY));
    handle.audition(Pad::Snare, LOUDEST);
    processor.apply_pending_commands();

    let mut previews = Vec::new();
    for at in 0..A_QUARTER_SECOND {
        let out = processor.next_frame();
        let preview = processor.auditioned_strips.mixed();
        let strips = processor.strips.mixed();
        assert!(apart(out, (strips + preview) * HALF_WAY_LEVEL) < ROUNDING, "frame {at}");
        previews.push(preview);
    }
    assert!(peak(previews.into_iter()) > HEARD, "the preview is heard");
}

#[test]
fn a_full_scale_pad_preview_over_loud_music_stays_within_full_scale() {
    let (p, _) = two_tracks(Sound::Synth, Sound::Strings);
    let (mut handle, mut processor) = playing(&p);
    let mut over_full_scale_before_the_limiter = false;
    for _ in 0..TIMES_STRUCK {
        for pad in PADS {
            handle.audition(pad, LOUDEST);
        }
        processor.apply_pending_commands();
        for at in 0..A_QUARTER_SECOND / 4 {
            let out = processor.next_frame();
            let summed = processor.strips.mixed() + processor.auditioned_strips.mixed();
            over_full_scale_before_the_limiter |= peak([summed].into_iter()) > FULL_SCALE;
            assert!(out.left.abs() <= FULL_SCALE && out.right.abs() <= FULL_SCALE, "frame {at}: {out:?}");
        }
    }
    assert!(over_full_scale_before_the_limiter, "the music and the preview together go past full scale");
}

use saw_core::{Command, Pad, Sound};

use crate::each_track_on_its_own_strip::{
    A_FEW_MS, A_QUARTER_SECOND, FIRST, Frame, HALF_A_SECOND, HEARD, LOUD, SAMPLE_RATE, SECOND, apart, frames, on_two_channels, peak,
    playing_sequence, two_tracks,
};
use crate::pan::Pan;
use crate::stereo::Stereo;
use crate::Sequence;

const TOWARDS_THE_RIGHT: f32 = 0.5;

fn the_strips_summed(frame: &Frame) -> Stereo {
    frame.strips[FIRST] + frame.strips[SECOND] + frame.leftover
}

fn assert_the_bus_carries_the_strips_summed(played: &[Frame]) {
    for (at, frame) in played.iter().enumerate() {
        assert_eq!(frame.out, the_strips_summed(frame), "frame {at}");
    }
}

fn panned_apart() -> Sequence {
    let (p, tracks) = two_tracks(Sound::Synth, Sound::Strings);
    Sequence::from_project(&p, SAMPLE_RATE).panned(tracks[FIRST], Pan::HARD_LEFT).panned(tracks[SECOND], Pan::new(TOWARDS_THE_RIGHT))
}

#[test]
fn the_master_bus_carries_the_sum_of_the_strips_on_both_channels() {
    let played = frames(&mut playing_sequence(panned_apart()).1, HALF_A_SECOND);
    let channels = on_two_channels(&mut playing_sequence(panned_apart()).1, HALF_A_SECOND);

    assert!(peak(played.iter().map(|f| f.strips[FIRST])) > HEARD, "the first strip is heard");
    assert!(peak(played.iter().map(|f| Stereo { left: 0.0, right: f.strips[SECOND].right })) > HEARD, "the second is heard on the right");
    assert!(played.iter().any(|f| apart(f.strips[FIRST], f.strips[SECOND]) > HEARD), "the strips differ");
    assert!(played.iter().any(|f| (f.out.left - f.out.right).abs() > HEARD), "the two channels differ");
    assert_the_bus_carries_the_strips_summed(&played);
    assert_eq!(channels, played.iter().map(|f| f.out).collect::<Vec<_>>(), "each channel carries its side");
}

#[test]
fn the_master_bus_carries_the_leftover_path_with_the_strips() {
    let (mut p, tracks) = two_tracks(Sound::Synth, Sound::Strings);
    let (mut handle, mut processor) = playing_sequence(Sequence::from_project(&p, SAMPLE_RATE));
    frames(&mut processor, HALF_A_SECOND);

    p.apply(Command::RemoveTrack { track: tracks[FIRST] }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    processor.apply_pending_commands();
    let after = frames(&mut processor, A_FEW_MS);

    assert!(peak(after.iter().map(|f| f.leftover)) > HEARD, "the deleted track dies away on the leftover path");
    assert_the_bus_carries_the_strips_summed(&after);
}

#[test]
fn the_pad_preview_joins_the_strips_sum_on_the_master_bus() {
    let (mut handle, mut processor) = playing_sequence(panned_apart());
    handle.audition(Pad::Snare, LOUD);
    processor.apply_pending_commands();

    let mut previews = Vec::new();
    for at in 0..A_QUARTER_SECOND {
        let out = processor.next_frame();
        let strips = &processor.strips;
        let preview = processor.auditioned_strips.mixed();
        assert_eq!(out, strips.heard(FIRST) + strips.heard(SECOND) + strips.leftover() + preview, "frame {at}");
        previews.push(preview);
    }
    assert!(peak(previews.into_iter()) > HEARD, "the preview is heard");
}

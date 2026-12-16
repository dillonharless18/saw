use saw_core::{Clip, Note, Pad, Position, Project, Sound, TimeSignature};
use saw_engine::{Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const HALF_A_SECOND: usize = SAMPLE_RATE as usize / 2;
const TWO_BARS: u64 = 7_680;
const BEAT: u64 = 960;
const A4: u8 = 69;
const E2: u8 = 40;
const LOUD: u8 = 110;
const MONO: usize = 1;
const STEREO: usize = 2;
const FOUR_CHANNELS: usize = 4;

fn synth_bass_and_drums() -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    let tracks = [
        (Sound::Synth, vec![Note::new(A4, 0, TWO_BARS, LOUD)]),
        (Sound::Bass, vec![Note::new(E2, 0, BEAT, LOUD), Note::new(E2 + 7, BEAT, BEAT, LOUD)]),
        (Sound::DrumKit, vec![Note::new(Pad::Kick.pitch(), 0, BEAT, LOUD), Note::new(Pad::Snare.pitch(), BEAT, BEAT, LOUD)]),
    ];
    for (sound, notes) in tracks {
        let clip = p.add_clip(Clip::midi(TWO_BARS, notes));
        let track = p.add_track_playing("Track", sound);
        p.place_clip(track, clip, 0);
    }
    p.set_loop(0, p.tick_at(Position::new(3, 1, 0)).unwrap());
    p
}

fn played_with_an_audition_on(channels: usize) -> Vec<f32> {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.load(Sequence::from_project(&synth_bass_and_drums(), SAMPLE_RATE));
    handle.play();
    handle.audition(Pad::ClosedHat, LOUD);
    let mut buffer = vec![f32::NAN; HALF_A_SECOND * channels];
    processor.process(&mut buffer, channels);
    buffer
}

fn channel(interleaved: &[f32], index: usize, channels: usize) -> Vec<f32> {
    interleaved.iter().skip(index).step_by(channels).copied().collect()
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

#[test]
fn a_two_channel_render_has_left_equal_to_right() {
    let heard = played_with_an_audition_on(STEREO);
    let left = channel(&heard, 0, STEREO);

    assert!(peak(&left) > 0.1, "the music is heard");
    assert_eq!(left, channel(&heard, 1, STEREO));
}

#[test]
fn a_one_channel_render_is_the_two_channel_render_mixed_down() {
    let mono = played_with_an_audition_on(MONO);

    assert_eq!(mono, channel(&played_with_an_audition_on(STEREO), 0, STEREO));
}

#[test]
fn a_four_channel_render_carries_the_music_on_its_first_two_channels_and_silence_on_the_rest() {
    let stereo = played_with_an_audition_on(STEREO);
    let four = played_with_an_audition_on(FOUR_CHANNELS);

    assert_eq!(channel(&four, 0, FOUR_CHANNELS), channel(&stereo, 0, STEREO));
    assert_eq!(channel(&four, 1, FOUR_CHANNELS), channel(&stereo, 1, STEREO));
    assert!(channel(&four, 2, FOUR_CHANNELS).iter().all(|s| *s == 0.0));
    assert!(channel(&four, 3, FOUR_CHANNELS).iter().all(|s| *s == 0.0));
}

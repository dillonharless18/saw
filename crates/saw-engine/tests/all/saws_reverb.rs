use saw_core::{Clip, Note, Pad, Project, Sound, TimeSignature, TrackId};
use saw_engine::{Effect, PlayingThrough, RENDER_SAMPLE_RATE, Render, Reverb, Stereo, render_to_the_end, render_to_the_end_through};

const A_BAR: u64 = 3_840;
const SIXTEENTH: u64 = 240;
const HARD: u8 = 110;
const HEARD: f32 = 1e-3;
const A_TENTH_OF_A_SECOND: usize = RENDER_SAMPLE_RATE as usize / 10;
const AT_REST: [u8; 2] = [50, 50];
const SMALL_ROOM: [u8; 2] = [0, 50];
const LARGE_HALL: [u8; 2] = [100, 50];
const DRY: [u8; 2] = [50, 0];
const A_LITTLE_WET: [u8; 2] = [50, 25];
const ALL_WET: [u8; 2] = [50, 100];

fn a_snare_click() -> (Project, TrackId) {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    let clip = p.add_clip(Clip::midi(A_BAR, vec![Note::new(Pad::Snare.pitch(), 0, SIXTEENTH, HARD)]));
    let track = p.add_track_playing("Drums", Sound::DrumKit);
    p.place_clip(track, clip, 0);
    (p, track)
}

fn through_saws_reverb(state: &[u8]) -> Render {
    let (project, track) = a_snare_click();
    let reverb: Box<dyn Effect> = Box::new(Reverb::from_state(RENDER_SAMPLE_RATE, state));
    render_to_the_end_through(&project, &[], PlayingThrough { effects: vec![(track, vec![reverb])], ..PlayingThrough::default() })
}

fn dry() -> Render {
    render_to_the_end(&a_snare_click().0, &[])
}

fn loudness(frame: &Stereo) -> f32 {
    frame.left.abs().max(frame.right.abs())
}

fn last_heard(render: &Render) -> usize {
    render.frames.iter().rposition(|frame| loudness(frame) > HEARD).unwrap_or(0)
}

fn energy_after(render: &Render, frame: usize) -> f32 {
    render.frames.iter().skip(frame).map(|frame| frame.left * frame.left + frame.right * frame.right).sum()
}

#[test]
fn a_click_through_saws_reverb_rings_on_well_after_the_dry_click_has_died() {
    let dry = dry();
    let wet = through_saws_reverb(&AT_REST);

    assert!(last_heard(&dry) > 0, "the dry click is heard");
    assert!(last_heard(&wet) > last_heard(&dry) + A_TENTH_OF_A_SECOND, "{} frames against {}", last_heard(&wet), last_heard(&dry));
    assert!(wet.frames[last_heard(&dry)..].iter().any(|frame| (frame.left - frame.right).abs() > HEARD), "the tail is wide, not centred");
}

#[test]
fn a_larger_size_rings_longer() {
    let small = through_saws_reverb(&SMALL_ROOM);
    let large = through_saws_reverb(&LARGE_HALL);

    assert!(last_heard(&large) > 2 * last_heard(&small), "{} frames against {}", last_heard(&large), last_heard(&small));
}

#[test]
fn at_mix_zero_the_click_renders_exactly_dry() {
    assert_eq!(through_saws_reverb(&DRY), dry());
}

#[test]
fn a_higher_mix_is_wetter() {
    let dry_ends = last_heard(&dry());
    let a_little = energy_after(&through_saws_reverb(&A_LITTLE_WET), dry_ends);
    let at_rest = energy_after(&through_saws_reverb(&AT_REST), dry_ends);
    let all = energy_after(&through_saws_reverb(&ALL_WET), dry_ends);

    assert!(a_little > 0.0);
    assert!(at_rest > a_little && all > at_rest, "{a_little} < {at_rest} < {all}");
}

#[test]
fn empty_or_bad_state_bytes_render_as_size_50_and_mix_50() {
    let at_rest = through_saws_reverb(&AT_REST);

    for state in [&[][..], &[255, 255], &[101], &[200, 101, 9, 9, 9]] {
        assert_eq!(through_saws_reverb(state), at_rest, "{state:?}");
    }
}

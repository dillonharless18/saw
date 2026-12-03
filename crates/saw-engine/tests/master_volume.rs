use saw_core::{Command, Project, TrackSetting};
use saw_engine::{Sequence, render_offline};

const SAMPLE_RATE: u32 = 16_000;
const TWO_SECONDS: usize = 2 * SAMPLE_RATE as usize;
const HALF_WAY: u8 = 50;
const A_TRACK_FADER_HALF_WAY: f32 = 0.5;
const ROUNDING: f32 = 1e-6;
const HEARD: f32 = 1e-3;

fn rendered(project: &Project) -> Vec<f32> {
    render_offline(Sequence::from_project(project, SAMPLE_RATE), SAMPLE_RATE, TWO_SECONDS)
}

fn demo_with_every_track_fader_half_way() -> Project {
    let mut p = Project::demo();
    let tracks: Vec<_> = p.tracks().iter().map(|track| track.id).collect();
    for track in tracks {
        p.set_track_setting(track, TrackSetting::Volume(A_TRACK_FADER_HALF_WAY)).unwrap();
    }
    p
}

#[test]
fn the_demo_with_the_master_half_way_down_is_heard_at_the_level_every_track_fader_half_way_down_gives() {
    let mut master_down = Project::demo();
    master_down.apply(Command::SetMasterVolume { percent: HALF_WAY }).unwrap();

    let through_the_master = rendered(&master_down);
    let through_the_tracks = rendered(&demo_with_every_track_fader_half_way());

    assert!(through_the_master.iter().any(|s| s.abs() > HEARD), "the demo is heard");
    let furthest = through_the_master.iter().zip(&through_the_tracks).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(furthest < ROUNDING, "they differ by {furthest}");
    let as_written = rendered(&Project::demo());
    let louder = as_written.iter().zip(&through_the_master).any(|(a, b)| (a - b).abs() > HEARD);
    assert!(louder, "the master turned the demo down");
}

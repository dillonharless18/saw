use saw_core::{Project, Sound, TimeSignature};

const EIGHTH: u64 = 480;
const BAR: u64 = 8 * EIGHTH;
const ROOT_LENGTH: u64 = BAR - EIGHTH / 2;
const ARPEGGIO_NOTE_LENGTH: u64 = EIGHTH - 60;

fn bar_of_the_demo(bar_start: u64, root: u8, arpeggio: [u8; 8]) -> Vec<(u8, u64, u64, u8)> {
    let mut notes = vec![(root, bar_start, ROOT_LENGTH, 90)];
    for (step, pitch) in arpeggio.into_iter().enumerate() {
        let velocity = if step % 2 == 0 { 100 } else { 76 };
        notes.push((pitch, bar_start + step as u64 * EIGHTH, ARPEGGIO_NOTE_LENGTH, velocity));
    }
    notes
}

#[test]
fn the_demo_is_two_bars_of_four_four_at_110_looping_whole_on_one_synth_track() {
    let p = Project::demo();

    assert_eq!(p.tempo_bpm(), 110.0);
    assert_eq!(p.time_signature(), TimeSignature::new(4, 4));
    assert_eq!(p.length_bars(), 2);
    assert_eq!(p.loop_range(), (0, 2 * BAR));
    let tracks: Vec<(&str, Option<Sound>)> = p.tracks().iter().map(|t| (t.name.as_str(), t.sound())).collect();
    assert_eq!(tracks, [("Synth", Some(Sound::Synth))]);
}

#[test]
fn the_demo_is_an_eighth_note_arpeggio_over_a_held_root_a_minor_then_f_major_in_the_order_written() {
    const A2: u8 = 45;
    const F2: u8 = 41;
    let a_minor = [57, 60, 64, 69, 64, 60, 64, 69];
    let f_major = [53, 57, 60, 65, 60, 57, 60, 65];
    let mut expected = bar_of_the_demo(0, A2, a_minor);
    expected.extend(bar_of_the_demo(BAR, F2, f_major));
    let p = Project::demo();

    let clip = p.clip(p.tracks()[0].placements[0].clip).unwrap();
    let notes: Vec<(u8, u64, u64, u8)> =
        clip.notes().iter().map(|(_, n)| (n.pitch, n.start_tick, n.duration_ticks, n.velocity)).collect();

    assert_eq!(clip.length_ticks, 2 * BAR);
    assert_eq!(notes, expected);
}

#[test]
fn an_empty_project_has_one_synth_track_holding_one_empty_clip_as_long_as_the_project_from_its_start() {
    let p = Project::empty_with_track_named("Synth", TimeSignature::new(3, 4));

    assert_eq!(p.tracks().len(), 1);
    assert_eq!(p.tracks()[0].sound(), Some(Sound::Synth));
    assert_eq!(p.tracks()[0].placements.len(), 1);
    assert_eq!(p.tracks()[0].placements[0].start_tick, 0);
    let clip = p.clip(p.tracks()[0].placements[0].clip).unwrap();
    assert_eq!(clip.length_ticks, p.length_ticks());
    assert!(clip.notes().is_empty());
}

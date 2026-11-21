//! Seam 1: the project model's timing.
//!
//! Expected values are worked by hand from the musical definitions:
//! PPQ = 960 ticks per quarter note; a beat is one denominator note.

use saw_core::{Clip, Command, Note, Position, Project, TimeSignature};

fn project(bpm: f64, numerator: u8, denominator: u8) -> Project {
    Project::new(bpm, TimeSignature::new(numerator, denominator))
}

#[test]
fn bar_and_beat_positions_convert_to_ticks_in_4_4() {
    let p = project(120.0, 4, 4);

    assert_eq!(p.tick_at(Position::new(1, 1, 0)), 0);
    // One 4/4 bar = 4 quarters = 3840 ticks.
    assert_eq!(p.tick_at(Position::new(2, 1, 0)), 3_840);
    // Bar 1, beat 3, plus an eighth note: 2 quarters + 480.
    assert_eq!(p.tick_at(Position::new(1, 3, 480)), 2_400);
}

#[test]
fn ticks_convert_to_sample_frames_at_the_project_tempo() {
    // At 120 bpm a quarter note lasts 0.5 s = 24_000 frames at 48 kHz.
    let p = project(120.0, 4, 4);
    assert_eq!(p.frame_at_tick(0, 48_000), 0);
    assert_eq!(p.frame_at_tick(960, 48_000), 24_000);
    assert_eq!(p.frame_at_tick(3_840, 48_000), 96_000);

    // At 90 bpm a quarter lasts 2/3 s; one 4/4 bar = 8/3 s = 128_000 frames.
    let slow = project(90.0, 4, 4);
    assert_eq!(slow.frame_at_tick(3_840, 48_000), 128_000);

    // Tempo counts quarter notes, so a 6/8 bar (3 quarters) at 120 bpm is 1.5 s.
    let compound = project(120.0, 6, 8);
    assert_eq!(compound.frame_at_tick(compound.tick_at(Position::new(2, 1, 0)), 48_000), 72_000);
}

#[test]
fn a_clip_placed_twice_plays_its_notes_at_both_timeline_positions() {
    let mut p = project(120.0, 4, 4);
    // Long enough to hold a clip at bar 5 (a new project is 4 bars).
    p.apply(Command::SetLength { bars: 8 }).unwrap();
    let a3 = 57;
    let clip = p.add_clip(Clip::midi(3_840, vec![Note::new(a3, 480, 240, 100)]));
    let track = p.add_track("Lead");

    p.place_clip(track, clip, p.tick_at(Position::new(3, 1, 0)));
    p.place_clip(track, clip, p.tick_at(Position::new(5, 1, 0)));

    let starts: Vec<u64> = p.timeline_notes().iter().map(|n| n.start_tick).collect();
    // Bar 3 = 2 bars in (7_680) + 480; bar 5 = 4 bars in (15_360) + 480.
    assert_eq!(starts, vec![8_160, 15_840]);
    let first = &p.timeline_notes()[0];
    assert_eq!((first.track, first.pitch, first.duration_ticks, first.velocity), (track, a3, 240, 100));
}

#[test]
fn bar_and_beat_positions_convert_to_ticks_in_6_8() {
    let p = project(120.0, 6, 8);

    // A 6/8 beat is an eighth note (480 ticks); a bar is 6 of them.
    assert_eq!(p.tick_at(Position::new(1, 2, 0)), 480);
    assert_eq!(p.tick_at(Position::new(3, 1, 0)), 5_760);
}

#[test]
fn sample_frames_convert_back_to_ticks_at_the_project_tempo() {
    // At 120 bpm, 48 kHz: 24_000 frames = one quarter = 960 ticks.
    let p = project(120.0, 4, 4);
    assert_eq!(p.tick_at_frame(0, 48_000), 0);
    assert_eq!(p.tick_at_frame(24_000, 48_000), 960);
    // 25 frames = 1 tick at this tempo; partial ticks round down.
    assert_eq!(p.tick_at_frame(24_049, 48_000), 961);
}

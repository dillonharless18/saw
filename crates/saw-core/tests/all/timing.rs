use saw_core::{Clip, Command, FrameClock, MAX_TEMPO, MIN_TEMPO, Note, Position, PositionRefused, Project, TimeSignature};

const TICKS_PER_QUARTER: u64 = 960;
const EIGHTH: u64 = TICKS_PER_QUARTER / 2;
const SAMPLE_RATE: u32 = 48_000;
const FRAMES_PER_SECOND: u64 = SAMPLE_RATE as u64;

fn project(bpm: f64, numerator: u8, denominator: u8) -> Project {
    Project::new(bpm, TimeSignature::new(numerator, denominator))
}

#[test]
fn bar_and_beat_positions_convert_to_ticks_in_4_4() {
    let p = project(120.0, 4, 4);
    let four_four_bar = 4 * TICKS_PER_QUARTER;

    assert_eq!(p.tick_at(Position::new(1, 1, 0)).unwrap(), 0);
    assert_eq!(p.tick_at(Position::new(2, 1, 0)).unwrap(), 3_840);
    assert_eq!(3_840, four_four_bar);
    let bar_1_beat_3_plus_an_eighth = 2 * TICKS_PER_QUARTER + EIGHTH;
    assert_eq!(p.tick_at(Position::new(1, 3, 480)).unwrap(), 2_400);
    assert_eq!(2_400, bar_1_beat_3_plus_an_eighth);
}

#[test]
fn bars_and_beats_count_from_1_so_a_bar_0_or_a_beat_0_is_refused_by_name() {
    let p = project(120.0, 4, 4);

    assert_eq!(p.tick_at(Position::new(0, 1, 0)), Err(PositionRefused::BarZero));
    assert_eq!(p.tick_at(Position::new(1, 0, 0)), Err(PositionRefused::BeatZero));
    assert_eq!(p.tick_at(Position::new(0, 0, 0)), Err(PositionRefused::BarZero));
    assert_eq!(PositionRefused::BarZero.to_string(), "bars count from 1, so there is no bar 0");
    assert_eq!(PositionRefused::BeatZero.to_string(), "beats count from 1, so there is no beat 0");
}

#[test]
fn ticks_convert_to_sample_frames_at_the_project_tempo() {
    let p = project(120.0, 4, 4);
    let half_a_second_a_quarter_at_120_bpm = FRAMES_PER_SECOND / 2;
    assert_eq!(p.frame_at_tick(0, SAMPLE_RATE), 0);
    assert_eq!(p.frame_at_tick(960, SAMPLE_RATE), 24_000);
    assert_eq!(24_000, half_a_second_a_quarter_at_120_bpm);
    assert_eq!(p.frame_at_tick(3_840, SAMPLE_RATE), 96_000);

    let slow = project(90.0, 4, 4);
    let eight_thirds_of_a_second_a_bar_at_90_bpm = FRAMES_PER_SECOND * 8 / 3;
    assert_eq!(slow.frame_at_tick(3_840, SAMPLE_RATE), 128_000);
    assert_eq!(128_000, eight_thirds_of_a_second_a_bar_at_90_bpm);

    let compound = project(120.0, 6, 8);
    let tempo_counts_quarters_so_a_6_8_bar_of_three_is_one_and_a_half_seconds = FRAMES_PER_SECOND * 3 / 2;
    assert_eq!(compound.frame_at_tick(compound.tick_at(Position::new(2, 1, 0)).unwrap(), SAMPLE_RATE), 72_000);
    assert_eq!(72_000, tempo_counts_quarters_so_a_6_8_bar_of_three_is_one_and_a_half_seconds);
}

#[test]
fn a_clip_placed_twice_plays_its_notes_at_both_timeline_positions() {
    let mut p = project(120.0, 4, 4);
    let long_enough_for_a_clip_at_bar_5 = Command::SetLength { bars: 8 };
    p.apply(long_enough_for_a_clip_at_bar_5).unwrap();
    let a3 = 57;
    let clip = p.add_clip(Clip::midi(3_840, vec![Note::new(a3, 480, 240, 100)]));
    let track = p.add_track("Lead");

    p.place_clip(track, clip, p.tick_at(Position::new(3, 1, 0)).unwrap());
    p.place_clip(track, clip, p.tick_at(Position::new(5, 1, 0)).unwrap());

    let starts: Vec<u64> = p.timeline_notes().iter().map(|n| n.start_tick).collect();
    let (two_bars_in, four_bars_in) = (7_680, 15_360);
    assert_eq!(starts, vec![8_160, 15_840]);
    assert_eq!(starts, vec![two_bars_in + 480, four_bars_in + 480]);
    let first = &p.timeline_notes()[0];
    assert_eq!((first.track, first.pitch, first.duration_ticks, first.velocity), (track, a3, 240, 100));
}

#[test]
fn a_new_project_is_four_bars_long() {
    assert_eq!(project(120.0, 4, 4).length_ticks(), 4 * 4 * TICKS_PER_QUARTER);
}

#[test]
fn bar_and_beat_positions_convert_to_ticks_in_6_8_where_a_beat_is_an_eighth() {
    let p = project(120.0, 6, 8);

    assert_eq!(p.tick_at(Position::new(1, 2, 0)).unwrap(), 480);
    assert_eq!(480, EIGHTH);
    assert_eq!(p.tick_at(Position::new(3, 1, 0)).unwrap(), 5_760);
    assert_eq!(5_760, 2 * 6 * EIGHTH);
}

#[test]
fn sample_frames_convert_back_to_ticks_at_the_project_tempo_rounding_partial_ticks_down() {
    let p = project(120.0, 4, 4);
    assert_eq!(p.tick_at_frame(0, SAMPLE_RATE), 0);
    assert_eq!(p.tick_at_frame(24_000, SAMPLE_RATE), 960);
    let frames_per_tick_at_120_bpm = 24_000 / TICKS_PER_QUARTER;
    assert_eq!(frames_per_tick_at_120_bpm, 25);
    assert_eq!(p.tick_at_frame(24_049, SAMPLE_RATE), 961);
}

const CD_SAMPLE_RATE: u32 = 44_100;
const SIXTEENTH: u64 = TICKS_PER_QUARTER / 4;

const SAMPLE_RATES: [u32; 2] = [SAMPLE_RATE, CD_SAMPLE_RATE];

fn every_whole_tempo() -> impl Iterator<Item = f64> {
    (MIN_TEMPO as u32..=MAX_TEMPO as u32).map(f64::from)
}

fn sixteen_bars_of_sixteenths() -> impl Iterator<Item = u64> {
    (0..16 * 16).map(|step| step * SIXTEENTH)
}

#[test]
fn a_tick_turned_into_a_frame_turns_back_into_the_same_tick_at_every_whole_tempo() {
    for sample_rate in SAMPLE_RATES {
        for tempo_bpm in every_whole_tempo() {
            let clock = FrameClock::new(tempo_bpm, sample_rate);
            for tick in sixteen_bars_of_sixteenths() {
                assert_eq!(clock.tick_at(clock.frame_at(tick)), tick, "{tempo_bpm} bpm at {sample_rate} Hz");
            }
        }
    }
}

#[test]
fn the_frame_before_a_ticks_frame_still_belongs_to_the_tick_before() {
    for sample_rate in SAMPLE_RATES {
        for tempo_bpm in every_whole_tempo() {
            let clock = FrameClock::new(tempo_bpm, sample_rate);
            for tick in sixteen_bars_of_sixteenths().skip(1) {
                assert_eq!(clock.tick_at(clock.frame_at(tick) - 1), tick - 1, "{tempo_bpm} bpm at {sample_rate} Hz");
            }
        }
    }
}

#[test]
fn a_tick_carried_to_a_new_tempo_turns_back_into_the_same_tick() {
    let every_third_whole_tempo = || every_whole_tempo().step_by(3);
    for sample_rate in SAMPLE_RATES {
        for was_bpm in every_third_whole_tempo() {
            for now_bpm in every_third_whole_tempo() {
                let (was, now) = (FrameClock::new(was_bpm, sample_rate), FrameClock::new(now_bpm, sample_rate));
                for tick in sixteen_bars_of_sixteenths() {
                    let carried = was.carried_to(now, was.frame_at(tick));
                    assert_eq!(now.tick_at(carried), tick, "{was_bpm} to {now_bpm} bpm at {sample_rate} Hz");
                }
            }
        }
    }
}

#[test]
fn a_frame_carried_to_a_new_tempo_keeps_how_far_into_its_tick_it_was() {
    let (twenty_five_frames_a_tick, fifty_frames_a_tick) = (FrameClock::new(120.0, SAMPLE_RATE), FrameClock::new(60.0, SAMPLE_RATE));
    let ten_frames_into_tick_40 = 40 * 25 + 10;

    assert_eq!(twenty_five_frames_a_tick.carried_to(fifty_frames_a_tick, ten_frames_into_tick_40), 40 * 50 + 20);
    assert_eq!(twenty_five_frames_a_tick.carried_to(twenty_five_frames_a_tick, 1_001), 1_001);
}

#[test]
fn a_clock_at_a_sample_rate_of_nothing_has_no_frames() {
    let no_device_rate = 0;

    assert!(!FrameClock::new(120.0, no_device_rate).has_frames());
    assert!(FrameClock::new(120.0, SAMPLE_RATE).has_frames());
}

#[test]
fn a_frame_past_every_tick_is_at_the_last_tick() {
    assert_eq!(FrameClock::new(MIN_TEMPO, 1).tick_at(u64::MAX), u64::MAX);
    assert_eq!(FrameClock::new(MAX_TEMPO, 768_000).tick_at(u64::MAX), u64::MAX);
}

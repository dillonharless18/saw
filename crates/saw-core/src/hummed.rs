use std::cmp::Reverse;
use std::f64::consts::TAU;
use std::ops::RangeInclusive;

use crate::scale::NOTES_IN_AN_OCTAVE;
use crate::{Key, MIDI_MAX, Note, PPQ, Project, Track};

const SHORTEST_TICKS: u64 = PPQ / 8;
const SOFTEST_VELOCITY: u8 = 60;
const LOUDEST_VELOCITY: u8 = 110;
const EVEN_VELOCITY: u8 = 85;
const SILENCE_DB: f64 = -120.0;
const LOUDER_THAN_ANY_DB: f64 = 120.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedSungNote {
    pub start_frame: u64,
    pub end_frame: u64,
    pub pitch: f32,
    pub loudness: f32,
}

pub fn hummed_pass(sung: &[PlacedSungNote], sample_rate: u32, project: &Project, track: &Track, key_snap: bool) -> Vec<Note> {
    let Some(sound) = track.sound() else {
        return Vec::new();
    };
    let timed = long_enough(ended_before_the_next(long_enough(in_ticks(sung, sample_rate, project))));
    let tuning = tuning_offset(&timed);
    let key = project.key().filter(|_| key_snap);
    let rounded = timed.iter().map(|note| nearest_note(note.pitch - tuning, key)).collect();
    let pitches = moved_into(rounded, sound.home_range());
    let velocities = velocities_from(&timed.iter().map(|note| note.loudness).collect::<Vec<f64>>());
    timed
        .iter()
        .zip(pitches)
        .zip(velocities)
        .map(|((note, pitch), velocity)| Note::new(pitch, note.start_tick, note.length(), velocity))
        .collect()
}

pub fn heard_note(pitch: f32, project: &Project, key_snap: bool) -> u8 {
    nearest_note(pitch as f64, project.key().filter(|_| key_snap))
}

#[derive(Debug, Clone, Copy)]
struct Timed {
    start_tick: u64,
    end_tick: u64,
    pitch: f64,
    loudness: f64,
}

impl Timed {
    fn length(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }
}

fn in_ticks(sung: &[PlacedSungNote], sample_rate: u32, project: &Project) -> Vec<Timed> {
    let mut in_order = sung.to_vec();
    in_order.sort_by_key(|note| note.start_frame);
    in_order
        .iter()
        .filter(|note| note.pitch.is_finite())
        .map(|note| Timed {
            start_tick: project.tick_at_frame(note.start_frame, sample_rate),
            end_tick: project.tick_at_frame(note.end_frame, sample_rate),
            pitch: note.pitch as f64,
            loudness: note.loudness as f64,
        })
        .collect()
}

fn long_enough(notes: Vec<Timed>) -> Vec<Timed> {
    notes.into_iter().filter(|note| note.length() >= SHORTEST_TICKS).collect()
}

fn ended_before_the_next(notes: Vec<Timed>) -> Vec<Timed> {
    let next_starts: Vec<u64> = notes.iter().skip(1).map(|note| note.start_tick).chain([u64::MAX]).collect();
    notes.into_iter().zip(next_starts).map(|(note, next_start)| Timed { end_tick: note.end_tick.min(next_start), ..note }).collect()
}

fn tuning_offset(notes: &[Timed]) -> f64 {
    let (across, up) = notes.iter().fold((0.0, 0.0), |(across, up), note| {
        let turn = TAU * note.pitch;
        let weight = note.length() as f64;
        (across + weight * turn.cos(), up + weight * turn.sin())
    });
    up.atan2(across) / TAU
}

fn nearest_note(pitch: f64, key: Option<Key>) -> u8 {
    match key {
        None => pitch.round().clamp(0.0, MIDI_MAX as f64) as u8,
        Some(key) => (0..=MIDI_MAX)
            .rev()
            .filter(|&note| key.contains(note))
            .min_by(|a, b| (pitch - *a as f64).abs().total_cmp(&(pitch - *b as f64).abs()))
            .unwrap_or(0),
    }
}

fn moved_into(pitches: Vec<u8>, (lowest, highest): (u8, u8)) -> Vec<u8> {
    let home = lowest as i32..=highest as i32;
    let inside = |octaves: i32| pitches.iter().filter(|&&pitch| home.contains(&(pitch as i32 + octaves * NOTES_IN_AN_OCTAVE as i32))).count();
    if inside(0) * 2 >= pitches.len() {
        return pitches;
    }
    let best = octave_moves_within_midi(&pitches).max_by_key(|&octaves| (inside(octaves), Reverse(octaves.abs()), Reverse(octaves))).unwrap_or(0);
    let semitones = best * NOTES_IN_AN_OCTAVE as i32;
    pitches.into_iter().map(|pitch| (pitch as i32 + semitones) as u8).collect()
}

fn octave_moves_within_midi(pitches: &[u8]) -> RangeInclusive<i32> {
    let octave = NOTES_IN_AN_OCTAVE as i32;
    let lowest = pitches.iter().copied().min().unwrap_or(0) as i32;
    let highest = pitches.iter().copied().max().unwrap_or(MIDI_MAX) as i32;
    -(lowest / octave)..=(MIDI_MAX as i32 - highest) / octave
}

pub(crate) fn velocities_from(loudness: &[f64]) -> Vec<u8> {
    let levels: Vec<f64> = loudness.iter().map(|&loudness| decibels(loudness)).collect();
    let quietest = levels.iter().copied().fold(f64::INFINITY, f64::min);
    let loudest = levels.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let spread = (LOUDEST_VELOCITY - SOFTEST_VELOCITY) as f64;
    levels
        .into_iter()
        .map(|level| if loudest > quietest { SOFTEST_VELOCITY + ((level - quietest) / (loudest - quietest) * spread).round() as u8 } else { EVEN_VELOCITY })
        .collect()
}

fn decibels(loudness: f64) -> f64 {
    let level = 20.0 * loudness.log10();
    if level.is_nan() { SILENCE_DB } else { level.clamp(SILENCE_DB, LOUDER_THAN_ANY_DB) }
}

#[cfg(test)]
mod tests {
    use super::{PlacedSungNote, heard_note, hummed_pass};
    use crate::{Command, Key, Note, PPQ, Project, Sound, TimeSignature, Track};

    const FRAMES_A_SECOND: u32 = 48_000;
    const TEMPO: f64 = 120.0;
    const FRAMES_A_BEAT: u64 = 24_000;
    const THIRTY_SECOND_TICKS: u64 = PPQ / 8;
    const EVEN: f32 = 0.5;
    const C4: u8 = 60;
    const C_SHARP_4: u8 = 61;
    const D4: u8 = 62;

    fn sung(pitch: f32, from_beat: u64, beats: u64) -> PlacedSungNote {
        sung_at(pitch, from_beat * FRAMES_A_BEAT, (from_beat + beats) * FRAMES_A_BEAT, EVEN)
    }

    fn sung_at(pitch: f32, start_frame: u64, end_frame: u64, loudness: f32) -> PlacedSungNote {
        PlacedSungNote { start_frame, end_frame, pitch, loudness }
    }

    fn one_after_another(pitches: &[f32]) -> Vec<PlacedSungNote> {
        (0..).zip(pitches).map(|(beat, &pitch)| sung(pitch, beat, 1)).collect()
    }

    fn project() -> Project {
        Project::new(TEMPO, TimeSignature::new(4, 4))
    }

    fn in_c_major() -> Project {
        let mut project = project();
        project.apply(Command::SetKey { key: Key::new(0, "major") }).unwrap();
        project
    }

    fn track_playing(sound: Sound) -> Track {
        let mut project = project();
        let id = project.add_track_playing(sound.track_name(), sound);
        project.track_with(id).unwrap().clone()
    }

    fn pass(sung: &[PlacedSungNote], project: &Project, sound: Sound, key_snap: bool) -> Vec<Note> {
        hummed_pass(sung, FRAMES_A_SECOND, project, &track_playing(sound), key_snap)
    }

    fn pitches(notes: &[Note]) -> Vec<u8> {
        notes.iter().map(|note| note.pitch).collect()
    }

    fn velocities(notes: &[Note]) -> Vec<u8> {
        notes.iter().map(|note| note.velocity).collect()
    }

    fn pitches_on(sound: Sound, sung: &[f32]) -> Vec<u8> {
        pitches(&pass(&one_after_another(sung), &project(), sound, false))
    }

    fn snapped(pitch: f32, project: &Project, key_snap: bool) -> u8 {
        let in_tune_around_it = [sung(60.0, 0, 4), sung(64.0, 4, 4), sung(67.0, 8, 4), sung(69.0, 12, 4), sung(pitch, 16, 1)];
        pass(&in_tune_around_it, project, Sound::Synth, key_snap)[4].pitch
    }

    #[test]
    fn a_take_sung_30_cents_flat_throughout_rounds_to_the_intended_notes() {
        let thirty_cents_flat_with_a_wobble = [59.7, 61.45, 63.95, 64.7];
        assert_eq!(pitches_on(Sound::Synth, &thirty_cents_flat_with_a_wobble), [60, 62, 64, 65]);
    }

    #[test]
    fn a_take_sung_half_a_semitone_off_keeps_its_notes_apart_across_the_wrap() {
        let near_half_a_semitone_sharp = [60.45, 62.55, 64.5, 65.48];
        assert_eq!(pitches_on(Sound::Synth, &near_half_a_semitone_sharp), [60, 62, 64, 65]);
    }

    #[test]
    fn a_take_in_tune_keeps_the_semitone_it_was_sung_on() {
        assert_eq!(pitches_on(Sound::Synth, &[60.0, 61.0, 66.0, 70.0]), [60, 61, 66, 70]);
    }

    #[test]
    fn with_key_snap_on_in_c_major_a_pitch_nearest_c_sharp_lands_on_the_nearer_of_c_and_d() {
        assert_eq!(snapped(60.7, &in_c_major(), true), C4);
        assert_eq!(snapped(61.3, &in_c_major(), true), D4);
    }

    #[test]
    fn with_key_snap_off_a_pitch_nearest_c_sharp_lands_on_c_sharp() {
        assert_eq!(snapped(60.7, &in_c_major(), false), C_SHARP_4);
        assert_eq!(snapped(61.3, &in_c_major(), false), C_SHARP_4);
    }

    #[test]
    fn with_key_snap_on_and_no_key_a_pitch_nearest_c_sharp_lands_on_c_sharp() {
        assert_eq!(snapped(60.7, &project(), true), C_SHARP_4);
        assert_eq!(snapped(61.3, &project(), true), C_SHARP_4);
    }

    #[test]
    fn a_heard_note_rounds_to_the_nearest_semitone_and_stays_in_the_octave_sung() {
        assert_eq!(heard_note(60.7, &in_c_major(), false), C_SHARP_4);
        assert_eq!(heard_note(36.2, &project(), false), 36);
    }

    #[test]
    fn a_heard_note_snaps_to_the_key_as_a_hummed_take_does() {
        assert_eq!(heard_note(60.7, &in_c_major(), true), snapped(60.7, &in_c_major(), true));
        assert_eq!(heard_note(61.3, &in_c_major(), true), D4);
        assert_eq!(heard_note(61.3, &project(), true), C_SHARP_4);
    }

    #[test]
    fn a_pitch_halfway_between_two_notes_of_the_key_snaps_up_as_a_halfway_semitone_rounds_up() {
        let only_c_sharps = one_after_another(&[61.0, 61.0]);
        assert_eq!(pitches(&pass(&only_c_sharps, &in_c_major(), Sound::Synth, true)), [D4, D4]);
    }

    #[test]
    fn a_take_hummed_around_c4_onto_a_bass_track_moves_down_two_octaves_with_its_intervals_kept() {
        assert_eq!(pitches_on(Sound::Bass, &[60.0, 62.0, 64.0, 65.0, 67.0]), [36, 38, 40, 41, 43]);
    }

    #[test]
    fn a_take_that_fits_the_home_range_is_not_moved() {
        assert_eq!(pitches_on(Sound::Synth, &[60.0, 62.0, 64.0]), [60, 62, 64]);
    }

    #[test]
    fn a_take_with_fewer_than_half_its_notes_outside_the_home_range_is_not_moved() {
        assert_eq!(pitches_on(Sound::Bass, &[40.0, 45.0, 50.0, 55.0, 57.0]), [40, 45, 50, 55, 57]);
    }

    #[test]
    fn a_tie_between_octave_moves_goes_to_the_smaller_move() {
        assert_eq!(pitches_on(Sound::Synth, &[30.0, 31.0, 32.0, 50.0]), [54, 55, 56, 74]);
    }

    #[test]
    fn a_tie_between_equal_moves_up_and_down_goes_down() {
        assert_eq!(pitches_on(Sound::Synth, &[30.0, 31.0, 90.0, 91.0]), [6, 7, 66, 67]);
    }

    #[test]
    fn an_octave_move_never_takes_a_note_past_the_midi_range() {
        assert_eq!(pitches_on(Sound::Bass, &[10.0, 120.0, 121.0]), [10, 120, 121]);
    }

    #[test]
    fn the_loudest_note_gets_110_and_the_quietest_60() {
        let loudnesses = [0.1, 0.4, 1.0, 0.2];
        let sung: Vec<PlacedSungNote> = (0..).zip(loudnesses).map(|(beat, loudness)| sung_at(60.0, beat * FRAMES_A_BEAT, (beat + 1) * FRAMES_A_BEAT, loudness)).collect();
        let velocities = velocities(&pass(&sung, &project(), Sound::Synth, false));
        assert_eq!((velocities[0], velocities[2]), (60, 110));
        assert!(velocities[3] > 60 && velocities[3] < velocities[1] && velocities[1] < 110, "{velocities:?}");
    }

    #[test]
    fn velocity_follows_loudness_in_decibels_so_a_note_halfway_in_decibels_gets_85() {
        let ten_decibels_apart = [0.1, 0.316_227_77, 1.0];
        let sung: Vec<PlacedSungNote> = (0..).zip(ten_decibels_apart).map(|(beat, loudness)| sung_at(60.0, beat * FRAMES_A_BEAT, (beat + 1) * FRAMES_A_BEAT, loudness)).collect();
        assert_eq!(velocities(&pass(&sung, &project(), Sound::Synth, false)), [60, 85, 110]);
    }

    #[test]
    fn a_note_of_endless_loudness_is_the_loudest_and_the_rest_still_scale() {
        let sung = [sung_at(60.0, 0, FRAMES_A_BEAT, 0.5), sung_at(62.0, FRAMES_A_BEAT, 2 * FRAMES_A_BEAT, f32::INFINITY)];
        assert_eq!(velocities(&pass(&sung, &project(), Sound::Synth, false)), [60, 110]);
    }

    #[test]
    fn an_evenly_loud_take_gets_85() {
        let sung = one_after_another(&[60.0, 62.0, 64.0]);
        assert_eq!(velocities(&pass(&sung, &project(), Sound::Synth, false)), [85, 85, 85]);
    }

    #[test]
    fn a_take_of_one_note_gets_85() {
        assert_eq!(velocities(&pass(&[sung(60.0, 0, 1)], &project(), Sound::Synth, false)), [85]);
    }

    #[test]
    fn a_silent_note_is_the_quietest_rather_than_no_number() {
        let sung = [sung_at(60.0, 0, FRAMES_A_BEAT, 0.0), sung_at(62.0, FRAMES_A_BEAT, 2 * FRAMES_A_BEAT, 0.5)];
        assert_eq!(velocities(&pass(&sung, &project(), Sound::Synth, false)), [60, 110]);
    }

    #[test]
    fn a_note_of_no_loudness_or_less_than_none_counts_as_silent() {
        let sung = [sung_at(60.0, 0, FRAMES_A_BEAT, f32::NAN), sung_at(62.0, FRAMES_A_BEAT, 2 * FRAMES_A_BEAT, -0.5), sung_at(64.0, 2 * FRAMES_A_BEAT, 3 * FRAMES_A_BEAT, 0.5)];
        assert_eq!(velocities(&pass(&sung, &project(), Sound::Synth, false)), [60, 60, 110]);
    }

    #[test]
    fn frames_become_the_ticks_the_project_gives() {
        let project = project();
        let (start_frame, end_frame) = (30_001, 77_777);
        let notes = pass(&[sung_at(60.0, start_frame, end_frame, EVEN)], &project, Sound::Synth, false);
        let start_tick = project.tick_at_frame(start_frame, FRAMES_A_SECOND);
        let end_tick = project.tick_at_frame(end_frame, FRAMES_A_SECOND);
        assert_eq!(notes, [Note::new(60, start_tick, end_tick - start_tick, 85)]);
    }

    #[test]
    fn frames_become_the_ticks_the_project_gives_at_its_own_tempo() {
        let slower = Project::new(90.0, TimeSignature::new(3, 4));
        let (start_frame, end_frame) = (30_001, 77_777);
        let notes = pass(&[sung_at(60.0, start_frame, end_frame, EVEN)], &slower, Sound::Synth, false);
        let start_tick = slower.tick_at_frame(start_frame, FRAMES_A_SECOND);
        let end_tick = slower.tick_at_frame(end_frame, FRAMES_A_SECOND);
        assert_eq!((start_tick, end_tick), (900, 2333));
        assert_eq!(notes, [Note::new(60, start_tick, end_tick - start_tick, 85)]);
    }

    #[test]
    fn a_note_shorter_than_a_32nd_is_dropped_and_one_a_32nd_long_is_kept() {
        let frames_a_32nd = FRAMES_A_BEAT / 8;
        let sung = [sung_at(60.0, 0, frames_a_32nd - 1, EVEN), sung_at(62.0, FRAMES_A_BEAT, FRAMES_A_BEAT + frames_a_32nd, EVEN)];
        let notes = pass(&sung, &project(), Sound::Synth, false);
        assert_eq!(notes, [Note::new(62, PPQ, THIRTY_SECOND_TICKS, 85)]);
    }

    #[test]
    fn a_note_ends_no_later_than_the_next_one_starts() {
        let overlapping = [sung(60.0, 0, 2), sung(62.0, 1, 2)];
        let notes = pass(&overlapping, &project(), Sound::Synth, false);
        assert_eq!(notes, [Note::new(60, 0, PPQ, 85), Note::new(62, PPQ, 2 * PPQ, 85)]);
    }

    #[test]
    fn notes_given_out_of_order_come_out_in_order_and_apart() {
        let out_of_order = [sung(62.0, 1, 2), sung(60.0, 0, 2)];
        let notes = pass(&out_of_order, &project(), Sound::Synth, false);
        assert_eq!(notes, [Note::new(60, 0, PPQ, 85), Note::new(62, PPQ, 2 * PPQ, 85)]);
    }

    #[test]
    fn a_note_cut_shorter_than_a_32nd_by_the_next_is_dropped_whatever_order_they_come_in() {
        let starting_together = [sung_at(60.0, 0, FRAMES_A_BEAT, EVEN), sung_at(62.0, 10, FRAMES_A_BEAT, EVEN)];
        let given_backwards = [starting_together[1], starting_together[0]];
        assert_eq!(pitches(&pass(&starting_together, &project(), Sound::Synth, false)), [62]);
        assert_eq!(pitches(&pass(&given_backwards, &project(), Sound::Synth, false)), [62]);
    }

    #[test]
    fn a_blip_too_short_to_keep_does_not_shift_the_tuning_or_the_loudness_scale() {
        let blip = sung_at(60.45, 4 * FRAMES_A_BEAT, 4 * FRAMES_A_BEAT + 10, 0.001);
        let mut sung = one_after_another(&[60.0, 62.0]);
        sung[1].loudness = 1.0;
        sung.push(blip);
        let notes = pass(&sung, &project(), Sound::Synth, false);
        assert_eq!((pitches(&notes), velocities(&notes)), (vec![60, 62], vec![60, 110]));
    }

    #[test]
    fn a_note_with_no_pitch_is_left_out() {
        let sung = [sung(f32::NAN, 0, 1), sung(60.0, 1, 1)];
        assert_eq!(pitches(&pass(&sung, &project(), Sound::Synth, false)), [60]);
    }

    #[test]
    fn no_sung_notes_make_an_empty_pass() {
        assert_eq!(pass(&[], &project(), Sound::Synth, false), []);
    }
}

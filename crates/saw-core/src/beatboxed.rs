use crate::hummed::velocities_from;
use crate::{HitSound, Note, PPQ, Project, TaughtSounds};

const DRUM_HIT_TICKS: u64 = PPQ / 4;
const SHORTEST_TICKS: u64 = 1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedHit {
    pub start_frame: u64,
    pub loudness: f32,
    pub sound: HitSound,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BeatboxedPass {
    pub notes: Vec<Note>,
    pub unclear: usize,
}

pub fn beatboxed_pass(hits: &[PlacedHit], sample_rate: u32, project: &Project, taught: &TaughtSounds) -> BeatboxedPass {
    let mut in_order = hits.to_vec();
    in_order.sort_by_key(|hit| hit.start_frame);
    let matched: Vec<_> = in_order.iter().map(|hit| taught.matched(&hit.sound)).collect();
    let starts: Vec<u64> = in_order.iter().map(|hit| project.tick_at_frame(hit.start_frame, sample_rate)).collect();
    let pitches: Vec<u8> = matched.iter().map(|matched| matched.pad.pitch()).collect();
    let velocities = velocities_from(&in_order.iter().map(|hit| f64::from(hit.loudness)).collect::<Vec<f64>>());
    BeatboxedPass { notes: drum_notes(&starts, &velocities, &pitches), unclear: matched.iter().filter(|matched| !matched.clear).count() }
}

fn drum_notes(starts: &[u64], velocities: &[u8], pitches: &[u8]) -> Vec<Note> {
    (0..starts.len()).map(|n| Note::new(pitches[n], starts[n], length_before_the_next_on_its_pad(n, starts, pitches), velocities[n])).collect()
}

fn length_before_the_next_on_its_pad(n: usize, starts: &[u64], pitches: &[u8]) -> u64 {
    let next_on_its_pad = (n + 1..starts.len()).find(|&later| pitches[later] == pitches[n]).map(|later| starts[later]);
    let until = next_on_its_pad.map_or(DRUM_HIT_TICKS, |next| next.saturating_sub(starts[n]));
    until.clamp(SHORTEST_TICKS, DRUM_HIT_TICKS)
}

#[cfg(test)]
mod tests {
    use super::{BeatboxedPass, PlacedHit, beatboxed_pass};
    use crate::{HitSound, PPQ, Pad, Project, TaughtSounds, TimeSignature};

    const FRAMES_A_SECOND: u32 = 48_000;
    const FRAMES_A_BEAT: u64 = 24_000;
    const SIXTEENTH: u64 = PPQ / 4;
    const BOOM: HitSound = HitSound { brightness: 62.0, low_share: 0.98, high_share: 0.0, noisiness: 0.02, decay: 0.2 };
    const PSH: HitSound =
        HitSound { brightness: 3_200.0, low_share: 0.08, high_share: 0.2, noisiness: 0.3, decay: 0.12 };
    const TS: HitSound =
        HitSound { brightness: 9_700.0, low_share: 0.0, high_share: 0.85, noisiness: 0.4, decay: 0.08 };
    const SLAP: HitSound =
        HitSound { brightness: 427.0, low_share: 0.44, high_share: 0.0, noisiness: 0.0, decay: 0.06 };
    const EVEN: f32 = 0.3;

    fn project() -> Project {
        Project::new(120.0, TimeSignature::new(4, 4))
    }

    fn hit(sound: HitSound, at_frame: u64, loudness: f32) -> PlacedHit {
        PlacedHit { start_frame: at_frame, loudness, sound }
    }

    fn on_the_beats(sounds: &[HitSound]) -> Vec<PlacedHit> {
        (0..).zip(sounds).map(|(beat, &sound)| hit(sound, beat * FRAMES_A_BEAT, EVEN)).collect()
    }

    fn pass(hits: &[PlacedHit], taught: &TaughtSounds) -> BeatboxedPass {
        beatboxed_pass(hits, FRAMES_A_SECOND, &project(), taught)
    }

    fn pitches(pass: &BeatboxedPass) -> Vec<u8> {
        pass.notes.iter().map(|note| note.pitch).collect()
    }

    #[test]
    fn before_any_teaching_the_starting_guesses_put_each_hit_on_its_pad_at_its_beat() {
        let landed = pass(&on_the_beats(&[BOOM, TS, PSH, TS]), &TaughtSounds::default());
        assert_eq!(pitches(&landed), [Pad::Kick, Pad::ClosedHat, Pad::Snare, Pad::ClosedHat].map(Pad::pitch));
        assert_eq!(landed.notes.iter().map(|note| note.start_tick).collect::<Vec<_>>(), [0, PPQ, 2 * PPQ, 3 * PPQ]);
        assert_eq!(landed.unclear, 0);
    }

    #[test]
    fn a_taught_sound_puts_its_hits_on_the_pad_it_was_taught_for() {
        let (taught, _) = TaughtSounds::default().taught(Pad::Clap, vec![PSH]).unwrap();
        let (taught, _) = taught.taught(Pad::Kick, vec![BOOM]).unwrap();
        assert_eq!(pitches(&pass(&on_the_beats(&[BOOM, PSH]), &taught)), [Pad::Kick.pitch(), Pad::Clap.pitch()]);
    }

    #[test]
    fn a_hit_like_nothing_taught_lands_on_the_nearest_and_counts_as_unclear() {
        let landed = pass(&on_the_beats(&[BOOM, SLAP, PSH]), &TaughtSounds::default());
        assert_eq!(landed.notes.len(), 3);
        assert_eq!(landed.unclear, 1);
    }

    #[test]
    fn louder_hits_get_higher_velocities_from_60_to_110() {
        let hits = [hit(BOOM, 0, 0.05), hit(PSH, FRAMES_A_BEAT, 0.2), hit(BOOM, 2 * FRAMES_A_BEAT, 0.8)];
        let velocities: Vec<u8> =
            pass(&hits, &TaughtSounds::default()).notes.iter().map(|note| note.velocity).collect();
        assert_eq!(velocities.first(), Some(&60));
        assert_eq!(velocities.last(), Some(&110));
        assert!(velocities[0] < velocities[1] && velocities[1] < velocities[2]);
    }

    #[test]
    fn each_hit_is_a_sixteenth_cut_short_by_the_next_hit_on_its_pad() {
        let a_thirty_second_of_frames = FRAMES_A_BEAT / 8;
        let hits = [
            hit(TS, 0, EVEN),
            hit(BOOM, a_thirty_second_of_frames, EVEN),
            hit(TS, a_thirty_second_of_frames, EVEN),
            hit(BOOM, FRAMES_A_BEAT, EVEN),
        ];
        let lengths: Vec<u64> =
            pass(&hits, &TaughtSounds::default()).notes.iter().map(|note| note.duration_ticks).collect();
        assert_eq!(lengths, [SIXTEENTH / 2, SIXTEENTH, SIXTEENTH, SIXTEENTH]);
    }

    #[test]
    fn hits_out_of_order_land_in_order_and_no_hits_land_nothing() {
        let backwards = [hit(PSH, FRAMES_A_BEAT, EVEN), hit(BOOM, 0, EVEN)];
        assert_eq!(pitches(&pass(&backwards, &TaughtSounds::default())), [Pad::Kick.pitch(), Pad::Snare.pitch()]);
        assert_eq!(pass(&[], &TaughtSounds::default()), BeatboxedPass::default());
    }
}

use saw_core::{HitSound, MatchedTake, Pad, TaughtSounds, matched_take, sounds_heard, starting_guess};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Boom,
    Burst,
    Ts,
    Tsss,
    Click,
    Slap,
    LipKick,
}

fn heard(kind: Kind, variant: u32) -> HitSound {
    let (brightness, low_share, high_share, noisiness, decay) = match kind {
        Kind::Boom => (60.0, 1.0, 0.0, 0.0, 0.21),
        Kind::Burst => (3_322.0, 0.08, 0.21, 0.28, 0.12),
        Kind::Ts => (9_803.0, 0.0, 0.86, 0.40, 0.08),
        Kind::Tsss => (9_891.0, 0.0, 0.87, 0.40, 0.51),
        Kind::Click => (4_882.0, 0.01, 0.28, 0.46, 0.03),
        Kind::Slap => (427.0, 0.44, 0.0, 0.0, 0.06),
        Kind::LipKick => (337.0, 0.21, 0.0, 0.0, 0.018),
    };
    let vary = 1.0 + 0.08 * variant as f32;
    let nudge = 0.02 * (variant % 3) as f32 - 0.02;
    HitSound {
        brightness: brightness * vary,
        low_share: (low_share + nudge).clamp(0.0, 1.0),
        high_share: (high_share - nudge).clamp(0.0, 1.0),
        noisiness: (noisiness + nudge).clamp(0.0, 1.0),
        decay: decay * vary,
    }
}

fn phrase(kinds: &[Kind]) -> Vec<HitSound> {
    kinds.iter().enumerate().map(|(n, &kind)| heard(kind, n as u32 % 4)).collect()
}

fn pads(take: &MatchedTake) -> Vec<Pad> {
    take.hits.iter().map(|hit| hit.pad).collect()
}

#[test]
fn three_kinds_of_hits_group_into_three_sounds_each_guessed_to_its_pad() {
    use Kind::*;
    let sounds = sounds_heard(&phrase(&[Boom, Ts, Burst, Ts, Boom, Ts, Burst, Ts]));

    let grouped: Vec<(Vec<usize>, Pad)> = sounds.iter().map(|sound| (sound.hits.clone(), sound.pad)).collect();
    assert_eq!(grouped, [(vec![0, 4], Pad::Kick), (vec![1, 3, 5, 7], Pad::ClosedHat), (vec![2, 6], Pad::Snare)]);
}

#[test]
fn a_heard_sounds_middle_lies_among_its_hits() {
    use Kind::*;
    let hits = phrase(&[Burst, Burst, Burst]);
    let sounds = sounds_heard(&hits);

    assert_eq!(sounds.len(), 1);
    let farthest = hits.iter().map(|hit| hit.distance(&sounds[0].middle)).fold(0.0, f32::max);
    let spread = hits[0].distance(&hits[2]);
    assert!(farthest < spread, "{farthest} from the middle, {spread} across");
}

#[test]
fn a_lone_odd_hit_is_a_sound_of_its_own_and_nothing_heard_is_no_sounds() {
    use Kind::*;
    let sounds = sounds_heard(&phrase(&[Boom, Boom, Slap, Boom]));

    let grouped: Vec<Vec<usize>> = sounds.iter().map(|sound| sound.hits.clone()).collect();
    assert_eq!(grouped, [vec![0, 1, 3], vec![2]]);
    assert!(sounds_heard(&[]).is_empty());
}

#[test]
fn with_nothing_taught_the_starting_guesses_map_the_kinds_to_kick_snare_closed_and_open_hat() {
    use Kind::*;
    let take = matched_take(&phrase(&[Boom, Burst, Ts, Tsss, Boom, Burst, Ts, Tsss]), &TaughtSounds::default());

    assert_eq!(
        pads(&take),
        [Pad::Kick, Pad::Snare, Pad::ClosedHat, Pad::OpenHat, Pad::Kick, Pad::Snare, Pad::ClosedHat, Pad::OpenHat]
    );
    assert_eq!(take.unclear, 0);
}

#[test]
fn with_nothing_taught_a_voiced_lip_kick_brighter_and_shorter_than_a_boom_is_a_clear_kick() {
    use Kind::*;
    let lip_kicks = phrase(&[LipKick, LipKick, LipKick, LipKick]);

    let take = matched_take(&lip_kicks, &TaughtSounds::default());

    assert_eq!(pads(&take), [Pad::Kick; 4]);
    assert_eq!(take.unclear, 0);
    assert!(lip_kicks.iter().all(|hit| starting_guess(hit) == Pad::Kick));
}

#[test]
fn two_taught_sounds_on_one_pad_both_match_to_that_pad() {
    use Kind::*;
    let (taught, _) = TaughtSounds::default().taught(Pad::Kick, phrase(&[Boom, Boom])).unwrap();
    let (taught, _) = taught.taught(Pad::Snare, phrase(&[Burst, Burst])).unwrap();
    let (taught, _) = taught.taught(Pad::Snare, phrase(&[Click, Click])).unwrap();

    let take = matched_take(&phrase(&[Boom, Burst, Click, Burst, Click]), &taught);

    assert_eq!(pads(&take), [Pad::Kick, Pad::Snare, Pad::Snare, Pad::Snare, Pad::Snare]);
    assert_eq!(take.unclear, 0);
}

#[test]
fn a_deleted_sound_no_longer_matches_and_its_hits_go_unclear_to_the_nearest_sound() {
    use Kind::*;
    let (taught, _) = TaughtSounds::default().taught(Pad::Kick, phrase(&[Boom])).unwrap();
    let (taught, hat) = taught.taught(Pad::OpenHat, phrase(&[Ts, Ts])).unwrap();
    let ts = heard(Ts, 1);
    assert_eq!(taught.matched(&ts).pad, Pad::OpenHat);

    let taught = taught.without(hat).unwrap();

    assert_eq!(taught.sounds().len(), 1);
    let matched = taught.matched(&ts);
    assert_eq!((matched.pad, matched.clear), (Pad::Kick, false));
}

#[test]
fn with_every_taught_sound_deleted_the_starting_guesses_map_again() {
    use Kind::*;
    let (taught, only) = TaughtSounds::default().taught(Pad::Clap, phrase(&[Ts])).unwrap();

    let taught = taught.without(only).unwrap();

    assert_eq!(taught.matched(&heard(Ts, 2)).pad, Pad::ClosedHat);
}

#[test]
fn a_hit_far_from_every_taught_sound_lands_on_the_nearest_ones_pad_and_is_counted_unclear() {
    use Kind::*;
    let (taught, _) = TaughtSounds::default().taught(Pad::Kick, phrase(&[Boom, Boom])).unwrap();
    let (taught, _) = taught.taught(Pad::ClosedHat, phrase(&[Ts, Ts])).unwrap();

    let take = matched_take(&phrase(&[Boom, Ts, Slap, Ts]), &taught);

    assert_eq!(pads(&take), [Pad::Kick, Pad::ClosedHat, Pad::Kick, Pad::ClosedHat]);
    let clear: Vec<bool> = take.hits.iter().map(|hit| hit.clear).collect();
    assert_eq!(clear, [true, true, false, true]);
    assert_eq!(take.unclear, 1);
}

#[test]
fn more_examples_of_a_taught_sound_sharpen_it() {
    use Kind::*;
    let odd_burst = HitSound { brightness: 1_500.0, noisiness: 0.1, decay: 0.25, ..heard(Burst, 0) };
    let (taught, snare) = TaughtSounds::default().taught(Pad::Snare, vec![odd_burst]).unwrap();
    let burst = heard(Burst, 1);
    assert_eq!((taught.matched(&burst).pad, taught.matched(&burst).clear), (Pad::Snare, false));

    let taught = taught.sharpened(snare, phrase(&[Burst, Burst, Burst, Burst])).unwrap();

    assert_eq!(taught.sounds()[0].examples.len(), 5);
    assert_eq!((taught.matched(&burst).pad, taught.matched(&burst).clear), (Pad::Snare, true));
}

#[test]
fn a_taught_sound_moved_to_another_pad_matches_to_it() {
    use Kind::*;
    let (taught, ts) = TaughtSounds::default().taught(Pad::ClosedHat, phrase(&[Ts])).unwrap();

    let taught = taught.put_on(ts, Pad::Clap).unwrap();

    assert_eq!(taught.matched(&heard(Ts, 3)).pad, Pad::Clap);
}

#[test]
fn a_heard_sound_taught_as_it_was_guessed_matches_its_own_hits() {
    use Kind::*;
    let hits = phrase(&[Boom, Ts, Burst, Ts, Boom, Ts, Burst, Ts]);
    let taught = sounds_heard(&hits).into_iter().fold(TaughtSounds::default(), |taught, sound| {
        let examples = sound.hits.iter().map(|&n| hits[n]).collect();
        taught.taught(sound.pad, examples).unwrap().0
    });

    let take = matched_take(&hits, &taught);

    assert_eq!(
        pads(&take),
        [Pad::Kick, Pad::ClosedHat, Pad::Snare, Pad::ClosedHat, Pad::Kick, Pad::ClosedHat, Pad::Snare, Pad::ClosedHat]
    );
    assert_eq!(take.unclear, 0);
}

#[test]
fn a_deleted_sounds_id_is_never_given_out_again() {
    use Kind::*;
    let (taught, _) = TaughtSounds::default().taught(Pad::Kick, phrase(&[Boom])).unwrap();
    let (taught, deleted) = taught.taught(Pad::Snare, phrase(&[Burst])).unwrap();
    let taught = taught.without(deleted).unwrap();

    let (taught, next) = taught.taught(Pad::Clap, phrase(&[Click])).unwrap();

    assert_ne!(next, deleted);
    assert!(taught.without(deleted).is_none());
}

#[test]
fn a_sound_unknown_or_with_nothing_heard_is_refused() {
    use Kind::*;
    let (taught, ts) = TaughtSounds::default().taught(Pad::ClosedHat, phrase(&[Ts])).unwrap();
    let gone = taught.without(ts).unwrap();

    assert!(taught.taught(Pad::Kick, Vec::new()).is_none());
    assert!(gone.sharpened(ts, phrase(&[Ts])).is_none());
    assert!(gone.put_on(ts, Pad::Clap).is_none());
    assert!(gone.without(ts).is_none());
    assert!(gone.described_again(ts, phrase(&[Ts])).is_none());
    assert!(taught.described_again(ts, Vec::new()).is_none());
}

#[test]
fn a_sound_described_again_keeps_its_id_and_pad_with_only_its_new_examples() {
    use Kind::*;
    let (taught, ts) = TaughtSounds::default().taught(Pad::ClosedHat, phrase(&[Ts, Ts])).unwrap();
    let (taught, boom) = taught.taught(Pad::Kick, phrase(&[Boom])).unwrap();

    let described = taught.described_again(ts, phrase(&[Tsss])).unwrap();

    let sound = described.sounds().iter().find(|sound| sound.id == ts).unwrap();
    assert_eq!((sound.pad, sound.examples.clone()), (Pad::ClosedHat, phrase(&[Tsss])));
    assert_eq!(described.sounds().iter().find(|sound| sound.id == boom), taught.sounds().iter().find(|sound| sound.id == boom));
    assert_eq!(described.next_id(), taught.next_id());
}

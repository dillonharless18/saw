use saw_core::{DrumBand, Example, HeardAt, HitSound, MatchedTake, PADS, Pad, TaughtSound, TaughtSoundId, TaughtSounds, drum_band, matched_take, sounds_heard, starting_guess};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Boom,
    Burst,
    Ts,
    Tsss,
    Click,
    Slap,
    LipKick,
    Kssshhh,
}

fn heard(kind: Kind, variant: u32) -> HitSound {
    let (brightness, low_share, high_share, noisiness, decay) = match kind {
        Kind::Boom => (60.0, 1.0, 0.0, 0.0, 0.21),
        Kind::Burst => (3_322.0, 0.08, 0.21, 0.28, 0.12),
        Kind::Ts => (9_803.0, 0.0, 0.86, 0.40, 0.08),
        Kind::Tsss => (9_891.0, 0.0, 0.87, 0.40, 0.51),
        Kind::Click => (4_882.0, 0.01, 0.28, 0.46, 0.01),
        Kind::Slap => (427.0, 0.44, 0.0, 0.0, 0.06),
        Kind::LipKick => (337.0, 0.21, 0.0, 0.0, 0.018),
        Kind::Kssshhh => (5_282.0, 0.0, 0.39, 0.44, 0.50),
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
fn with_nothing_taught_a_click_is_the_rim_and_a_long_kssshhh_a_clear_crash() {
    use Kind::*;
    let take = matched_take(&phrase(&[Click, Kssshhh, Click, Kssshhh, Click, Kssshhh, Click, Kssshhh]), &TaughtSounds::default());

    assert_eq!(pads(&take), [Pad::Rim, Pad::Crash, Pad::Rim, Pad::Crash, Pad::Rim, Pad::Crash, Pad::Rim, Pad::Crash]);
    let every_kssshhh_is_clear = take.hits.iter().filter(|hit| hit.pad == Pad::Crash).all(|hit| hit.clear);
    assert!(every_kssshhh_is_clear, "{take:?}");
}

#[test]
fn with_nothing_taught_a_k_twice_as_long_as_a_click_stays_on_the_snare() {
    let short_k = HitSound { brightness: 3_598.0, low_share: 0.0, high_share: 0.21, noisiness: 0.32, decay: 0.02 };

    assert_eq!(starting_guess(&short_k), Pad::Snare);
}

#[test]
fn with_nothing_taught_a_click_and_a_long_kssshhh_among_the_four_group_into_six_sounds_each_guessed_to_its_pad() {
    use Kind::*;
    let sounds = sounds_heard(&phrase(&[Boom, Ts, Click, Ts, Burst, Tsss, Boom, Kssshhh, Click, Ts, Burst, Kssshhh]));

    let grouped: Vec<(Vec<usize>, Pad)> = sounds.iter().map(|sound| (sound.hits.clone(), sound.pad)).collect();
    assert_eq!(
        grouped,
        [
            (vec![0, 6], Pad::Kick),
            (vec![1, 3, 9], Pad::ClosedHat),
            (vec![2, 8], Pad::Rim),
            (vec![4, 10], Pad::Snare),
            (vec![5], Pad::OpenHat),
            (vec![7, 11], Pad::Crash),
        ]
    );
}

#[test]
fn with_nothing_taught_a_hit_near_no_starting_sound_lands_on_the_nearest_ones_pad_and_is_counted_unclear() {
    use Kind::*;
    let take = matched_take(&phrase(&[Boom, Slap, Ts]), &TaughtSounds::default());

    assert_eq!(pads(&take), [Pad::Kick, Pad::Kick, Pad::ClosedHat]);
    assert_eq!(take.hits.iter().map(|hit| hit.clear).collect::<Vec<_>>(), [true, false, true]);
    assert_eq!(take.unclear, 1);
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
        let examples: Vec<HitSound> = sound.hits.iter().map(|&n| hits[n]).collect();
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

    assert!(taught.taught(Pad::Kick, Vec::<HitSound>::new()).is_none());
    assert!(gone.sharpened(ts, phrase(&[Ts])).is_none());
    assert!(gone.put_on(ts, Pad::Clap).is_none());
    assert!(gone.without(ts).is_none());
    assert!(gone.described_again(ts, phrase(&[Ts])).is_none());
    assert!(taught.described_again(ts, Vec::<HitSound>::new()).is_none());
}

#[test]
fn a_sound_described_again_keeps_its_id_and_pad_with_only_its_new_examples() {
    use Kind::*;
    let (taught, ts) = TaughtSounds::default().taught(Pad::ClosedHat, phrase(&[Ts, Ts])).unwrap();
    let (taught, boom) = taught.taught(Pad::Kick, phrase(&[Boom])).unwrap();

    let described = taught.described_again(ts, phrase(&[Tsss])).unwrap();

    let sound = described.sounds().iter().find(|sound| sound.id == ts).unwrap();
    assert_eq!((sound.pad, sound.examples.clone()), (Pad::ClosedHat, phrase(&[Tsss]).into_iter().map(Example::from).collect()));
    assert_eq!(described.sounds().iter().find(|sound| sound.id == boom), taught.sounds().iter().find(|sound| sound.id == boom));
    assert_eq!(described.next_id(), taught.next_id());
}

#[test]
fn a_hit_is_like_the_taught_sound_it_is_near_and_like_none_when_far_from_all() {
    use Kind::*;
    let (taught, boom) = TaughtSounds::default().taught(Pad::Kick, phrase(&[Boom, Boom])).unwrap();
    let (taught, ts) = taught.taught(Pad::ClosedHat, phrase(&[Ts, Ts])).unwrap();

    assert_eq!(taught.like(&heard(Boom, 3)), Some(boom));
    assert_eq!(taught.like(&heard(Ts, 2)), Some(ts));
    assert_eq!(taught.like(&heard(Slap, 0)), None);
}

#[test]
fn like_on_a_pad_looks_only_at_that_pads_sounds() {
    use Kind::*;
    let (taught, _) = TaughtSounds::default().taught(Pad::Kick, phrase(&[Boom])).unwrap();
    let (taught, ts) = taught.taught(Pad::Snare, phrase(&[Ts])).unwrap();

    assert_eq!(taught.like_on(Pad::Snare, &heard(Ts, 1)), Some(ts));
    assert_eq!(taught.like_on(Pad::Snare, &heard(Boom, 1)), None);
    assert_eq!(taught.like_on(Pad::Clap, &heard(Ts, 1)), None);
}

#[test]
fn each_new_sound_takes_the_first_colour_no_other_sound_has() {
    use Kind::*;
    let (taught, _) = TaughtSounds::default().taught(Pad::Kick, phrase(&[Boom])).unwrap();
    let (taught, second) = taught.taught(Pad::Snare, phrase(&[Burst])).unwrap();
    let (taught, _) = taught.taught(Pad::ClosedHat, phrase(&[Ts])).unwrap();
    let taught = taught.without(second).unwrap();

    let (taught, fourth) = taught.taught(Pad::Clap, phrase(&[Click])).unwrap();
    let (taught, fifth) = taught.taught(Pad::OpenHat, phrase(&[Tsss])).unwrap();

    let colour_of = |id| taught.sounds().iter().find(|sound| sound.id == id).unwrap().colour;
    assert_eq!((colour_of(fourth), colour_of(fifth)), (1, 3));
}

#[test]
fn a_hit_split_off_becomes_a_sound_of_its_own_on_the_same_pad_in_a_new_colour() {
    use Kind::*;
    let at = |seconds| Some(HeardAt { phrase: 0, seconds });
    let examples = phrase(&[Burst, Click, Burst]).into_iter().zip([0.0, 0.5, 1.0]).map(|(sound, seconds)| Example { sound, heard: at(seconds) });
    let (taught, snare) = TaughtSounds::default().taught(Pad::Snare, examples).unwrap();

    let (split, alone) = taught.split_off(snare, 1).unwrap();

    let sound = |id| split.sounds().iter().find(|sound| sound.id == id).unwrap().clone();
    assert_eq!(sound(snare).examples.iter().map(|example| example.heard).collect::<Vec<_>>(), [at(0.0), at(1.0)]);
    assert_eq!((sound(alone).pad, sound(alone).colour, sound(alone).examples[0].heard), (Pad::Snare, 1, at(0.5)));
    assert!(taught.split_off(snare, 3).is_none());
    assert!(split.split_off(alone, 0).is_none(), "a sound's only hit is already a sound of its own");
}

#[test]
fn a_renamed_sound_keeps_its_name_and_an_empty_name_gives_it_back_its_own() {
    use Kind::*;
    let (taught, boom) = TaughtSounds::default().taught(Pad::Kick, phrase(&[Boom])).unwrap();

    let named = taught.renamed(boom, Some("  pencil tap ".to_string())).unwrap();
    let unnamed = named.renamed(boom, Some("   ".to_string())).unwrap();

    assert_eq!(named.sounds()[0].name.as_deref(), Some("pencil tap"));
    assert_eq!(unnamed.sounds()[0].name, None);
    assert!(taught.without(boom).unwrap().renamed(boom, None).is_none());
}

#[test]
fn the_next_phrase_follows_the_last_one_heard() {
    use Kind::*;
    let in_phrase = |phrase| Example { sound: heard(Boom, 0), heard: Some(HeardAt { phrase, seconds: 0.0 }) };
    assert_eq!(TaughtSounds::default().next_phrase(), 0);
    let (taught, _) = TaughtSounds::default().taught(Pad::Kick, phrase(&[Boom])).unwrap();
    assert_eq!(taught.next_phrase(), 0);

    let (taught, _) = taught.taught(Pad::Kick, [in_phrase(0), in_phrase(4)]).unwrap();

    assert_eq!(taught.next_phrase(), 5);
}

#[test]
fn each_pad_sits_in_one_drum_band() {
    let bands: Vec<(Pad, DrumBand)> = PADS.into_iter().map(|pad| (pad, pad.band())).collect();
    assert_eq!(
        bands,
        [
            (Pad::Kick, DrumBand::Low),
            (Pad::Rim, DrumBand::Mid),
            (Pad::Snare, DrumBand::Mid),
            (Pad::Clap, DrumBand::Mid),
            (Pad::LowTom, DrumBand::Low),
            (Pad::MidTom, DrumBand::Mid),
            (Pad::HighTom, DrumBand::Mid),
            (Pad::ClosedHat, DrumBand::High),
            (Pad::OpenHat, DrumBand::High),
            (Pad::Crash, DrumBand::High),
            (Pad::Ride, DrumBand::High),
            (Pad::China, DrumBand::High),
            (Pad::Splash, DrumBand::High),
            (Pad::Tambourine, DrumBand::High),
            (Pad::Cowbell, DrumBand::Mid),
            (Pad::HighBongo, DrumBand::Mid),
            (Pad::LowBongo, DrumBand::Mid),
            (Pad::HighConga, DrumBand::Mid),
            (Pad::LowConga, DrumBand::Mid),
            (Pad::HighTimbale, DrumBand::Mid),
            (Pad::LowTimbale, DrumBand::Mid),
            (Pad::Shaker, DrumBand::High),
            (Pad::Clave, DrumBand::Mid),
        ]
    );
}

#[test]
fn a_snare_that_rings_on_and_a_click_sit_in_the_mid_band_as_before_the_rim_and_crash_guesses() {
    let ringing_snare = HitSound { brightness: 3_322.0, low_share: 0.08, high_share: 0.21, noisiness: 0.28, decay: 0.4 };

    assert_eq!(starting_guess(&ringing_snare), Pad::Crash);
    assert_eq!(drum_band(&ringing_snare), DrumBand::Mid);
    for variant in 0..4 {
        assert_eq!(drum_band(&heard(Kind::Click, variant)), DrumBand::Mid, "click {variant}");
    }
}

#[test]
fn a_hit_sorts_into_the_band_of_the_pad_it_is_first_guessed_as() {
    for (kind, band) in [(Kind::Boom, DrumBand::Low), (Kind::LipKick, DrumBand::Low), (Kind::Burst, DrumBand::Mid), (Kind::Ts, DrumBand::High), (Kind::Tsss, DrumBand::High)] {
        for variant in 0..4 {
            let sound = heard(kind, variant);
            assert_eq!(drum_band(&sound), band, "{kind:?} {variant}");
        }
    }
}

fn three_recordings_taught() -> (TaughtSounds, [TaughtSoundId; 3]) {
    use Kind::*;
    let in_recording = |recording: Option<u64>, kind, variant| Example { sound: heard(kind, variant), heard: recording.map(|phrase| HeardAt { phrase, seconds: 0.1 * variant as f32 }) };
    let (taught, kick) = TaughtSounds::default()
        .taught(Pad::Kick, [in_recording(None, Boom, 0), in_recording(Some(0), Boom, 1), in_recording(Some(1), Boom, 2), in_recording(Some(0), Boom, 3)])
        .unwrap();
    let (taught, only_in_0) = taught.taught(Pad::Snare, [in_recording(Some(0), Burst, 0), in_recording(Some(0), Burst, 1)]).unwrap();
    let (taught, hat) = taught.taught(Pad::ClosedHat, [in_recording(Some(1), Ts, 0), in_recording(None, Ts, 1)]).unwrap();
    let taught = taught.renamed(hat, Some("pencil tap".to_string())).unwrap().put_on(hat, Pad::Cowbell).unwrap();
    (taught, [kick, only_in_0, hat])
}

fn as_kept_without(taught: &TaughtSounds, recording: Option<u64>) -> Vec<TaughtSound> {
    taught
        .sounds()
        .iter()
        .map(|sound| TaughtSound { examples: sound.examples.iter().filter(|example| example.heard.map(|at| at.phrase) != recording).copied().collect(), ..sound.clone() })
        .filter(|sound| !sound.examples.is_empty())
        .collect()
}

#[test]
fn removing_a_recording_leaves_every_other_recordings_hits_names_colours_and_drums_as_they_were() {
    let (taught, [kick, only_in_0, hat]) = three_recordings_taught();

    let removed = taught.without_recording(Some(0)).unwrap();

    assert_eq!(removed.taught.sounds(), as_kept_without(&taught, Some(0)));
    assert_eq!(removed.taught.sounds().iter().map(|sound| sound.id).collect::<Vec<_>>(), [kick, hat], "a sound left with no hits goes");
    assert_eq!(removed.hits_gone, [(kick, vec![1, 3])], "only the kick's hits in that recording leave a sound that stays");
    assert!(!removed.taught.sounds().iter().any(|sound| sound.id == only_in_0));
    assert_eq!(removed.taught.next_id(), taught.next_id(), "a removed sound's id is not given again");
}

#[test]
fn the_hits_taught_before_recordings_were_kept_apart_are_removed_as_one_group() {
    let (taught, [kick, _, hat]) = three_recordings_taught();

    let removed = taught.without_recording(None).unwrap();

    assert_eq!(removed.taught.sounds(), as_kept_without(&taught, None));
    assert_eq!(removed.hits_gone, [(kick, vec![0]), (hat, vec![1])]);
}

#[test]
fn a_recording_with_no_hits_taught_removes_nothing() {
    let (taught, _) = three_recordings_taught();

    assert_eq!(taught.without_recording(Some(7)), None);
    assert_eq!(TaughtSounds::default().without_recording(None), None);
}

use std::fs::{self, File};
use std::ops::Range;
use std::path::{Path, PathBuf};

use saw_core::storage::TAUGHT_SOUNDS_FILE;
use saw_core::{Matched, Pad, TaughtSound, TaughtSoundId, TaughtSounds, matched_take, sounds_heard};
use saw_engine::{CLIPS_FOLDER, Hit, HitSound, MonoSound, TAUGHT_SOUNDS_FOLDER, clips_of, hits, mono_float_wav_file, mono_wav, taught_sounds_in};

use crate::made_beatbox::{MIC_RATE, TICK_SAMPLES, closed_hat, empty_tick, lip_kick, psh, snare_with_a_body, tonal_k};
use crate::recorded_takes::real_take;

const THE_BEATBOX: &str = "test-beatbox.wav";
const THE_PENCIL: &str = "test-pencil.wav";
const PATTERN: [Kind; 4] = [Kind::Kick, Kind::Hat, Kind::Snare, Kind::Hat];
const TIMES_PLAYED: usize = 4;
const PATTERN_HITS: usize = PATTERN.len() * TIMES_PLAYED;
const ALL_HITS: usize = PATTERN_HITS + 1;
const COUNT_WITHIN: f32 = 0.1;
const ONSET_TOLERANCE_MS: f32 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Kick,
    Hat,
    Snare,
    LongHiss,
}

struct HeardTake {
    hits: Vec<Hit>,
    rate: u32,
}

impl HeardTake {
    fn of(name: &str) -> Option<Self> {
        let path = real_take(name)?;
        let MonoSound { samples, rate } = mono_wav(File::open(path).unwrap()).unwrap();
        Some(Self { hits: hits(&samples, rate), rate })
    }

    fn onsets_ms(&self) -> Vec<f32> {
        self.hits.iter().map(|hit| hit.start as f32 * 1_000.0 / self.rate as f32).collect()
    }
}

fn kind_played(at: usize) -> Kind {
    if at < PATTERN_HITS { PATTERN[at % PATTERN.len()] } else { Kind::LongHiss }
}

fn steady_beat(onsets: &[f32]) -> Vec<f32> {
    let count = onsets.len() as f32;
    let mean_at = (count - 1.0) / 2.0;
    let mean_onset = onsets.iter().sum::<f32>() / count;
    let spread: f32 = (0..onsets.len()).map(|n| (n as f32 - mean_at).powi(2)).sum();
    let beat = (0..onsets.len()).map(|n| (n as f32 - mean_at) * (onsets[n] - mean_onset)).sum::<f32>() / spread;
    (0..onsets.len()).map(|n| mean_onset + beat * (n as f32 - mean_at)).collect()
}

fn farthest_within_and_nearest_outside(sounds: &[(Kind, HitSound)], kind: Kind) -> (f32, f32) {
    let distances = |same: bool| {
        sounds.iter().filter(move |(k, _)| *k == kind).flat_map(move |(_, a)| {
            sounds.iter().filter(move |(k, b)| (*k == kind) == same && a != b).map(move |(_, b)| a.distance(b))
        })
    };
    (distances(true).fold(0.0, f32::max), distances(false).fold(f32::MAX, f32::min))
}

#[test]
fn the_recorded_beatbox_gives_its_patterns_hits_within_10_percent_on_a_steady_beat() {
    let Some(take) = HeardTake::of(THE_BEATBOX) else { return };

    let found = take.hits.len();
    assert!(found.abs_diff(ALL_HITS) as f32 <= COUNT_WITHIN * ALL_HITS as f32, "{found} hits for {ALL_HITS}");
    let onsets = take.onsets_ms();
    let played = &onsets[..PATTERN_HITS.min(onsets.len())];
    for (onset, on_the_beat) in played.iter().zip(steady_beat(played)) {
        assert!((onset - on_the_beat).abs() <= ONSET_TOLERANCE_MS, "{onset} ms, on the beat at {on_the_beat}");
    }
}

#[test]
fn the_recorded_beatboxs_hits_group_by_kind() {
    let Some(take) = HeardTake::of(THE_BEATBOX) else { return };
    assert_eq!(take.hits.len(), ALL_HITS, "{:?}", take.onsets_ms());

    let sounds: Vec<(Kind, HitSound)> =
        take.hits.iter().enumerate().map(|(n, hit)| (kind_played(n), hit.sound)).collect();

    for kind in [Kind::Kick, Kind::Hat, Kind::Snare] {
        let (within, outside) = farthest_within_and_nearest_outside(&sounds, kind);
        assert!(within < outside, "{kind:?}: within {within}, nearest other {outside}");
    }
    let (long_hiss, hats): (Vec<_>, Vec<_>) = sounds
        .iter()
        .filter(|(kind, _)| matches!(kind, Kind::LongHiss | Kind::Hat))
        .partition(|(kind, _)| *kind == Kind::LongHiss);
    let longest_hat = hats.iter().map(|(_, sound)| sound.decay).fold(0.0, f32::max);
    assert!(
        long_hiss[0].1.decay > longest_hat,
        "the long hiss rings {} s, a hat {longest_hat} s",
        long_hiss[0].1.decay
    );
}

fn pad_of(kind: Kind) -> Pad {
    match kind {
        Kind::Kick => Pad::Kick,
        Kind::Snare => Pad::Snare,
        Kind::Hat => Pad::ClosedHat,
        Kind::LongHiss => Pad::OpenHat,
    }
}

#[test]
fn the_recorded_beatbox_grouped_gives_the_patterns_sounds_on_the_right_pads() {
    let Some(take) = HeardTake::of(THE_BEATBOX) else { return };
    assert_eq!(take.hits.len(), ALL_HITS, "{:?}", take.onsets_ms());

    let found: Vec<HitSound> = take.hits.iter().map(|hit| hit.sound).collect();
    let sounds = sounds_heard(&found);

    for kind in [Kind::Kick, Kind::Snare, Kind::Hat, Kind::LongHiss] {
        let played: Vec<usize> = (0..ALL_HITS).filter(|&n| kind_played(n) == kind).collect();
        let heard = sounds.iter().find(|sound| sound.hits.contains(&played[0]));
        assert_eq!(
            heard.map(|sound| (&sound.hits, sound.pad)),
            Some((&played, pad_of(kind))),
            "{kind:?} in {sounds:?}"
        );
    }
}

const KEPT_THE_OLD_WAY: &str = include_str!("../fixtures/taught-sounds-kept-the-old-way.json");
const THE_REAL_SAW_FOLDER: &str = "users-taught-sounds-2026-12-15";
const THE_EMPTY_ONE: TaughtSoundId = TaughtSoundId(19);
const EMPTY_ONE_AS_KEPT: HitSound = HitSound {
    brightness: 218.85683,
    low_share: 0.7982241,
    high_share: 0.00010220258,
    noisiness: 0.0005564465,
    decay: 0.004,
};
const SECONDS_BETWEEN: f32 = 0.1;
const ROOM_DBFS: f32 = -55.0;
const ROUNDS: usize = 3;

const REAL_CLIPS_GUESSED: [(u64, Pad, bool); 5] =
    [(9, Pad::Kick, true), (13, Pad::ClosedHat, true), (15, Pad::Snare, true), (18, Pad::Snare, false), (20, Pad::Snare, false)];
const MADE_CLIPS_GUESSED: [(u64, Pad, bool); 5] =
    [(9, Pad::Kick, true), (13, Pad::ClosedHat, true), (15, Pad::Snare, true), (18, Pad::Snare, false), (20, Pad::Snare, false)];

fn made_clip_of(id: TaughtSoundId) -> Vec<f32> {
    match id.0 {
        9 => lip_kick(),
        13 => closed_hat(),
        15 => psh(),
        18 => tonal_k(),
        19 => empty_tick(),
        20 => snare_with_a_body(),
        other => panic!("the kept file holds no sound {other}"),
    }
}

fn a_saw_folder_of_made_clips(test: &str) -> PathBuf {
    let saw_folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("made-kept-clips-{test}"));
    let _ = fs::remove_dir_all(&saw_folder);
    let store = saw_folder.join(TAUGHT_SOUNDS_FOLDER);
    fs::create_dir_all(&store).unwrap();
    fs::write(store.join(TAUGHT_SOUNDS_FILE), KEPT_THE_OLD_WAY).unwrap();
    for id in [9, 13, 15, 18, 19, 20].map(TaughtSoundId) {
        let clips = store.join(CLIPS_FOLDER).join(id.0.to_string());
        fs::create_dir_all(&clips).unwrap();
        let clip = MonoSound { samples: made_clip_of(id), rate: MIC_RATE };
        fs::write(clips.join("0.wav"), mono_float_wav_file(&clip)).unwrap();
    }
    saw_folder
}

fn kept_clips_in(saw_folder: &Path) -> Vec<(TaughtSound, MonoSound)> {
    let kept = taught_sounds_in(saw_folder);
    assert_eq!(kept.refused, None);
    kept.taught
        .sounds()
        .iter()
        .map(|sound| {
            let clips = clips_of(saw_folder, sound.id);
            assert_eq!(clips.len(), 1, "sound {}", sound.id.0);
            assert_eq!(clips[0].rate, MIC_RATE);
            (sound.clone(), clips[0].clone())
        })
        .collect()
}

fn made_kept_clips(test: &str) -> Vec<(TaughtSound, MonoSound)> {
    kept_clips_in(&a_saw_folder_of_made_clips(test))
}

fn real_kept_clips() -> Option<Vec<(TaughtSound, MonoSound)>> {
    real_take(THE_REAL_SAW_FOLDER).map(|folder| kept_clips_in(Path::new(&folder)))
}

struct Phrase {
    samples: Vec<f32>,
    played: Vec<(Range<usize>, TaughtSound)>,
}

impl Phrase {
    fn of_clips_in_a_room(kept: &[(TaughtSound, MonoSound)], rounds: usize) -> Self {
        let between = vec![0.0; (SECONDS_BETWEEN * MIC_RATE as f32) as usize];
        let mut samples = between.clone();
        let mut played = Vec::new();
        for (sound, clip) in (0..rounds).flat_map(|_| kept.iter()) {
            played.push((samples.len()..samples.len() + clip.samples.len(), sound.clone()));
            samples.extend(&clip.samples);
            samples.extend(&between);
        }
        Self { samples: in_a_room(samples), played }
    }

    fn sound_played_at(&self, hit: &Hit) -> Option<&TaughtSound> {
        self.played.iter().find(|(clip, _)| clip.contains(&hit.start)).map(|(_, sound)| sound)
    }
}

fn in_a_room(samples: Vec<f32>) -> Vec<f32> {
    let level = 10f32.powf(ROOM_DBFS / 20.0) * 3f32.sqrt();
    let mut state = 0x2545_f491_u32;
    samples
        .into_iter()
        .map(|s| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            s + level * ((state >> 8) as f32 / (1 << 23) as f32 - 1.0)
        })
        .collect()
}

fn alone_in_silence(clip: &[f32]) -> Vec<f32> {
    let silence = vec![0.0; MIC_RATE as usize / 5];
    [&silence, clip, &silence].concat()
}

fn the_empty_clip_is_a_4_ms_tick_and_no_hit(kept: &[(TaughtSound, MonoSound)]) {
    let (_, empty) = kept.iter().find(|(sound, _)| sound.id == THE_EMPTY_ONE).unwrap();
    assert_eq!(empty.samples.len(), TICK_SAMPLES);

    let found = hits(&alone_in_silence(&empty.samples), MIC_RATE);

    assert_eq!(found, Vec::new());
}

fn sounds_kept_the_old_way_are_described_again_from_their_clips_and_the_empty_one_as_kept(kept: &[(TaughtSound, MonoSound)]) {
    for (sound, clip) in kept {
        let heard: Vec<HitSound> = hits(&alone_in_silence(&clip.samples), MIC_RATE).iter().map(|hit| hit.sound).collect();
        let kept_as_it_was = vec![EMPTY_ONE_AS_KEPT];

        let expected = if sound.id == THE_EMPTY_ONE { &kept_as_it_was } else { &heard };
        assert_eq!(&sound.examples.iter().map(|example| example.sound).collect::<Vec<_>>(), expected, "sound {}", sound.id.0);
    }
}

fn each_clip_alone_in_silence_is_one_hit_and_the_empty_one_none(kept: &[(TaughtSound, MonoSound)]) {
    for (sound, clip) in kept {
        let found = hits(&alone_in_silence(&clip.samples), MIC_RATE);

        assert_eq!(found.len(), usize::from(sound.id != THE_EMPTY_ONE), "sound {}: {found:?}", sound.id.0);
    }
}

fn each_clip_in_a_phrase_is_one_hit_and_the_empty_one_none(kept: &[(TaughtSound, MonoSound)]) {
    let phrase = Phrase::of_clips_in_a_room(kept, 1);

    let found = hits(&phrase.samples, MIC_RATE);

    for (clip, sound) in &phrase.played {
        let heard = found.iter().filter(|hit| clip.contains(&hit.start)).count();
        assert_eq!(heard, usize::from(sound.id != THE_EMPTY_ONE), "sound {} in {found:?}", sound.id.0);
    }
    assert_eq!(found.len(), phrase.played.len() - 1, "{found:?}");
}

fn the_clips_played_three_times_group_with_no_sound_holding_two_kinds(kept: &[(TaughtSound, MonoSound)]) {
    let phrase = Phrase::of_clips_in_a_room(kept, 3);
    let found = hits(&phrase.samples, MIC_RATE);
    let sounds: Vec<HitSound> = found.iter().map(|hit| hit.sound).collect();

    for heard in sounds_heard(&sounds) {
        let mut pads: Vec<Pad> =
            heard.hits.iter().filter_map(|&n| phrase.sound_played_at(&found[n])).map(|sound| sound.pad).collect();
        pads.sort_by_key(|pad| pad.pitch());
        pads.dedup();
        assert_eq!(pads.len(), 1, "one heard sound holds {pads:?}");
    }
}

fn before_any_teaching_the_kept_kick_grouped_in_a_phrase_is_the_only_sound_on_kick(kept: &[(TaughtSound, MonoSound)]) {
    let phrase = Phrase::of_clips_in_a_room(kept, ROUNDS);
    let found = hits(&phrase.samples, MIC_RATE);
    let sounds: Vec<HitSound> = found.iter().map(|hit| hit.sound).collect();

    for heard in sounds_heard(&sounds) {
        let kicks_played = heard
            .hits
            .iter()
            .filter_map(|&n| phrase.sound_played_at(&found[n]))
            .filter(|sound| sound.pad == Pad::Kick)
            .count();
        assert_eq!(heard.pad == Pad::Kick, kicks_played > 0, "{heard:?}");
    }
}

fn before_any_teaching_each_hit_of_the_kept_kick_lands_clearly_on_kick(kept: &[(TaughtSound, MonoSound)]) {
    let phrase = Phrase::of_clips_in_a_room(kept, ROUNDS);
    let found = hits(&phrase.samples, MIC_RATE);
    let sounds: Vec<HitSound> = found.iter().map(|hit| hit.sound).collect();

    let take = matched_take(&sounds, &TaughtSounds::default());

    let kicks: Vec<Matched> = (0..found.len())
        .filter(|&n| phrase.sound_played_at(&found[n]).is_some_and(|sound| sound.pad == Pad::Kick))
        .map(|n| take.hits[n])
        .collect();
    assert_eq!(kicks, vec![Matched { pad: Pad::Kick, clear: true }; ROUNDS]);
}

fn guessed_before_teaching(sound: &HitSound) -> (Pad, bool) {
    let Matched { pad, clear } = TaughtSounds::default().matched(sound);
    (pad, clear)
}

fn before_any_teaching_each_clip_alone_is_guessed(kept: &[(TaughtSound, MonoSound)], expected: &[(u64, Pad, bool)]) {
    let guessed: Vec<(u64, Pad, bool)> = kept
        .iter()
        .filter(|(sound, _)| sound.id != THE_EMPTY_ONE)
        .map(|(sound, clip)| {
            let found = hits(&alone_in_silence(&clip.samples), MIC_RATE);
            let (pad, clear) = guessed_before_teaching(&found[0].sound);
            (sound.id.0, pad, clear)
        })
        .collect();

    assert_eq!(guessed, expected);
}

fn before_any_teaching_each_clip_in_a_phrase_is_guessed(kept: &[(TaughtSound, MonoSound)], expected: &[(u64, Pad, bool)]) {
    let phrase = Phrase::of_clips_in_a_room(kept, ROUNDS);
    let found = hits(&phrase.samples, MIC_RATE);

    let guessed: Vec<(u64, Pad, bool)> = found
        .iter()
        .filter_map(|hit| {
            let (pad, clear) = guessed_before_teaching(&hit.sound);
            Some((phrase.sound_played_at(hit)?.id.0, pad, clear))
        })
        .collect();

    assert_eq!(guessed, expected.repeat(ROUNDS));
}

#[test]
fn the_empty_made_clip_is_a_4_ms_tick_and_no_hit() {
    the_empty_clip_is_a_4_ms_tick_and_no_hit(&made_kept_clips("tick"));
}

#[test]
fn made_sounds_kept_the_old_way_are_described_again_from_their_clips_and_the_empty_one_as_kept() {
    sounds_kept_the_old_way_are_described_again_from_their_clips_and_the_empty_one_as_kept(&made_kept_clips("described"));
}

#[test]
fn each_made_kept_clip_alone_in_silence_is_one_hit_and_the_empty_one_none() {
    each_clip_alone_in_silence_is_one_hit_and_the_empty_one_none(&made_kept_clips("alone"));
}

#[test]
fn each_made_kept_clip_in_a_phrase_is_one_hit_and_the_empty_one_none() {
    each_clip_in_a_phrase_is_one_hit_and_the_empty_one_none(&made_kept_clips("phrase"));
}

#[test]
fn the_made_kept_clips_played_three_times_group_with_no_sound_holding_two_kinds() {
    the_clips_played_three_times_group_with_no_sound_holding_two_kinds(&made_kept_clips("grouped"));
}

#[test]
fn before_any_teaching_the_made_kick_grouped_in_a_phrase_is_the_only_sound_on_kick() {
    before_any_teaching_the_kept_kick_grouped_in_a_phrase_is_the_only_sound_on_kick(&made_kept_clips("kick-grouped"));
}

#[test]
fn before_any_teaching_each_hit_of_the_made_kick_lands_clearly_on_kick() {
    before_any_teaching_each_hit_of_the_kept_kick_lands_clearly_on_kick(&made_kept_clips("kick-clear"));
}

#[test]
fn before_any_teaching_each_made_clip_alone_is_guessed_where_it_was_before_the_rim_and_crash_guesses() {
    before_any_teaching_each_clip_alone_is_guessed(&made_kept_clips("guessed-alone"), &MADE_CLIPS_GUESSED);
}

#[test]
fn before_any_teaching_each_made_clip_in_a_phrase_is_guessed_where_it_was_before_the_rim_and_crash_guesses() {
    before_any_teaching_each_clip_in_a_phrase_is_guessed(&made_kept_clips("guessed-phrase"), &MADE_CLIPS_GUESSED);
}

#[test]
fn the_real_kept_clips_pass_every_check_when_they_are_on_this_mac() {
    let Some(kept) = real_kept_clips() else { return };

    the_empty_clip_is_a_4_ms_tick_and_no_hit(&kept);
    sounds_kept_the_old_way_are_described_again_from_their_clips_and_the_empty_one_as_kept(&kept);
    each_clip_alone_in_silence_is_one_hit_and_the_empty_one_none(&kept);
    each_clip_in_a_phrase_is_one_hit_and_the_empty_one_none(&kept);
    the_clips_played_three_times_group_with_no_sound_holding_two_kinds(&kept);
    before_any_teaching_the_kept_kick_grouped_in_a_phrase_is_the_only_sound_on_kick(&kept);
    before_any_teaching_each_hit_of_the_kept_kick_lands_clearly_on_kick(&kept);
    before_any_teaching_each_clip_alone_is_guessed(&kept, &REAL_CLIPS_GUESSED);
    before_any_teaching_each_clip_in_a_phrase_is_guessed(&kept, &REAL_CLIPS_GUESSED);
}

#[test]
#[ignore = "prints how the step hears the recorded beatbox and pencil, for the plan"]
fn print_the_recorded_takes_hits() {
    for name in [THE_BEATBOX, THE_PENCIL] {
        let Some(take) = HeardTake::of(name) else { continue };
        println!("{name}: {} hits", take.hits.len());
        for (onset, hit) in take.onsets_ms().iter().zip(&take.hits) {
            println!("{onset:.0} ms {hit:?}");
        }
    }
}

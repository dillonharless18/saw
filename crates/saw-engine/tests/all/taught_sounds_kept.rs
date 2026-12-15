use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use saw_disk as disk;
use saw_core::storage::TAUGHT_SOUNDS_FILE;
use saw_core::{HitSound, Pad, Project, TaughtSoundId, TaughtSounds};
use saw_engine::{CLIPS_FOLDER, MonoSound, TAUGHT_SOUNDS_FOLDER, clip_of, clips_of, keep_split, keep_taught_sounds, taught_sounds_in};

fn scratch(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("taught-sounds-{test}"));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn hit(brightness: f32, decay: f32) -> HitSound {
    HitSound { brightness, low_share: 0.5, high_share: 0.125, noisiness: 0.2, decay }
}

fn clip(seed: f32, rate: u32) -> MonoSound {
    MonoSound { samples: (0..2_400).map(|n| (n as f32 * seed).sin() * 0.7).collect(), rate }
}

fn the_file_in(saw_folder: &Path) -> PathBuf {
    saw_folder.join(TAUGHT_SOUNDS_FOLDER).join(TAUGHT_SOUNDS_FILE)
}

fn every_file_in(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .flat_map(|path| if path.is_dir() { every_file_in(&path) } else { BTreeMap::from([(path.clone(), fs::read(&path).unwrap())]) })
        .collect()
}

fn kick_and_snare_taught(saw_folder: &Path) -> (TaughtSounds, TaughtSoundId, TaughtSoundId) {
    let (taught, kick) = TaughtSounds::default().taught(Pad::Kick, vec![hit(62.0, 0.2), hit(58.5, 0.22)]).unwrap();
    let (taught, snare) = taught.taught(Pad::Snare, vec![hit(3_300.0, 0.12)]).unwrap();
    let clips = [(kick, clip(0.01, 48_000)), (kick, clip(0.02, 48_000)), (snare, clip(0.3, 44_100))];
    keep_taught_sounds(saw_folder, &taught, &clips).unwrap();
    (taught, kick, snare)
}

#[test]
fn taught_sounds_kept_load_back_the_same_clips_included() {
    let saw_folder = scratch("round-trip");
    let (taught, kick, snare) = kick_and_snare_taught(&saw_folder);

    let kept = taught_sounds_in(&saw_folder);

    assert_eq!(kept.taught, taught);
    assert_eq!(kept.refused, None);
    assert_eq!(clips_of(&saw_folder, kick), vec![clip(0.01, 48_000), clip(0.02, 48_000)]);
    assert_eq!(clips_of(&saw_folder, snare), vec![clip(0.3, 44_100)]);
}

#[test]
fn sharpening_a_sound_adds_its_clips_after_those_kept() {
    let saw_folder = scratch("sharpened");
    let (taught, kick, _) = kick_and_snare_taught(&saw_folder);
    let sharper = taught.sharpened(kick, vec![hit(60.0, 0.21)]).unwrap();

    keep_taught_sounds(&saw_folder, &sharper, &[(kick, clip(0.05, 48_000))]).unwrap();

    assert_eq!(taught_sounds_in(&saw_folder).taught, sharper);
    assert_eq!(clips_of(&saw_folder, kick), vec![clip(0.01, 48_000), clip(0.02, 48_000), clip(0.05, 48_000)]);
}

#[test]
fn a_deleted_sound_takes_its_clips_with_it() {
    let saw_folder = scratch("deleted");
    let (taught, kick, snare) = kick_and_snare_taught(&saw_folder);

    keep_taught_sounds(&saw_folder, &taught.without(kick).unwrap(), &[]).unwrap();

    assert_eq!(clips_of(&saw_folder, kick), Vec::<MonoSound>::new());
    assert!(!saw_folder.join(TAUGHT_SOUNDS_FOLDER).join(CLIPS_FOLDER).join(kick.0.to_string()).exists());
    assert_eq!(clips_of(&saw_folder, snare).len(), 1);
}

#[test]
fn a_clip_for_a_sound_not_taught_is_refused_and_nothing_is_kept() {
    let saw_folder = scratch("clip-for-nothing");
    let (taught, _, _) = kick_and_snare_taught(&saw_folder);
    let before = every_file_in(&saw_folder);
    let (more, _) = taught.taught(Pad::OpenHat, vec![hit(9_800.0, 0.5)]).unwrap();

    let refused = keep_taught_sounds(&saw_folder, &more, &[(TaughtSoundId(99), clip(0.1, 48_000))]).unwrap_err();

    assert!(refused.contains("not taught"), "{refused}");
    assert_eq!(every_file_in(&saw_folder), before);
}

#[test]
fn a_missing_file_loads_as_nothing_taught_without_a_word() {
    let saw_folder = scratch("missing");

    let kept = taught_sounds_in(&saw_folder);

    assert_eq!(kept.taught, TaughtSounds::default());
    assert_eq!(kept.refused, None);
}

#[test]
fn an_unreadable_or_newer_file_is_refused_in_words_and_left_untouched() {
    let saw_folder = scratch("unreadable");
    let (taught, _, _) = kick_and_snare_taught(&saw_folder);
    let file = the_file_in(&saw_folder);
    let whole = fs::read_to_string(&file).unwrap();
    let newer = whole.replace("\"version\": 3", "\"version\": 7");
    let cut_short = whole[..whole.len() / 3].to_string();

    for (unreadable, said) in [(newer, "newer version of SAW"), (cut_short, "damaged"), ("\u{0}\u{1}".to_string(), "")] {
        fs::write(&file, &unreadable).unwrap();
        let before = every_file_in(&saw_folder);

        let kept = taught_sounds_in(&saw_folder);
        let words = kept.refused.expect("refused in words");
        let not_kept = keep_taught_sounds(&saw_folder, &taught.without(taught.sounds()[0].id).unwrap(), &[]).unwrap_err();

        assert_eq!(kept.taught, TaughtSounds::default());
        assert!(words.starts_with("SAW could not read the sounds you taught it") && words.contains(said), "{words}");
        assert!(not_kept.contains("as not to write over a file it could not read"), "{not_kept}");
        assert_eq!(every_file_in(&saw_folder), before, "the file and its clips are left as they were");
    }
}

#[test]
fn the_store_sits_in_saws_own_folder_and_no_project_file_changes_when_it_does() {
    let root = scratch("beside-a-project");
    let saw_folder = root.join("SAW's own folder");
    let project_folder = root.join("Song.saw");
    let mut project = Project::new(96.0, saw_core::TimeSignature::new(4, 4));
    project.add_track_playing("Drums", saw_core::Sound::DrumKit);
    disk::save(&project_folder, &project).unwrap();
    let project_before = every_file_in(&project_folder);

    let (taught, kick, _) = kick_and_snare_taught(&saw_folder);
    keep_taught_sounds(&saw_folder, &taught.put_on(kick, Pad::LowTom).unwrap(), &[(kick, clip(0.04, 48_000))]).unwrap();

    assert_eq!(every_file_in(&project_folder), project_before);
    let store = saw_folder.join(TAUGHT_SOUNDS_FOLDER);
    assert!(every_file_in(&saw_folder).keys().all(|path| path.starts_with(&store)));
    assert!(store.join(TAUGHT_SOUNDS_FILE).is_file());
    assert_eq!(fs::read_dir(store.join(CLIPS_FOLDER)).unwrap().count(), 2);
}

#[test]
fn a_clip_folder_left_without_its_file_is_not_taken_up_by_a_new_sound() {
    let saw_folder = scratch("left-behind");
    let (_, kick, _) = kick_and_snare_taught(&saw_folder);
    fs::remove_file(the_file_in(&saw_folder)).unwrap();
    let (taught, first) = TaughtSounds::default().taught(Pad::Clap, vec![hit(1_500.0, 0.05)]).unwrap();
    assert_eq!(first, kick, "with the file gone, ids start again");

    keep_taught_sounds(&saw_folder, &taught, &[(first, clip(0.6, 48_000))]).unwrap();

    assert_eq!(clips_of(&saw_folder, first), vec![clip(0.6, 48_000)]);
}

#[test]
fn a_clip_at_a_rate_saw_would_not_read_back_is_refused_and_nothing_is_kept() {
    let saw_folder = scratch("odd-rate");
    let (taught, kick, _) = kick_and_snare_taught(&saw_folder);
    let before = every_file_in(&saw_folder);

    let refused = keep_taught_sounds(&saw_folder, &taught, &[(kick, clip(0.1, 4_000))]).unwrap_err();

    assert!(refused.contains("4000 a second"), "{refused}");
    assert_eq!(every_file_in(&saw_folder), before);
}

#[test]
fn a_hit_split_off_takes_its_clip_to_its_new_sound() {
    let saw_folder = scratch("split");
    let (taught, kick, _) = kick_and_snare_taught(&saw_folder);
    let (split, alone) = taught.split_off(kick, 0).unwrap();

    keep_split(&saw_folder, &split, kick, 0, alone).unwrap();

    assert_eq!(taught_sounds_in(&saw_folder).taught, split);
    assert_eq!(clips_of(&saw_folder, kick), vec![clip(0.02, 48_000)]);
    assert_eq!(clips_of(&saw_folder, alone), vec![clip(0.01, 48_000)]);
}

#[test]
fn one_hits_clip_is_the_one_kept_in_its_place() {
    let saw_folder = scratch("one-clip");
    let (_, kick, snare) = kick_and_snare_taught(&saw_folder);

    assert_eq!(clip_of(&saw_folder, kick, 1), Some(clip(0.02, 48_000)));
    assert_eq!(clip_of(&saw_folder, snare, 0), Some(clip(0.3, 44_100)));
    assert_eq!(clip_of(&saw_folder, snare, 1), None);
}

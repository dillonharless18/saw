use std::path::PathBuf;

use saw_core::disk::{taught_sounds_file_in, write_taught_sounds_file};
use saw_core::storage::{StorageError, TAUGHT_SOUNDS_FILE, TaughtSoundsRead, taught_sounds_from_text, taught_sounds_read_from_text, taught_sounds_text, taught_sounds_text_to_keep};
use saw_core::{Example, HeardAt, HitSound, Pad, TaughtSound, TaughtSoundId, TaughtSounds};

fn hit(brightness: f32, decay: f32) -> HitSound {
    HitSound { brightness, low_share: 0.125, high_share: 0.3, noisiness: 0.41, decay }
}

fn a_few_taught() -> TaughtSounds {
    let (taught, kick) = TaughtSounds::default().taught(Pad::Kick, vec![hit(61.5, 0.21), hit(70.25, 0.19)]).unwrap();
    let (taught, snare) = taught.taught(Pad::Snare, vec![hit(3_322.7, 0.12)]).unwrap();
    let (taught, _psh) = taught.taught(Pad::Snare, vec![hit(4_100.1, 0.1)]).unwrap();
    let taught = taught.without(kick).unwrap();
    taught.put_on(snare, Pad::ClosedHat).unwrap()
}

#[test]
fn taught_sounds_written_as_text_read_back_the_same() {
    let taught = a_few_taught();

    let read = taught_sounds_from_text(&taught_sounds_text(&taught)).unwrap();

    assert_eq!(read, taught);
    assert_eq!(read.next_id(), 3, "a deleted sound's id is still never given out again");
}

#[test]
fn a_version_1_file_was_described_the_old_way_and_one_written_now_was_not() {
    let now = taught_sounds_text(&a_few_taught());
    let first = now.replace("\"version\": 3", "\"version\": 1");

    assert_eq!(taught_sounds_read_from_text(&now), Ok(TaughtSoundsRead { taught: a_few_taught(), described_the_old_way: false }));
    assert_eq!(taught_sounds_read_from_text(&first), Ok(TaughtSoundsRead { taught: a_few_taught(), described_the_old_way: true }));
}

#[test]
fn a_sounds_colour_name_and_where_each_hit_was_heard_read_back() {
    let heard = |phrase, seconds| Example { sound: hit(60.0, 0.2), heard: Some(HeardAt { phrase, seconds }) };
    let (taught, kick) = TaughtSounds::default().taught(Pad::Kick, [heard(0, 0.25), heard(2, 1.5)]).unwrap();
    let taught = taught.renamed(kick, Some("pencil tap".to_string())).unwrap();

    let read = taught_sounds_from_text(&taught_sounds_text(&taught)).unwrap();

    assert_eq!(read, taught);
    assert_eq!(read.sounds()[0].name.as_deref(), Some("pencil tap"));
    assert_eq!(read.sounds()[0].examples[1].heard, Some(HeardAt { phrase: 2, seconds: 1.5 }));
}

#[test]
fn a_version_2_file_reads_with_colours_given_in_order_and_its_hits_heard_nowhere() {
    let version_2 = r#"{"format": "saw-taught-sounds", "version": 2, "next_id": 3, "sounds": [
        {"id": 0, "pad": "kick", "examples": [{"brightness": 60.0, "low_share": 1.0, "high_share": 0.0, "noisiness": 0.0, "decay": 0.2}]},
        {"id": 2, "pad": "snare", "examples": [{"brightness": 3300.0, "low_share": 0.1, "high_share": 0.2, "noisiness": 0.3, "decay": 0.1}]}
    ]}"#;

    let read = taught_sounds_read_from_text(version_2).unwrap();

    let sounds = read.taught.sounds();
    assert_eq!(sounds.iter().map(|sound| (sound.colour, sound.name.clone())).collect::<Vec<_>>(), [(0, None), (1, None)]);
    assert!(sounds.iter().flat_map(|sound| &sound.examples).all(|example| example.heard.is_none()));
    assert!(!read.described_the_old_way);
}

#[test]
fn nothing_taught_reads_back_as_nothing_taught() {
    assert_eq!(taught_sounds_from_text(&taught_sounds_text(&TaughtSounds::default())).unwrap(), TaughtSounds::default());
}

#[test]
fn the_text_names_each_pad_in_words() {
    assert!(taught_sounds_text(&a_few_taught()).contains("\"closed hat\""));
}

#[test]
fn a_file_from_a_newer_saw_is_refused_in_words() {
    let newer = taught_sounds_text(&a_few_taught()).replace("\"version\": 3", "\"version\": 4");

    let refused = taught_sounds_from_text(&newer).unwrap_err();

    assert_eq!(refused, StorageError::NewerVersion { found: 4, supported: 3 });
    assert!(refused.to_string().contains("newer version of SAW"));
}

#[test]
fn damaged_text_is_refused_in_words() {
    let text = taught_sounds_text(&a_few_taught());
    for damaged in [String::new(), text[..text.len() / 2].to_string(), text.replace("closed hat", "cowbell"), "{\"format\": \"saw-project\", \"version\": 1}".to_string()] {
        let refused = taught_sounds_from_text(&damaged).unwrap_err();
        assert!(matches!(refused, StorageError::Damaged(_)), "{damaged:?} gave {refused:?}");
    }
}

#[test]
fn a_file_whose_ids_repeat_or_run_past_the_next_id_is_refused() {
    let text = taught_sounds_text(&a_few_taught());
    let ids_repeat = text.replace("\"id\": 2", "\"id\": 1");
    let id_past_next = text.replace("\"next_id\": 3", "\"next_id\": 2");

    for damaged in [ids_repeat, id_past_next] {
        assert!(matches!(taught_sounds_from_text(&damaged), Err(StorageError::Damaged(_))), "{damaged}");
    }
}

#[test]
fn rebuilding_refuses_a_sound_with_no_examples_an_id_twice_or_an_id_not_yet_given() {
    let sound = |id, examples: Vec<HitSound>| TaughtSound { id: TaughtSoundId(id), pad: Pad::Kick, colour: 0, name: None, examples: examples.into_iter().map(Example::from).collect() };

    assert!(TaughtSounds::rebuilt(vec![sound(0, vec![hit(60.0, 0.2)]), sound(4, vec![hit(60.0, 0.2)])], 5).is_some());
    assert_eq!(TaughtSounds::rebuilt(vec![sound(0, vec![])], 1), None);
    assert_eq!(TaughtSounds::rebuilt(vec![sound(1, vec![hit(60.0, 0.2)]), sound(1, vec![hit(61.0, 0.2)])], 2), None);
    assert_eq!(TaughtSounds::rebuilt(vec![sound(2, vec![hit(60.0, 0.2)])], 2), None);
}

#[test]
fn a_sound_with_a_number_that_is_not_a_number_is_not_written_and_a_file_holding_one_is_refused() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("taught-sounds-file-not-a-number");
    let _ = std::fs::remove_dir_all(&folder);
    let (taught, _) = TaughtSounds::default().taught(Pad::Kick, vec![hit(f32::NAN, 0.2)]).unwrap();

    let refused = write_taught_sounds_file(&folder, &taught).unwrap_err();

    assert!(matches!(refused, StorageError::NotWritten(_)), "{refused:?}");
    assert_eq!(taught_sounds_text_to_keep(&taught), Err(refused));
    assert!(!folder.join(TAUGHT_SOUNDS_FILE).exists());
    assert_eq!(taught_sounds_file_in(&folder), Ok(TaughtSounds::default()));
    let sound = TaughtSound { id: TaughtSoundId(0), pad: Pad::Kick, colour: 0, name: None, examples: vec![hit(f32::INFINITY, 0.2).into()] };
    assert_eq!(TaughtSounds::rebuilt(vec![sound], 1), None);
}

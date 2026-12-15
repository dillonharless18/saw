use std::path::PathBuf;

use saw_core::storage::{StorageError, TAUGHT_SOUNDS_FILE, taught_sounds_text_to_keep};
use saw_core::{HitSound, Pad, TaughtSounds};
use saw_disk::{taught_sounds_file_in, write_taught_sounds_file};

fn hit(brightness: f32, decay: f32) -> HitSound {
    HitSound { brightness, low_share: 0.125, high_share: 0.3, noisiness: 0.41, decay }
}

#[test]
fn a_sound_with_a_number_that_is_not_a_number_is_not_written_and_leaves_no_file() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("taught-sounds-file-not-a-number");
    let _ = std::fs::remove_dir_all(&folder);
    let (taught, _) = TaughtSounds::default().taught(Pad::Kick, vec![hit(f32::NAN, 0.2)]).unwrap();

    let refused = write_taught_sounds_file(&folder, &taught).unwrap_err();

    assert!(matches!(refused, StorageError::NotWritten(_)), "{refused:?}");
    assert_eq!(taught_sounds_text_to_keep(&taught), Err(refused));
    assert!(!folder.join(TAUGHT_SOUNDS_FILE).exists());
    assert_eq!(taught_sounds_file_in(&folder), Ok(TaughtSounds::default()));
}

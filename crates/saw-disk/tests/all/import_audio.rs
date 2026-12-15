use saw_disk as disk;

fn scratch(test: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-import-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_file_copied_into_a_project_is_there_whole_with_no_unfinished_copy_beside_it() {
    let outside = scratch("outside");
    let project = scratch("project.saw");
    let chosen = outside.join("Vox.wav");
    std::fs::write(&chosen, b"the samples").unwrap();

    disk::copy_audio_in(&project, &chosen, "audio/Vox.wav").unwrap();

    let found = disk::audio_file_to_read(&project, "audio/Vox.wav").unwrap();
    assert_eq!(std::fs::read(found.path).unwrap(), b"the samples");
    let beside: Vec<_> = std::fs::read_dir(project.join("audio")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(beside, ["Vox.wav"]);
    assert!(chosen.exists());
}

#[cfg(unix)]
#[test]
fn audio_is_copied_into_a_project_only_through_folders_that_lie_inside_it() {
    let chosen_from = scratch("linked-chosen");
    let elsewhere = scratch("linked-elsewhere");
    let project = scratch("linked-project.saw");
    let chosen = chosen_from.join("my vocal.wav");
    std::fs::write(&chosen, b"the user's take").unwrap();
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(elsewhere.join("takes")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, project.join("audio")).unwrap();
    std::fs::create_dir_all(project.join("inside")).unwrap();
    std::os::unix::fs::symlink(project.join("inside"), project.join("also")).unwrap();

    let refused = disk::copy_audio_in(&project, &chosen, "audio/my vocal.wav").unwrap_err();
    let deeper = disk::copy_audio_in(&project, &chosen, "audio/takes/my vocal.wav").unwrap_err();
    let made_through = disk::copy_audio_in(&project, &chosen, "audio/new/my vocal.wav").unwrap_err();

    let words = "it could not be written: the audio could not be copied into the project: the audio folder lies outside the project folder";
    assert_eq!(refused.to_string(), words);
    assert_eq!(deeper.to_string(), words);
    assert_eq!(made_through.to_string(), words);
    assert_eq!(std::fs::read_dir(&elsewhere).unwrap().map(|e| e.unwrap().file_name()).collect::<Vec<_>>(), ["takes"]);
    assert_eq!(std::fs::read_dir(elsewhere.join("takes")).unwrap().count(), 0);
    disk::copy_audio_in(&project, &chosen, "also/my vocal.wav").unwrap();
    assert_eq!(std::fs::read(project.join("inside").join("my vocal.wav")).unwrap(), b"the user's take");
}

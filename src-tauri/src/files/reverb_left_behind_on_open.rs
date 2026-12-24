use std::path::{Path, PathBuf};

use saw_core::{Clip, Command, Note, Output, Project, Session, Sound, TimeSignature};
use saw_disk as disk;
use saw_engine::render_to_the_end;

use super::{replace_with_opened_telling, save_in};
use crate::testing::app_state_on_an_engine;

const RATE: u32 = 48_000;
const BAR: u64 = 3_840;

fn keys_and_pad_on_a_room_bus() -> Project {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 2 }).unwrap();
    project.apply(Command::AddBus { name: "Room".into() }).unwrap();
    let room = project.buses()[0].id;
    for (name, pitch) in [("Keys", 60), ("Pad", 67)] {
        let track = project.add_track_playing(name, Sound::Synth);
        let notes = project.add_clip(Clip::midi(BAR, vec![Note::new(pitch, 0, 960, 100)]));
        project.place_clip(track, notes, 0);
        project.apply(Command::RouteTrack { track, output: Output::Bus(room) }).unwrap();
    }
    project
}

fn saved_by_an_older_saw_with_reverb_sends(project: &Project) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-reverb-left-{}", std::process::id())).join("Song.saw");
    let _ = std::fs::remove_dir_all(&folder);
    disk::save(&folder, project).unwrap();
    let file = folder.join(saw_core::storage::PROJECT_FILE);
    let mut json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    json["version"] = serde_json::json!(15);
    json["reverb_size"] = serde_json::json!(70);
    json["reverb_mix"] = serde_json::json!(40);
    json["tracks"][0]["reverb_send"] = serde_json::json!(30);
    json["tracks"][1]["reverb_send_curve"] = serde_json::json!([{ "tick": 0, "value": 40.0 }, { "tick": 3_840, "value": 0.0 }]);
    json["buses"][0]["reverb_send"] = serde_json::json!(20);
    std::fs::write(&file, serde_json::to_string(&json).unwrap()).unwrap();
    folder
}

fn notice_on_opening(folder: &Path) -> Option<String> {
    let (state, _processor) = app_state_on_an_engine(Session::new(Project::new(120.0, TimeSignature::new(4, 4))), RATE);
    let file = disk::open_with_what_was_left_behind(folder).unwrap();
    let notice = replace_with_opened_telling(&state, file, folder, crate::let_go::whatever_stands, |_| {}).unwrap().notice;
    save_in(&state, folder.to_path_buf()).unwrap();
    notice
}

#[test]
fn an_old_project_with_reverb_sends_opens_dry_and_tells_once_what_sent_to_the_reverb() {
    let project = keys_and_pad_on_a_room_bus();
    let folder = saved_by_an_older_saw_with_reverb_sends(&project);

    let opened = disk::open(&folder).unwrap();
    assert_eq!(render_to_the_end(&opened, &[]).frames, render_to_the_end(&project, &[]).frames, "it plays as the project with no reverb");

    assert_eq!(
        notice_on_opening(&folder).as_deref(),
        Some(
            r#"SAW's old shared reverb was taken out, so this project plays drier than it did. What sent to it: "Keys" at 30, "Pad", by an amount that changed over the song, the bus "Room" at 20. To hear reverb again, put a reverb on a bus, SAW's Reverb with its Mix at 100 or a reverb plugin, and send these to that bus."#
        )
    );
    assert_eq!(notice_on_opening(&folder), None, "saved again, the project no longer holds the old reverb");
    let saved = std::fs::read_to_string(folder.join(saw_core::storage::PROJECT_FILE)).unwrap();
    assert!(!saved.contains("reverb"), "{saved}");
}

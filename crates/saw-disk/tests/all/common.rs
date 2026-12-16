use std::collections::HashSet;
use std::path::Path;

use saw_core::storage::{ChatEntry, SavedChat, StorageError};
use saw_core::{Command, Project, SetAside, TimeSignature};

pub const C4: u8 = 60;
pub const E4: u8 = 64;
pub const BAR: u64 = 3_840;
pub const EIGHTH: u64 = 480;

pub fn four_four() -> Project {
    Project::new(120.0, TimeSignature::new(4, 4))
}

pub fn four_four_bars_long(bars: u32) -> Project {
    let mut project = four_four();
    project.apply(Command::SetLength { bars }).expect("an empty project can be lengthened");
    project
}

pub fn open_chat_beside_no_drums(folder: &Path) -> Result<SavedChat, StorageError> {
    saw_disk::open_chat(folder, &HashSet::new())
}

pub fn save_chat(folder: &Path, entries: &[ChatEntry], set_aside: &[SetAside]) -> Result<(), StorageError> {
    saw_disk::save_chat(folder, entries, &[], None, set_aside)
}

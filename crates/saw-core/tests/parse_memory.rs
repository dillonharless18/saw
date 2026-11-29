mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

use saw_core::storage::{self, ChatEntry, PastProposal, Speaker, StorageError};
use saw_core::Project;
use serde_json::{Value, json};

struct CountingAllocator;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let live = LIVE.fetch_add(layout.size(), Ordering::SeqCst) + layout.size();
        PEAK.fetch_max(live, Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::SeqCst);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING: CountingAllocator = CountingAllocator;

fn growth_while<T>(work: impl FnOnce() -> T) -> (T, usize) {
    let before = LIVE.load(Ordering::SeqCst);
    PEAK.store(before, Ordering::SeqCst);
    let done = work();
    (done, PEAK.load(Ordering::SeqCst).saturating_sub(before))
}

fn tiny_objects(count: usize) -> Value {
    Value::Array(vec![json!({ "": 0 }); count])
}

fn with(mut file: Value, key: &str, value: Value) -> String {
    file[key] = value;
    serde_json::to_string(&file).unwrap()
}

#[test]
fn a_file_padded_with_values_saw_does_not_read_opens_without_holding_them_all_in_memory() {
    let project = common::four_four();
    let file: Value = serde_json::from_str(&project.to_file_text()).unwrap();

    let padded = with(file.clone(), "padding", tiny_objects(600_000));
    let (opened, grew) = growth_while(|| Project::from_file_text(&padded));
    assert_eq!(opened.unwrap(), project);
    assert!(grew < 4 * padded.len(), "a project file of {} bytes took {grew} bytes to open", padded.len());

    let padded_format = with(file, "format", tiny_objects(600_000));
    let (opened, grew) = growth_while(|| Project::from_file_text(&padded_format));
    assert_eq!(opened.unwrap_err(), StorageError::NotAProject);
    assert!(grew < 4 * padded_format.len(), "a project file of {} bytes took {grew} bytes to refuse", padded_format.len());

    let folder = std::env::temp_dir().join(format!("saw-test-{}-padded-chat", std::process::id())).join("Song.saw");
    let _ = fs::remove_dir_all(&folder);
    let said = vec![ChatEntry {
        from: Speaker::Claude,
        text: "Here.".to_string(),
        proposal: Some(PastProposal::Accepted { variation: None, added: 1 }),
        settings: Vec::new(),
    }];
    storage::save_chat(&folder, &said).unwrap();
    let mut chat: Value = serde_json::from_str(&fs::read_to_string(folder.join("chat.json")).unwrap()).unwrap();
    chat["entries"][0]["proposal"]["padding"] = tiny_objects(300_000);
    let padded_chat = with(chat, "padding", tiny_objects(300_000));
    fs::write(folder.join("chat.json"), &padded_chat).unwrap();
    let (opened, grew) = growth_while(|| storage::open_chat(&folder));
    assert_eq!(opened.unwrap(), said);
    assert!(grew < 4 * padded_chat.len(), "a chat file of {} bytes took {grew} bytes to open", padded_chat.len());
}

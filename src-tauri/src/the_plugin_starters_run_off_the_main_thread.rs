const STARTERS: [(&str, &str, &[&str]); 5] = [
    ("lib.rs", include_str!("lib.rs"), &["apply_command", "apply_commands", "duplicate_track", "undo", "redo", "undo_step"]),
    ("tools.rs", include_str!("tools.rs"), &["change_track"]),
    ("plugin_tracks.rs", include_str!("plugin_tracks.rs"), &["restart_plugin"]),
    ("files.rs", include_str!("files.rs"), &["open_saved_project", "open_chosen_project", "reopen_last_project"]),
    ("mix_checking.rs", include_str!("mix_checking.rs"), &["check_mix"]),
];

fn declares(line: &str, command: &str) -> bool {
    let words: Vec<&str> = line.split(|c: char| c.is_whitespace() || c == '(').collect();
    words.windows(2).any(|pair| pair == ["fn", command])
}

fn attribute_over(source: &str, command: &str) -> Option<String> {
    let above: Vec<&str> = source.lines().take_while(|line| !declares(line, command)).collect();
    if above.len() == source.lines().count() {
        return None;
    }
    above.iter().rev().map(|line| line.trim()).take_while(|line| line.starts_with("#[")).last().map(str::to_string)
}

#[test]
fn every_command_that_can_start_a_plugin_runs_off_the_main_thread() {
    let on_the_main_thread: Vec<String> = STARTERS
        .iter()
        .flat_map(|(file, source, commands)| commands.iter().map(move |command| (*file, *source, *command)))
        .filter(|(_, source, command)| attribute_over(source, command).as_deref() != Some("#[tauri::command(async)]"))
        .map(|(file, _, command)| format!("{file}: {command}"))
        .collect();
    assert!(on_the_main_thread.is_empty(), "these still hold the main thread while a plugin starts: {on_the_main_thread:?}");
}

#[test]
fn a_command_read_from_the_source_has_its_own_attribute_just_above_it() {
    let source = "#[tauri::command]\nfn seek(x: u8) {}\n\n#[tauri::command(async)]\npub(crate) fn undo(state: u8) {}\nfn undo_step() {}\n#[tauri::command(async)]\npub fn redo() {}\n";
    assert_eq!(attribute_over(source, "seek").as_deref(), Some("#[tauri::command]"));
    assert_eq!(attribute_over(source, "undo").as_deref(), Some("#[tauri::command(async)]"));
    assert_eq!(attribute_over(source, "undo_step"), None);
    assert_eq!(attribute_over(source, "redo").as_deref(), Some("#[tauri::command(async)]"));
    assert_eq!(attribute_over(source, "record"), None);
}

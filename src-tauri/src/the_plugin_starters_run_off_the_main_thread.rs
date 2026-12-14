const STARTERS: [(&str, &str, &[&str]); 3] = [
    ("lib.rs", include_str!("lib.rs"), &["apply_command", "apply_commands", "add_track", "duplicate_track", "undo", "redo", "undo_step"]),
    (
        "tools.rs",
        include_str!("tools.rs"),
        &["change_track", "accept_proposal", "reject_proposal", "bring_back", "claude_brings_back", "pick_variation", "pick_variation_named", "set_hearing"],
    ),
    ("plugin_tracks.rs", include_str!("plugin_tracks.rs"), &["restart_plugin"]),
];

fn attribute_over(source: &str, command: &str) -> Option<String> {
    let lines: Vec<&str> = source.lines().collect();
    let declared = |line: &&str| {
        let line = line.trim_start().trim_start_matches("pub(crate) ");
        line.strip_prefix("fn ").and_then(|rest| rest.strip_prefix(command)).is_some_and(|rest| rest.starts_with('('))
    };
    let at = lines.iter().position(declared)?;
    lines[..at].iter().rev().find(|line| line.trim_start().starts_with("#[")).map(|line| line.trim().to_string())
}

#[test]
fn every_command_that_can_start_a_plugin_runs_off_the_main_thread() {
    let on_the_main_thread: Vec<String> = STARTERS
        .iter()
        .flat_map(|(file, source, commands)| commands.iter().map(move |command| (*file, *source, *command)))
        .filter(|(_, source, command)| attribute_over(source, command).as_deref() != Some("#[tauri::command(async)]"))
        .map(|(file, _, command)| (file, command))
        .map(|(file, command)| format!("{file}: {command}"))
        .collect();
    assert!(on_the_main_thread.is_empty(), "these still hold the main thread while a plugin starts: {on_the_main_thread:?}");
}

#[test]
fn a_command_read_from_the_source_has_the_attribute_just_above_it() {
    let source = "#[tauri::command]\nfn seek(x: u8) {}\n\n#[tauri::command(async)]\npub(crate) fn undo(state: u8) {}\nfn undo_step() {}\n";
    assert_eq!(attribute_over(source, "seek").as_deref(), Some("#[tauri::command]"));
    assert_eq!(attribute_over(source, "undo").as_deref(), Some("#[tauri::command(async)]"));
    assert_eq!(attribute_over(source, "redo"), None);
}

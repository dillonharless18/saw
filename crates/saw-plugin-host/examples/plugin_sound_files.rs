use std::path::{Path, PathBuf};

use saw_plugin_host::sound_files::{SoundFile, estimated_tokens, listing, sound_file, summary};
use saw_plugin_host::sound_folders::listed_under;

const DEFAULT_EXTENSION: &str = "st3i";
const LISTING_LINES_SHOWN: usize = 20;

fn sounds_under(root: &Path, extension: &str) -> Result<Vec<SoundFile>, String> {
    let listed = listed_under(root, extension).map_err(|failure| format!("{} could not be listed: {failure}", root.display()))?;
    Ok(listed.iter().filter_map(|path| sound_file(path)).collect())
}

fn listed(root: &Path, extension: &str) -> Result<String, String> {
    let sounds = sounds_under(root, extension)?;
    let (whole, counts) = (listing(&sounds), summary(&sounds));
    let mut text = format!(
        "{}: {} sounds with the extension .{extension}\nWhole listing: {} characters, about {} tokens\nFolders with counts: {} characters, about {} tokens\n\n{counts}\nThe listing's first {LISTING_LINES_SHOWN} lines:\n",
        root.display(),
        sounds.len(),
        whole.chars().count(),
        estimated_tokens(&whole),
        counts.chars().count(),
        estimated_tokens(&counts)
    );
    text.extend(whole.lines().take(LISTING_LINES_SHOWN).map(|line| format!("{line}\n")));
    Ok(text)
}

fn list_mode(arguments: &[String]) -> Option<Result<String, String>> {
    let [flag, root, rest @ ..] = arguments else { return None };
    (flag == "--list").then(|| listed(&PathBuf::from(root), rest.first().map_or(DEFAULT_EXTENSION, String::as_str)))
}

#[cfg(target_os = "macos")]
mod on_a_mac {
    use std::fs;
    use std::io;
    use std::path::PathBuf;
    use std::process::ExitCode;
    use std::sync::mpsc::{self, RecvTimeoutError};
    use std::thread;
    use std::time::{Duration, Instant};

    use saw_plugin_host::audio_unit::{self, AudioUnitPlugin};
    use saw_plugin_host::sound_files::{Findings, NO_SUCH_SOUND, another_sound, extension_of, missing_beside, report, sound_paths_in, switch_probe};
    use saw_plugin_host::sound_folders::first_held;
    use saw_plugin_host::sounds::chosen;
    use saw_plugin_host::{Found, Plugin, Setup, app};

    const SETUP: Setup = Setup { sample_rate: 48_000, most_frames_a_block: 512 };
    const PUMPED_EVERY: Duration = Duration::from_millis(10);
    const SETTLED_FOR: Duration = Duration::from_secs(2);
    const READ_AGAIN_AFTER: Duration = Duration::from_millis(250);
    const SETTLED_AT_MOST: Duration = Duration::from_secs(10);
    const IK_FOLDERS: [&str; 2] = ["/Users/Shared/IK Multimedia", "/Users/Shared/Documents/IK Multimedia"];
    const USAGE: &str = "usage: cargo run -p saw-plugin-host --example plugin_sound_files -- \"<plugin name or id>\" [--root \"<sound folder>\"]\n   or: cargo run -p saw-plugin-host --example plugin_sound_files -- --list \"<sound folder>\" [extension]";

    fn name_in_its_format(id: &str) -> &str {
        id.strip_prefix(audio_unit::FORMAT.prefix).and_then(|rest| rest.strip_prefix(':')).unwrap_or(id)
    }

    fn loaded(found: &Found) -> Result<AudioUnitPlugin, String> {
        AudioUnitPlugin::load(name_in_its_format(&found.id), SETUP).map_err(|refused| refused.to_string())
    }

    fn pumped_for(how_long: Duration) {
        let until = Instant::now() + how_long;
        while Instant::now() < until {
            audio_unit::pump();
            thread::sleep(PUMPED_EVERY);
        }
    }

    fn settle(plugin: &dyn Plugin) {
        pumped_for(SETTLED_FOR);
        let given_up_at = Instant::now() + SETTLED_AT_MOST;
        let mut last = plugin.state().ok();
        while Instant::now() < given_up_at {
            pumped_for(READ_AGAIN_AFTER);
            let now = plugin.state().ok();
            if now == last {
                return;
            }
            last = now;
        }
    }

    fn typed_while_the_window_is_open() -> String {
        let (send, typed) = mpsc::channel();
        thread::spawn(move || {
            let mut line = String::new();
            let _an_unread_line_is_taken_as_empty = io::stdin().read_line(&mut line);
            let _the_waiting_side_may_have_gone = send.send(line);
        });
        loop {
            audio_unit::pump();
            match typed.recv_timeout(PUMPED_EVERY) {
                Ok(line) => return line.trim().to_string(),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return String::new(),
            }
        }
    }

    fn subfolders(folder: &str) -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
        let mut found: Vec<PathBuf> = entries.flatten().filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir())).map(|entry| entry.path()).collect();
        found.sort();
        found
    }

    fn candidate_roots(given: Option<&str>) -> Vec<PathBuf> {
        match given {
            Some(root) => vec![PathBuf::from(root)],
            None => IK_FOLDERS.iter().flat_map(|folder| std::iter::once(PathBuf::from(folder)).chain(subfolders(folder))).collect(),
        }
    }

    fn shown(roots: &[PathBuf]) -> Vec<String> {
        roots.iter().map(|root| root.display().to_string()).collect()
    }

    fn asked_in_the_window(name: &str) -> String {
        if name == NO_SUCH_SOUND {
            eprintln!("SAW loaded a state naming a sound file that is not there. What does the window show now (an error, your sound, another sound)? If it offers to locate or rescan, cancel that. Type what you see and press Enter.");
        } else {
            eprintln!("SAW loaded a state naming \"{name}\". Does the window now show \"{name}\"? Look, then type yes, no, or what it shows, and press Enter.");
        }
        typed_while_the_window_is_open()
    }

    fn probed(found: &Found, root_given: Option<&str>) -> Result<String, String> {
        let mut plugin = loaded(found)?;
        plugin.open_window(&found.name).map_err(|refused| format!("its window would not open: {refused}"))?;
        settle(&plugin);
        eprintln!("{}'s window is open (it may be behind other windows). Pick a sound in it and wait until it has loaded. Then come back here and press Enter.", found.name);
        let _ready = typed_while_the_window_is_open();
        settle(&plugin);
        let from = plugin.state().map_err(|refused| refused.to_string())?;
        let paths = sound_paths_in(&from);
        let candidates = candidate_roots(root_given);
        let held = first_held(&candidates, &paths);
        let present = held.as_ref().map(|(path, _)| path.clone()).or_else(|| paths.first().cloned()).unwrap_or_default();
        let root = held.map(|(_, root)| root).ok_or_else(|| shown(&candidates));
        let sounds = match (&root, extension_of(&present)) {
            (Ok(root), Some(extension)) => super::sounds_under(root, extension)?,
            _ => Vec::new(),
        };
        let probed = another_sound(&sounds, &present).filter(|_| root.is_ok()).map(|another| {
            eprintln!("SAW will now load three states into this copy of {}, one at a time: one naming another sound, one naming a file that is not there, and yours again. It asks you about the window after each.", found.name);
            switch_probe(&mut plugin, &from, &present, &another.path, &missing_beside(&present), &mut settle, &mut asked_in_the_window)
        });
        let root = root.map(|root| root.display().to_string());
        Ok(report(&Findings { plugin: format!("{} by {} ({})", found.name, found.maker, found.id), paths, root, sounds, probed }))
    }

    fn root_given(arguments: &[String]) -> (String, Option<&str>) {
        match arguments.iter().position(|argument| argument == "--root") {
            Some(at) => (arguments[..at].join(" "), arguments.get(at + 1).map(String::as_str)),
            None => (arguments.join(" "), None),
        }
    }

    fn printed(result: Result<String, String>) -> ExitCode {
        match result {
            Ok(text) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            Err(failure) => {
                eprintln!("{failure}");
                ExitCode::FAILURE
            }
        }
    }

    pub fn main() -> ExitCode {
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        if let Some(result) = super::list_mode(&arguments) {
            return printed(result);
        }
        let (asked, root) = root_given(&arguments);
        if asked.trim().is_empty() {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
        if let Err(refused) = app::launched_as_an_app() {
            eprintln!("could not start as an app: {refused}");
            return ExitCode::FAILURE;
        }
        let installed = audio_unit::installed();
        match chosen(&installed, &asked).as_slice() {
            [] => {
                eprintln!("no installed instrument or effect is named {asked:?}");
                ExitCode::FAILURE
            }
            [found] => printed(probed(found, root).map_err(|failure| format!("{}: {failure}", found.name))),
            several => {
                eprintln!("{asked:?} names several plugins; run it again with one of these ids:");
                for found in several {
                    eprintln!("  {}  {} by {}", found.id, found.name, found.maker);
                }
                ExitCode::FAILURE
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    on_a_mac::main()
}

#[cfg(not(target_os = "macos"))]
fn main() -> std::process::ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match list_mode(&arguments) {
        Some(Ok(text)) => {
            print!("{text}");
            std::process::ExitCode::SUCCESS
        }
        Some(Err(failure)) => {
            eprintln!("{failure}");
            std::process::ExitCode::FAILURE
        }
        None => {
            eprintln!("plugin_sound_files loads an Audio Unit, on macOS only; --list works anywhere");
            std::process::ExitCode::FAILURE
        }
    }
}

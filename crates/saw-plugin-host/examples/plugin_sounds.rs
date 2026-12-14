#[cfg(target_os = "macos")]
mod on_a_mac {
    use std::io;
    use std::process::ExitCode;
    use std::sync::mpsc::{self, RecvTimeoutError};
    use std::thread;
    use std::time::{Duration, Instant};

    use saw_plugin_host::audio_unit::{self, AudioUnitPlugin};
    use saw_plugin_host::sounds::{Tried, chosen, report};
    use saw_plugin_host::which_sound::{Findings, PROGRAMS_TRIED, SELECTORS_TRIED, attempts, look, looks_like_a_sound_selector, report as which_sound_report};
    use saw_plugin_host::{Edit, Found, Plugin, Probed, Preset, Setup, app};

    const SETUP: Setup = Setup { sample_rate: 48_000, most_frames_a_block: 512 };
    const LISTENED_FOR: Duration = Duration::from_millis(500);
    const PUMPED_EVERY: Duration = Duration::from_millis(10);
    const SETTLED_FOR: Duration = Duration::from_secs(1);
    const READ_AGAIN_AFTER: Duration = Duration::from_millis(250);
    const SETTLED_AT_MOST: Duration = Duration::from_secs(5);
    const WHICH_SOUND: &str = "--which-sound";
    const USAGE: &str = "usage: cargo run -p saw-plugin-host --example plugin_sounds -- [--which-sound] \"<plugin name or id>\"";

    fn name_in_its_format(id: &str) -> &str {
        id.strip_prefix(audio_unit::FORMAT.prefix).and_then(|rest| rest.strip_prefix(':')).unwrap_or(id)
    }

    fn heard_a_whole_state_change(plugin: &mut AudioUnitPlugin) -> bool {
        let until = Instant::now() + LISTENED_FOR;
        let mut heard = false;
        while Instant::now() < until {
            (audio_unit::FORMAT.pump)();
            heard |= plugin.edits().contains(&Edit::Replaced);
            thread::sleep(PUMPED_EVERY);
        }
        heard
    }

    fn another_than(presets: &[Preset], present: Option<&Preset>) -> Option<Preset> {
        let present_number = present.map(|preset| preset.number);
        presets.iter().find(|preset| Some(preset.number) != present_number).cloned()
    }

    fn tried(plugin: &mut AudioUnitPlugin, presets: &[Preset], present: Option<&Preset>, before: &[u8]) -> Result<Option<Tried>, String> {
        let Some(picked) = another_than(presets, present) else { return Ok(None) };
        let _earlier_changes_are_not_this_picks = plugin.edits();
        plugin.pick_preset(picked.number).map_err(|refused| format!("picking {:?} was refused: {refused}", picked.name))?;
        let heard = heard_a_whole_state_change(plugin);
        let after = plugin.state().map_err(|refused| refused.to_string())?;
        Ok(Some(Tried { picked, state_changed: after != before, present_after: plugin.present_preset(), heard }))
    }

    fn reported(found: &Found) -> Result<String, String> {
        let mut plugin = AudioUnitPlugin::load(name_in_its_format(&found.id), SETUP).map_err(|refused| refused.to_string())?;
        let before = plugin.state().map_err(|refused| refused.to_string())?;
        let presets = plugin.presets();
        let present = plugin.present_preset();
        let tried = tried(&mut plugin, &presets, present.as_ref(), &before)?;
        Ok(report(found, before.len(), &presets, present.as_ref(), tried.as_ref()))
    }

    fn pumped_for(how_long: Duration) {
        let until = Instant::now() + how_long;
        while Instant::now() < until {
            (audio_unit::FORMAT.pump)();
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
            (audio_unit::FORMAT.pump)();
            match typed.recv_timeout(PUMPED_EVERY) {
                Ok(line) => return line.trim().to_string(),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return String::new(),
            }
        }
    }

    fn which_sound(found: &Found) -> Result<String, String> {
        let mut plugin = AudioUnitPlugin::load(name_in_its_format(&found.id), SETUP).map_err(|refused| refused.to_string())?;
        plugin.open_window(&found.name).map_err(|refused| format!("its window would not open: {refused}"))?;
        settle(&plugin);
        let before = look(&plugin).map_err(|refused| refused.to_string())?;
        eprintln!(
            "{}'s window is open. Pick a different sound in it. Then come back here, type that sound's name if you like, and press Enter.",
            found.name
        );
        let typed = typed_while_the_window_is_open();
        settle(&plugin);
        let after = look(&plugin).map_err(|refused| refused.to_string())?;
        let selectors: Vec<_> = after.parameters.iter().filter(|parameter| looks_like_a_sound_selector(parameter)).take(SELECTORS_TRIED).cloned().collect();
        let tries = 1 + selectors.len() + PROGRAMS_TRIED.count();
        let at_most = (SETTLED_FOR + SETTLED_AT_MOST + READ_AGAIN_AFTER) * u32::try_from(2 * tries + 1).unwrap_or(u32::MAX);
        eprintln!(
            "Trying {} sound selector parameters and program changes {} to {}, each from the sound you picked. Each waits for the plugin to settle, so this takes from about {} seconds up to {}.",
            selectors.len(),
            PROGRAMS_TRIED.start(),
            PROGRAMS_TRIED.end(),
            (SETTLED_FOR * u32::try_from(2 * tries + 1).unwrap_or(u32::MAX)).as_secs(),
            at_most.as_secs()
        );
        let attempts = attempts(&mut plugin, &after.state, &selectors, &mut settle);
        Ok(which_sound_report(&Findings { found: found.clone(), before, after, typed, attempts }))
    }

    pub fn main() -> ExitCode {
        let mut words: Vec<String> = std::env::args().skip(1).collect();
        let asks_which_sound = words.first().is_some_and(|word| word == WHICH_SOUND);
        if asks_which_sound {
            words.remove(0);
        }
        let asked = words.join(" ");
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
            [found] => match if asks_which_sound { which_sound(found) } else { reported(found) } {
                Ok(text) => {
                    print!("{text}");
                    ExitCode::SUCCESS
                }
                Err(failure) => {
                    eprintln!("{}: {failure}", found.name);
                    ExitCode::FAILURE
                }
            },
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
fn main() {
    eprintln!("plugin_sounds lists Audio Unit presets, on macOS only");
}

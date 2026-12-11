#[cfg(target_os = "macos")]
mod on_a_mac {
    use std::process::ExitCode;
    use std::thread;
    use std::time::{Duration, Instant};

    use saw_plugin_host::audio_unit::{self, AudioUnitPlugin};
    use saw_plugin_host::sounds::{Tried, chosen, report};
    use saw_plugin_host::{Edit, Found, Plugin, Preset, Setup, app};

    const SETUP: Setup = Setup { sample_rate: 48_000, most_frames_a_block: 512 };
    const LISTENED_FOR: Duration = Duration::from_millis(500);
    const PUMPED_EVERY: Duration = Duration::from_millis(10);
    const USAGE: &str = "usage: cargo run -p saw-plugin-host --example plugin_sounds -- \"<plugin name or id>\"";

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

    pub fn main() -> ExitCode {
        let asked = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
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
            [found] => match reported(found) {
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

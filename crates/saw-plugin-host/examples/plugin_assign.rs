#[cfg(target_os = "macos")]
mod on_a_mac {
    use std::io;
    use std::process::ExitCode;
    use std::sync::mpsc::{self, RecvTimeoutError};
    use std::thread;
    use std::time::{Duration, Instant};

    use saw_plugin_host::assigning::{Findings, Reloaded, Written, report, slots_renamed, transplanted};
    use saw_plugin_host::audio_unit::{self, AudioUnitPlugin};
    use saw_plugin_host::controls::sweep;
    use saw_plugin_host::sounds::chosen;
    use saw_plugin_host::which_sound::{Look, look};
    use saw_plugin_host::{Found, Parameter, Plugin, Setup, app};

    const SETUP: Setup = Setup { sample_rate: 48_000, most_frames_a_block: 512 };
    const PUMPED_EVERY: Duration = Duration::from_millis(10);
    const SETTLED_FOR: Duration = Duration::from_secs(1);
    const READ_AGAIN_AFTER: Duration = Duration::from_millis(250);
    const SETTLED_AT_MOST: Duration = Duration::from_secs(5);
    const SWEEP_STEPS: u32 = 40;
    const SWEEP_STEP_TAKES: Duration = Duration::from_millis(50);
    const SWEEPS: u32 = 3;
    const USAGE: &str = "usage: cargo run -p saw-plugin-host --example plugin_assign -- \"<plugin name or id>\"";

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

    fn seen_swept(plugin: &mut AudioUnitPlugin, before: &Look, after: &Look) -> Result<Option<String>, String> {
        let Some(renamed) = slots_renamed(&before.parameters, &after.parameters).into_iter().next() else { return Ok(None) };
        let Some(control) = after.parameters.iter().find(|parameter| parameter.id == renamed.id).cloned() else { return Ok(None) };
        eprintln!("SAW will now move \"{}\" up and down {SWEEPS} times. Find that control in the window, then press Enter here and watch it.", control.name);
        let _ready = typed_while_the_window_is_open();
        swept(plugin, &control)?;
        plugin.set_state(&after.state).map_err(|refused| refused.to_string())?;
        eprintln!("Did that control move in the window? Type yes or no and press Enter.");
        Ok(Some(typed_while_the_window_is_open()))
    }

    fn picked_in_the_window(plugin: &AudioUnitPlugin, after: &Look) -> Result<Option<Look>, String> {
        eprintln!("Now pick a different sound in the window (another instrument or preset), then press Enter here. To skip this, just press Enter.");
        let _picked = typed_while_the_window_is_open();
        settle(plugin);
        let other = look(plugin).map_err(|refused| refused.to_string())?;
        Ok((other.state != after.state).then_some(other))
    }

    fn swept(plugin: &mut dyn Plugin, control: &Parameter) -> Result<(), String> {
        for _ in 0..SWEEPS {
            for value in sweep(control, SWEEP_STEPS) {
                plugin.turn_parameter(control.id, value).map_err(|refused| refused.to_string())?;
                pumped_for(SWEEP_STEP_TAKES);
            }
        }
        Ok(())
    }

    fn reloaded(found: &Found, assigned: &[u8]) -> Result<Reloaded, String> {
        let mut scratch = loaded(found)?;
        settle(&scratch);
        let as_loaded = scratch.parameters();
        scratch.set_state(assigned).map_err(|refused| refused.to_string())?;
        settle(&scratch);
        Ok(Reloaded { as_loaded, with_state: scratch.parameters() })
    }

    fn another_sound(scratch: &mut AudioUnitPlugin) -> String {
        let present = scratch.present_preset().map(|preset| preset.number);
        let Some(other) = scratch.presets().into_iter().find(|preset| Some(preset.number) != present) else {
            return "the state a fresh copy loads with, as it offers no other factory preset".to_string();
        };
        match scratch.pick_preset(other.number) {
            Ok(()) => format!("factory preset {}  {}", other.number, other.name),
            Err(refused) => format!("the state a fresh copy loads with, as picking factory preset {} was refused: {refused}", other.number),
        }
    }

    fn into_another_sound(scratch: &mut AudioUnitPlugin, other_sound: Option<&Look>) -> Result<String, String> {
        let Some(other) = other_sound else { return Ok(another_sound(scratch)) };
        scratch.set_state(&other.state).map_err(|refused| format!("it would not take the other sound's state: {refused}"))?;
        Ok("the other sound you picked in the window".to_string())
    }

    fn written(found: &Found, before: &Look, after: &Look, other_sound: Option<&Look>) -> Result<Written, String> {
        let mut scratch = loaded(found)?;
        settle(&scratch);
        let into = into_another_sound(&mut scratch, other_sound)?;
        settle(&scratch);
        let base = look(&scratch).map_err(|refused| refused.to_string())?;
        let placed = transplanted(&base.state, &before.state, &after.state).map_err(|unplaced| unplaced.to_string())?;
        scratch.set_state(&placed.state).map_err(|refused| format!("it would not take the written state: {refused}"))?;
        settle(&scratch);
        Ok(Written { into, context: placed.context, went: placed.went, came: placed.came, renamed: slots_renamed(&base.parameters, &scratch.parameters()) })
    }

    fn assigned(found: &Found) -> Result<String, String> {
        let mut plugin = loaded(found)?;
        plugin.open_window(&found.name).map_err(|refused| format!("its window would not open: {refused}"))?;
        settle(&plugin);
        let before = look(&plugin).map_err(|refused| refused.to_string())?;
        eprintln!(
            "{}'s window is open (it may be behind other windows). Right-click one control in it, such as a filter cutoff, and choose Automate. Then come back here, type that control's name if you like, and press Enter.",
            found.name
        );
        let typed = typed_while_the_window_is_open();
        settle(&plugin);
        let after = look(&plugin).map_err(|refused| refused.to_string())?;
        let swept = seen_swept(&mut plugin, &before, &after)?;
        let other_sound = picked_in_the_window(&plugin, &after)?;
        eprintln!("Now trying the assigned state on two scratch copies, with no window. This takes about 20 seconds.");
        let reloaded = reloaded(found, &after.state);
        let written = written(found, &before, &after, other_sound.as_ref());
        Ok(report(&Findings { found: found.clone(), typed, before, after, reloaded, written, swept, other_sound }))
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
            [found] => match assigned(found) {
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
    eprintln!("plugin_assign opens an Audio Unit's window, on macOS only");
}

#[cfg(target_os = "macos")]
mod on_a_mac {
    use std::io;
    use std::process::ExitCode;
    use std::sync::mpsc::{self, RecvTimeoutError};
    use std::thread;
    use std::time::{Duration, Instant};

    use saw_plugin_host::audio_unit::{self, AudioUnitPlugin};
    use saw_plugin_host::controls::{Findings, named_for_claude, probe, report, worth_trying};
    use saw_plugin_host::sounds::chosen;
    use saw_plugin_host::which_sound::another_value;
    use saw_plugin_host::{Found, Parameter, Plugin, Refused, Setup, app};

    const SETUP: Setup = Setup { sample_rate: 48_000, most_frames_a_block: 512 };
    const PUMPED_EVERY: Duration = Duration::from_millis(10);
    const SETTLED_FOR: Duration = Duration::from_millis(500);
    const SWEEP_STEPS: u32 = 40;
    const SWEEP_STEP_TAKES: Duration = Duration::from_millis(50);
    const SWEEPS: u32 = 3;
    const ALL: &str = "--all";
    const WINDOW: &str = "--window";
    const USAGE: &str = "usage: cargo run -p saw-plugin-host --example plugin_controls -- [--all] [--window \"<control name>\"] \"<plugin name or id>\"";

    struct Asked {
        plugin: String,
        all_listed: bool,
        watched: Option<String>,
    }

    fn asked_of(mut words: Vec<String>) -> Option<Asked> {
        let all_listed = words.iter().any(|word| word == ALL);
        words.retain(|word| word != ALL);
        let watched = words.iter().position(|word| word == WINDOW).map(|at| {
            words.remove(at);
            if at < words.len() { words.remove(at) } else { String::new() }
        });
        let plugin = words.join(" ");
        (!plugin.trim().is_empty() && watched.as_ref().is_none_or(|name| !name.is_empty())).then_some(Asked { plugin, all_listed, watched })
    }

    fn name_in_its_format(id: &str) -> &str {
        id.strip_prefix(audio_unit::FORMAT.prefix).and_then(|rest| rest.strip_prefix(':')).unwrap_or(id)
    }

    fn pumped_for(how_long: Duration) {
        let until = Instant::now() + how_long;
        while Instant::now() < until {
            audio_unit::pump();
            thread::sleep(PUMPED_EVERY);
        }
    }

    fn settle(_plugin: &dyn Plugin) {
        pumped_for(SETTLED_FOR);
    }

    fn announced(plugin: &mut dyn Plugin, id: u32, value: f32) -> Result<(), Refused> {
        plugin.turn_parameter(id, value)
    }

    fn unannounced(plugin: &mut dyn Plugin, id: u32, value: f32) -> Result<(), Refused> {
        plugin.set_parameter(id, value)
    }

    fn reported(found: &Found, all_listed: bool) -> Result<String, String> {
        let mut plugin = AudioUnitPlugin::load(name_in_its_format(&found.id), SETUP).map_err(|refused| refused.to_string())?;
        settle(&plugin);
        let from = plugin.state().map_err(|refused| refused.to_string())?;
        let parameters = plugin.parameters();
        let tried = worth_trying(&parameters);
        let settles = 2 * tried.len() + 2 * tried.len().min(1) + 4;
        eprintln!("Trying {} controls announced and {} unannounced; this takes about {} seconds or more.", tried.len(), tried.len().min(1), (SETTLED_FOR * u32::try_from(settles).unwrap_or(u32::MAX)).as_secs());
        let announced = probe(&mut plugin, &from, &tried, &mut announced, &mut settle);
        let unannounced = probe(&mut plugin, &from, &tried[..tried.len().min(1)], &mut unannounced, &mut settle);
        Ok(report(&Findings { found: found.clone(), parameters, announced, unannounced, all_listed }))
    }

    fn the_control(parameters: &[Parameter], name: &str) -> Result<Parameter, String> {
        let writable: Vec<Parameter> = parameters.iter().filter(|parameter| parameter.writable).cloned().collect();
        named_for_claude(&writable, name)
            .cloned()
            .ok_or_else(|| format!("it has no settable control named {name:?}; run it without --window to see its controls, and give a name as it lists them"))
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

    fn swept(plugin: &mut dyn Plugin, control: &Parameter) -> Result<(), String> {
        let other = another_value(control);
        for _ in 0..SWEEPS {
            for step in (0..=SWEEP_STEPS).chain((0..SWEEP_STEPS).rev()) {
                let value = control.value + (other - control.value) * step as f32 / SWEEP_STEPS as f32;
                plugin.turn_parameter(control.id, value).map_err(|refused| refused.to_string())?;
                pumped_for(SWEEP_STEP_TAKES);
            }
        }
        Ok(())
    }

    fn watched(found: &Found, name: &str) -> Result<String, String> {
        let mut plugin = AudioUnitPlugin::load(name_in_its_format(&found.id), SETUP).map_err(|refused| refused.to_string())?;
        let control = the_control(&plugin.parameters(), name)?;
        let from = plugin.state().map_err(|refused| refused.to_string())?;
        plugin.open_window(&found.name).map_err(|refused| format!("its window would not open: {refused}"))?;
        eprintln!("{}'s window is open (it may be behind other windows). Find {} in it, then come back here and press Enter.", found.name, control.name);
        let _ready = typed_while_the_window_is_open();
        eprintln!("Moving {} from {} to {} and back, {SWEEPS} times. Watch the window.", control.name, control.value, another_value(&control));
        swept(&mut plugin, &control)?;
        plugin.set_state(&from).map_err(|refused| refused.to_string())?;
        eprintln!("Did {} move in the window? Type yes or no and press Enter.", control.name);
        let seen = typed_while_the_window_is_open();
        Ok(format!("{} by {} ({})\nMoved {} from SAW, announced: the window followed: {}\n", found.name, found.maker, found.id, control.name, if seen.is_empty() { "not said" } else { &seen }))
    }

    pub fn main() -> ExitCode {
        let Some(asked) = asked_of(std::env::args().skip(1).collect()) else {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        };
        if let Err(refused) = app::launched_as_an_app() {
            eprintln!("could not start as an app: {refused}");
            return ExitCode::FAILURE;
        }
        let installed = audio_unit::installed();
        match chosen(&installed, &asked.plugin).as_slice() {
            [] => {
                eprintln!("no installed instrument or effect is named {:?}", asked.plugin);
                ExitCode::FAILURE
            }
            [found] => match asked.watched.as_deref().map_or_else(|| reported(found, asked.all_listed), |name| watched(found, name)) {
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
                eprintln!("{:?} names several plugins; run it again with one of these ids:", asked.plugin);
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
    eprintln!("plugin_controls reads Audio Unit controls, on macOS only");
}

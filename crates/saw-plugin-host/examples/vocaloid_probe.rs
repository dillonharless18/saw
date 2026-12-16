#[cfg(target_os = "macos")]
mod on_a_mac {
    use std::io;
    use std::path::{Path, PathBuf};
    use std::process::ExitCode;
    use std::sync::mpsc::{self, RecvTimeoutError};
    use std::thread;
    use std::time::{Duration, Instant};

    use saw_plugin_host::audio_unit::{self, AudioUnitPlugin};
    use saw_plugin_host::host_time::{Meter, Pass, Played, Transport, loudness_each_second, report, state_report, wav};
    use saw_plugin_host::sounds::chosen;
    use saw_plugin_host::{Found, Frame, Plugin, Setup, app};

    const SETUP: Setup = Setup { sample_rate: 48_000, most_frames_a_block: 512 };
    const PLAYING_FROM_BAR_1: Transport = Transport { playing: true, sample: 0, tempo: 120.0, meter: Meter::FOUR_FOUR, cycle: None };
    const STOPPED_AT_BAR_1: Transport = Transport { playing: false, ..PLAYING_FROM_BAR_1 };
    const PLUGIN: &str = "VOCALOID AU";
    const PUMPED_EVERY: Duration = Duration::from_millis(10);
    const SETTLED_FOR: Duration = Duration::from_secs(2);
    const SECONDS_PLAYED: u64 = 10;
    const USAGE: &str = "usage: cargo run -p saw-plugin-host --example vocaloid_probe -- \
        play [--state FILE] [--seconds N] [--out DIR] | window --save FILE [WORD ...]";

    struct Options {
        state: Option<PathBuf>,
        seconds: u64,
        out: PathBuf,
        save: Option<PathBuf>,
        words: Vec<String>,
    }

    fn options(words: &[String]) -> Result<Options, String> {
        let mut asked = Options { state: None, seconds: SECONDS_PLAYED, out: PathBuf::from("."), save: None, words: Vec::new() };
        let mut words = words.iter();
        while let Some(word) = words.next() {
            let mut value = || words.next().cloned().ok_or_else(|| format!("{word} needs a value"));
            match word.as_str() {
                "--state" => asked.state = Some(PathBuf::from(value()?)),
                "--seconds" => asked.seconds = value()?.parse().map_err(|_| "--seconds needs a whole number".to_string())?,
                "--out" => asked.out = PathBuf::from(value()?),
                "--save" => asked.save = Some(PathBuf::from(value()?)),
                other => asked.words.push(other.to_string()),
            }
        }
        Ok(asked)
    }

    fn pumped_for(how_long: Duration) {
        let until = Instant::now() + how_long;
        while Instant::now() < until {
            (audio_unit::FORMAT.pump)();
            thread::sleep(PUMPED_EVERY);
        }
    }

    fn vocaloid() -> Result<Found, String> {
        let installed = audio_unit::installed();
        match chosen(&installed, PLUGIN).as_slice() {
            [found] => Ok((*found).clone()),
            [] => Err(format!("no {PLUGIN} is installed")),
            several => Err(format!("{PLUGIN} names {} plugins", several.len())),
        }
    }

    fn loaded(found: &Found) -> Result<(AudioUnitPlugin, f64), String> {
        let name = found.id.strip_prefix("au:").unwrap_or(&found.id);
        eprintln!("Loading {}. If Vocaloid shows a licence message, answer it; the time it takes is counted.", found.name);
        let started = Instant::now();
        let plugin = AudioUnitPlugin::load(name, SETUP).map_err(|refused| refused.to_string())?;
        Ok((plugin, started.elapsed().as_secs_f64()))
    }

    fn played(plugin: &mut AudioUnitPlugin, from: Transport, seconds: u64) -> Vec<Frame> {
        let frames_wanted = SETUP.sample_rate as usize * seconds as usize;
        let block = SETUP.most_frames_a_block;
        let block_lasts = Duration::from_secs_f64(block as f64 / f64::from(SETUP.sample_rate));
        let mut audio = Vec::with_capacity(frames_wanted);
        let mut buffer = vec![Frame::SILENCE; block];
        let started = Instant::now();
        let mut now = from;
        while audio.len() < frames_wanted {
            plugin.told(now);
            plugin.render(&[], &mut buffer);
            now = now.after(block);
            audio.extend_from_slice(&buffer);
            (audio_unit::FORMAT.pump)();
            let due = block_lasts * u32::try_from(audio.len() / block).unwrap_or(u32::MAX);
            thread::sleep(due.saturating_sub(started.elapsed()));
        }
        audio.truncate(frames_wanted);
        audio
    }

    fn written(out: &Path, name: &str, audio: &[Frame]) -> Result<(), String> {
        let path = out.join(name);
        std::fs::write(&path, wav(audio, SETUP.sample_rate)).map_err(|error| format!("could not write {}: {error}", path.display()))?;
        eprintln!("Wrote {}", path.display());
        Ok(())
    }

    fn play(asked: &Options) -> Result<String, String> {
        let found = vocaloid()?;
        let (mut plugin, initialised_in_seconds) = loaded(&found)?;
        if let Some(state) = &asked.state {
            let bytes = std::fs::read(state).map_err(|error| format!("could not read {}: {error}", state.display()))?;
            plugin.set_state(&bytes).map_err(|refused| refused.to_string())?;
            pumped_for(SETTLED_FOR);
        }
        let state_bytes = plugin.state().map(|state| state.len()).unwrap_or(0);
        eprintln!("Playing {} s telling it SAW is stopped, then {} s telling {} bpm and playing.", asked.seconds, asked.seconds, PLAYING_FROM_BAR_1.tempo);
        let silent = played(&mut plugin, STOPPED_AT_BAR_1, asked.seconds);
        let asked_while_stopped = plugin.clock().asked();
        written(&asked.out, "vocaloid-told-stopped.wav", &silent)?;
        plugin.reset();
        let told = played(&mut plugin, PLAYING_FROM_BAR_1, asked.seconds);
        written(&asked.out, "vocaloid-told-the-time.wav", &told)?;
        Ok(report(&Played {
            plugin: found.name,
            initialised_in_seconds,
            state_bytes,
            passes: vec![
                Pass { told: Some((STOPPED_AT_BAR_1, asked_while_stopped)), loudness: loudness_each_second(&silent, SETUP.sample_rate) },
                Pass { told: Some((PLAYING_FROM_BAR_1, plugin.clock().asked().since(asked_while_stopped))), loudness: loudness_each_second(&told, SETUP.sample_rate) },
            ],
        }))
    }

    fn typed_while_the_window_is_open() {
        let (send, typed) = mpsc::channel();
        thread::spawn(move || {
            let mut line = String::new();
            let _an_unread_line_is_taken_as_empty = io::stdin().read_line(&mut line);
            let _the_waiting_side_may_have_gone = send.send(());
        });
        loop {
            (audio_unit::FORMAT.pump)();
            match typed.recv_timeout(PUMPED_EVERY) {
                Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    fn window(asked: &Options) -> Result<String, String> {
        let save = asked.save.as_ref().ok_or("window needs --save FILE")?;
        let found = vocaloid()?;
        let (mut plugin, _) = loaded(&found)?;
        plugin.open_window(&found.name).map_err(|refused| format!("its window would not open: {refused}"))?;
        eprintln!("Vocaloid's window is open. Import the MIDI file in it, then come back here and press Enter.");
        typed_while_the_window_is_open();
        pumped_for(SETTLED_FOR);
        let state = plugin.state().map_err(|refused| refused.to_string())?;
        std::fs::write(save, &state).map_err(|error| format!("could not write {}: {error}", save.display()))?;
        eprintln!("Saved Vocaloid's state to {}", save.display());
        Ok(state_report(&state, &asked.words))
    }

    pub fn main() -> ExitCode {
        let words: Vec<String> = std::env::args().skip(1).collect();
        let Some((mode, rest)) = words.split_first() else {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        };
        if let Err(refused) = app::launched_as_an_app() {
            eprintln!("could not start as an app: {refused}");
            return ExitCode::FAILURE;
        }
        let outcome = options(rest).and_then(|asked| match mode.as_str() {
            "play" => play(&asked),
            "window" => window(&asked),
            _ => Err(USAGE.to_string()),
        });
        match outcome {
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
}

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    on_a_mac::main()
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("vocaloid_probe tries Vocaloid as an Audio Unit, on macOS only");
}

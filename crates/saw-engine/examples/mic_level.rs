use std::time::{Duration, Instant};

use saw_engine::{DefaultMic, MicState, VoiceInput};

const LISTEN_FOR: Duration = Duration::from_secs(5);
const READ_EVERY: Duration = Duration::from_millis(250);
const SILENCE_DB: f32 = -120.0;

fn decibels(level: f32) -> f32 {
    if level > 0.0 { 20.0 * level.log10() } else { SILENCE_DB }
}

fn peak_and_rms(samples: &[f32]) -> (f32, f32) {
    let peak = samples.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
    let mean_square = samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32;
    (peak, mean_square.sqrt())
}

fn main() -> Result<(), String> {
    let mut listening = DefaultMic::default().open()?;
    let info = listening.info().clone();
    println!("listening to {} at {} Hz, {} channel(s), for {:?}", info.device_name, info.sample_rate, info.channels, LISTEN_FOR);

    let started = Instant::now();
    let mut said_refused = false;
    while started.elapsed() < LISTEN_FOR {
        std::thread::sleep(READ_EVERY);
        let samples: Vec<f32> = listening.read().into_iter().flat_map(|block| block.samples).collect();
        let (peak, rms) = peak_and_rms(&samples);
        println!("{:>6} samples  peak {:>7.1} dBFS  rms {:>7.1} dBFS  {:?}", samples.len(), decibels(peak), decibels(rms), listening.mic());
        if listening.mic() == MicState::Refused && !said_refused {
            println!("the mic was refused: allow it in System Settings, Privacy, Microphone");
            said_refused = true;
        }
    }
    println!("dropped {} samples", listening.dropped());
    listening.close();
    Ok(())
}

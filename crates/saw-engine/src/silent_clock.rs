use std::thread;
use std::time::{Duration, Instant};

use crate::output::OutputInfo;
use crate::{AudioProcessor, EngineHandle, create_engine};

pub const SILENT_CLOCK_THREAD: &str = "saw-silent-clock";
const NO_DEVICE: &str = "none (a silent clock)";
const CHANNELS: u16 = 2;
const BLOCK_FRAMES: u32 = 512;

pub fn start_silent_clock(sample_rate: u32) -> Result<(EngineHandle, OutputInfo), String> {
    let (handle, processor) = create_engine(sample_rate);
    thread::Builder::new()
        .name(SILENT_CLOCK_THREAD.into())
        .spawn(move || keep_time(processor, sample_rate))
        .map_err(|e| format!("failed to spawn the silent clock: {e}"))?;
    Ok((handle, silent_info(sample_rate)))
}

fn silent_info(sample_rate: u32) -> OutputInfo {
    OutputInfo { device_name: NO_DEVICE.to_string(), sample_rate, channels: CHANNELS, buffer_size: format!("{BLOCK_FRAMES} frames") }
}

fn keep_time(mut processor: AudioProcessor, sample_rate: u32) -> ! {
    let started = Instant::now();
    let mut block = vec![0.0; BLOCK_FRAMES as usize * usize::from(CHANNELS)];
    let mut frames_done = 0;
    loop {
        processor.process(&mut block, usize::from(CHANNELS));
        frames_done += u64::from(BLOCK_FRAMES);
        thread::sleep(wait_before_next(started.elapsed(), frames_done, sample_rate));
    }
}

fn time_of(frames: u64, sample_rate: u32) -> Duration {
    Duration::from_nanos(frames.saturating_mul(1_000_000_000) / u64::from(sample_rate.max(1)))
}

fn wait_before_next(elapsed: Duration, frames_done: u64, sample_rate: u32) -> Duration {
    time_of(frames_done, sample_rate).saturating_sub(elapsed)
}

#[cfg(test)]
mod tests {
    use saw_core::{Project, TimeSignature};

    use super::*;
    use crate::Sequence;

    #[test]
    fn a_block_waits_for_the_time_its_frames_take_to_play() {
        assert_eq!(time_of(48_000, 48_000), Duration::from_secs(1));
        assert_eq!(wait_before_next(Duration::from_millis(400), 48_000, 48_000), Duration::from_millis(600));
    }

    #[test]
    fn a_clock_running_late_does_not_wait() {
        assert_eq!(wait_before_next(Duration::from_secs(2), 48_000, 48_000), Duration::ZERO);
    }

    #[test]
    fn the_silent_clock_names_no_device() {
        assert_eq!(silent_info(44_100).device_name, "none (a silent clock)");
        assert_eq!(silent_info(44_100).sample_rate, 44_100);
    }

    #[test]
    fn the_playhead_moves_in_real_time_with_no_output_opened() {
        let (mut handle, info) = start_silent_clock(48_000).unwrap();
        handle.load(Sequence::from_project(&Project::empty(TimeSignature::new(4, 4)), info.sample_rate));
        let _ = handle.play();
        thread::sleep(Duration::from_millis(300));

        let played = handle.playhead_frame();

        assert!(played > 4_800, "the playhead moved {played} frames in 300 ms");
        assert!(played < 48_000, "the playhead ran ahead of time: {played} frames in 300 ms");
    }
}

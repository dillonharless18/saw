//! Real audio-device output via `cpal`. Thin glue around `AudioProcessor`:
//! all behaviour lives behind the processor seam, so this is verified by
//! running the app rather than by automated tests.

use std::sync::mpsc;
use std::thread;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::{EngineHandle, create_engine};

/// What the output device actually gave us, for diagnostics.
#[derive(Debug, Clone)]
pub struct OutputInfo {
    pub device_name: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub buffer_size: String,
}

/// Open the default output device and start the engine on it.
///
/// The `cpal` stream is not `Send`, so it lives on a dedicated thread for the
/// lifetime of the process; only the `EngineHandle` comes back.
pub fn start_default_output() -> Result<(EngineHandle, OutputInfo), String> {
    let (ready_tx, ready_rx) = mpsc::channel();

    thread::Builder::new()
        .name("saw-audio-output".into())
        .spawn(move || {
            let stream = match open_stream() {
                Ok((stream, handle, info)) => {
                    let _ = ready_tx.send(Ok((handle, info)));
                    stream
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            // Keep the stream alive for as long as the app runs.
            let _stream = stream;
            loop {
                thread::park();
            }
        })
        .map_err(|e| format!("failed to spawn audio thread: {e}"))?;

    ready_rx
        .recv()
        .map_err(|_| "audio thread exited before reporting".to_string())?
}

fn open_stream() -> Result<(cpal::Stream, EngineHandle, OutputInfo), String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("no default output device")?;
    let supported = device
        .default_output_config()
        .map_err(|e| format!("no default output config: {e}"))?;

    if supported.sample_format() != cpal::SampleFormat::F32 {
        return Err(format!(
            "unsupported sample format {:?}; only f32 for now",
            supported.sample_format()
        ));
    }

    let config: cpal::StreamConfig = supported.config();
    let sample_rate = config.sample_rate;
    let channels = config.channels;
    let (handle, mut processor) = create_engine(sample_rate);

    let stream = device
        .build_output_stream(
            config.clone(),
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                processor.process(data, channels as usize);
            },
            |err| eprintln!("audio stream error: {err}"),
            None,
        )
        .map_err(|e| format!("failed to build output stream: {e}"))?;
    stream
        .play()
        .map_err(|e| format!("failed to start output stream: {e}"))?;

    let info = OutputInfo {
        device_name: device
            .description()
            .map(|d| d.name().to_string())
            .unwrap_or_else(|_| "unknown".into()),
        sample_rate,
        channels,
        buffer_size: format!("{:?}", supported.buffer_size()),
    };
    Ok((stream, handle, info))
}

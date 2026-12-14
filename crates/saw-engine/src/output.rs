use std::sync::mpsc;
use std::thread;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::{EngineHandle, create_engine};

#[derive(Debug, Clone)]
pub struct OutputInfo {
    pub device_name: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub buffer_size: String,
}

pub fn start_default_output() -> Result<(EngineHandle, OutputInfo), String> {
    let (ready_tx, ready_rx) = mpsc::channel();

    thread::Builder::new()
        .name("saw-audio-output".into())
        .spawn(move || {
            let (errors_tx, errors) = mpsc::channel();
            let stream = match open_stream(errors_tx) {
                Ok((stream, handle, info)) => {
                    let _ = ready_tx.send(Ok((handle, info)));
                    stream
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            keep(stream, errors);
        })
        .map_err(|e| format!("failed to spawn audio thread: {e}"))?;

    ready_rx
        .recv()
        .map_err(|_| "audio thread exited before reporting".to_string())?
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AfterError {
    Resume,
    Wait,
}

fn after_stream_error(kind: cpal::ErrorKind) -> AfterError {
    match kind {
        cpal::ErrorKind::DeviceChanged => AfterError::Resume,
        _ => AfterError::Wait,
    }
}

fn keep(stream: cpal::Stream, errors: mpsc::Receiver<cpal::Error>) -> ! {
    while let Ok(err) = errors.recv() {
        eprintln!("audio stream error: {err}");
        if after_stream_error(err.kind()) == AfterError::Resume {
            resume(&stream);
        }
    }
    loop {
        thread::park();
    }
}

fn resume(stream: &cpal::Stream) {
    match stream.play() {
        Ok(()) => eprintln!("audio output: now {}", default_output_name()),
        Err(e) => eprintln!("audio output could not play again: {e}"),
    }
}

fn default_output_name() -> String {
    cpal::default_host()
        .default_output_device()
        .map_or_else(|| "none".into(), |d| name_of(&d))
}

fn open_stream(
    errors: mpsc::Sender<cpal::Error>,
) -> Result<(cpal::Stream, EngineHandle, OutputInfo), String> {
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
            config,
            move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
                processor.process_heard_at(data, channels as usize, info.timestamp().into());
            },
            move |err| {
                let _ = errors.send(err);
            },
            None,
        )
        .map_err(|e| format!("failed to build output stream: {e}"))?;
    stream
        .play()
        .map_err(|e| format!("failed to start output stream: {e}"))?;

    let info = OutputInfo {
        device_name: name_of(&device),
        sample_rate,
        channels,
        buffer_size: format!("{:?}", supported.buffer_size()),
    };
    Ok((stream, handle, info))
}

pub(crate) fn name_of(device: &cpal::Device) -> String {
    device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "unknown".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_default_output_plays_the_stream_again() {
        assert_eq!(
            after_stream_error(cpal::ErrorKind::DeviceChanged),
            AfterError::Resume
        );
    }

    #[test]
    fn any_other_stream_error_waits() {
        let others = [
            cpal::ErrorKind::DeviceNotAvailable,
            cpal::ErrorKind::Xrun,
            cpal::ErrorKind::StreamInvalidated,
            cpal::ErrorKind::BackendError,
        ];
        for kind in others {
            assert_eq!(after_stream_error(kind), AfterError::Wait, "{kind:?}");
        }
    }
}

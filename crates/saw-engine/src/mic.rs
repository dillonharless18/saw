use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::capture::voice_ring;
use crate::output::name_of;
use crate::voice::{InputInfo, Listening, VoiceInput};

const SECONDS_KEPT: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefaultMic {
    pub seconds_kept: u32,
}

impl Default for DefaultMic {
    fn default() -> Self {
        Self { seconds_kept: SECONDS_KEPT }
    }
}

impl VoiceInput for DefaultMic {
    fn name(&self) -> Option<String> {
        cpal::default_host().default_input_device().map(|device| name_of(&device))
    }

    fn open(&mut self) -> Result<Listening, String> {
        let device = cpal::default_host().default_input_device().ok_or("no default input device")?;
        let supported = device.default_input_config().map_err(|e| format!("no default input config: {e}"))?;
        if supported.sample_format() != cpal::SampleFormat::F32 {
            return Err(format!("unsupported input sample format {:?}; only f32 for now", supported.sample_format()));
        }

        let config: cpal::StreamConfig = supported.config();
        let (sample_rate, channels) = (config.sample_rate, config.channels);
        let capacity = sample_rate as usize * self.seconds_kept.max(1) as usize;
        let (mut capture, captured) = voice_ring(capacity, sample_rate);

        let stream = device
            .build_input_stream(
                config,
                move |data: &[f32], info: &cpal::InputCallbackInfo| {
                    capture.take(data, usize::from(channels), info.timestamp().capture.into());
                },
                |err| eprintln!("audio input error: {err}"),
                None,
            )
            .map_err(|e| format!("failed to build input stream: {e}"))?;
        stream.play().map_err(|e| format!("failed to start input stream: {e}"))?;

        let info = InputInfo { device_name: name_of(&device), sample_rate, channels };
        Ok(Listening::new(info, captured, Box::new(stream)))
    }
}

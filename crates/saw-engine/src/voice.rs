use crate::capture::{CapturedBlock, Heard, voice_ring};
use crate::refused::MicState;
use crate::when_heard::Moment;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputInfo {
    pub device_name: String,
    pub sample_rate: u32,
    pub channels: u16,
}

pub trait VoiceInput {
    fn open(&mut self) -> Result<Listening, String>;
}

pub struct Listening {
    info: InputInfo,
    heard: Heard,
    stream: Option<cpal::Stream>,
}

impl Listening {
    pub(crate) fn new(info: InputInfo, heard: Heard, stream: Option<cpal::Stream>) -> Self {
        Self { info, heard, stream }
    }

    pub fn info(&self) -> &InputInfo {
        &self.info
    }

    pub fn read(&mut self) -> Vec<CapturedBlock> {
        self.heard.read()
    }

    pub fn dropped(&self) -> u64 {
        self.heard.dropped()
    }

    pub fn mic(&self) -> MicState {
        self.heard.mic()
    }

    pub fn close(self) {
        drop(self.stream);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreparedBlock {
    pub interleaved: Vec<f32>,
    pub at: Moment,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FakeVoice {
    pub info: InputInfo,
    pub capacity: usize,
    pub blocks: Vec<PreparedBlock>,
}

impl VoiceInput for FakeVoice {
    fn open(&mut self) -> Result<Listening, String> {
        let (mut capture, heard) = voice_ring(self.capacity, self.info.sample_rate);
        for block in &self.blocks {
            capture.take(&block.interleaved, usize::from(self.info.channels), block.at);
        }
        Ok(Listening::new(self.info.clone(), heard, None))
    }
}

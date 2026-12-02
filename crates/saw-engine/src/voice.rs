use crate::capture::{Captured, CapturedBlock, voice_ring};
use crate::refused::MicState;
use crate::when_heard::Moment;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputInfo {
    pub device_name: String,
    pub sample_rate: u32,
    pub channels: u16,
}

pub trait VoiceInput {
    fn name(&self) -> Option<String>;
    fn open(&mut self) -> Result<Listening, String>;
}

pub struct Listening {
    info: InputInfo,
    captured: Captured,
    _kept_open_until_dropped: Box<dyn Send>,
}

impl Listening {
    pub(crate) fn new(info: InputInfo, captured: Captured, kept_open: Box<dyn Send>) -> Self {
        Self { info, captured, _kept_open_until_dropped: kept_open }
    }

    pub fn info(&self) -> &InputInfo {
        &self.info
    }

    pub fn read(&mut self) -> Vec<CapturedBlock> {
        self.captured.read()
    }

    pub fn dropped(&self) -> u64 {
        self.captured.dropped()
    }

    pub fn mic(&self) -> MicState {
        self.captured.mic()
    }

    pub fn close(self) {}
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
    fn name(&self) -> Option<String> {
        Some(self.info.device_name.clone())
    }

    fn open(&mut self) -> Result<Listening, String> {
        let (mut capture, captured) = voice_ring(self.capacity, self.info.sample_rate);
        for block in &self.blocks {
            capture.take(&block.interleaved, usize::from(self.info.channels), block.at);
        }
        Ok(Listening::new(self.info.clone(), captured, Box::new(())))
    }
}

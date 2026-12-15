use crate::resample::at_rate;
use crate::sample_buffer::SampleBuffer;
use crate::stereo::Stereo;
use crate::wav::MonoSound;

pub(crate) struct ClipPlaying {
    buffer: SampleBuffer,
    at: usize,
}

impl ClipPlaying {
    pub(crate) fn from_the_start(buffer: SampleBuffer) -> Self {
        Self { buffer, at: 0 }
    }

    pub(crate) fn next(&mut self) -> Option<Stereo> {
        let frame = self.buffer.frames().get(self.at).copied()?;
        self.at += 1;
        Some(frame)
    }
}

pub(crate) fn clip_at_rate(clip: &MonoSound, output_rate: u32) -> Result<SampleBuffer, String> {
    let centred = clip.samples.iter().copied().map(Stereo::centred).collect();
    Ok(SampleBuffer::new(at_rate(centred, clip.rate, output_rate)?))
}

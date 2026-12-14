use std::ffi::c_void;
use std::ptr::NonNull;
use std::slice;

use objc2_audio_toolbox::AudioUnitRenderActionFlags;
use objc2_core_audio_types::{AudioBuffer, AudioBufferList, AudioTimeStamp};

use super::codes::deinterleave;
use super::property::{NO_ERROR, OsStatus};
use crate::plugin::Frame;

const NO_BUFFERS_GIVEN: OsStatus = -50;
const BYTES_A_SAMPLE: usize = size_of::<f32>();

pub struct AudioIn {
    left: Box<[f32]>,
    right: Box<[f32]>,
    frames: usize,
}

impl AudioIn {
    pub fn holding(most_frames: usize) -> AudioIn {
        AudioIn {
            left: vec![0.0; most_frames].into_boxed_slice(),
            right: vec![0.0; most_frames].into_boxed_slice(),
            frames: 0,
        }
    }

    pub fn take(&mut self, audio: &[Frame]) {
        self.frames = audio.len().min(self.left.len());
        deinterleave(&audio[..self.frames], &mut self.left, &mut self.right);
        self.left[self.frames..].fill(0.0);
        self.right[self.frames..].fill(0.0);
    }

    fn channel(&mut self, which: usize) -> Option<&mut [f32]> {
        match which {
            0 => Some(&mut self.left),
            1 => Some(&mut self.right),
            _ => None,
        }
    }

    fn give(&mut self, which: usize, buffer: &mut AudioBuffer, frames: usize) {
        let samples = NonNull::new(buffer.mData.cast::<f32>());
        match (samples, self.channel(which)) {
            (None, Some(channel)) => lent(channel, buffer, frames),
            (None, None) => {}
            (Some(samples), Some(channel)) if samples.is_aligned() => copied_in(channel, samples, room_in(buffer).min(frames)),
            (Some(_), _) => silenced(buffer),
        }
    }
}

fn lent(channel: &mut [f32], buffer: &mut AudioBuffer, frames: usize) {
    let given = channel.len().min(frames);
    buffer.mData = channel.as_mut_ptr().cast::<c_void>();
    buffer.mDataByteSize = u32::try_from(given * BYTES_A_SAMPLE).unwrap_or(u32::MAX);
}

fn room_in(buffer: &AudioBuffer) -> usize {
    buffer.mDataByteSize as usize / BYTES_A_SAMPLE
}

fn copied_in(channel: &[f32], samples: NonNull<f32>, filled: usize) {
    let samples = unsafe { slice::from_raw_parts_mut(samples.as_ptr(), filled) };
    let given = samples.len().min(channel.len());
    samples[..given].copy_from_slice(&channel[..given]);
    samples[given..].fill(0.0);
}

fn silenced(buffer: &mut AudioBuffer) {
    let bytes = unsafe { slice::from_raw_parts_mut(buffer.mData.cast::<u8>(), buffer.mDataByteSize as usize) };
    bytes.fill(0);
}

pub unsafe extern "C-unwind" fn give_audio_in(
    audio_in: NonNull<c_void>,
    _flags: NonNull<AudioUnitRenderActionFlags>,
    _stamp: NonNull<AudioTimeStamp>,
    _bus: u32,
    frames: u32,
    buffers: *mut AudioBufferList,
) -> OsStatus {
    let Some(mut buffers) = NonNull::new(buffers) else {
        return NO_BUFFERS_GIVEN;
    };
    let audio_in = unsafe { audio_in.cast::<AudioIn>().as_mut() };
    let list = unsafe { buffers.as_mut() };
    let count = list.mNumberBuffers as usize;
    let each = unsafe { slice::from_raw_parts_mut(list.mBuffers.as_mut_ptr(), count) };
    for (which, buffer) in each.iter_mut().enumerate() {
        audio_in.give(which, buffer, frames as usize);
    }
    NO_ERROR
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAMES: usize = 4;

    fn holding_a_block() -> AudioIn {
        let mut audio_in = AudioIn::holding(FRAMES);
        audio_in.take(&[Frame { left: 0.25, right: -0.25 }, Frame { left: 0.5, right: -0.5 }]);
        audio_in
    }

    fn buffer_over(samples: *mut c_void, bytes: usize) -> AudioBuffer {
        AudioBuffer { mNumberChannels: 1, mDataByteSize: u32::try_from(bytes).unwrap(), mData: samples }
    }

    #[test]
    fn a_buffer_with_no_samples_of_its_own_is_lent_the_channel_for_the_frames_asked() {
        let mut audio_in = holding_a_block();
        let mut buffer = buffer_over(std::ptr::null_mut(), 0);
        audio_in.give(1, &mut buffer, 3);
        assert_eq!(buffer.mData, audio_in.right.as_mut_ptr().cast::<c_void>());
        assert_eq!(buffer.mDataByteSize as usize, 3 * BYTES_A_SAMPLE);
    }

    #[test]
    fn a_lent_channel_says_no_more_bytes_than_it_holds() {
        let mut audio_in = holding_a_block();
        let mut buffer = buffer_over(std::ptr::null_mut(), 0);
        audio_in.give(0, &mut buffer, FRAMES * 2);
        assert_eq!(buffer.mData, audio_in.left.as_mut_ptr().cast::<c_void>());
        assert_eq!(buffer.mDataByteSize as usize, FRAMES * BYTES_A_SAMPLE);
    }

    #[test]
    fn a_buffer_past_the_two_channels_with_no_samples_is_left_as_it_is() {
        let mut audio_in = holding_a_block();
        let mut buffer = buffer_over(std::ptr::null_mut(), 8);
        audio_in.give(2, &mut buffer, FRAMES);
        assert!(buffer.mData.is_null());
        assert_eq!(buffer.mDataByteSize, 8);
    }

    #[test]
    fn a_buffer_with_samples_gets_the_channel_copied_in_and_silence_after() {
        let mut audio_in = holding_a_block();
        let mut samples = [9.0_f32; FRAMES + 2];
        let mut buffer = buffer_over(samples.as_mut_ptr().cast(), samples.len() * BYTES_A_SAMPLE);
        audio_in.give(0, &mut buffer, FRAMES + 2);
        assert_eq!(samples, [0.25, 0.5, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_buffer_with_samples_is_filled_no_further_than_its_room() {
        let mut audio_in = holding_a_block();
        let mut samples = [9.0_f32; FRAMES];
        let mut buffer = buffer_over(samples.as_mut_ptr().cast(), 3 * BYTES_A_SAMPLE);
        audio_in.give(1, &mut buffer, FRAMES);
        assert_eq!(samples, [-0.25, -0.5, 0.0, 9.0]);
    }

    #[test]
    fn a_buffer_with_samples_is_filled_no_further_than_the_frames_asked() {
        let mut audio_in = holding_a_block();
        let mut samples = [9.0_f32; FRAMES];
        let mut buffer = buffer_over(samples.as_mut_ptr().cast(), samples.len() * BYTES_A_SAMPLE);
        audio_in.give(1, &mut buffer, 1);
        assert_eq!(samples, [-0.25, 9.0, 9.0, 9.0]);
    }

    #[test]
    fn a_buffer_with_samples_past_the_two_channels_is_silenced() {
        let mut audio_in = holding_a_block();
        let mut samples = [9.0_f32; FRAMES];
        let mut buffer = buffer_over(samples.as_mut_ptr().cast(), samples.len() * BYTES_A_SAMPLE);
        audio_in.give(2, &mut buffer, FRAMES);
        assert_eq!(samples, [0.0; FRAMES]);
    }

    #[test]
    fn a_buffer_whose_samples_are_not_aligned_is_silenced_byte_for_byte() {
        let mut audio_in = holding_a_block();
        let mut aligned = [f32::from_ne_bytes([7; BYTES_A_SAMPLE]); 3];
        let unaligned = unsafe { aligned.as_mut_ptr().cast::<u8>().add(1) };
        let mut buffer = buffer_over(unaligned.cast(), 2 * BYTES_A_SAMPLE);
        audio_in.give(0, &mut buffer, 2);
        let bytes: Vec<u8> = aligned.iter().flat_map(|sample| sample.to_ne_bytes()).collect();
        assert_eq!(bytes[0], 7);
        assert_eq!(bytes[1..=2 * BYTES_A_SAMPLE], [0; 2 * BYTES_A_SAMPLE]);
        assert_eq!(bytes[2 * BYTES_A_SAMPLE + 1..], [7; BYTES_A_SAMPLE - 1]);
    }
}

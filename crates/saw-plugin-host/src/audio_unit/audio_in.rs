use std::ffi::c_void;
use std::ptr::NonNull;
use std::slice;

use objc2_audio_toolbox::AudioUnitRenderActionFlags;
use objc2_core_audio_types::{AudioBuffer, AudioBufferList, AudioTimeStamp};

use super::codes::deinterleave;
use crate::plugin::Frame;

const NO_ERROR: i32 = 0;
const NO_BUFFERS_GIVEN: i32 = -50;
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
        let channel = self.channel(which);
        match (NonNull::new(buffer.mData.cast::<f32>()), channel) {
            (None, Some(channel)) => {
                let given = channel.len().min(frames);
                buffer.mData = channel.as_mut_ptr().cast::<c_void>();
                buffer.mDataByteSize = u32::try_from(given * BYTES_A_SAMPLE).unwrap_or(u32::MAX);
            }
            (None, None) => {}
            (Some(samples), Some(channel)) if samples.is_aligned() => {
                let room = buffer.mDataByteSize as usize / BYTES_A_SAMPLE;
                let samples = unsafe { slice::from_raw_parts_mut(samples.as_ptr(), room.min(frames)) };
                let given = samples.len().min(channel.len());
                samples[..given].copy_from_slice(&channel[..given]);
                samples[given..].fill(0.0);
            }
            (Some(_), _) => silenced(buffer),
        }
    }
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
) -> i32 {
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

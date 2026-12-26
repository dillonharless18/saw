use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{NonNull, null_mut};
use std::slice;
use std::sync::Arc;

use objc2_audio_toolbox::{
    AURenderCallbackStruct, AudioComponentDescription, AudioComponentFindNext,
    AudioComponentInstanceNew, AudioUnit, AudioUnitInitialize,
    AudioUnitPropertyID, AudioUnitRender, AudioUnitRenderActionFlags, AudioUnitReset,
    AudioUnitScope, AudioUnitSetParameter, AudioUnitSetProperty,
    HostCallbackInfo, MusicDeviceMIDIEvent, kAudioUnitProperty_ClassInfo, kAudioUnitProperty_HostCallbacks, kAudioUnitProperty_Latency,
    kAudioUnitProperty_MaximumFramesPerSlice, kAudioUnitProperty_SetRenderCallback, kAudioUnitProperty_StreamFormat,
    kAudioUnitProperty_TailTime, kAudioUnitScope_Global, kAudioUnitScope_Input,
    kAudioUnitScope_Output,
};
use objc2_core_audio_types::{
    AudioBuffer, AudioBufferList, AudioStreamBasicDescription, AudioTimeStamp,
    AudioTimeStampFlags, kAudioFormatFlagIsFloat, kAudioFormatFlagIsNonInterleaved,
    kAudioFormatFlagIsPacked, kAudioFormatLinearPCM,
};
use objc2_core_foundation::{
    CFData, CFPropertyList, CFPropertyListCreateData, CFPropertyListCreateWithData,
    CFPropertyListFormat, CFRetained,
};

use super::audio_in::{AudioIn, give_audio_in};
use super::codes::{ComponentCodes, codes_of, frames_of, interleave, midi_of, offset_within, program_change_of};
use super::finding::kind_of;
use super::host_time::{Clock, callbacks_for};
use super::instance::Instance;
use super::listening::turned;
use super::parameters::parameters;
use super::presets::{factory_presets, picked, present_preset};
use super::property::{FIRST_ELEMENT, NO_ERROR, OsStatus, read, size_of_u32, write};
use super::scheduling::Scheduled;
use crate::found::PluginKind;
use crate::host_time::Transport;
use crate::plugin::{Alongside, Frame, NoteAt, Parameter, Plugin, Preset, Probed, Refused, Setup, TurnAt, preset_numbered};
use crate::steps::Edit;

const OUTPUT_BUS: u32 = 0;
const INPUT_BUS: u32 = 0;
const CHANNELS: u32 = 2;
const BYTES_A_SAMPLE: u32 = size_of::<f32>() as u32;
const BITS_A_BYTE: u32 = 8;
const ONE_CHANNEL: u32 = 1;
const NO_OPTIONS: usize = 0;
const IMMEDIATELY: u32 = 0;

#[repr(C)]
struct StereoBufferList {
    number_buffers: u32,
    buffers: [AudioBuffer; CHANNELS as usize],
}

pub struct AudioUnitPlugin {
    instance: Arc<Instance>,
    unit: AudioUnit,
    sample_rate: u32,
    most_frames: usize,
    left: Box<[f32]>,
    right: Box<[f32]>,
    list: StereoBufferList,
    audio_in: NonNull<AudioIn>,
    takes_audio_in: bool,
    sample_time: f64,
    scheduled: Scheduled,
}

struct AudioUnitAlongside(Arc<Instance>);

unsafe impl Send for AudioUnitPlugin {}

fn stereo_float_at(sample_rate: u32) -> AudioStreamBasicDescription {
    AudioStreamBasicDescription {
        mSampleRate: f64::from(sample_rate),
        mFormatID: kAudioFormatLinearPCM,
        mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked | kAudioFormatFlagIsNonInterleaved,
        mBytesPerPacket: BYTES_A_SAMPLE,
        mFramesPerPacket: 1,
        mBytesPerFrame: BYTES_A_SAMPLE,
        mChannelsPerFrame: CHANNELS,
        mBitsPerChannel: BYTES_A_SAMPLE * BITS_A_BYTE,
        mReserved: 0,
    }
}

fn description_of(codes: ComponentCodes) -> AudioComponentDescription {
    AudioComponentDescription {
        componentType: codes.kind,
        componentSubType: codes.subtype,
        componentManufacturer: codes.manufacturer,
        componentFlags: 0,
        componentFlagsMask: 0,
    }
}

fn succeeded(status: OsStatus, step: &str) -> Result<(), Refused> {
    if status == NO_ERROR {
        Ok(())
    } else {
        Err(Refused(format!("the Audio Unit refused to {step} (OSStatus {status})")))
    }
}

fn empty_buffer() -> AudioBuffer {
    AudioBuffer {
        mNumberChannels: ONE_CHANNEL,
        mDataByteSize: 0,
        mData: null_mut(),
    }
}

fn channel_buffer(samples: &mut [f32], byte_size: u32) -> AudioBuffer {
    AudioBuffer {
        mNumberChannels: ONE_CHANNEL,
        mDataByteSize: byte_size,
        mData: samples.as_mut_ptr().cast::<c_void>(),
    }
}

fn stereo_list(left: &mut [f32], right: &mut [f32], byte_size: u32) -> StereoBufferList {
    StereoBufferList {
        number_buffers: CHANNELS,
        buffers: [channel_buffer(left, byte_size), channel_buffer(right, byte_size)],
    }
}

fn holds_samples(buffer: &AudioBuffer, byte_size: u32) -> bool {
    let samples = buffer.mData.cast::<f32>();
    !samples.is_null() && samples.is_aligned() && buffer.mDataByteSize >= byte_size
}

fn rendered_whole(status: OsStatus, list: &StereoBufferList, byte_size: u32) -> bool {
    status == NO_ERROR && list.buffers.iter().all(|buffer| holds_samples(buffer, byte_size))
}

fn byte_size_of(frames: usize) -> u32 {
    u32::try_from(frames).unwrap_or(u32::MAX).saturating_mul(BYTES_A_SAMPLE)
}

fn state_of(unit: AudioUnit) -> Result<Vec<u8>, Refused> {
    let mut list: *const CFPropertyList = std::ptr::null();
    succeeded(read(unit, kAudioUnitProperty_ClassInfo, &mut list), "give its state")?;
    let list = NonNull::new(list.cast_mut())
        .ok_or_else(|| Refused("the Audio Unit gave no state".to_string()))?;
    let list = unsafe { CFRetained::from_raw(list) };
    let data = unsafe {
        CFPropertyListCreateData(None, Some(&list), CFPropertyListFormat::BinaryFormat_v1_0, NO_OPTIONS, null_mut())
    };
    data.map(|data| data.to_vec())
        .ok_or_else(|| Refused("the Audio Unit's state is not data".to_string()))
}

fn set_state_of(unit: AudioUnit, state: &[u8]) -> Result<(), Refused> {
    let data = CFData::from_bytes(state);
    let list: CFRetained<CFPropertyList> =
        unsafe { CFPropertyListCreateWithData(None, Some(&data), NO_OPTIONS, null_mut(), null_mut()) }
            .ok_or_else(|| Refused("the Audio Unit's state is not a property list".to_string()))?;
    let pointer: *const CFPropertyList = CFRetained::as_ptr(&list).as_ptr();
    succeeded(write(unit, kAudioUnitProperty_ClassInfo, kAudioUnitScope_Global, &pointer), "take this state")
}

impl AudioUnitPlugin {
    pub fn load(name: &str, setup: Setup) -> Result<AudioUnitPlugin, Refused> {
        let codes = codes_of(name)?;
        let description = description_of(codes);
        let component = unsafe { AudioComponentFindNext(null_mut(), NonNull::from(&description)) };
        if component.is_null() {
            return Err(Refused(format!("no Audio Unit {name:?} is installed")));
        }
        let mut unit: AudioUnit = null_mut();
        succeeded(
            unsafe { AudioComponentInstanceNew(component, NonNull::from(&mut unit)) },
            "make an instance",
        )?;
        let audio_in = NonNull::from(Box::leak(Box::new(AudioIn::holding(setup.most_frames_a_block))));
        let mut plugin = AudioUnitPlugin {
            instance: Arc::new(Instance::new(unit, audio_in, Clock::new(setup.sample_rate))),
            unit,
            sample_rate: setup.sample_rate,
            most_frames: setup.most_frames_a_block,
            left: vec![0.0; setup.most_frames_a_block].into_boxed_slice(),
            right: vec![0.0; setup.most_frames_a_block].into_boxed_slice(),
            list: StereoBufferList {
                number_buffers: CHANNELS,
                buffers: [empty_buffer(), empty_buffer()],
            },
            audio_in,
            takes_audio_in: kind_of(codes) == Some(PluginKind::Effect),
            sample_time: 0.0,
            scheduled: Scheduled::none(),
        };
        plugin.prepare()?;
        plugin.instance.listened_to_on_this_thread();
        Ok(plugin)
    }

    fn prepare(&mut self) -> Result<(), Refused> {
        let format = stereo_float_at(self.sample_rate);
        succeeded(
            self.set_property(kAudioUnitProperty_StreamFormat, kAudioUnitScope_Output, &format),
            "play stereo float at this sample rate",
        )?;
        let input_format = self.set_property(kAudioUnitProperty_StreamFormat, kAudioUnitScope_Input, &format);
        if self.takes_audio_in {
            succeeded(input_format, "take stereo float in at this sample rate")?;
            succeeded(self.feed_audio_in(), "take audio in")?;
        }
        let _a_plugin_that_refuses_the_clock_still_plays = self.set_property(kAudioUnitProperty_HostCallbacks, kAudioUnitScope_Global, &callbacks_for(self.instance.clock()));
        let most = u32::try_from(self.most_frames).unwrap_or(u32::MAX);
        succeeded(
            self.set_property(kAudioUnitProperty_MaximumFramesPerSlice, kAudioUnitScope_Global, &most),
            "take blocks this long",
        )?;
        succeeded(unsafe { AudioUnitInitialize(self.unit) }, "initialise")?;
        self.instance.initialised();
        Ok(())
    }

    fn feed_audio_in(&self) -> OsStatus {
        let callback = AURenderCallbackStruct { inputProc: Some(give_audio_in), inputProcRefCon: self.audio_in.as_ptr().cast::<c_void>() };
        unsafe {
            AudioUnitSetProperty(
                self.unit,
                kAudioUnitProperty_SetRenderCallback,
                kAudioUnitScope_Input,
                INPUT_BUS,
                (&raw const callback).cast::<c_void>(),
                size_of_u32::<AURenderCallbackStruct>(),
            )
        }
    }

    pub(super) fn set_property<T>(&self, id: AudioUnitPropertyID, scope: AudioUnitScope, value: &T) -> OsStatus {
        write(self.unit, id, scope, value)
    }

    fn get_property<T>(&self, id: AudioUnitPropertyID, value: &mut T) -> OsStatus {
        read(self.unit, id, value)
    }

    fn seconds_of(&self, id: AudioUnitPropertyID) -> f64 {
        let mut seconds = 0.0_f64;
        if self.get_property(id, &mut seconds) == NO_ERROR { seconds } else { 0.0 }
    }

    fn send(&self, notes: &[NoteAt], frames: usize) {
        for note in notes {
            let (status, data1, data2) = midi_of(note.event);
            let _an_effect_takes_no_notes =
                unsafe { MusicDeviceMIDIEvent(self.unit, status, data1, data2, offset_within(note.frame, frames)) };
        }
    }

    fn time_stamp(&self) -> AudioTimeStamp {
        let mut stamp: AudioTimeStamp = unsafe { zeroed() };
        stamp.mSampleTime = self.sample_time;
        stamp.mFlags = AudioTimeStampFlags::SampleTimeValid;
        stamp
    }

    fn rendered_into_channels(&mut self, frames: usize) -> bool {
        let byte_size = byte_size_of(frames);
        self.list = stereo_list(&mut self.left, &mut self.right, byte_size);
        let stamp = self.time_stamp();
        let mut flags = AudioUnitRenderActionFlags(0);
        let status = unsafe {
            AudioUnitRender(
                self.unit,
                &mut flags,
                NonNull::from(&stamp),
                OUTPUT_BUS,
                u32::try_from(frames).unwrap_or(u32::MAX),
                NonNull::from(&mut self.list).cast::<AudioBufferList>(),
            )
        };
        rendered_whole(status, &self.list, byte_size)
    }

    pub fn clock(&self) -> &Clock {
        self.instance.clock()
    }

    pub fn takes_saws_clock(&self) -> bool {
        let mut given: HostCallbackInfo = unsafe { zeroed() };
        self.get_property(kAudioUnitProperty_HostCallbacks, &mut given) == NO_ERROR && given.hostUserData == callbacks_for(self.clock()).hostUserData
    }

    fn channel(&self, which: usize, frames: usize) -> &[f32] {
        unsafe { slice::from_raw_parts(self.list.buffers[which].mData.cast::<f32>(), frames) }
    }
}

impl Plugin for AudioUnitPlugin {
    fn render(&mut self, notes: &[NoteAt], audio: &mut [Frame]) {
        let frames = audio.len();
        if frames == 0 || frames > self.most_frames {
            self.scheduled.given_to(self.unit, 0);
            audio.fill(Frame::SILENCE);
            return;
        }
        self.send(notes, frames);
        self.scheduled.given_to(self.unit, frames);
        if self.takes_audio_in {
            unsafe { self.audio_in.as_mut() }.take(audio);
        }
        if self.rendered_into_channels(frames) {
            interleave(self.channel(0, frames), self.channel(1, frames), audio);
        } else {
            audio.fill(Frame::SILENCE);
        }
        self.sample_time += frames as f64;
        self.instance.clock().rendered(frames);
    }

    fn told(&mut self, now: Transport) {
        self.instance.clock().tell(now);
    }

    fn schedule(&mut self, turns: &[TurnAt]) {
        self.scheduled.hold(turns);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        state_of(self.unit)
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        set_state_of(self.unit, state)
    }

    fn latency_frames(&self) -> u32 {
        frames_of(self.seconds_of(kAudioUnitProperty_Latency), self.sample_rate)
    }

    fn tail_frames(&self) -> u32 {
        frames_of(self.seconds_of(kAudioUnitProperty_TailTime), self.sample_rate)
    }

    fn reset(&mut self) {
        let _a_reset_has_nothing_to_report = unsafe { AudioUnitReset(self.unit, kAudioUnitScope_Global, FIRST_ELEMENT) };
    }

    fn open_window(&mut self, title: &str) -> Result<(), Refused> {
        self.instance.open_window(title)
    }

    fn close_window(&mut self) {
        self.instance.close_window();
    }

    fn edits(&mut self) -> Vec<Edit> {
        self.instance.edits()
    }

    fn alongside(&mut self) -> Option<Box<dyn Alongside>> {
        Some(Box::new(AudioUnitAlongside(Arc::clone(&self.instance))))
    }

    fn parameters(&self) -> Vec<Parameter> {
        parameters(self.unit)
    }

    fn turn_parameter(&mut self, id: u32, value: f32) -> Result<(), Refused> {
        succeeded(turned(self.unit, id, value), "turn a parameter")
    }
}

impl Probed for AudioUnitPlugin {
    fn presets(&self) -> Vec<Preset> {
        factory_presets(self.unit)
    }

    fn pick_preset(&mut self, number: i32) -> Result<(), Refused> {
        let presets = self.presets();
        let preset = preset_numbered(&presets, number)?;
        succeeded(picked(self.unit, preset), "take this sound")
    }

    fn present_preset(&self) -> Option<Preset> {
        present_preset(self.unit)
    }

    fn set_parameter(&mut self, id: u32, value: f32) -> Result<(), Refused> {
        succeeded(
            unsafe { AudioUnitSetParameter(self.unit, id, kAudioUnitScope_Global, FIRST_ELEMENT, value, IMMEDIATELY) },
            "set a parameter",
        )
    }

    fn change_program(&mut self, program: u8) -> Result<(), Refused> {
        let (status, data1, data2) = program_change_of(program);
        succeeded(unsafe { MusicDeviceMIDIEvent(self.unit, status, data1, data2, IMMEDIATELY) }, "take a program change")
    }
}

impl Alongside for AudioUnitAlongside {
    fn state(&self) -> Result<Vec<u8>, Refused> {
        state_of(self.0.unit())
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        set_state_of(self.0.unit(), state)
    }

    fn open_window(&mut self, title: &str) -> Result<(), Refused> {
        self.0.open_window(title)
    }

    fn close_window(&mut self) {
        self.0.close_window();
    }

    fn edits(&mut self) -> Vec<Edit> {
        self.0.edits()
    }

    fn controls(&self) -> Vec<Parameter> {
        parameters(self.0.unit())
    }

    fn turn_control(&mut self, id: u32, value: f32) -> Result<(), Refused> {
        succeeded(turned(self.0.unit(), id, value), "turn a parameter")
    }
}

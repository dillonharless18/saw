use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use objc2_audio_toolbox::{HostCallbackInfo, kAudioUnitProperty_HostCallbacks, kAudioUnitScope_Global};

use super::property::{NO_ERROR, OsStatus};
use super::unit::AudioUnitPlugin;
use crate::host_time::{Asked, Position, Song, position};
use crate::plugin::Refused;

type Boolean = u8;

const NOT_TOLD: OsStatus = -1;

pub struct Clock {
    song: Song,
    sample: AtomicU64,
    playing: AtomicBool,
    changed: AtomicBool,
    beat_and_tempo: AtomicU64,
    musical_time: AtomicU64,
    transport: AtomicU64,
    transport_2: AtomicU64,
}

impl Clock {
    pub fn new(song: Song) -> Clock {
        Clock {
            song,
            sample: AtomicU64::new(0),
            playing: AtomicBool::new(false),
            changed: AtomicBool::new(false),
            beat_and_tempo: AtomicU64::new(0),
            musical_time: AtomicU64::new(0),
            transport: AtomicU64::new(0),
            transport_2: AtomicU64::new(0),
        }
    }

    pub fn play_from_the_start(&self) {
        self.sample.store(0, Ordering::Relaxed);
        self.playing.store(true, Ordering::Release);
        self.changed.store(true, Ordering::Release);
    }

    pub fn advance(&self, frames: usize) {
        if self.playing.load(Ordering::Relaxed) {
            self.sample.fetch_add(frames as u64, Ordering::Relaxed);
        }
    }

    pub fn asked(&self) -> Asked {
        Asked {
            beat_and_tempo: self.beat_and_tempo.load(Ordering::Relaxed),
            musical_time: self.musical_time.load(Ordering::Relaxed),
            transport: self.transport.load(Ordering::Relaxed),
            transport_2: self.transport_2.load(Ordering::Relaxed),
        }
    }

    fn now(&self) -> Position {
        position(self.song, self.sample.load(Ordering::Relaxed) as f64)
    }

    fn playing(&self) -> Boolean {
        Boolean::from(self.playing.load(Ordering::Acquire))
    }

    fn changed_since_last_asked(&self) -> Boolean {
        Boolean::from(self.changed.swap(false, Ordering::AcqRel))
    }
}

unsafe fn clock(user_data: *mut c_void) -> Option<&'static Clock> {
    unsafe { user_data.cast::<Clock>().as_ref() }
}

unsafe fn put<T>(at: *mut T, value: T) {
    if let Some(at) = unsafe { at.as_mut() } {
        *at = value;
    }
}

unsafe extern "C-unwind" fn beat_and_tempo(user_data: *mut c_void, beat: *mut f64, tempo: *mut f64) -> OsStatus {
    let Some(clock) = (unsafe { clock(user_data) }) else { return NOT_TOLD };
    clock.beat_and_tempo.fetch_add(1, Ordering::Relaxed);
    let now = clock.now();
    unsafe {
        put(beat, now.beat);
        put(tempo, now.tempo);
    }
    NO_ERROR
}

unsafe extern "C-unwind" fn musical_time(
    user_data: *mut c_void,
    to_next_beat: *mut u32,
    beats_a_bar: *mut f32,
    note_value: *mut u32,
    bar_downbeat: *mut f64,
) -> OsStatus {
    let Some(clock) = (unsafe { clock(user_data) }) else { return NOT_TOLD };
    clock.musical_time.fetch_add(1, Ordering::Relaxed);
    let now = clock.now();
    unsafe {
        put(to_next_beat, now.samples_to_next_beat);
        put(beats_a_bar, now.beats_a_bar as f32);
        put(note_value, now.note_value);
        put(bar_downbeat, now.bar_downbeat);
    }
    NO_ERROR
}

unsafe extern "C-unwind" fn transport(
    user_data: *mut c_void,
    playing: *mut Boolean,
    changed: *mut Boolean,
    sample: *mut f64,
    cycling: *mut Boolean,
    cycle_start: *mut f64,
    cycle_end: *mut f64,
) -> OsStatus {
    let Some(clock) = (unsafe { clock(user_data) }) else { return NOT_TOLD };
    clock.transport.fetch_add(1, Ordering::Relaxed);
    unsafe { told_transport(clock, playing, changed, sample, cycling, cycle_start, cycle_end) }
    NO_ERROR
}

unsafe extern "C-unwind" fn transport_2(
    user_data: *mut c_void,
    playing: *mut Boolean,
    recording: *mut Boolean,
    changed: *mut Boolean,
    sample: *mut f64,
    cycling: *mut Boolean,
    cycle_start: *mut f64,
    cycle_end: *mut f64,
) -> OsStatus {
    let Some(clock) = (unsafe { clock(user_data) }) else { return NOT_TOLD };
    clock.transport_2.fetch_add(1, Ordering::Relaxed);
    unsafe {
        put(recording, 0);
        told_transport(clock, playing, changed, sample, cycling, cycle_start, cycle_end);
    }
    NO_ERROR
}

unsafe fn told_transport(
    clock: &Clock,
    playing: *mut Boolean,
    changed: *mut Boolean,
    sample: *mut f64,
    cycling: *mut Boolean,
    cycle_start: *mut f64,
    cycle_end: *mut f64,
) {
    unsafe {
        put(playing, clock.playing());
        put(changed, clock.changed_since_last_asked());
        put(sample, clock.now().sample);
        put(cycling, 0);
        put(cycle_start, 0.0);
        put(cycle_end, 0.0);
    }
}

pub fn callbacks_for(clock: &'static Clock) -> HostCallbackInfo {
    HostCallbackInfo {
        hostUserData: std::ptr::from_ref(clock).cast_mut().cast::<c_void>(),
        beatAndTempoProc: Some(beat_and_tempo),
        musicalTimeLocationProc: Some(musical_time),
        transportStateProc: Some(transport),
        transportStateProc2: Some(transport_2),
    }
}

impl AudioUnitPlugin {
    pub fn tell_time(&mut self, clock: &'static Clock) -> Result<(), Refused> {
        let status = self.set_property(kAudioUnitProperty_HostCallbacks, kAudioUnitScope_Global, &callbacks_for(clock));
        if status == NO_ERROR {
            Ok(())
        } else {
            Err(Refused(format!("the Audio Unit refused the host's clock (OSStatus {status})")))
        }
    }
}

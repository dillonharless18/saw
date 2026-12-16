use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use objc2_audio_toolbox::HostCallbackInfo;

use super::property::{NO_ERROR, OsStatus};
use crate::host_time::{Asked, HeldTransport, Transport, cycle_in_beats, jumped, played_on, position};

type Boolean = u8;

const NOT_TOLD: OsStatus = -1;
const NOT_RECORDING: Boolean = 0;

pub struct Clock {
    sample_rate: u32,
    told: HeldTransport,
    expected: HeldTransport,
    rendered_before: AtomicBool,
    changed: AtomicBool,
    beat_and_tempo: AtomicU64,
    musical_time: AtomicU64,
    transport: AtomicU64,
    transport_2: AtomicU64,
}

impl Clock {
    pub fn new(sample_rate: u32) -> Clock {
        Clock {
            sample_rate,
            told: HeldTransport::holding(Transport::STOPPED),
            expected: HeldTransport::holding(Transport::STOPPED),
            rendered_before: AtomicBool::new(false),
            changed: AtomicBool::new(false),
            beat_and_tempo: AtomicU64::new(0),
            musical_time: AtomicU64::new(0),
            transport: AtomicU64::new(0),
            transport_2: AtomicU64::new(0),
        }
    }

    pub fn tell(&self, now: Transport) {
        let expected = self.rendered_before.load(Ordering::Relaxed).then(|| self.expected.load());
        if jumped(expected, &now) {
            self.changed.store(true, Ordering::Relaxed);
        }
        self.told.store(now);
    }

    pub fn rendered(&self, frames: usize) {
        self.expected.store(played_on(self.told.load(), frames));
        self.rendered_before.store(true, Ordering::Relaxed);
    }

    pub fn told(&self) -> Transport {
        self.told.load()
    }

    pub fn asked(&self) -> Asked {
        Asked {
            beat_and_tempo: self.beat_and_tempo.load(Ordering::Relaxed),
            musical_time: self.musical_time.load(Ordering::Relaxed),
            transport: self.transport.load(Ordering::Relaxed),
            transport_2: self.transport_2.load(Ordering::Relaxed),
        }
    }

    fn changed_since_last_asked(&self) -> Boolean {
        Boolean::from(self.changed.swap(false, Ordering::Relaxed))
    }
}

unsafe fn clock<'a>(user_data: *mut c_void) -> Option<&'a Clock> {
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
    let now = position(&clock.told(), clock.sample_rate);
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
    let now = position(&clock.told(), clock.sample_rate);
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
    unsafe { told_transport(clock, playing, changed, sample, (cycling, cycle_start, cycle_end)) }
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
        put(recording, NOT_RECORDING);
        told_transport(clock, playing, changed, sample, (cycling, cycle_start, cycle_end));
    }
    NO_ERROR
}

type CycleOut = (*mut Boolean, *mut f64, *mut f64);

unsafe fn told_transport(clock: &Clock, playing: *mut Boolean, changed: *mut Boolean, sample: *mut f64, (cycling, cycle_start, cycle_end): CycleOut) {
    let now = clock.told();
    let (start, end) = cycle_in_beats(&now, clock.sample_rate).unwrap_or((0.0, 0.0));
    unsafe {
        put(playing, Boolean::from(now.playing));
        put(changed, clock.changed_since_last_asked());
        put(sample, now.sample as f64);
        put(cycling, Boolean::from(now.cycle.is_some()));
        put(cycle_start, start);
        put(cycle_end, end);
    }
}

pub fn callbacks_for(clock: &Clock) -> HostCallbackInfo {
    HostCallbackInfo {
        hostUserData: std::ptr::from_ref(clock).cast_mut().cast::<c_void>(),
        beatAndTempoProc: Some(beat_and_tempo),
        musicalTimeLocationProc: Some(musical_time),
        transportStateProc: Some(transport),
        transportStateProc2: Some(transport_2),
    }
}

use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use objc2_audio_toolbox::{AudioComponentInstanceDispose, AudioUnit, AudioUnitUninitialize};

use super::audio_in::AudioIn;
use super::host_time::Clock;
use super::listening::Listening;
use super::window::Window;
use crate::plugin::Refused;
use crate::steps::Edit;

#[derive(Default)]
struct Seen {
    window: Option<Window>,
    listening: Option<Listening>,
}

unsafe impl Send for Seen {}

pub(super) struct Instance {
    unit: AudioUnit,
    audio_in: NonNull<AudioIn>,
    initialised: AtomicBool,
    seen: Mutex<Seen>,
    clock: Box<Clock>,
}

unsafe impl Send for Instance {}
unsafe impl Sync for Instance {}

impl Instance {
    pub(super) fn new(unit: AudioUnit, audio_in: NonNull<AudioIn>, clock: Clock) -> Instance {
        Instance { unit, audio_in, initialised: AtomicBool::new(false), seen: Mutex::new(Seen::default()), clock: Box::new(clock) }
    }

    pub(super) fn clock(&self) -> &Clock {
        &self.clock
    }

    pub(super) fn unit(&self) -> AudioUnit {
        self.unit
    }

    pub(super) fn initialised(&self) {
        self.initialised.store(true, Ordering::Release);
    }

    pub(super) fn listened_to_on_this_thread(&self) {
        self.seen().listening = Listening::on_this_thread(self.unit);
    }

    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn open_window(&self, title: &str) -> Result<(), Refused> {
        let mut seen = self.seen();
        match &seen.window {
            Some(window) => window.shown_again(),
            None => {
                seen.window = Some(Window::opened(self.unit, title)?);
                Ok(())
            }
        }
    }

    pub(super) fn close_window(&self) {
        self.seen().window = None;
    }

    pub(super) fn edits(&self) -> Vec<Edit> {
        self.seen().listening.as_ref().map(Listening::edits).unwrap_or_default()
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        *self.seen() = Seen::default();
        if self.initialised.load(Ordering::Acquire) {
            let _an_ending_has_nothing_to_report = unsafe { AudioUnitUninitialize(self.unit) };
        }
        let _a_disposal_has_nothing_to_report = unsafe { AudioComponentInstanceDispose(self.unit) };
        drop(unsafe { Box::from_raw(self.audio_in.as_ptr()) });
    }
}

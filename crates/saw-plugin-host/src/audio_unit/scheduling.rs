use objc2_audio_toolbox::{AUParameterEventType, AudioUnit, kAudioUnitScope_Global};

use super::codes::offset_within;
use super::property::{FIRST_ELEMENT, OsStatus};
use crate::plugin::{MOST_TURNS, TurnAt};

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
struct ParameterEvent {
    scope: u32,
    element: u32,
    parameter: u32,
    event_type: AUParameterEventType,
    buffer_offset: u32,
    value: f32,
    rest_of_the_ramps_room: [u32; 2],
}

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioUnitScheduleParameters(unit: AudioUnit, events: *const ParameterEvent, count: u32) -> OsStatus;
}

const NO_EVENT: ParameterEvent = ParameterEvent {
    scope: kAudioUnitScope_Global,
    element: FIRST_ELEMENT,
    parameter: 0,
    event_type: AUParameterEventType::ParameterEvent_Immediate,
    buffer_offset: 0,
    value: 0.0,
    rest_of_the_ramps_room: [0; 2],
};

fn stepped_to(turn: &TurnAt) -> ParameterEvent {
    ParameterEvent { parameter: turn.control, buffer_offset: turn.frame, value: turn.value, ..NO_EVENT }
}

pub(super) struct Scheduled {
    events: Box<[ParameterEvent; MOST_TURNS]>,
    count: usize,
}

impl Scheduled {
    pub(super) fn none() -> Scheduled {
        Scheduled { events: Box::new([NO_EVENT; MOST_TURNS]), count: 0 }
    }

    pub(super) fn hold(&mut self, turns: &[TurnAt]) {
        self.count = turns.len().min(MOST_TURNS);
        for (event, turn) in self.events.iter_mut().zip(&turns[..self.count]) {
            *event = stepped_to(turn);
        }
    }

    pub(super) fn given_to(&mut self, unit: AudioUnit, frames: usize) {
        let held = &mut self.events[..self.count];
        self.count = 0;
        if held.is_empty() || frames == 0 {
            return;
        }
        for event in held.iter_mut() {
            event.buffer_offset = offset_within(event.buffer_offset, frames);
        }
        let count = u32::try_from(held.len()).unwrap_or(u32::MAX);
        let _a_knob_it_will_not_take_keeps_its_value = unsafe { AudioUnitScheduleParameters(unit, held.as_ptr(), count) };
    }
}

#[cfg(test)]
mod tests {
    use std::mem::{offset_of, size_of};

    use super::*;

    #[test]
    fn an_event_is_laid_out_as_apples_with_the_immediate_values_first_in_the_union() {
        assert_eq!(size_of::<ParameterEvent>(), 32);
        assert_eq!(offset_of!(ParameterEvent, event_type), 12);
        assert_eq!(offset_of!(ParameterEvent, buffer_offset), 16);
        assert_eq!(offset_of!(ParameterEvent, value), 20);
    }

    #[test]
    fn every_turn_is_a_step_at_its_frame_and_never_a_ramp() {
        let mut scheduled = Scheduled::none();
        scheduled.hold(&[TurnAt { frame: 64, control: 3, value: 800.0 }]);
        assert_eq!(scheduled.count, 1);
        assert_eq!(scheduled.events[0], ParameterEvent { parameter: 3, buffer_offset: 64, value: 800.0, ..NO_EVENT });
        assert_eq!(scheduled.events[0].event_type, AUParameterEventType::ParameterEvent_Immediate);
    }
}

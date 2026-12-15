use crate::frame_curve::FrameCurve;
use crate::gains::Gains;
use crate::pan::{Pan, PanLaw};
use crate::solos::Switches;
use crate::strips::NOTHING_SENT;
use crate::{SILENT, sent_of_the_value};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StripMix {
    pub level: f32,
    pub volume: FrameCurve,
    pub law: PanLaw,
    pub panning: Gains,
    pub pan: FrameCurve,
    pub send: f32,
    pub reverb_send: FrameCurve,
    pub switches: Switches,
    pub heard: bool,
}

pub(crate) struct StripCurves {
    pub volume: FrameCurve,
    pub pan: FrameCurve,
    pub reverb_send: FrameCurve,
}

impl StripMix {
    pub fn panned(level: f32, law: PanLaw, pan: Pan) -> StripMix {
        StripMix {
            level,
            volume: FrameCurve::NONE,
            law,
            panning: law.gains(pan),
            pan: FrameCurve::NONE,
            send: NOTHING_SENT,
            reverb_send: FrameCurve::NONE,
            switches: Switches { muted: false, soloed: false },
            heard: true,
        }
    }

    pub fn switched(self, switches: Switches) -> StripMix {
        StripMix { switches, ..self }
    }

    pub fn heard_through_the_solos(self, heard: bool) -> StripMix {
        StripMix { heard, ..self }
    }

    pub fn following(self, curves: StripCurves) -> StripMix {
        StripMix { volume: curves.volume, pan: curves.pan, reverb_send: curves.reverb_send, ..self }
    }

    pub fn sending(self, send: f32) -> StripMix {
        StripMix { send, ..self }
    }

    pub fn dry(self) -> StripMix {
        StripMix { send: NOTHING_SENT, reverb_send: FrameCurve::NONE, ..self }
    }

    pub fn only_sending(self) -> StripMix {
        StripMix { panning: Gains::SILENT, pan: FrameCurve::NONE, ..self }
    }

    pub fn level_at(&self, frame: u64) -> f32 {
        if !self.heard {
            return SILENT;
        }
        self.volume.value_at(frame).map_or(self.level, saw_core::level_of_the_fader)
    }

    fn panning_at(&self, frame: u64) -> Gains {
        self.pan.value_at(frame).map_or(self.panning, |value| self.law.gains(Pan::of_the_value(value)))
    }

    fn send_at(&self, frame: u64) -> f32 {
        self.reverb_send.value_at(frame).map_or(self.send, sent_of_the_value)
    }

    pub fn is_silent_throughout(&self) -> bool {
        !self.heard || (self.volume.is_none() && self.level == SILENT)
    }

    pub fn gains_at(&self, frame: u64) -> Gains {
        self.panning_at(frame) * self.level_at(frame)
    }

    pub fn sent_at(&self, frame: u64) -> f32 {
        self.level_at(frame) * self.send_at(frame)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TrackMix {
    pub track: u32,
    pub bus: Option<u32>,
    pub strip: StripMix,
}

impl TrackMix {
    #[cfg(test)]
    pub fn centred(track: u32, level: f32, law: PanLaw) -> TrackMix {
        TrackMix { track, bus: None, strip: StripMix::panned(level, law, Pan::CENTRE) }
    }

    pub fn with_strip(self, change: impl FnOnce(StripMix) -> StripMix) -> TrackMix {
        TrackMix { strip: change(self.strip), ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: f32 = 0.5;

    fn at_half_sending_half() -> StripMix {
        StripMix::panned(HALF, PanLaw::ConstantPower, Pan::CENTRE).sending(HALF)
    }

    #[test]
    fn a_strip_the_solos_leave_heard_is_at_its_level_and_one_they_silence_is_silent_and_sends_nothing() {
        let heard = at_half_sending_half();
        assert_eq!((heard.level_at(0), heard.sent_at(0)), (HALF, HALF * HALF));
        assert!(!heard.is_silent_throughout());
        let silenced = at_half_sending_half().heard_through_the_solos(false);
        assert_eq!((silenced.level_at(0), silenced.sent_at(0), silenced.gains_at(0)), (SILENT, 0.0, Gains::SILENT));
        assert!(silenced.is_silent_throughout());
    }

    #[test]
    fn a_strip_keeps_its_mute_and_solo_as_switched() {
        let switches = Switches { muted: true, soloed: true };
        assert_eq!(at_half_sending_half().switched(switches).switches, switches);
    }
}

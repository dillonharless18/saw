use crate::frame_curve::FrameCurve;
use crate::gains::Gains;
use crate::pan::{Pan, PanLaw};
use crate::solos::Switches;
use crate::SILENT;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StripMix {
    pub level: f32,
    pub volume: FrameCurve,
    pub law: PanLaw,
    pub panning: Gains,
    pub pan: FrameCurve,
    pub switches: Switches,
    pub heard: bool,
}

pub(crate) struct StripCurves {
    pub volume: FrameCurve,
    pub pan: FrameCurve,
}

impl StripMix {
    pub fn panned(level: f32, law: PanLaw, pan: Pan) -> StripMix {
        StripMix {
            level,
            volume: FrameCurve::NONE,
            law,
            panning: law.gains(pan),
            pan: FrameCurve::NONE,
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
        StripMix { volume: curves.volume, pan: curves.pan, ..self }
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

    pub fn is_silent_throughout(&self) -> bool {
        !self.heard || (self.volume.is_none() && self.level == SILENT)
    }

    pub fn gains_at(&self, frame: u64) -> Gains {
        self.panning_at(frame) * self.level_at(frame)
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

    fn at_half() -> StripMix {
        StripMix::panned(HALF, PanLaw::ConstantPower, Pan::CENTRE)
    }

    #[test]
    fn a_strip_the_solos_leave_heard_is_at_its_level_and_one_they_silence_is_silent() {
        let heard = at_half();
        assert_eq!(heard.level_at(0), HALF);
        assert!(!heard.is_silent_throughout());
        let silenced = at_half().heard_through_the_solos(false);
        assert_eq!((silenced.level_at(0), silenced.gains_at(0)), (SILENT, Gains::SILENT));
        assert!(silenced.is_silent_throughout());
    }

    #[test]
    fn a_strip_keeps_its_mute_and_solo_as_switched() {
        let switches = Switches { muted: true, soloed: true };
        assert_eq!(at_half().switched(switches).switches, switches);
    }
}

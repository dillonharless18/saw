use crate::gains::Gains;
use crate::heading::{Destination, Heading};
use crate::route::Route;
use crate::stereo::Stereo;
use crate::strips::{NOTHING_SENT, StripLevels};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Owed {
    pub by: usize,
    pub at: usize,
    pub rendered_at: usize,
    pub to: OwedTo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OwedTo {
    Chain(usize),
    Strip { route: Route, levels: StripLevels, besides: Stereo },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SettledOnAStrip {
    pub headed: [(Destination, Stereo); 2],
    pub sent: f32,
    pub metered: Option<(usize, Stereo)>,
}

impl OwedTo {
    pub fn to_the_leftover(gains: Gains) -> OwedTo {
        OwedTo::Strip { route: Route::Leftover(gains), levels: StripLevels { gains, send: NOTHING_SENT, heading: Heading::TO_THE_MASTER }, besides: Stereo::SILENCE }
    }
}

pub fn owed_to(route: Route, chain_of_slot: &[Option<usize>], on_the_strip: impl Fn(usize) -> (StripLevels, Stereo)) -> OwedTo {
    match route {
        Route::Track(slot) => match chain_of_slot.get(slot).copied().flatten() {
            Some(chain) => OwedTo::Chain(chain),
            None => {
                let (levels, besides) = on_the_strip(slot);
                OwedTo::Strip { route, levels, besides }
            }
        },
        Route::Leftover(gains) => OwedTo::to_the_leftover(gains),
    }
}

pub fn settled_on_a_strip(route: Route, levels: StripLevels, besides: Stereo, played: Stereo) -> SettledOnAStrip {
    let metered = match route {
        Route::Track(slot) => Some((slot, levels.heard(besides + played))),
        Route::Leftover(_) => None,
    };
    SettledOnAStrip { headed: levels.headed(played), sent: levels.sent(played), metered }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BESIDES: Stereo = Stereo { left: 0.25, right: -0.5 };
    const PLAYED: Stereo = Stereo { left: 0.5, right: 0.25 };
    const LEVELS: StripLevels = StripLevels { gains: Gains { left: 0.5, right: 1.0 }, send: 0.5, heading: Heading::TO_THE_MASTER };

    #[test]
    fn a_sample_routed_to_a_strip_with_a_chain_is_owed_to_the_chain_and_one_without_to_the_strip_at_its_levels() {
        let chain_of_slot = [None, Some(4), None];
        let on_the_strip = |slot: usize| (LEVELS, BESIDES * slot as f32);

        assert_eq!(owed_to(Route::Track(1), &chain_of_slot, on_the_strip), OwedTo::Chain(4));
        assert_eq!(owed_to(Route::Track(2), &chain_of_slot, on_the_strip), OwedTo::Strip { route: Route::Track(2), levels: LEVELS, besides: BESIDES * 2.0 });
        assert_eq!(owed_to(Route::Leftover(Gains::UNITY), &chain_of_slot, on_the_strip), OwedTo::to_the_leftover(Gains::UNITY));
    }

    #[test]
    fn a_sample_owed_to_a_track_strip_is_heard_and_sent_at_that_frames_levels_and_metered_with_what_else_the_strip_had() {
        let settled = settled_on_a_strip(Route::Track(3), LEVELS, BESIDES, PLAYED);

        assert_eq!(settled.headed, LEVELS.headed(PLAYED));
        assert_eq!(settled.sent, LEVELS.sent(PLAYED));
        assert_eq!(settled.metered, Some((3, LEVELS.heard(BESIDES + PLAYED))));
    }

    #[test]
    fn a_sample_owed_to_the_leftover_is_heard_at_its_gains_on_the_master_unsent_and_unmetered() {
        let gains = Gains::both(0.5);
        let OwedTo::Strip { route, levels, besides } = OwedTo::to_the_leftover(gains) else { unreachable!() };

        let settled = settled_on_a_strip(route, levels, besides, PLAYED);

        let heard: Stereo = settled.headed.iter().filter(|(to, _)| *to == Destination::Master).map(|(_, heard)| *heard).sum();
        assert_eq!(heard, PLAYED * gains);
        assert_eq!(settled.sent, 0.0);
        assert_eq!(settled.metered, None);
    }
}

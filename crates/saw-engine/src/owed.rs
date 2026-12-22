use crate::gains::Gains;
use crate::heading::{Destination, Heading};
use crate::route::{Route, SentAs};
use crate::stereo::Stereo;
use crate::strips::StripLevels;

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
    pub metered: Option<(usize, Stereo)>,
}

impl OwedTo {
    pub fn to_the_leftover(gains: Gains, sent_as: SentAs) -> OwedTo {
        OwedTo::Strip { route: Route::Leftover(gains, sent_as), levels: StripLevels { gains, heading: Heading::TO_THE_MASTER }, besides: Stereo::SILENCE }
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
        Route::Leftover(gains, sent_as) => OwedTo::to_the_leftover(gains, sent_as),
    }
}

pub fn kept_and_handed_back(held: Vec<Owed>, given: Vec<Owed>) -> (Vec<Owed>, Vec<Owed>) {
    if given.capacity() <= held.capacity() {
        return (held, given);
    }
    let mut kept = given;
    kept.extend_from_slice(&held);
    (kept, held)
}

pub fn settled_on_a_strip(route: Route, levels: StripLevels, besides: Stereo, played: Stereo) -> SettledOnAStrip {
    let metered = match route {
        Route::Track(slot) => Some((slot, levels.heard(besides + played))),
        Route::Leftover(..) => None,
    };
    SettledOnAStrip { headed: levels.headed(played), metered }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BESIDES: Stereo = Stereo { left: 0.25, right: -0.5 };
    const PLAYED: Stereo = Stereo { left: 0.5, right: 0.25 };
    const LEVELS: StripLevels = StripLevels { gains: Gains { left: 0.5, right: 1.0 }, heading: Heading::TO_THE_MASTER };

    const A_DEBT: Owed = Owed { by: 2, at: 5, rendered_at: 5, to: OwedTo::Chain(1) };

    #[test]
    fn a_larger_room_given_for_the_owed_is_kept_with_the_debts_held_and_the_old_room_handed_back() {
        let held = vec![A_DEBT];
        let given: Vec<Owed> = Vec::with_capacity(held.capacity() + 4);
        let (held_room, given_room) = (held.as_ptr(), given.as_ptr());

        let (kept, handed_back) = kept_and_handed_back(held, given);

        assert_eq!(kept, [A_DEBT]);
        assert_eq!(kept.as_ptr(), given_room, "the room given is kept");
        assert_eq!(handed_back.as_ptr(), held_room, "the room held is handed back");
    }

    #[test]
    fn a_room_given_for_the_owed_no_larger_than_the_one_held_is_handed_straight_back() {
        let mut held = Vec::with_capacity(8);
        held.push(A_DEBT);
        let given: Vec<Owed> = Vec::with_capacity(held.capacity());
        let (held_room, given_room) = (held.as_ptr(), given.as_ptr());

        let (kept, handed_back) = kept_and_handed_back(held, given);

        assert_eq!(kept, [A_DEBT]);
        assert_eq!(kept.as_ptr(), held_room, "the room held is kept");
        assert_eq!(handed_back.as_ptr(), given_room, "the room given is handed back");
    }

    #[test]
    fn a_sample_routed_to_a_strip_with_a_chain_is_owed_to_the_chain_and_one_without_to_the_strip_at_its_levels() {
        let chain_of_slot = [None, Some(4), None];
        let on_the_strip = |slot: usize| (LEVELS, BESIDES * slot as f32);

        assert_eq!(owed_to(Route::Track(1), &chain_of_slot, on_the_strip), OwedTo::Chain(4));
        assert_eq!(owed_to(Route::Track(2), &chain_of_slot, on_the_strip), OwedTo::Strip { route: Route::Track(2), levels: LEVELS, besides: BESIDES * 2.0 });
        assert_eq!(owed_to(Route::AS_HEARD, &chain_of_slot, on_the_strip), OwedTo::to_the_leftover(Gains::UNITY, SentAs::Nowhere));
    }

    #[test]
    fn a_sample_owed_to_a_track_strip_is_heard_at_that_frames_levels_and_metered_with_what_else_the_strip_had() {
        let settled = settled_on_a_strip(Route::Track(3), LEVELS, BESIDES, PLAYED);

        assert_eq!(settled.headed, LEVELS.headed(PLAYED));
        assert_eq!(settled.metered, Some((3, LEVELS.heard(BESIDES + PLAYED))));
    }

    #[test]
    fn a_sample_owed_to_the_leftover_is_heard_at_its_gains_on_the_master_and_unmetered() {
        let gains = Gains::both(0.5);
        let OwedTo::Strip { route, levels, besides } = OwedTo::to_the_leftover(gains, SentAs::Nowhere) else { unreachable!() };

        let settled = settled_on_a_strip(route, levels, besides, PLAYED);

        let heard: Stereo = settled.headed.iter().filter(|(to, _)| *to == Destination::Master).map(|(_, heard)| *heard).sum();
        assert_eq!(heard, PLAYED * gains);
        assert_eq!(settled.metered, None);
    }
}

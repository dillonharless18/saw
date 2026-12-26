use crate::heading::Destination;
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
    Strip { slot: usize, levels: StripLevels, besides: Stereo },
    Leftover { levels: StripLevels, sent_as: SentAs },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnAStrip {
    pub route: Route,
    pub levels: StripLevels,
    pub besides: Stereo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SettledOnAStrip {
    pub headed: [(Destination, Stereo); 2],
    pub metered: Option<(usize, Stereo)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Settling {
    Chain(usize),
    Strip(OnAStrip),
}

impl OwedTo {
    pub fn settled_by(self) -> Settling {
        match self {
            OwedTo::Chain(chain) => Settling::Chain(chain),
            OwedTo::Strip { slot, levels, besides } => Settling::Strip(OnAStrip { route: Route::Track(slot), levels, besides }),
            OwedTo::Leftover { levels, sent_as } => Settling::Strip(OnAStrip { route: Route::Leftover(levels, sent_as), levels, besides: Stereo::SILENCE }),
        }
    }
}

pub fn owed_to(route: Route, chain_of_slot: &[Option<usize>], on_the_strip: impl Fn(usize) -> (StripLevels, Stereo)) -> OwedTo {
    match route {
        Route::Track(slot) => match chain_of_slot.get(slot).copied().flatten() {
            Some(chain) => OwedTo::Chain(chain),
            None => {
                let (levels, besides) = on_the_strip(slot);
                OwedTo::Strip { slot, levels, besides }
            }
        },
        Route::Leftover(levels, sent_as) => OwedTo::Leftover { levels, sent_as },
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

pub fn settled_on_a_strip(OnAStrip { route, levels, besides }: OnAStrip, played: Stereo) -> SettledOnAStrip {
    let metered = match route {
        Route::Track(slot) => Some((slot, levels.heard(besides + played))),
        Route::Leftover(..) => None,
    };
    SettledOnAStrip { headed: levels.headed(played), metered }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gains::Gains;
    use crate::heading::Heading;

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
        assert_eq!(owed_to(Route::Track(2), &chain_of_slot, on_the_strip), OwedTo::Strip { slot: 2, levels: LEVELS, besides: BESIDES * 2.0 });
        assert_eq!(owed_to(Route::AS_HEARD, &chain_of_slot, on_the_strip), OwedTo::Leftover { levels: StripLevels::UNITY, sent_as: SentAs::Nowhere });
        assert_eq!(OwedTo::Chain(4).settled_by(), Settling::Chain(4));
    }

    #[test]
    fn a_sample_owed_to_a_track_strip_is_heard_at_that_frames_levels_and_metered_with_what_else_the_strip_had() {
        let on = OnAStrip { route: Route::Track(3), levels: LEVELS, besides: BESIDES };
        assert_eq!(OwedTo::Strip { slot: 3, levels: LEVELS, besides: BESIDES }.settled_by(), Settling::Strip(on));
        let settled = settled_on_a_strip(on, PLAYED);

        assert_eq!(settled.headed, LEVELS.headed(PLAYED));
        assert_eq!(settled.metered, Some((3, LEVELS.heard(BESIDES + PLAYED))));
    }

    #[test]
    fn a_sample_owed_to_the_leftover_is_heard_at_its_gains_where_its_track_headed_and_unmetered() {
        let gains = Gains::both(0.5);
        let on_a_bus = StripLevels { gains, heading: Heading::settled_at(Destination::Bus(3)) };
        let on = OnAStrip { route: Route::Leftover(on_a_bus, SentAs::Nowhere), levels: on_a_bus, besides: Stereo::SILENCE };
        assert_eq!(OwedTo::Leftover { levels: on_a_bus, sent_as: SentAs::Nowhere }.settled_by(), Settling::Strip(on));

        let settled = settled_on_a_strip(on, PLAYED);

        let heard_at = |at: Destination| settled.headed.iter().filter(|(to, _)| *to == at).map(|(_, heard)| *heard).sum::<Stereo>();
        assert_eq!((heard_at(Destination::Bus(3)), heard_at(Destination::Master)), (PLAYED * gains, Stereo::SILENCE));
        assert_eq!(settled.metered, None);
    }
}

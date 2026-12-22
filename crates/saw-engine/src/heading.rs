use crate::gains::glided;
use crate::stereo::Stereo;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    Master,
    Bus(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heading {
    to: Destination,
    from: Destination,
    across: f32,
}

const ARRIVED: f32 = 1.0;
const SET_OFF: f32 = 0.0;

impl Heading {
    pub const TO_THE_MASTER: Heading = Heading::settled_at(Destination::Master);

    pub const fn settled_at(to: Destination) -> Heading {
        Heading { to, from: to, across: ARRIVED }
    }

    pub fn turned_to(self, to: Destination) -> Heading {
        match to {
            _ if to == self.to => self,
            _ if to == self.from => Heading { to, from: self.to, across: ARRIVED - self.across },
            _ => Heading { to, from: self.to, across: SET_OFF },
        }
    }

    pub fn glided(self, glide: f32) -> Heading {
        Heading { across: glided(self.across, ARRIVED, glide), ..self }
    }

    pub fn goes_through(self, bus: usize) -> bool {
        self.to == Destination::Bus(bus) || (self.across < ARRIVED && self.from == Destination::Bus(bus))
    }

    pub fn split(self, signal: Stereo) -> [(Destination, Stereo); 2] {
        self.split_from(|_| signal)
    }

    pub fn split_from(self, signal_for: impl Fn(Destination) -> Stereo) -> [(Destination, Stereo); 2] {
        [(self.to, signal_for(self.to) * self.across), (self.from, signal_for(self.from) * (ARRIVED - self.across))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIGNAL: Stereo = Stereo { left: 0.5, right: -0.25 };
    const GLIDE: f32 = 0.25;

    fn summed_at(parts: [(Destination, Stereo); 2], at: Destination) -> Stereo {
        parts.iter().filter(|(to, _)| *to == at).map(|(_, part)| *part).sum()
    }

    #[test]
    fn a_settled_heading_sends_the_whole_signal_to_its_one_destination() {
        let parts = Heading::settled_at(Destination::Bus(2)).split(SIGNAL);
        assert_eq!(summed_at(parts, Destination::Bus(2)), SIGNAL);
        assert_eq!(summed_at(parts, Destination::Master), Stereo::SILENCE);
    }

    #[test]
    fn turned_to_a_new_destination_the_signal_crosses_over_gliding_and_never_more_or_less_than_whole() {
        let mut heading = Heading::TO_THE_MASTER.turned_to(Destination::Bus(1));
        assert_eq!(summed_at(heading.split(SIGNAL), Destination::Master), SIGNAL);
        let mut last_on_the_bus = 0.0;
        for _ in 0..200 {
            heading = heading.glided(GLIDE);
            let parts = heading.split(SIGNAL);
            let on_the_bus = summed_at(parts, Destination::Bus(1)).left;
            assert!(on_the_bus >= last_on_the_bus);
            assert!((summed_at(parts, Destination::Bus(1)).left + summed_at(parts, Destination::Master).left - SIGNAL.left).abs() < 1e-6);
            last_on_the_bus = on_the_bus;
        }
        assert_eq!(heading, Heading { to: Destination::Bus(1), from: Destination::Master, across: ARRIVED });
        assert_eq!(summed_at(heading.split(SIGNAL), Destination::Bus(1)), SIGNAL);
    }

    #[test]
    fn turned_back_mid_crossing_it_crosses_back_from_where_it_had_reached_with_no_jump() {
        let partway = (0..300).fold(Heading::TO_THE_MASTER.turned_to(Destination::Bus(1)), |heading, _| heading.glided(GLIDE / 100.0));
        let back = partway.turned_to(Destination::Master);
        for at in [Destination::Master, Destination::Bus(1)] {
            assert_eq!(summed_at(back.split(SIGNAL), at), summed_at(partway.split(SIGNAL), at));
        }
        assert_eq!(back.to, Destination::Master);
    }

    #[test]
    fn split_from_a_signal_for_each_destination_each_part_takes_its_own_signal() {
        let crossing = Heading::TO_THE_MASTER.turned_to(Destination::Bus(1)).glided(GLIDE);
        let other = Stereo { left: -1.0, right: 2.0 };
        let parts = crossing.split_from(|to| if to == Destination::Master { other } else { SIGNAL });
        let [(to_the_bus, _), (to_the_master, _)] = crossing.split(SIGNAL);
        assert_eq!(parts[0], (to_the_bus, crossing.split(SIGNAL)[0].1));
        assert_eq!(parts[1], (to_the_master, crossing.split(other)[1].1));
    }

    #[test]
    fn turned_to_where_it_already_goes_nothing_changes() {
        let gliding = Heading::TO_THE_MASTER.turned_to(Destination::Bus(1)).glided(GLIDE);
        assert_eq!(gliding.turned_to(Destination::Bus(1)), gliding);
    }

    #[test]
    fn a_heading_goes_through_its_bus_and_through_the_one_it_leaves_until_it_has_left() {
        let leaving = Heading::settled_at(Destination::Bus(3)).turned_to(Destination::Master);
        assert!(leaving.goes_through(3) && !leaving.goes_through(0));
        let left = (0..200).fold(leaving, |heading, _| heading.glided(GLIDE));
        assert!(!left.goes_through(3));
        assert!(Heading::settled_at(Destination::Bus(0)).goes_through(0));
    }
}

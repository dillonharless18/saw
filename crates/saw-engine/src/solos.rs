#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Switches {
    pub muted: bool,
    pub soloed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TrackSwitches {
    pub switches: Switches,
    pub on_bus: Option<usize>,
}

impl TrackSwitches {
    fn its_bus<'a>(&self, buses: &'a [Switches]) -> Option<&'a Switches> {
        self.on_bus.and_then(|bus| buses.get(bus))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HeardThroughTheSolos {
    pub tracks: Vec<bool>,
    pub buses: Vec<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FromPlace {
    Track(usize),
    Bus(usize),
}

pub(crate) fn heard_through_the_solos(tracks: &[TrackSwitches], buses: &[Switches], sends: &[(FromPlace, usize)]) -> HeardThroughTheSolos {
    let any_soloed = tracks.iter().any(|track| track.switches.soloed) || buses.iter().any(|bus| bus.soloed);
    let bus_soloed = |track: &TrackSwitches| track.its_bus(buses).is_some_and(|bus| bus.soloed);
    let track_heard = |track: &TrackSwitches| !track.switches.muted && (!any_soloed || track.switches.soloed || bus_soloed(track));
    let kept = reached_by_a_solo(tracks, buses, sends);
    let bus_heard = |(place, bus): (usize, &Switches)| !bus.muted && (!any_soloed || bus.soloed || kept[place]);
    HeardThroughTheSolos { tracks: tracks.iter().map(track_heard).collect(), buses: buses.iter().enumerate().map(bus_heard).collect() }
}

pub(crate) fn sending_past_their_buses_mutes(tracks: &[TrackSwitches], buses: &[Switches]) -> Vec<bool> {
    tracks.iter().map(|track| !track.its_bus(buses).is_some_and(|bus| bus.muted)).collect()
}

pub(crate) fn buses_kept_heard_by_a_solo(tracks: &[TrackSwitches], buses: &[Switches], sends: &[(FromPlace, usize)]) -> Vec<usize> {
    let kept = reached_by_a_solo(tracks, buses, sends);
    (0..buses.len()).filter(|&place| !buses[place].soloed && kept[place]).collect()
}

fn reached_by_a_solo(tracks: &[TrackSwitches], buses: &[Switches], sends: &[(FromPlace, usize)]) -> Vec<bool> {
    let soloed = |from: FromPlace| match from {
        FromPlace::Track(place) => tracks.get(place).is_some_and(|track| track.switches.soloed),
        FromPlace::Bus(place) => buses.get(place).is_some_and(|bus| bus.soloed),
    };
    let on_soloed_tracks = tracks.iter().filter(|track| track.switches.soloed).filter_map(|track| track.on_bus);
    let sent_from_solos = sends.iter().filter(|(from, _)| soloed(*from)).map(|(_, to)| *to);
    let mut reached = vec![false; buses.len()];
    let mut waiting: Vec<usize> = on_soloed_tracks.chain(sent_from_solos).collect();
    while let Some(bus) = waiting.pop() {
        if bus < reached.len() && !reached[bus] {
            reached[bus] = true;
            waiting.extend(sends.iter().filter(|(from, _)| *from == FromPlace::Bus(bus)).map(|(_, to)| *to));
        }
    }
    reached
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Switches = Switches { muted: false, soloed: false };
    const SOLOED: Switches = Switches { muted: false, soloed: true };
    const MUTED: Switches = Switches { muted: true, soloed: false };
    const MUTED_AND_SOLOED: Switches = Switches { muted: true, soloed: true };

    fn track(switches: Switches, on_bus: Option<usize>) -> TrackSwitches {
        TrackSwitches { switches, on_bus }
    }

    fn heard(tracks: &[TrackSwitches], buses: &[Switches]) -> (Vec<bool>, Vec<bool>) {
        heard_sending(tracks, buses, &[])
    }

    fn heard_sending(tracks: &[TrackSwitches], buses: &[Switches], sends: &[(FromPlace, usize)]) -> (Vec<bool>, Vec<bool>) {
        let heard = heard_through_the_solos(tracks, buses, sends);
        (heard.tracks, heard.buses)
    }

    #[test]
    fn with_nothing_soloed_every_strip_but_a_muted_one_is_heard() {
        let tracks = [track(PLAIN, None), track(MUTED, Some(0)), track(PLAIN, Some(1))];
        assert_eq!(heard(&tracks, &[PLAIN, MUTED]), (vec![true, false, true], vec![true, false]));
    }

    #[test]
    fn with_no_buses_a_track_is_heard_as_the_projects_solo_rule_has_it() {
        let tracks = [track(SOLOED, None), track(PLAIN, None), track(MUTED_AND_SOLOED, None)];
        assert_eq!(heard(&tracks, &[]), (vec![true, false, false], vec![]));
    }

    #[test]
    fn soloing_a_bus_plays_its_tracks_and_silences_the_rest() {
        let tracks = [track(PLAIN, Some(0)), track(PLAIN, Some(0)), track(PLAIN, None), track(PLAIN, Some(1))];
        assert_eq!(heard(&tracks, &[SOLOED, PLAIN]), (vec![true, true, false, false], vec![true, false]));
    }

    #[test]
    fn soloing_a_track_on_a_bus_keeps_its_bus_heard_and_the_bus_is_reported_kept_heard() {
        let tracks = [track(SOLOED, Some(1)), track(PLAIN, Some(1)), track(PLAIN, Some(0))];
        let buses = [PLAIN, PLAIN];
        assert_eq!(heard(&tracks, &buses), (vec![true, false, false], vec![false, true]));
        assert_eq!(buses_kept_heard_by_a_solo(&tracks, &buses, &[]), vec![1]);
    }

    #[test]
    fn a_bus_soloed_itself_is_not_reported_kept_heard_by_a_track() {
        let tracks = [track(SOLOED, Some(0)), track(SOLOED, Some(1))];
        assert_eq!(buses_kept_heard_by_a_solo(&tracks, &[SOLOED, PLAIN], &[]), vec![1]);
        assert_eq!(buses_kept_heard_by_a_solo(&[track(PLAIN, Some(0))], &[PLAIN], &[]), Vec::<usize>::new());
    }

    #[test]
    fn a_muted_strip_stays_silent_whatever_is_soloed_and_mute_on_a_bus_leaves_its_tracks_strips_heard() {
        let tracks = [track(MUTED, Some(0)), track(PLAIN, Some(1))];
        assert_eq!(heard(&tracks, &[SOLOED, MUTED_AND_SOLOED]), (vec![false, true], vec![true, false]));
    }

    #[test]
    fn a_track_on_a_bus_that_is_not_there_is_heard_as_on_the_master() {
        let tracks = [track(PLAIN, Some(5)), track(SOLOED, Some(5))];
        assert_eq!(heard(&tracks, &[PLAIN]), (vec![false, true], vec![false]));
    }

    #[test]
    fn a_bus_a_soloed_track_sends_to_is_kept_heard_and_so_is_every_bus_reached_from_it_by_sends() {
        let tracks = [track(SOLOED, None), track(PLAIN, None)];
        let buses = [PLAIN, PLAIN, PLAIN, PLAIN];
        let sends = [(FromPlace::Track(0), 0), (FromPlace::Bus(0), 1), (FromPlace::Track(1), 2), (FromPlace::Bus(2), 3)];
        assert_eq!(heard_sending(&tracks, &buses, &sends), (vec![true, false], vec![true, true, false, false]));
        assert_eq!(buses_kept_heard_by_a_solo(&tracks, &buses, &sends), vec![0, 1]);
    }

    #[test]
    fn the_buses_a_soloed_tracks_bus_and_a_soloed_bus_send_to_are_kept_heard_but_a_muted_one_stays_silent() {
        let tracks = [track(SOLOED, Some(0))];
        let buses = [PLAIN, PLAIN, SOLOED, MUTED, PLAIN];
        let sends = [(FromPlace::Bus(0), 1), (FromPlace::Bus(2), 3), (FromPlace::Bus(2), 4)];
        assert_eq!(heard_sending(&tracks, &buses, &sends).1, vec![true, true, true, false, true]);
        assert_eq!(buses_kept_heard_by_a_solo(&tracks, &buses, &sends), vec![0, 1, 3, 4]);
    }

    #[test]
    fn a_track_sends_unless_the_bus_it_goes_to_is_muted_whatever_is_soloed() {
        let tracks = [track(PLAIN, None), track(PLAIN, Some(0)), track(SOLOED, Some(1)), track(MUTED, Some(2)), track(PLAIN, Some(5))];
        assert_eq!(sending_past_their_buses_mutes(&tracks, &[PLAIN, MUTED_AND_SOLOED, MUTED]), vec![true, true, false, false, true]);
    }
}

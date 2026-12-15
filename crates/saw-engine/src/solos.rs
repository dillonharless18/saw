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

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HeardThroughTheSolos {
    pub tracks: Vec<bool>,
    pub buses: Vec<bool>,
}

pub(crate) fn heard_through_the_solos(tracks: &[TrackSwitches], buses: &[Switches]) -> HeardThroughTheSolos {
    let any_soloed = tracks.iter().any(|track| track.switches.soloed) || buses.iter().any(|bus| bus.soloed);
    let bus_soloed = |bus: Option<usize>| bus.and_then(|bus| buses.get(bus)).is_some_and(|bus| bus.soloed);
    let track_heard = |track: &TrackSwitches| !track.switches.muted && (!any_soloed || track.switches.soloed || bus_soloed(track.on_bus));
    let bus_heard = |(place, bus): (usize, &Switches)| !bus.muted && (!any_soloed || bus.soloed || a_soloed_track_is_on(tracks, place));
    HeardThroughTheSolos { tracks: tracks.iter().map(track_heard).collect(), buses: buses.iter().enumerate().map(bus_heard).collect() }
}

pub(crate) fn buses_kept_heard_by_a_soloed_track(tracks: &[TrackSwitches], buses: &[Switches]) -> Vec<usize> {
    (0..buses.len()).filter(|&place| !buses[place].soloed && a_soloed_track_is_on(tracks, place)).collect()
}

fn a_soloed_track_is_on(tracks: &[TrackSwitches], bus: usize) -> bool {
    tracks.iter().any(|track| track.switches.soloed && track.on_bus == Some(bus))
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
        let heard = heard_through_the_solos(tracks, buses);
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
        assert_eq!(buses_kept_heard_by_a_soloed_track(&tracks, &buses), vec![1]);
    }

    #[test]
    fn a_bus_soloed_itself_is_not_reported_kept_heard_by_a_track() {
        let tracks = [track(SOLOED, Some(0)), track(SOLOED, Some(1))];
        assert_eq!(buses_kept_heard_by_a_soloed_track(&tracks, &[SOLOED, PLAIN]), vec![1]);
        assert_eq!(buses_kept_heard_by_a_soloed_track(&[track(PLAIN, Some(0))], &[PLAIN]), Vec::<usize>::new());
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
}

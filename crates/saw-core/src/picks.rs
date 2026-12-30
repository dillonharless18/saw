use std::collections::HashMap;

use crate::TrackId;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picks {
    every_track: usize,
    by_track: Vec<(TrackId, usize)>,
    left_out: Vec<TrackId>,
    kept_out: Vec<TrackId>,
    bars: Option<(u64, u64)>,
}

impl Picks {
    pub fn every_track(variation: usize) -> Picks {
        Picks { every_track: variation, by_track: Vec::new(), left_out: Vec::new(), kept_out: Vec::new(), bars: None }
    }

    pub fn from_list(every_track: usize, picks: impl IntoIterator<Item = (TrackId, usize)>) -> Picks {
        let picks: Vec<(TrackId, usize)> = picks.into_iter().collect();
        let last_of: HashMap<TrackId, usize> = picks.iter().enumerate().map(|(at, &(track, _))| (track, at)).collect();
        let by_track = picks
            .into_iter()
            .enumerate()
            .filter(|&(at, (track, variation))| last_of[&track] == at && variation != every_track)
            .map(|(_, pick)| pick)
            .collect();
        Picks { every_track, by_track, left_out: Vec::new(), kept_out: Vec::new(), bars: None }
    }

    pub fn for_every_track(&self) -> usize {
        self.every_track
    }

    pub fn by_track(&self) -> &[(TrackId, usize)] {
        &self.by_track
    }

    pub fn of(&self, track: TrackId) -> usize {
        self.by_track.iter().find(|(picked, _)| *picked == track).map_or(self.every_track, |&(_, variation)| variation)
    }

    pub fn with(self, track: Option<TrackId>, variation: usize) -> Picks {
        let Some(track) = track else {
            return Picks { bars: self.bars, kept_out: self.kept_out, ..Picks::every_track(variation) };
        };
        let taken_in = self.leaving_out(track, false);
        let others = taken_in.by_track.into_iter().filter(|(picked, _)| *picked != track);
        let own = (variation != taken_in.every_track).then_some((track, variation));
        Picks { by_track: others.chain(own).collect(), ..taken_in }
    }

    pub fn left_out(&self) -> &[TrackId] {
        &self.left_out
    }

    pub fn leaves_out(&self, track: TrackId) -> bool {
        self.left_out.contains(&track) || self.keeps_out(track)
    }

    pub fn keeps_out(&self, track: TrackId) -> bool {
        self.kept_out.contains(&track)
    }

    pub(crate) fn keeping_out(self, tracks: impl IntoIterator<Item = TrackId>) -> Picks {
        Picks { kept_out: tracks.into_iter().collect(), ..self }
    }

    pub(crate) fn out(&self) -> Vec<TrackId> {
        self.left_out.iter().chain(&self.kept_out).copied().collect()
    }

    pub fn leaving_out(self, track: TrackId, left_out: bool) -> Picks {
        let others = self.left_out.iter().copied().filter(|&out| out != track);
        let left_out = others.chain(left_out.then_some(track)).collect::<Vec<_>>();
        self.with_left_out(left_out)
    }

    pub fn with_left_out(self, tracks: impl IntoIterator<Item = TrackId>) -> Picks {
        let mut left_out: Vec<TrackId> = tracks.into_iter().collect();
        left_out.sort_unstable_by_key(|track| track.0);
        left_out.dedup();
        Picks { left_out, ..self }
    }

    pub fn bars(&self) -> Option<(u64, u64)> {
        self.bars
    }

    pub fn only_bars(self, bars: Option<(u64, u64)>) -> Picks {
        Picks { bars, ..self }
    }

    pub fn shared_by(&self, tracks: &[TrackId]) -> Option<usize> {
        let mut picked = tracks.iter().map(|&track| self.of(track));
        let first = picked.next().unwrap_or(self.every_track);
        picked.all(|variation| variation == first).then_some(first)
    }
}

#[cfg(test)]
mod tests {
    use super::Picks;
    use crate::TrackId;

    const DRUMS: TrackId = TrackId(1);
    const BASS: TrackId = TrackId(2);
    const KEYS: TrackId = TrackId(3);

    #[test]
    fn picks_read_back_through_for_every_track_and_by_track_are_made_again_the_same() {
        let picks = Picks::every_track(1).with(Some(BASS), 2).with(Some(DRUMS), 0);

        let again = picks.by_track().iter().fold(Picks::every_track(picks.for_every_track()), |made, &(track, variation)| made.with(Some(track), variation));

        assert_eq!(again, picks);
    }

    #[test]
    fn picks_made_from_a_list_are_those_made_one_at_a_time_in_its_order() {
        let list = [(BASS, 2), (DRUMS, 0), (KEYS, 1), (BASS, 1), (DRUMS, 2), (KEYS, 0)];

        let one_at_a_time = list.iter().fold(Picks::every_track(1), |made, &(track, variation)| made.with(Some(track), variation));

        assert_eq!(Picks::from_list(1, list), one_at_a_time);
    }

    #[test]
    fn every_track_takes_the_first_variation_until_one_is_picked() {
        let picks = Picks::default();

        assert_eq!((picks.of(DRUMS), picks.of(BASS)), (0, 0));
        assert_eq!(picks.shared_by(&[DRUMS, BASS]), Some(0));
    }

    #[test]
    fn a_pick_on_one_track_changes_only_that_track() {
        let picks = Picks::default().with(Some(BASS), 2);

        assert_eq!((picks.of(DRUMS), picks.of(BASS), picks.of(KEYS)), (0, 2, 0));
        assert_eq!(picks.shared_by(&[DRUMS, BASS]), None);
        assert_eq!(picks.shared_by(&[BASS]), Some(2));
    }

    #[test]
    fn a_pick_for_every_track_replaces_each_track_s_own() {
        let picks = Picks::default().with(Some(BASS), 2).with(Some(DRUMS), 1).with(None, 1);

        assert_eq!(picks, Picks::every_track(1));
    }

    #[test]
    fn a_track_picked_back_to_what_every_track_takes_keeps_no_pick_of_its_own() {
        let picks = Picks::every_track(1).with(Some(BASS), 2).with(Some(BASS), 1);

        assert_eq!(picks, Picks::every_track(1));
    }

    #[test]
    fn a_track_picked_again_keeps_only_its_latest_pick() {
        let picks = Picks::default().with(Some(BASS), 2).with(Some(BASS), 1);

        assert_eq!(picks.of(BASS), 1);
        assert_eq!(picks.shared_by(&[DRUMS, BASS, KEYS]), None);
    }

    #[test]
    fn a_track_left_out_keeps_its_variation_for_when_it_is_taken_back_in() {
        let picks = Picks::default().with(Some(BASS), 2).leaving_out(BASS, true);

        assert!(picks.leaves_out(BASS));
        assert!(!picks.leaves_out(DRUMS));
        let back_in = picks.leaving_out(BASS, false);
        assert_eq!((back_in.leaves_out(BASS), back_in.of(BASS)), (false, 2));
        assert_eq!(back_in, Picks::default().with(Some(BASS), 2));
    }

    #[test]
    fn picking_a_variation_for_a_track_takes_it_back_in() {
        let picks = Picks::default().leaving_out(BASS, true).leaving_out(KEYS, true).with(Some(BASS), 1);

        assert_eq!(picks.left_out(), [KEYS]);
        assert_eq!(picks.of(BASS), 1);
    }

    #[test]
    fn picking_a_variation_for_every_track_takes_every_track_back_in() {
        let picks = Picks::default().leaving_out(BASS, true).leaving_out(KEYS, true).with(None, 1);

        assert_eq!(picks, Picks::every_track(1));
    }

    #[test]
    fn tracks_left_out_in_any_order_are_the_same_picks() {
        let one_way = Picks::default().leaving_out(KEYS, true).leaving_out(BASS, true).leaving_out(KEYS, true);
        let other_way = Picks::default().leaving_out(BASS, true).leaving_out(KEYS, true);

        assert_eq!(one_way, other_way);
        assert_eq!(Picks::default().with_left_out([KEYS, BASS, KEYS]), other_way);
    }

    #[test]
    fn bars_marked_stay_marked_whatever_is_picked_or_left_out() {
        let marked = Picks::default().only_bars(Some((3_840, 7_680)));

        let picked = marked.clone().with(Some(BASS), 2).with(None, 1).leaving_out(KEYS, true);

        assert_eq!(picked.bars(), Some((3_840, 7_680)));
        assert_eq!(picked.only_bars(None).bars(), None);
        assert_eq!(Picks::default().bars(), None);
    }

    #[test]
    fn a_track_added_later_takes_what_every_track_takes() {
        let picks = Picks::every_track(2).with(Some(DRUMS), 0);

        assert_eq!(picks.of(KEYS), 2);
    }
}

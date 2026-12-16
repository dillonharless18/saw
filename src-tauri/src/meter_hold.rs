use std::time::Duration;

use saw_engine::{BusLevel, MasterLevel, TrackLevel};
use serde::Serialize;

const HOLD: Duration = Duration::from_millis(500);
const CLIP_LIT: Duration = Duration::from_millis(1_500);
const FALL_DB_A_SECOND: f32 = 20.0;
const FLOOR_DBFS: f32 = -60.0;
const FULL_SCALE: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Shown<K> {
    key: K,
    level: f32,
    held_for: u32,
    lit_for: u32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Ballistics {
    held_for: u32,
    lit_for: u32,
    fall: f32,
    floor: f32,
}

impl Ballistics {
    pub(crate) fn reported_every(interval: Duration) -> Self {
        let reports_in = |span: Duration| (span.as_secs_f32() / interval.as_secs_f32()).round() as u32;
        Self { held_for: reports_in(HOLD), lit_for: reports_in(CLIP_LIT), fall: gain_of(-FALL_DB_A_SECOND * interval.as_secs_f32()), floor: gain_of(FLOOR_DBFS) }
    }
}

fn gain_of(dbfs: f32) -> f32 {
    10f32.powf(dbfs / 20.0)
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MeterHold<K = u32> {
    shown: Vec<Shown<K>>,
}

impl<K> Default for MeterHold<K> {
    fn default() -> Self {
        Self { shown: Vec::new() }
    }
}

#[derive(Debug, Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LevelView {
    track: u32,
    level: f32,
    clipped: bool,
}

impl MeterHold {
    pub(crate) fn after(&self, heard: &[TrackLevel], ballistics: Ballistics) -> MeterHold {
        let heard: Vec<(u32, f32)> = heard.iter().map(|level| (level.track.0, level.peak)).collect();
        self.after_hearing(&heard, ballistics)
    }

    pub(crate) fn view(&self) -> Vec<LevelView> {
        self.shown.iter().map(|shown| LevelView { track: shown.key, level: shown.level, clipped: shown.lit_for > 0 }).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct BusKey(u32);

#[derive(Debug, Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BusLevelView {
    bus: u32,
    level: f32,
    clipped: bool,
}

impl MeterHold<BusKey> {
    pub(crate) fn after_the_buses(&self, heard: &[BusLevel], ballistics: Ballistics) -> MeterHold<BusKey> {
        let heard: Vec<(BusKey, f32)> = heard.iter().map(|level| (BusKey(level.bus.0), level.peak)).collect();
        self.after_hearing(&heard, ballistics)
    }

    pub(crate) fn buses_view(&self) -> Vec<BusLevelView> {
        self.shown.iter().map(|shown| BusLevelView { bus: shown.key.0, level: shown.level, clipped: shown.lit_for > 0 }).collect()
    }
}

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Side {
    Left,
    Right,
}

#[derive(Debug, Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SideView {
    side: Side,
    level: f32,
    clipped: bool,
}

impl MeterHold<Side> {
    pub(crate) fn after_the_master(&self, heard: MasterLevel, ballistics: Ballistics) -> MeterHold<Side> {
        self.after_hearing(&[(Side::Left, heard.left), (Side::Right, heard.right)], ballistics)
    }

    pub(crate) fn sides_view(&self) -> Vec<SideView> {
        self.shown.iter().map(|shown| SideView { side: shown.key, level: shown.level, clipped: shown.lit_for > 0 }).collect()
    }
}

impl<K: Ord + Copy> MeterHold<K> {
    fn after_hearing(&self, heard: &[(K, f32)], ballistics: Ballistics) -> MeterHold<K> {
        let mut keys: Vec<K> = self.shown.iter().map(|shown| shown.key).chain(heard.iter().map(|(key, _)| *key)).collect();
        keys.sort_unstable();
        keys.dedup();
        let shown = keys
            .into_iter()
            .map(|key| next_shown(self.shown_for(key), key, peak_heard(heard, key), ballistics))
            .filter(|shown| shown.level >= ballistics.floor || shown.lit_for > 0)
            .collect();
        MeterHold { shown }
    }

    fn shown_for(&self, key: K) -> Option<Shown<K>> {
        self.shown.iter().find(|shown| shown.key == key).copied()
    }
}

fn peak_heard<K: PartialEq>(heard: &[(K, f32)], key: K) -> f32 {
    heard.iter().filter(|(heard_on, _)| *heard_on == key).map(|(_, peak)| *peak).fold(0.0, f32::max)
}

fn next_shown<K>(was: Option<Shown<K>>, key: K, peak: f32, ballistics: Ballistics) -> Shown<K> {
    let was = was.unwrap_or(Shown { key, level: 0.0, held_for: 0, lit_for: 0 });
    let lit_for = if peak >= FULL_SCALE { ballistics.lit_for } else { was.lit_for.saturating_sub(1) };
    let (level, held_for) = if peak >= was.level {
        (peak, ballistics.held_for)
    } else if was.held_for > 0 {
        (was.level, was.held_for - 1)
    } else {
        (peak.max(was.level * ballistics.fall), 0)
    };
    Shown { key: was.key, level, held_for, lit_for }
}

#[cfg(test)]
mod tests {
    use saw_core::TrackId;

    use super::*;
    use crate::reporter::REPORT_INTERVAL;
    use crate::testing::page_json;

    const KEYS: u32 = 4;
    const BASS: u32 = 2;
    const HALF: f32 = 0.5;

    fn ballistics() -> Ballistics {
        Ballistics::reported_every(REPORT_INTERVAL)
    }

    fn heard(track: u32, peak: f32) -> TrackLevel {
        TrackLevel { track: TrackId(track), peak }
    }

    fn after_reports(hold: MeterHold, reports: u32, each: &[TrackLevel]) -> MeterHold {
        (0..reports).fold(hold, |hold, _| hold.after(each, ballistics()))
    }

    fn level_of(hold: &MeterHold, track: u32) -> Option<f32> {
        hold.view().iter().find(|view| view.track == track).map(|view| view.level)
    }

    fn clipped(hold: &MeterHold, track: u32) -> bool {
        hold.view().iter().any(|view| view.track == track && view.clipped)
    }

    #[test]
    fn a_bus_is_metered_as_a_track_is_and_named_by_its_id() {
        let heard = [BusLevel { bus: saw_engine::BusId(7), peak: HALF }, BusLevel { bus: saw_engine::BusId(9), peak: 1.0 }];

        let hold = MeterHold::<BusKey>::default().after_the_buses(&heard, ballistics());

        assert_eq!(
            page_json(hold.buses_view()),
            serde_json::json!([{ "bus": 7, "level": HALF, "clipped": false }, { "bus": 9, "level": 1.0, "clipped": true }])
        );
        let held = (0..15).fold(hold, |hold, _| hold.after_the_buses(&[], ballistics()));
        assert_eq!(held.buses_view()[0].level, HALF, "held as a track's peak is");
    }

    #[test]
    fn reported_every_33_ms_a_peak_is_held_for_15_reports_and_a_clip_stays_lit_for_45() {
        let ballistics = ballistics();
        assert_eq!((ballistics.held_for, ballistics.lit_for), (15, 45));
        assert!((ballistics.fall - gain_of(-0.66)).abs() < 1e-4, "about 20 dB a second");
        assert!((ballistics.floor - 0.001).abs() < 1e-6, "-60 dBFS");
    }

    #[test]
    fn a_peak_shows_at_once_and_is_held_before_it_falls() {
        let hold = MeterHold::default().after(&[heard(KEYS, HALF)], ballistics());
        assert_eq!(level_of(&hold, KEYS), Some(HALF));

        let held = after_reports(hold, 15, &[]);
        assert_eq!(level_of(&held, KEYS), Some(HALF), "held");

        let falling = held.after(&[], ballistics());
        assert!(level_of(&falling, KEYS).is_some_and(|level| level < HALF && level > HALF * 0.9), "{:?}", falling.view());
    }

    #[test]
    fn a_louder_peak_takes_over_at_once_and_a_quieter_one_waits_under_the_held_level() {
        let hold = MeterHold::default().after(&[heard(KEYS, 0.25)], ballistics());
        let louder = hold.after(&[heard(KEYS, HALF)], ballistics());
        assert_eq!(level_of(&louder, KEYS), Some(HALF));

        let quieter = louder.after(&[heard(KEYS, 0.25)], ballistics());
        assert_eq!(level_of(&quieter, KEYS), Some(HALF));
    }

    #[test]
    fn a_falling_level_stops_at_what_is_heard_now() {
        let falling = after_reports(MeterHold::default().after(&[heard(KEYS, HALF)], ballistics()), 16, &[]);
        let heard_now = HALF * 0.9;

        assert_eq!(level_of(&falling.after(&[heard(KEYS, heard_now)], ballistics()), KEYS), Some(heard_now));
    }

    #[test]
    fn a_track_falls_below_the_floor_and_is_left_out_so_silence_reads_as_nothing() {
        let silenced = after_reports(MeterHold::default().after(&[heard(KEYS, HALF)], ballistics()), 200, &[]);

        assert_eq!(silenced.view(), vec![]);
        assert_eq!(silenced, MeterHold::default());
    }

    #[test]
    fn a_track_heard_below_the_floor_reads_nothing() {
        assert_eq!(MeterHold::default().after(&[heard(KEYS, 0.000_5)], ballistics()).view(), vec![]);
    }

    #[test]
    fn a_peak_at_full_scale_lights_clipped_for_a_while_after_the_level_falls() {
        let clipping = MeterHold::default().after(&[heard(KEYS, FULL_SCALE)], ballistics());
        assert!(clipped(&clipping, KEYS));

        let still_lit = after_reports(clipping.clone(), 44, &[heard(KEYS, 0.25)]);
        assert!(clipped(&still_lit, KEYS));
        assert!(!clipped(&still_lit.after(&[heard(KEYS, 0.25)], ballistics()), KEYS));
        assert!(!clipped(&MeterHold::default().after(&[heard(KEYS, 0.99)], ballistics()), KEYS), "just under full scale");
    }

    #[test]
    fn tracks_are_listed_by_id_whatever_order_they_were_heard_in() {
        let hold = MeterHold::default().after(&[heard(KEYS, HALF), heard(BASS, 0.25)], ballistics());

        assert_eq!(hold.view().iter().map(|view| view.track).collect::<Vec<_>>(), vec![BASS, KEYS]);
    }

    #[test]
    fn the_page_reads_each_tracks_level_and_whether_it_clipped() {
        let hold = MeterHold::default().after(&[heard(KEYS, HALF)], ballistics());

        assert_eq!(page_json(hold.view()), serde_json::json!([{ "track": KEYS, "level": HALF, "clipped": false }]));
    }

    fn master(left: f32, right: f32) -> MasterLevel {
        MasterLevel { left, right }
    }

    #[test]
    fn the_masters_sides_are_held_and_light_clipped_each_on_its_own() {
        let hold = MeterHold::default().after_the_master(master(FULL_SCALE, HALF), ballistics());

        assert_eq!(page_json(hold.sides_view()), serde_json::json!([
            { "side": "left", "level": FULL_SCALE, "clipped": true },
            { "side": "right", "level": HALF, "clipped": false },
        ]));

        let held = (0..15).fold(hold, |hold, _| hold.after_the_master(MasterLevel::SILENT, ballistics()));
        assert_eq!(held.sides_view().iter().map(|view| view.level).collect::<Vec<_>>(), vec![FULL_SCALE, HALF], "held like a track's");
    }

    #[test]
    fn a_master_gone_silent_falls_below_the_floor_and_reads_nothing() {
        let heard = MeterHold::default().after_the_master(master(HALF, HALF), ballistics());

        let silenced = (0..200).fold(heard, |hold, _| hold.after_the_master(MasterLevel::SILENT, ballistics()));

        assert_eq!(silenced.sides_view(), vec![]);
    }

    #[test]
    fn a_silent_master_reads_nothing_on_either_side() {
        assert_eq!(MeterHold::default().after_the_master(MasterLevel::SILENT, ballistics()).sides_view(), vec![]);
        assert_eq!(page_json(MeterHold::default().after_the_master(master(0.0, HALF), ballistics()).sides_view()), serde_json::json!([{ "side": "right", "level": HALF, "clipped": false }]));
    }
}

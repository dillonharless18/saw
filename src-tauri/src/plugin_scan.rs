use std::io;
use std::sync::{Arc, Mutex};
use std::thread;

use saw_core::{NotRunning, EffectKind, EffectSlotId, PluginAt, PluginFound, PluginRef, PluginsFound, PluginsNotRunning, StripKey, TrackId};
use saw_plugin_host::{Found, PluginKind};
use serde::Serialize;

use crate::built_in_effects::{as_added, built_in_effects, saw_draws_its_window, with_the_built_ins};
use crate::view::StripDto;

pub type Find = Arc<dyn Fn() -> Vec<Found> + Send + Sync>;

#[cfg(not(feature = "check-copy"))]
pub(crate) fn plugins_installed() -> Find {
    #[cfg(target_os = "macos")]
    let find: Find = Arc::new(saw_plugin_host::audio_unit::installed);
    #[cfg(not(target_os = "macos"))]
    let find: Find = Arc::new(Vec::new);
    find
}

pub const SCAN_THREAD: &str = "plugin scan";

#[derive(Debug)]
pub struct PluginScan {
    scanning: bool,
    found: Vec<Found>,
}

impl Default for PluginScan {
    fn default() -> Self {
        PluginScan { scanning: false, found: built_in_effects() }
    }
}

impl PluginScan {
    pub fn is_scanning(&self) -> bool {
        self.scanning
    }

    pub fn found(&self) -> &[Found] {
        &self.found
    }

    fn of_kind(&self, kind: PluginKind) -> impl Iterator<Item = &Found> {
        self.found.iter().filter(move |found| found.kind == kind)
    }

    pub fn for_the_core(&self) -> PluginsFound {
        let of_kind = |kind| self.of_kind(kind).map(found_for_the_core).collect();
        PluginsFound { scanning: self.scanning, instruments: of_kind(PluginKind::Instrument), effects: of_kind(PluginKind::Effect) }
    }

    fn begun(&mut self) -> bool {
        !std::mem::replace(&mut self.scanning, true)
    }

    pub(crate) fn ended(&mut self, found: Vec<Found>) {
        self.found = with_the_built_ins(found);
        self.scanning = false;
    }

    fn never_begun(&mut self) {
        self.scanning = false;
    }
}

fn effect_kind_declared(found: &Found) -> EffectKind {
    EffectKind::declared_by(&found.declared)
}

fn effect_kind_of(found: &Found) -> Option<EffectKind> {
    (found.kind == PluginKind::Effect).then(|| effect_kind_declared(found))
}

fn found_for_the_core(found: &Found) -> PluginFound {
    PluginFound { id: found.id.clone(), name: found.name.clone(), maker: found.maker.clone(), kind: effect_kind_of(found), starts_with: as_added(found.id.clone()).state }
}

pub fn rescan(scan: &Arc<Mutex<PluginScan>>, find: &Find, ended: impl FnOnce() + Send + 'static) -> io::Result<bool> {
    let begun = scan.lock().map_err(|_| io::Error::other("the plugin scan's lock is poisoned"))?.begun();
    if !begun {
        return Ok(false);
    }
    let (scanned, find) = (Arc::clone(scan), Arc::clone(find));
    let spawned = thread::Builder::new().name(SCAN_THREAD.to_string()).spawn(move || {
        let found = find();
        if let Ok(mut scan) = scanned.lock() {
            scan.ended(found);
        }
        ended();
    });
    if let Err(error) = spawned {
        if let Ok(mut scan) = scan.lock() {
            scan.never_begun();
        }
        return Err(error);
    }
    Ok(true)
}

pub fn name_of<'a>(found: &'a [Found], id: &'a str) -> &'a str {
    found.iter().find(|plugin| plugin.id == id).map_or(id, |plugin| plugin.name.as_str())
}

pub fn now_found(missing: &[(TrackId, &PluginRef)], found: &[Found]) -> Vec<TrackId> {
    missing.iter().filter(|(_, plugin)| found.iter().any(|f| f.id == plugin.id)).map(|(track, _)| *track).collect()
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FoundView {
    id: String,
    name: String,
    maker: String,
}

impl From<&Found> for FoundView {
    fn from(found: &Found) -> Self {
        FoundView { id: found.id.clone(), name: found.name.clone(), maker: found.maker.clone() }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EffectView {
    #[serde(flatten)]
    found: FoundView,
    kind: &'static str,
    drawn: bool,
}

impl From<&Found> for EffectView {
    fn from(found: &Found) -> Self {
        EffectView { found: FoundView::from(found), kind: effect_kind_declared(found).word(), drawn: saw_draws_its_window(&found.id) }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PluginsView {
    scanning: bool,
    found: Vec<FoundView>,
    effects: Vec<EffectView>,
    not_running: Vec<NotRunningView>,
    project: u64,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
enum NotRunningState {
    Starting,
    Late,
    Missing,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NotRunningView {
    of: StripDto,
    #[serde(skip_serializing_if = "Option::is_none")]
    effect: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    slot: Option<u32>,
    state: NotRunningState,
}

impl NotRunningView {
    fn of(at: PluginAt, slot: Option<EffectSlotId>, listed_as: NotRunning) -> Option<NotRunningView> {
        let state = match listed_as {
            NotRunning::Starting => NotRunningState::Starting,
            NotRunning::Late => NotRunningState::Late,
            NotRunning::Missing => NotRunningState::Missing,
            NotRunning::Stopped => return None,
        };
        let (of, effect) = match at {
            PluginAt::Instrument(track) => (StripKey::Track(track), None),
            PluginAt::Effect(strip, place) => (strip, Some(place)),
        };
        Some(NotRunningView { of: StripDto::of(of), effect, slot: slot.map(|slot| slot.0), state })
    }
}

impl PluginsView {
    pub fn of(scan: &PluginScan, not_running: &PluginsNotRunning, project: u64) -> PluginsView {
        PluginsView {
            scanning: scan.is_scanning(),
            found: scan.of_kind(PluginKind::Instrument).map(FoundView::from).collect(),
            effects: scan.of_kind(PluginKind::Effect).map(EffectView::from).collect(),
            not_running: not_running.states_with_slots().filter_map(|(at, slot, state)| NotRunningView::of(at, slot, state)).collect(),
            project,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;
    use crate::built_in_effects::{SAWS_FILTER, SAWS_REVERB};
    use crate::testing::{dls_found as dls, lowpass_found as lowpass, page_json};

    const A_WHILE: Duration = Duration::from_secs(5);

    fn plugin(id: &str) -> PluginRef {
        PluginRef { id: id.to_string(), state: vec![7] }
    }

    #[test]
    fn a_plugin_is_called_by_its_scanned_name_or_else_by_its_id() {
        let found = [dls()];
        assert_eq!(name_of(&found, "au:aumu:dls :appl"), "DLSMusicDevice");
        assert_eq!(name_of(&found, "au:aumu:choi:none"), "au:aumu:choi:none");
    }

    #[test]
    fn an_effect_is_called_by_its_scanned_name_too() {
        assert_eq!(name_of(&[dls(), lowpass()], "au:aufx:lpas:appl"), "AULowpass");
    }

    #[test]
    fn a_missing_plugin_a_scan_now_finds_is_to_be_started_again() {
        let (dls_plugin, choir) = (plugin("au:aumu:dls :appl"), plugin("au:aumu:choi:none"));
        assert_eq!(now_found(&[(TrackId(1), &dls_plugin), (TrackId(2), &choir)], &[dls()]), vec![TrackId(1)]);
    }

    #[test]
    fn the_page_is_told_whether_a_scan_runs_what_it_found_each_effects_kind_and_each_plugin_or_effect_that_starts_was_late_or_is_missing_but_not_those_that_stopped() {
        let scan = PluginScan { scanning: true, found: vec![lowpass(), dls()] };
        assert_eq!(
            page_json(PluginsView::of(
                &scan,
                &PluginsNotRunning::from_iter([
                    (PluginAt::Instrument(TrackId(3)), NotRunning::Missing),
                    (PluginAt::Instrument(TrackId(5)), NotRunning::Late),
                    (PluginAt::Instrument(TrackId(4)), NotRunning::Starting),
                    (PluginAt::Instrument(TrackId(3)), NotRunning::Starting),
                    (PluginAt::Instrument(TrackId(6)), NotRunning::Stopped),
                    (PluginAt::Effect(StripKey::Track(TrackId(2)), 1), NotRunning::Missing),
                    (PluginAt::Effect(StripKey::Master, 0), NotRunning::Late),
                    (PluginAt::Effect(StripKey::Bus(saw_core::BusId(9)), 2), NotRunning::Missing),
                    (PluginAt::Effect(StripKey::Track(TrackId(2)), 0), NotRunning::Late),
                    (PluginAt::Effect(StripKey::Track(TrackId(2)), 0), NotRunning::Starting),
                ]),
                7
            )),
            serde_json::json!({
                "scanning": true,
                "found": [{ "id": "au:aumu:dls :appl", "name": "DLSMusicDevice", "maker": "Apple" }],
                "effects": [{ "id": "au:aufx:lpas:appl", "name": "AULowpass", "maker": "Apple", "kind": "EQ", "drawn": false }],
                "notRunning": [
                    { "of": { "strip": "track", "track": 3 }, "state": "starting" },
                    { "of": { "strip": "track", "track": 5 }, "state": "late" },
                    { "of": { "strip": "track", "track": 4 }, "state": "starting" },
                    { "of": { "strip": "track", "track": 2 }, "effect": 1, "state": "missing" },
                    { "of": { "strip": "master" }, "effect": 0, "state": "late" },
                    { "of": { "strip": "bus", "bus": 9 }, "effect": 2, "state": "missing" },
                    { "of": { "strip": "track", "track": 2 }, "effect": 0, "state": "starting" },
                ],
                "project": 7,
            })
        );
    }

    #[test]
    fn an_effect_told_with_its_slot_is_sent_to_the_page_with_it_and_one_still_starting_without() {
        let keys = StripKey::Track(TrackId(2));
        let told = PluginsNotRunning::told_with_slots([
            (PluginAt::Effect(keys, 1), Some(EffectSlotId(12)), NotRunning::Missing),
            (PluginAt::Effect(StripKey::Master, 0), Some(EffectSlotId(4)), NotRunning::Late),
            (PluginAt::Effect(keys, 0), None, NotRunning::Starting),
        ]);
        assert_eq!(
            page_json(PluginsView::of(&PluginScan { scanning: false, found: Vec::new() }, &told, 0))["notRunning"],
            serde_json::json!([
                { "of": { "strip": "track", "track": 2 }, "effect": 1, "slot": 12, "state": "missing" },
                { "of": { "strip": "master" }, "effect": 0, "slot": 4, "state": "late" },
                { "of": { "strip": "track", "track": 2 }, "effect": 0, "state": "starting" },
            ])
        );
    }

    #[test]
    fn the_core_is_handed_the_found_instruments_and_effects_apart_each_effect_with_its_kind_and_whether_a_scan_runs() {
        let scan = PluginScan { scanning: true, found: vec![lowpass(), dls()] };
        assert_eq!(
            scan.for_the_core(),
            PluginsFound {
                scanning: true,
                instruments: vec![PluginFound { id: "au:aumu:dls :appl".to_string(), name: "DLSMusicDevice".to_string(), maker: "Apple".to_string(), kind: None, starts_with: Vec::new() }],
                effects: vec![PluginFound {
                    id: "au:aufx:lpas:appl".to_string(),
                    name: "AULowpass".to_string(),
                    maker: "Apple".to_string(),
                    kind: Some(EffectKind::Eq),
                    starts_with: Vec::new(),
                }],
            }
        );
    }

    fn saws_reverb_listed() -> serde_json::Value {
        serde_json::json!({ "id": SAWS_REVERB, "name": "Reverb", "maker": "SAW", "kind": "Reverb", "drawn": true })
    }

    fn saws_filter_listed() -> serde_json::Value {
        serde_json::json!({ "id": SAWS_FILTER, "name": "Filter", "maker": "SAW", "kind": "Filter", "drawn": true })
    }

    #[test]
    fn saws_reverb_and_filter_are_listed_under_reverb_and_filter_by_saw_and_drawn_by_saw_before_any_scan_and_before_what_each_scan_finds() {
        let mut scan = PluginScan::default();
        assert_eq!(page_json(PluginsView::of(&scan, &PluginsNotRunning::default(), 0))["effects"], serde_json::json!([saws_reverb_listed(), saws_filter_listed()]));

        scan.ended(vec![lowpass(), dls()]);

        let view = page_json(PluginsView::of(&scan, &PluginsNotRunning::default(), 0));
        assert_eq!(view["effects"], serde_json::json!([saws_reverb_listed(), saws_filter_listed(), { "id": "au:aufx:lpas:appl", "name": "AULowpass", "maker": "Apple", "kind": "EQ", "drawn": false }]));
        assert_eq!(view["found"], serde_json::json!([{ "id": "au:aumu:dls :appl", "name": "DLSMusicDevice", "maker": "Apple" }]));
    }

    #[test]
    fn claude_can_put_saws_reverb_on_a_strip_with_nothing_scanned() {
        let found = PluginScan::default().for_the_core();

        let asked = found.effect_asked(SAWS_REVERB).expect("SAW's Reverb is always there");

        assert_eq!((asked.name.as_str(), asked.maker.as_str(), asked.kind), ("Reverb", "SAW", Some(EffectKind::Reverb)));
        assert!(found.in_words().contains("\"Reverb\" by \"SAW\", kind Reverb (id \"saw:reverb\")"), "{}", found.in_words());
    }

    #[test]
    fn claude_can_put_saws_filter_on_a_strip_with_nothing_scanned_and_it_starts_open() {
        let found = PluginScan::default().for_the_core();

        let asked = found.effect_asked(SAWS_FILTER).expect("SAW's Filter is always there");

        assert_eq!((asked.name.as_str(), asked.maker.as_str(), asked.kind), ("Filter", "SAW", Some(EffectKind::Filter)));
        assert_eq!(asked.starts_with, crate::built_in_effects::as_added(SAWS_FILTER.to_string()).state);
        assert!(found.in_words().contains("\"Filter\" by \"SAW\", kind Filter (id \"saw:filter\")"), "{}", found.in_words());
    }

    struct Held {
        scan: Arc<Mutex<PluginScan>>,
        let_go: mpsc::Sender<()>,
        ran_on: mpsc::Receiver<Option<String>>,
        ended: mpsc::Receiver<()>,
    }

    fn a_scan_held_until_let_go() -> (Held, bool) {
        let scan = Arc::new(Mutex::new(PluginScan::default()));
        let (let_go, held) = mpsc::channel();
        let (tell, ran_on) = mpsc::channel();
        let held = Mutex::new(held);
        let find: Find = Arc::new(move || {
            tell.send(thread::current().name().map(str::to_string)).expect("the test listens");
            held.lock().expect("one finder at a time").recv_timeout(A_WHILE).expect("the test lets the scan go");
            vec![dls()]
        });
        let (told_ended, ended) = mpsc::channel();
        let begun = rescan(&scan, &find, move || told_ended.send(()).expect("the test listens")).expect("the scan's thread starts");
        (Held { scan, let_go, ran_on, ended }, begun)
    }

    #[test]
    fn a_scan_runs_on_its_own_thread_and_rescan_returns_while_it_runs() {
        let (held, begun) = a_scan_held_until_let_go();

        assert!(begun);
        assert_eq!(held.ran_on.recv_timeout(A_WHILE).expect("the finder runs"), Some(SCAN_THREAD.to_string()));
        assert!(held.scan.lock().expect("the scan's lock is free while it runs").is_scanning());

        held.let_go.send(()).expect("the finder waits");
        held.ended.recv_timeout(A_WHILE).expect("the scan ends");
        let scan = held.scan.lock().expect("the lock");
        assert!(!scan.is_scanning());
        assert_eq!(scan.found(), [built_in_effects(), vec![dls()]].concat());
    }

    #[test]
    fn a_rescan_while_one_runs_starts_no_second_scan() {
        let (held, _) = a_scan_held_until_let_go();
        held.ran_on.recv_timeout(A_WHILE).expect("the finder runs");
        let never: Find = Arc::new(|| panic!("a second scan must not start"));

        assert!(!rescan(&held.scan, &never, || {}).expect("no thread is needed"));

        held.let_go.send(()).expect("the finder waits");
        held.ended.recv_timeout(A_WHILE).expect("the first scan ends");
    }
}

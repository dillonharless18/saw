use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use saw_engine::{BusLevel, EngineHandle, MasterLevel, TrackLevel};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::meter_hold::{Ballistics, BusKey, MeterHold, Side};

pub(crate) const REPORT_INTERVAL: Duration = Duration::from_millis(33);

struct Report {
    tick: u64,
    transport: TransportView,
    heard: Vec<TrackLevel>,
    buses_heard: Vec<BusLevel>,
    master_heard: MasterLevel,
    sound_stopped: bool,
}

fn report_once(engine: &Mutex<EngineHandle>) -> Option<Report> {
    let mut engine = engine.lock().ok()?;
    engine.free_what_the_audio_thread_handed_back();
    Some(Report {
        tick: engine.playhead_tick(),
        transport: TransportView::of(&engine),
        heard: engine.take_levels(),
        buses_heard: engine.take_bus_levels(),
        master_heard: engine.take_master_level(),
        sound_stopped: engine.sound_stopped_at(Instant::now()),
    })
}

pub(crate) fn spawn_engine_reporter(app: AppHandle, engine: Arc<Mutex<EngineHandle>>) {
    thread::spawn(move || {
        let ballistics = Ballistics::reported_every(REPORT_INTERVAL);
        let mut playhead = LastSent::default();
        let mut transport = LastSent::default();
        let mut levels_sent = LastSent::default();
        let mut sound_stopped = LastSent::default();
        let mut levels = MeterHold::default();
        let mut buses_sent = LastSent::default();
        let mut buses = MeterHold::<BusKey>::default();
        let mut master_sent = LastSent::default();
        let mut master = MeterHold::<Side>::default();
        loop {
            thread::sleep(REPORT_INTERVAL);
            let Some(report) = report_once(&engine) else {
                return;
            };
            levels = levels.after(&report.heard, ballistics);
            buses = buses.after_the_buses(&report.buses_heard, ballistics);
            master = master.after_the_master(report.master_heard, ballistics);
            emit_if_changed(&app, TRANSPORT_EVENT, &mut transport, report.transport);
            emit_if_changed(&app, PLAYHEAD_EVENT, &mut playhead, report.tick);
            emit_if_changed(&app, LEVELS_EVENT, &mut levels_sent, levels.view());
            emit_if_changed(&app, BUS_LEVELS_EVENT, &mut buses_sent, buses.buses_view());
            emit_if_changed(&app, MASTER_LEVEL_EVENT, &mut master_sent, master.sides_view());
            emit_if_changed(&app, SOUND_STOPPED_EVENT, &mut sound_stopped, report.sound_stopped);
        }
    });
}

fn emit_if_changed<T: PartialEq + Clone + Serialize>(app: &AppHandle, event: &str, last: &mut LastSent<T>, now: T) {
    if last.changed_to(now.clone()) {
        let _ = app.emit(event, now);
    }
}

const PLAYHEAD_EVENT: &str = "playhead";
const TRANSPORT_EVENT: &str = "transport";
const LEVELS_EVENT: &str = "levels";
const BUS_LEVELS_EVENT: &str = "bus-levels";
const MASTER_LEVEL_EVENT: &str = "master-level";
const SOUND_STOPPED_EVENT: &str = "sound-stopped";

#[derive(Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
struct TransportView {
    playing: bool,
    recording: bool,
    count_in_beat: Option<u32>,
}

impl TransportView {
    fn of(engine: &EngineHandle) -> Self {
        Self { playing: engine.is_playing(), recording: engine.is_recording(), count_in_beat: engine.count_in_beat() }
    }
}

struct LastSent<T> {
    last: Option<T>,
}

impl<T> Default for LastSent<T> {
    fn default() -> Self {
        Self { last: None }
    }
}

impl<T: PartialEq> LastSent<T> {
    fn changed_to(&mut self, value: T) -> bool {
        if self.last.as_ref() == Some(&value) {
            return false;
        }
        self.last = Some(value);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::page_json;

    #[test]
    fn the_playhead_is_sent_to_the_page_only_when_it_moves() {
        let mut playhead = LastSent::default();
        assert!(playhead.changed_to(0), "the first tick is news");
        assert!(!playhead.changed_to(0));
        assert!(playhead.changed_to(480));
        assert!(!playhead.changed_to(480));
        assert!(playhead.changed_to(0), "back at the cycle's start");
        assert_eq!(PLAYHEAD_EVENT, "playhead");
        assert_eq!(LEVELS_EVENT, "levels");
        assert_eq!(BUS_LEVELS_EVENT, "bus-levels");
        assert_eq!(MASTER_LEVEL_EVENT, "master-level");
        assert_eq!(REPORT_INTERVAL, Duration::from_millis(33));
    }

    #[test]
    fn whether_the_engine_plays_records_or_counts_in_is_sent_to_the_page_once_at_first_and_then_only_when_it_changes() {
        let stopped = TransportView { playing: false, recording: false, count_in_beat: None };
        let playing = TransportView { playing: true, recording: false, count_in_beat: None };
        let recording = TransportView { playing: true, recording: true, count_in_beat: None };
        let counting_in = |beat| TransportView { playing: false, recording: false, count_in_beat: Some(beat) };
        let mut transport = LastSent::default();
        assert!(transport.changed_to(stopped), "the page hears where the engine starts");
        assert!(!transport.changed_to(stopped));
        assert!(transport.changed_to(playing));
        assert!(!transport.changed_to(playing));
        assert!(transport.changed_to(stopped));
        assert!(transport.changed_to(counting_in(1)));
        assert!(!transport.changed_to(counting_in(1)));
        assert!(transport.changed_to(counting_in(2)));
        assert!(transport.changed_to(recording));
        assert!(transport.changed_to(stopped));
        assert_eq!(TRANSPORT_EVENT, "transport");
        assert_eq!(page_json(recording), serde_json::json!({ "playing": true, "recording": true, "countInBeat": null }));
        assert_eq!(page_json(counting_in(3)), serde_json::json!({ "playing": false, "recording": false, "countInBeat": 3 }));
    }

    #[test]
    fn whether_the_sound_has_stopped_is_sent_to_the_page_once_at_first_and_then_only_when_it_changes() {
        let mut sound_stopped = LastSent::default();
        assert!(sound_stopped.changed_to(false), "the page hears that the sound plays");
        assert!(!sound_stopped.changed_to(false));
        assert!(sound_stopped.changed_to(true));
        assert!(!sound_stopped.changed_to(true));
        assert!(sound_stopped.changed_to(false), "the stream ran again");
        assert_eq!(SOUND_STOPPED_EVENT, "sound-stopped");
    }
}

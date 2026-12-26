use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use saw_core::{ClipId, NoteId, NoteRef, NotesWrite, Project, Session, SettingsChange, TrackChange};
use saw_engine::{AudioPool, AudioProcessor, EngineHandle, FakeKeyboard, Listening, VoiceInput, create_engine, play_keys};
use saw_core::tool_input::{SettingsAsked, TrackChangeAsked};
use serde::Serialize;

use crate::dictation::Dictation;
use crate::dictation::fake::FakeRecognizer;
use crate::humming::Voice;
use crate::let_go::Standing;
use crate::plugin_helpers::WindowsBesideTheHelpers;
use crate::where_saved::WhereSaved;
use crate::{AppState, EditResult, NoteRefDto, ProjectView};

pub(crate) mod synthetic_hits;
pub(crate) mod three_strips;

#[expect(clippy::disallowed_methods, reason = "a test swaps songs over its own fake work, with no one to ask")]
pub(crate) fn whatever_stands(standing: &Standing) -> Result<(), String> {
    crate::let_go::whatever_stands(standing)
}

pub(crate) struct FakeWindows(Receiver<saw_core::Command>);

impl WindowsBesideTheHelpers for FakeWindows {
    fn edits(&mut self) -> Vec<saw_core::Command> {
        self.0.try_iter().collect()
    }
}

pub(crate) fn fake_windows() -> (Sender<saw_core::Command>, FakeWindows) {
    let (knobs, windows) = mpsc::channel();
    (knobs, FakeWindows(windows))
}

pub(crate) const DEMO_BAR_1_REWRITE: &str = "1.1.000 C4 1/4 v100\n1.2.000 E4 1/4 v90";

pub(crate) fn rewrite_bar_1(session: &mut Session) -> u32 {
    session.write_notes(NotesWrite::new("Synth", 1, 1, DEMO_BAR_1_REWRITE)).unwrap().id
}

pub(crate) fn keys_of(value: &serde_json::Value) -> Vec<&str> {
    value.as_object().expect("an object").keys().map(String::as_str).collect()
}

pub(crate) fn page_json(value: impl Serialize) -> serde_json::Value {
    serde_json::to_value(value).expect("the page's words")
}

pub(crate) fn whatever_its_edition(project: &serde_json::Value) -> serde_json::Value {
    let mut project = project.clone();
    project.as_object_mut().expect("a project's words").remove("edition");
    project
}

pub(crate) fn demo_session() -> Session {
    Session::new(Project::demo())
}

pub(crate) fn note(clip: u32, note: u32) -> NoteRef {
    NoteRef {
        clip: ClipId(clip),
        note: NoteId(note),
    }
}

pub(crate) fn edit_result() -> EditResult {
    EditResult {
        project: ProjectView::of(&demo_session()),
        notes: vec![NoteRefDto::from(note(1, 2))],
    }
}

pub(crate) struct NoMic;

impl VoiceInput for NoMic {
    fn name(&self) -> Option<String> {
        None
    }

    fn open(&mut self) -> Result<Listening, String> {
        Err("no default input device".to_string())
    }
}

pub(crate) fn app_state_on_an_engine(session: Session, sample_rate: u32) -> (AppState, AudioProcessor) {
    let (handle, processor) = create_engine(sample_rate);
    (app_state_on(handle, FakeKeyboard::named(&[]), session, sample_rate), processor)
}

pub(crate) fn app_state_on(mut handle: EngineHandle, keyboard: FakeKeyboard, session: Session, sample_rate: u32) -> AppState {
    let (keys, keyboards) = play_keys(keyboard, handle.take_live_keys().expect("live keys, once"));
    let recorded = handle.take_recorded().expect("the recorded notes, once");
    AppState {
        engine: Arc::new(Mutex::new(handle)),
        keys,
        keyboards: Mutex::new(keyboards),
        session: Arc::new(Mutex::new(session)),
        where_saved: Arc::new(Mutex::new(WhereSaved::NotYet)),
        opened: Arc::default(),
        outside_apps: Mutex::new(None),
        reopen_forgone: AtomicBool::default(),
        safety_copies: Default::default(),
        voice: Mutex::new(Voice::from(Box::new(NoMic))),
        keeping_taught_sounds: Mutex::default(),
        takes: Mutex::default(),
        recorder: Mutex::new(crate::recorder::Gathering::from(recorded)),
        dictation: Mutex::new(Dictation::from(Box::new(FakeRecognizer::granted()), Box::new(NoMic))),
        editor: Arc::default(),
        audio: Arc::new(Mutex::new(AudioPool::new(sample_rate))),
        in_edit_order: Arc::default(),
        audio_picks: Mutex::default(),
        example_picks: Mutex::default(),
        exporting: Arc::default(),
        grid_step_sent: AtomicU64::default(),
        plugins: Arc::new(Mutex::new(crate::plugin_helpers::PluginHelpers::new(crate::plugin_tracks::live_helper_start(sample_rate)))),
        scan: Arc::default(),
        find: Arc::new(Vec::new),
        learned_stresses: Default::default(),
        saved_lenses: Default::default(),
        sample_rate,
    }
}

pub(crate) fn with_no_plugin_helper(sample_rate: u32) -> crate::plugin_helpers::HelperStart {
    crate::plugin_helpers::HelperStart {
        program: std::path::PathBuf::from("/no/such/saw-plugin-helper"),
        sample_rate,
        deadline: saw_plugin_host::Deadline::SharedInEachCallback,
        starts_within: crate::plugin_helpers::PLUGINS_START_WITHIN,
    }
}

pub(crate) fn saws_reverb() -> saw_core::PluginRef {
    saw_core::PluginRef { id: crate::built_in_effects::SAWS_REVERB.to_string(), state: Vec::new() }
}

pub(crate) fn saws_filter() -> saw_core::PluginRef {
    saw_core::PluginRef { id: crate::built_in_effects::SAWS_FILTER.to_string(), state: Vec::new() }
}

pub(crate) fn saws_filter_at(mode: u8, resonance: u8, cutoff_hz: f32) -> saw_core::PluginRef {
    saws_filter_wobbling(mode, resonance, cutoff_hz, [0, 50, 0])
}

pub(crate) fn saws_filter_wobbling(mode: u8, resonance: u8, cutoff_hz: f32, [rate, depth, shape]: [u8; 3]) -> saw_core::PluginRef {
    saw_core::PluginRef { state: [vec![mode, resonance], cutoff_hz.to_le_bytes().to_vec(), vec![rate, depth, shape]].concat(), ..saws_filter() }
}

pub(crate) fn dls_found() -> saw_plugin_host::Found {
    saw_plugin_host::Found { id: "au:aumu:dls :appl".to_string(), name: "DLSMusicDevice".to_string(), maker: "Apple".to_string(), kind: saw_plugin_host::PluginKind::Instrument, declared: vec![] }
}

pub(crate) fn lowpass_found() -> saw_plugin_host::Found {
    saw_plugin_host::Found { id: "au:aufx:lpas:appl".to_string(), name: "AULowpass".to_string(), maker: "Apple".to_string(), kind: saw_plugin_host::PluginKind::Effect, declared: ["Effects", "Filter", "Equalizer"].map(String::from).to_vec() }
}

pub(crate) fn settings_asked(changed: serde_json::Value) -> SettingsAsked {
    let mut asked = serde_json::json!({
        "lengthBars": null, "cycleStartBar": null, "cycleEndBar": null, "cycleStartBeat": null, "cycleEndBeat": null,
        "cycleOn": null, "tempoBpm": null, "key": null, "clearKey": false, "masterVolume": null
    });
    asked.as_object_mut().expect("an object").extend(changed.as_object().expect("an object").clone());
    serde_json::from_value(asked).expect("the page's words for set_project")
}

pub(crate) fn scan_that_found(found: Vec<saw_plugin_host::Found>) -> crate::plugin_scan::PluginScan {
    let mut scan = crate::plugin_scan::PluginScan::default();
    scan.ended(found);
    scan
}

pub(crate) const PLAYED_AT: u32 = 48_000;
const STEREO: usize = 2;
const A_SECOND: usize = PLAYED_AT as usize;

pub(crate) struct Playing {
    pub state: AppState,
    pub processor: AudioProcessor,
}

impl Playing {
    pub fn opened_with_nothing_scanned_and_no_plugin_helper(project: Project) -> Playing {
        let (state, processor) = app_state_on_an_engine(Session::new(Project::new(120.0, saw_core::TimeSignature::new(4, 4))), PLAYED_AT);
        *state.plugins.lock().unwrap() = crate::plugin_helpers::PluginHelpers::new(with_no_plugin_helper(PLAYED_AT));
        crate::replace_session(&state, Session::new(project), None, AudioPool::new(PLAYED_AT)).expect("the project opens");
        Playing { state, processor }
    }

    pub fn heard_for_a_second(&mut self) -> Vec<f32> {
        {
            let mut engine = self.state.engine.lock().unwrap();
            engine.seek(0);
            engine.play();
        }
        let heard = self.heard_next(A_SECOND);
        self.state.engine.lock().unwrap().stop();
        heard
    }

    pub fn heard_for_a_second_and_a_second_after_stop(&mut self) -> Vec<f32> {
        let mut heard = self.heard_for_a_second();
        heard.extend(self.heard_next(A_SECOND));
        heard
    }

    pub fn heard_next(&mut self, frames: usize) -> Vec<f32> {
        let mut heard = vec![0.0; frames * STEREO];
        self.processor.process(&mut heard, STEREO);
        heard
    }

    pub fn follow_the_controls(&self) {
        let found = self.state.scan.lock().unwrap().found().to_vec();
        crate::plugin_controls::controls_followed(&self.state, &found).expect("the controls are followed");
    }

    pub fn claude_sets(&self, session: &mut Session, change: TrackChange<'_>) -> SettingsChange {
        let asked = session.controls_asked(&change).expect("a set of a plugin's controls").expect("the set is wanted");
        let changed = crate::plugin_controls::controls_set_off_the_lock(&self.state.plugins, &asked.to_set);
        session.take_controls_set(&asked, changed).expect("Claude's change is taken")
    }

    pub fn claude_asks(&self, change: serde_json::Value) {
        let change: TrackChangeAsked = serde_json::from_value(change).expect("Claude's words");
        crate::tools::track_change_asked(&self.state, change).expect("Claude's change is taken");
    }

    pub fn what_the_page_is_told(&self) -> serde_json::Value {
        let scan = self.state.scan.lock().unwrap();
        let mut plugins = self.state.plugins.lock().unwrap();
        page_json(crate::plugin_scan::PluginsView::of(&scan, &plugins.not_running()))
    }
}


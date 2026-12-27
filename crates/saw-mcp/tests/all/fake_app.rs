use std::collections::BTreeSet;
use std::future::{Future, ready};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use saw_core::tool_input::{Fields, ViewChangeAsked, set_notes_behind, set_view};
use saw_core::{Clip, ControlsChanged, ControlsToSet, Note, NoteRef, NotesWrite, Output, OutsideWork, PPQ, Pan, Project, Proposer, Session, SteppedChange, TimeSignature, ToolbarItem};
use saw_mcp::{
    Answer, CHANGE_HELD, Doorkeeper, Editor, Gate, INSTRUCTIONS, LinesDone, Listed, User, asking_in_words, not_let_in_words, NOTHING_SELECTED, NO_NOTES_SELECTED, OpenSession, Opened, SawMcp, Seen, Selected, another_project_opened, bars,
    overview, proposals, serve,
};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines, ReadHalf, WriteHalf};

const BAR: u64 = 4 * PPQ;
const C4: u8 = 60;
const E4: u8 = 64;
const G3: u8 = 55;
const ROOM_FOR_A_LONG_READ: usize = 1 << 20;

#[derive(Clone, Copy)]
enum Version {
    WithHandshake,
    Stateless,
}

impl Version {
    fn name(self) -> &'static str {
        match self {
            Version::WithHandshake => "2025-11-25",
            Version::Stateless => "2026-07-28",
        }
    }
}

fn nothing_proposed() -> Session {
    let mut p = Project::new(96.0, TimeSignature::new(4, 4));
    let track = p.add_track("Synth");
    let clip = p.add_clip(Clip::midi(4 * BAR, vec![Note::new(C4, 0, PPQ, 100), Note::new(E4, 2 * BAR, PPQ, 90)]));
    p.place_clip(track, clip, 0);
    Session::new(p)
}

fn test_session() -> Session {
    let mut s = nothing_proposed();
    s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 D4 1/4 v100")).unwrap();
    s.outside_agent("Cursor").write_notes(NotesWrite::new("Synth", 2, 2, "2.1.000 G4 1/4 v100")).unwrap();
    s
}

struct FakeApp {
    version: Version,
    name: &'static str,
    to_saw: WriteHalf<DuplexStream>,
    from_saw: Lines<BufReader<ReadHalf<DuplexStream>>>,
    next_id: u64,
}

impl FakeApp {
    async fn connect(version: Version, name: &'static str) -> FakeApp {
        FakeApp::connect_to(version, name, Arc::new(Mutex::new(test_session()))).await
    }

    async fn connect_to(version: Version, name: &'static str, session: Arc<Mutex<Session>>) -> FakeApp {
        FakeApp::connect_seeing(version, name, SawMcp::over(session)).await
    }

    async fn connect_seeing<S: OpenSession, E: Editor, G: Gate>(version: Version, name: &'static str, saw: SawMcp<S, E, G>) -> FakeApp {
        let (app_end, saw_end) = tokio::io::duplex(ROOM_FOR_A_LONG_READ);
        tokio::spawn(async move {
            if let Ok(running) = serve(saw, saw_end).await {
                let _ = running.waiting().await;
            }
        });
        let (from_saw, to_saw) = tokio::io::split(app_end);
        FakeApp { version, name, to_saw, from_saw: BufReader::new(from_saw).lines(), next_id: 1 }
    }

    fn meta(&self) -> Value {
        json!({
            "io.modelcontextprotocol/protocolVersion": self.version.name(),
            "io.modelcontextprotocol/clientCapabilities": {},
            "io.modelcontextprotocol/clientInfo": { "name": self.name, "version": "1.0" }
        })
    }

    fn with_meta(&self, params: Value) -> Value {
        match (self.version, params) {
            (Version::Stateless, Value::Object(mut fields)) => {
                fields.insert("_meta".to_string(), self.meta());
                Value::Object(fields)
            }
            (_, params) => params,
        }
    }

    async fn send(&mut self, message: Value) {
        let line = format!("{message}\n");
        self.to_saw.write_all(line.as_bytes()).await.unwrap();
    }

    async fn ask(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        let params = self.with_meta(params);
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).await;
        loop {
            let line = self.from_saw.next_line().await.unwrap().expect("SAW answers before closing");
            let reply: Value = serde_json::from_str(&line).unwrap();
            if reply["id"] == json!(id) {
                return reply;
            }
        }
    }

    async fn open(&mut self) -> Value {
        match self.version {
            Version::WithHandshake => {
                let opened = self
                    .ask(
                        "initialize",
                        json!({ "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": self.name, "version": "1.0" } }),
                    )
                    .await;
                self.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).await;
                opened
            }
            Version::Stateless => {
                let meta = self.meta();
                self.ask("server/discover", json!({ "_meta": meta })).await
            }
        }
    }

    async fn tool_names(&mut self) -> Vec<String> {
        let listed = self.ask("tools/list", json!({})).await;
        listed["result"]["tools"].as_array().unwrap().iter().map(|tool| tool["name"].as_str().unwrap().to_string()).collect()
    }

    async fn call(&mut self, tool: &str, arguments: Value) -> (String, bool) {
        let called = self.ask("tools/call", json!({ "name": tool, "arguments": arguments })).await;
        let result = &called["result"];
        assert!(called["error"].is_null(), "{called}");
        (result["content"][0]["text"].as_str().unwrap().to_string(), result["isError"] == json!(true))
    }
}

fn app(name: &str) -> Proposer {
    Proposer::App(name.to_string())
}

async fn an_app_lists_the_tools_and_reads_the_overview_bars_and_proposals(version: Version) {
    let mut cursor = FakeApp::connect(version, "Cursor").await;
    let opened = cursor.open().await;
    let session = test_session();

    assert_eq!(opened["result"]["instructions"], json!(INSTRUCTIONS), "{opened}");
    assert_eq!(cursor.tool_names().await, [
        "project_overview",
        "read_bars",
        "list_proposals",
        "plugin_controls",
        "write_notes",
        "copy_bars",
        "transform_notes",
        "finish_proposal",
        "bring_back",
        "last_proposal",
        "set_project",
        "change_track",
        "change_clip",
        "mix_track",
        "selection_and_view",
        "set_view",
        "set_notes_behind"
    ]);
    assert_eq!(cursor.call("project_overview", json!({})).await, (overview(&session, &app("Cursor")), false));
    assert_eq!(
        cursor.call("read_bars", json!({ "start_bar": 1, "end_bar": 3 })).await,
        (bars(session.project(), session.audio_missing(), &json!({ "start_bar": 1, "end_bar": 3 })).unwrap(), false)
    );
    let (listed, refused) = cursor.call("list_proposals", json!({})).await;
    assert_eq!((listed.as_str(), refused), (proposals(&session, &app("Cursor"), SystemTime::now()).as_str(), false));
    assert!(listed.starts_with("A change you proposed is still open"), "{listed}");
}

async fn another_app_is_told_whose_proposal_is_open(version: Version) {
    let mut zed = FakeApp::connect(version, "Zed").await;
    zed.open().await;

    let (listed, _) = zed.call("list_proposals", json!({})).await;

    assert!(listed.starts_with("A change the app \"Cursor\" proposed is still open"), "{listed}");
}

async fn a_bad_request_gets_the_shared_checks_refusal_as_a_tool_error(version: Version) {
    let mut cursor = FakeApp::connect(version, "Cursor").await;
    cursor.open().await;

    let answered = cursor.call("read_bars", json!({ "start_bar": 0, "end_bar": 2.5 })).await;

    assert_eq!(
        answered,
        ("INVALID_INPUT: start_bar and end_bar must be whole numbers from 1, got {\"end_bar\":2.5,\"start_bar\":0}".to_string(), true)
    );
}

async fn cursor_on(version: Version, session: &Arc<Mutex<Session>>) -> FakeApp {
    let mut cursor = FakeApp::connect_to(version, "Cursor", Arc::clone(session)).await;
    cursor.open().await;
    cursor
}

fn shared() -> Arc<Mutex<Session>> {
    Arc::new(Mutex::new(nothing_proposed()))
}

fn open_proposal(session: &Arc<Mutex<Session>>) -> Option<(u32, Proposer)> {
    session.lock().unwrap().proposal().map(|open| (open.id, open.by.clone()))
}

fn a_g_in_bar(bar: u32) -> Value {
    json!({ "track": "Synth", "start_bar": bar, "end_bar": bar, "notes": format!("{bar}.1.000 G4 1/4 v100"), "summary": "A G on the downbeat." })
}

async fn an_app_writes_notes_and_saw_holds_its_open_proposal(version: Version) {
    let session = shared();
    let mut cursor = cursor_on(version, &session).await;

    let (told, refused) = cursor.call("write_notes", a_g_in_bar(2)).await;

    assert!(!refused, "{told}");
    assert!(told.starts_with("Wrote bar 2 on the track \"Synth\". It opened your proposal 1."), "{told}");
    assert_eq!(open_proposal(&session), Some((1, app("Cursor"))));
}

async fn an_app_copies_and_transforms_into_the_same_proposal_then_finishes_it(version: Version) {
    let session = shared();
    let mut cursor = cursor_on(version, &session).await;
    cursor.call("write_notes", a_g_in_bar(1)).await;

    let (copied, _) = cursor
        .call("copy_bars", json!({ "track": "Synth", "from_start_bar": 1, "from_end_bar": 1, "to_start_bar": 2, "times": 1, "on_top": false, "summary": "Again." }))
        .await;
    let (transformed, _) = cursor
        .call(
            "transform_notes",
            json!({ "target": "bars", "track": "Synth", "start_bar": 1, "end_bar": 2, "operations": [{ "operation": "transpose", "semitones": -12 }], "summary": "Down an octave." }),
        )
        .await;
    let heard: Vec<u8> = session.lock().unwrap().audible().timeline_notes().iter().map(|note| note.pitch).collect();
    let (finished, _) = cursor.call("finish_proposal", json!({})).await;
    let (written_after, _) = cursor.call("write_notes", a_g_in_bar(4)).await;

    assert!(copied.contains("It joined your proposal 1."), "{copied}");
    assert!(transformed.contains("It joined your proposal 1."), "{transformed}");
    assert!(finished.starts_with("Your proposal 1 is finished."), "{finished}");
    assert!(written_after.contains("It opened your proposal 2."), "{written_after}");
    assert_eq!(heard, [G3, G3, E4]);
}

async fn an_app_is_told_what_became_of_its_proposal(version: Version) {
    let session = shared();
    let mut cursor = cursor_on(version, &session).await;

    cursor.call("write_notes", a_g_in_bar(1)).await;
    session.lock().unwrap().accept(1).unwrap();
    let (accepted, _) = cursor.call("last_proposal", json!({})).await;

    cursor.call("write_notes", a_g_in_bar(2)).await;
    session.lock().unwrap().reject();
    let (rejected, _) = cursor.call("last_proposal", json!({})).await;

    cursor.call("write_notes", a_g_in_bar(3)).await;
    session.lock().unwrap().write_notes(NotesWrite::new("Synth", 4, 4, "4.1.000 D4 1/4 v100")).unwrap();
    let (set_aside, _) = cursor.call("last_proposal", json!({})).await;
    let (listed, _) = cursor.call("list_proposals", json!({})).await;

    assert!(accepted.starts_with("The user accepted your last proposal, number 1"), "{accepted}");
    assert!(rejected.starts_with("The user rejected your last proposal, number 2"), "{rejected}");
    assert!(set_aside.starts_with("Your last proposal, number 3, was replaced by a newer proposal from SAW's assistant."), "{set_aside}");
    assert!(listed.starts_with(&set_aside), "{listed}");
}

async fn an_app_brings_a_set_aside_proposal_back(version: Version) {
    let session = shared();
    let mut cursor = cursor_on(version, &session).await;
    cursor.call("write_notes", a_g_in_bar(3)).await;
    session.lock().unwrap().write_notes(NotesWrite::new("Synth", 4, 4, "4.1.000 D4 1/4 v100")).unwrap();

    let (brought, refused) = cursor.call("bring_back", json!({ "id": 1 })).await;

    assert!(!refused, "{brought}");
    assert!(brought.starts_with("Brought back proposal 1 as proposal 3, which is now open."), "{brought}");
    assert_eq!(open_proposal(&session), Some((3, app("Cursor"))));
}

async fn no_tool_accepts_a_proposal(version: Version) {
    let session = shared();
    let mut cursor = cursor_on(version, &session).await;
    cursor.call("write_notes", a_g_in_bar(3)).await;

    session.lock().unwrap().write_notes(NotesWrite::new("Synth", 4, 4, "4.1.000 D4 1/4 v100")).unwrap();
    cursor.call("bring_back", json!({ "id": 1 })).await;
    cursor.call("finish_proposal", json!({})).await;
    cursor.call("last_proposal", json!({})).await;
    let listed = cursor.ask("tools/list", json!({})).await;
    let (refused, is_error) = cursor.call("accept_proposal", json!({ "id": 3 })).await;

    for tool in listed["result"]["tools"].as_array().unwrap() {
        let name = tool["name"].as_str().unwrap();
        assert!(!name.contains("accept") && !name.contains("reject"), "{name}");
    }
    assert!(is_error && refused.starts_with("INVALID_INPUT: there is no tool \"accept_proposal\""), "{refused}");
    assert_eq!(open_proposal(&session), Some((3, app("Cursor"))));
    let in_the_music: Vec<u8> = session.lock().unwrap().project().timeline_notes().iter().map(|note| note.pitch).collect();
    assert_eq!(in_the_music, [C4, E4]);
}

struct OpenInSaw {
    session: Mutex<Session>,
    opened: Mutex<Opened>,
}

impl OpenInSaw {
    fn on(session: Session, opened: Opened) -> Arc<OpenInSaw> {
        Arc::new(OpenInSaw { session: Mutex::new(session), opened: Mutex::new(opened) })
    }

    fn open_another(&self, session: Session, opened: Opened) {
        let mut open = self.session.lock().unwrap();
        *open = session;
        *self.opened.lock().unwrap() = opened;
    }
}

impl OpenSession for OpenInSaw {
    fn look<R>(&self, at: impl FnOnce(&Session) -> R) -> Result<R, String> {
        self.session.look(at)
    }

    fn change<R, S, P>(&self, edit: impl FnOnce(&mut Session) -> R, seen: impl FnOnce(R, &Session) -> S, publish: impl FnOnce(S) -> P) -> Result<P, String> {
        self.session.change(edit, seen, publish)
    }

    fn opened(&self) -> Opened {
        self.opened.lock().unwrap().clone()
    }

    fn recording(&self) -> bool {
        false
    }

    fn set_plugin_controls(&self, to_set: &ControlsToSet) -> Result<ControlsChanged, String> {
        self.session.set_plugin_controls(to_set)
    }
}

fn song_b() -> Session {
    let mut p = Project::new(120.0, TimeSignature::new(3, 4));
    let track = p.add_track("Synth");
    let clip = p.add_clip(Clip::midi(4 * BAR, vec![Note::new(G3, 0, PPQ, 80)]));
    p.place_clip(track, clip, 0);
    Session::new(p)
}

async fn cursor_in_song_a(version: Version) -> (FakeApp, Arc<OpenInSaw>) {
    let saw = OpenInSaw::on(test_session(), Opened::named(1, "Song A"));
    let mut cursor = FakeApp::connect_seeing(version, "Cursor", SawMcp::over(Arc::clone(&saw))).await;
    cursor.open().await;
    (cursor, saw)
}

async fn opening_another_project_tells_the_agent_and_its_next_read_is_of_it(version: Version) {
    let (mut cursor, saw) = cursor_in_song_a(version).await;
    let (before, _) = cursor.call("project_overview", json!({})).await;

    saw.open_another(song_b(), Opened::named(2, "Song B"));
    let (after, refused) = cursor.call("project_overview", json!({})).await;
    let (again, _) = cursor.call("project_overview", json!({})).await;

    let song_b_overview = overview(&song_b(), &app("Cursor"));
    assert_eq!(before, overview(&test_session(), &app("Cursor")));
    assert!(!refused, "{after}");
    assert_eq!(after, another_project_opened(Some(1), &Opened::named(2, "Song B")).unwrap() + &song_b_overview);
    assert!(after.starts_with("The user opened another project in SAW: the project \"Song B\"."), "{after}");
    assert_eq!(again, song_b_overview);
}

async fn a_change_asked_just_after_another_project_opened_is_held(version: Version) {
    let (mut cursor, saw) = cursor_in_song_a(version).await;
    cursor.call("project_overview", json!({})).await;

    saw.open_another(song_b(), Opened::unsaved(2));
    let (held, refused) = cursor.call("write_notes", a_g_in_bar(2)).await;
    let nothing_proposed = saw.look(|session| session.proposal().is_none()).unwrap();
    let (written, _) = cursor.call("write_notes", a_g_in_bar(2)).await;

    assert!(refused, "{held}");
    assert!(held.starts_with("The user opened another project in SAW: a new project, not saved yet."), "{held}");
    assert!(held.ends_with(CHANGE_HELD), "{held}");
    assert!(nothing_proposed);
    assert!(written.contains("It opened your proposal 1."), "{written}");
}

struct OpensAnotherWhileAnswering {
    saw: Arc<OpenInSaw>,
}

impl Editor for OpensAnotherWhileAnswering {
    fn seen(&self) -> impl Future<Output = Result<Seen, String>> + Send {
        let notes = self.saw.look(|session| session.project().timeline_notes().iter().map(|note| note.id).collect()).unwrap();
        self.saw.open_another(song_b(), Opened::named(2, "Song B"));
        ready(Ok(Seen { selected: Selected::Notes(notes), showing: None, in_view: None }))
    }

    fn show(&self, _: ViewChangeAsked) -> impl Future<Output = Result<LinesDone, String>> + Send {
        ready(Ok(Vec::new()))
    }

    type Shown = ();

    fn shown(&self, _: &Session) {}

    fn worked(&self, _: OutsideWork, (): ()) {}
}

async fn another_project_opened_while_the_window_answers_holds_the_change(version: Version) {
    let saw = OpenInSaw::on(test_session(), Opened::named(1, "Song A"));
    let mcp = SawMcp::over(Arc::clone(&saw)).seeing(OpensAnotherWhileAnswering { saw: Arc::clone(&saw) });
    let mut cursor = FakeApp::connect_seeing(version, "Cursor", mcp).await;
    cursor.open().await;
    cursor.call("project_overview", json!({})).await;

    let (held, refused) = cursor
        .call("transform_notes", json!({ "target": "selection", "operations": [{ "operation": "transpose", "semitones": 12 }], "summary": "Up an octave." }))
        .await;

    assert!(refused && held.starts_with("The user opened another project in SAW: the project \"Song B\"."), "{held}");
    assert!(saw.look(|session| session.proposal().is_none()).unwrap());
}

fn track_names(session: &Arc<Mutex<Session>>) -> Vec<String> {
    session.lock().unwrap().project().tracks().iter().map(|track| track.name.clone()).collect()
}

async fn an_app_changes_the_tempo_tracks_a_clip_and_the_mix_at_once(version: Version) {
    let session = shared();
    let mut cursor = cursor_on(version, &session).await;

    let (tempo, _) = cursor.call("set_project", json!({ "tempo_bpm": 100 })).await;
    let (added, _) = cursor.call("change_track", json!({ "operation": "add", "name": "Bass", "sound": "bass" })).await;
    let (renamed, _) = cursor.call("change_track", json!({ "operation": "rename", "track": "Bass", "name": "Low end" })).await;
    let (split, _) = cursor.call("change_clip", json!({ "operation": "split", "track": "Synth", "bar": 3 })).await;
    let (muted, refused) = cursor.call("mix_track", json!({ "track": "Low end", "muted": true })).await;

    assert_eq!(tempo, "Done: Tempo 96 → 100 bpm. It took effect at once: the user hears it, sees it in SAW and can undo it there.");
    assert!(added.starts_with("Done: Added the track \"Bass\""), "{added}");
    assert!(added.ends_with("It has no notes yet: propose some with write_notes, naming the track as it is named here."), "{added}");
    assert!(renamed.starts_with("Done: Renamed the track \"Bass\" to \"Low end\""), "{renamed}");
    assert!(split.starts_with("Done: Split"), "{split}");
    assert!(!refused, "{muted}");
    assert!(muted.starts_with("Done: Muted \"Low end\". It took effect at once"), "{muted}");
    let s = session.lock().unwrap();
    assert_eq!(s.project().tempo_bpm(), 100.0);
    assert_eq!(s.project().tracks().iter().map(|track| track.name.as_str()).collect::<Vec<_>>(), ["Synth", "Low end"]);
    assert_eq!(s.project().tracks()[0].placements.len(), 2);
    assert!(s.project().tracks()[1].strip.muted);
    assert!(s.app_changes().iter().all(|change| change.by == app("Cursor")));
    assert_eq!(s.app_changes().len(), 5);
}

async fn the_user_undoes_an_apps_change_in_one_step(version: Version) {
    let session = shared();
    let mut cursor = cursor_on(version, &session).await;

    cursor.call("change_track", json!({ "operation": "add", "name": "Bass", "sound": "bass" })).await;
    session.lock().unwrap().undo().unwrap();

    assert_eq!(track_names(&session), ["Synth"]);
}

async fn an_apps_change_that_sets_the_open_proposal_aside_says_so(version: Version) {
    let session = shared();
    let mut cursor = cursor_on(version, &session).await;
    cursor.call("write_notes", a_g_in_bar(2)).await;

    let (renamed, _) = cursor.call("change_track", json!({ "operation": "rename", "track": "Synth", "name": "Lead" })).await;
    let (added, _) = cursor.call("change_track", json!({ "operation": "add", "sound": "bass" })).await;

    assert!(!renamed.contains("set aside"), "{renamed}");
    assert!(added.contains("The proposal that was open (number 1) was set aside; the user can bring it back."), "{added}");
    assert_eq!(open_proposal(&session), None);
}

async fn a_bad_change_is_refused_and_changes_nothing(version: Version) {
    let session = shared();
    let mut cursor = cursor_on(version, &session).await;

    let (refused, is_error) = cursor.call("change_track", json!({ "operation": "rename", "track": "Nope", "name": "Lead" })).await;

    assert!(is_error, "{refused}");
    assert_eq!(track_names(&session), ["Synth"]);
    assert!(session.lock().unwrap().app_changes().is_empty());
}

#[tokio::test]
async fn over_2025_11_25_an_app_changes_the_tempo_tracks_a_clip_and_the_mix_at_once() {
    an_app_changes_the_tempo_tracks_a_clip_and_the_mix_at_once(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_an_app_changes_the_tempo_tracks_a_clip_and_the_mix_at_once() {
    an_app_changes_the_tempo_tracks_a_clip_and_the_mix_at_once(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_the_user_undoes_an_apps_change_in_one_step() {
    the_user_undoes_an_apps_change_in_one_step(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_the_user_undoes_an_apps_change_in_one_step() {
    the_user_undoes_an_apps_change_in_one_step(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_an_apps_change_that_sets_the_open_proposal_aside_says_so() {
    an_apps_change_that_sets_the_open_proposal_aside_says_so(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_an_apps_change_that_sets_the_open_proposal_aside_says_so() {
    an_apps_change_that_sets_the_open_proposal_aside_says_so(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_a_bad_change_is_refused_and_changes_nothing() {
    a_bad_change_is_refused_and_changes_nothing(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_a_bad_change_is_refused_and_changes_nothing() {
    a_bad_change_is_refused_and_changes_nothing(Version::Stateless).await;
}

#[derive(Clone)]
struct FakeEditor {
    seen: Seen,
    shown: Arc<Mutex<Vec<ViewChangeAsked>>>,
    worked: Arc<Mutex<Vec<OutsideWork>>>,
}

const SHOWN: [&str; 2] = ["The editor shows the track \"Synth\"", "Bars 2 to 3 in view"];

impl FakeEditor {
    fn seeing(selected: Selected) -> FakeEditor {
        let synth = nothing_proposed().project().tracks()[0].id;
        FakeEditor { seen: Seen { selected, showing: Some(synth), in_view: Some(0..4 * BAR) }, shown: Arc::default(), worked: Arc::default() }
    }
}

impl Editor for FakeEditor {
    fn seen(&self) -> impl Future<Output = Result<Seen, String>> + Send {
        ready(Ok(self.seen.clone()))
    }

    fn show(&self, change: ViewChangeAsked) -> impl Future<Output = Result<LinesDone, String>> + Send {
        self.shown.lock().unwrap().push(change);
        ready(Ok(SHOWN.map(str::to_string).to_vec()))
    }

    type Shown = ();

    fn shown(&self, _: &Session) {}

    fn worked(&self, work: OutsideWork, (): ()) {
        self.worked.lock().unwrap().push(work);
    }
}

fn every_note(session: &Arc<Mutex<Session>>) -> Vec<NoteRef> {
    session.lock().unwrap().project().timeline_notes().iter().map(|note| note.id).collect()
}

async fn cursor_seeing(version: Version, session: &Arc<Mutex<Session>>, editor: &FakeEditor) -> FakeApp {
    let mut cursor = FakeApp::connect_seeing(version, "Cursor", SawMcp::over(Arc::clone(session)).seeing(editor.clone())).await;
    cursor.open().await;
    cursor
}

async fn an_app_reads_the_selection_and_the_bars_in_view(version: Version) {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(every_note(&session)));
    let mut cursor = cursor_seeing(version, &session, &editor).await;

    let (seen, refused) = cursor.call("selection_and_view", json!({})).await;

    assert!(!refused, "{seen}");
    assert!(seen.starts_with("Selected: 2 notes, bars 1 to 3\n"), "{seen}");
    assert!(seen.contains("1.1.000 C4") && seen.contains("3.1.000 E4"), "{seen}");
    assert!(seen.ends_with("The editor shows the track \"Synth\", with bars 1 to 4 in view.\n"), "{seen}");
}

async fn an_app_transforms_the_selected_notes(version: Version) {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(every_note(&session)[1..].to_vec()));
    let mut cursor = cursor_seeing(version, &session, &editor).await;

    let (told, refused) = cursor
        .call("transform_notes", json!({ "target": "selection", "operations": [{ "operation": "transpose", "semitones": 12 }], "summary": "Up an octave." }))
        .await;
    let heard: Vec<u8> = session.lock().unwrap().audible().timeline_notes().iter().map(|note| note.pitch).collect();

    assert!(!refused, "{told}");
    assert!(told.starts_with("Transformed the 1 note(s) the user has selected. It opened your proposal 1."), "{told}");
    assert_eq!(heard, [C4, E4 + 12]);
    assert_eq!(open_proposal(&session), Some((1, app("Cursor"))));
}

async fn an_app_changes_the_view_through_the_editor(version: Version) {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(version, &session, &editor).await;
    let asked = json!({ "track": "Synth", "show_start_bar": 2, "show_end_bar": 3, "select": "bars", "select_start_bar": 2, "select_end_bar": 3 });

    let (told, refused) = cursor.call("set_view", asked.clone()).await;

    assert_eq!(
        (told.as_str(), refused),
        (
            "Done: The editor shows the track \"Synth\"; Bars 2 to 3 in view. This is the user's view of the project: the music has not changed, and there is nothing here to undo.",
            false
        )
    );
    assert_eq!(*editor.shown.lock().unwrap(), [ViewChangeAsked::View(set_view(Fields::of(&asked), "").unwrap())]);
    assert_eq!(open_proposal(&session), None);
}

fn notes_behind(read: Value) -> ViewChangeAsked {
    ViewChangeAsked::NotesBehind(set_notes_behind(Fields::of(&read), "").unwrap())
}

async fn an_app_sets_the_notes_behind_through_the_editor_and_its_proposal_stays_open(version: Version) {
    let session = Arc::new(Mutex::new(test_session()));
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(version, &session, &editor).await;
    let asks = [json!({ "all": "off" }), json!({ "all": "on" }), json!({ "track": "Synth", "on_others": "off", "others_here": "on" }), json!({ "track": "Synth", "on_others": "unchanged", "others_here": "off" })];
    let open_before = open_proposal(&session);
    assert_eq!(open_before, Some((2, app("Cursor"))));

    let mut answers = Vec::new();
    for asked in &asks {
        answers.push(cursor.call("set_notes_behind", asked.clone()).await);
    }

    let done = format!("Done: {}. {} {}", SHOWN.join("; "), saw_mcp::SAVED_NOT_AN_UNDO_STEP, saw_mcp::ONLY_THE_VIEW);
    assert_eq!(answers, vec![(done, false); 4]);
    assert_eq!(*editor.shown.lock().unwrap(), [
        notes_behind(json!({ "all": false })),
        notes_behind(json!({ "all": true })),
        notes_behind(json!({ "track": "Synth", "on_others": false, "others_here": true })),
        notes_behind(json!({ "track": "Synth", "others_here": false })),
    ]);
    assert_eq!(open_proposal(&session), open_before);
}

async fn a_notes_behind_call_the_core_refuses_never_reaches_the_editor(version: Version) {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(version, &session, &editor).await;
    let asked = json!({ "track": "Synth" });

    let answered = cursor.call("set_notes_behind", asked.clone()).await;

    assert_eq!(answered, (set_notes_behind(Fields::of(&asked), &asked.to_string()).unwrap_err(), true));
    assert!(answered.0.contains("on_others and others_here (\"on\", \"off\", or \"unchanged\""), "{}", answered.0);
    assert!(editor.shown.lock().unwrap().is_empty());
}

const NO_KEYS_TRACK: &str = "nothing was changed: there is no track named \"Keys\". The tracks are: \"Synth\".";

struct RefusesEveryChange;

impl Editor for RefusesEveryChange {
    fn seen(&self) -> impl Future<Output = Result<Seen, String>> + Send {
        ready(Err(saw_mcp::NO_EDITOR.to_string()))
    }

    fn show(&self, _: ViewChangeAsked) -> impl Future<Output = Result<LinesDone, String>> + Send {
        ready(Err(NO_KEYS_TRACK.to_string()))
    }

    type Shown = ();

    fn shown(&self, _: &Session) {}

    fn worked(&self, _: OutsideWork, (): ()) {}
}

async fn the_windows_refusal_of_an_unknown_track_reaches_the_app_in_its_words(version: Version) {
    let mut cursor = FakeApp::connect_seeing(version, "Cursor", SawMcp::over(shared()).seeing(RefusesEveryChange)).await;
    cursor.open().await;

    let answered = cursor.call("set_notes_behind", json!({ "track": "Keys", "on_others": "on" })).await;

    assert_eq!(answered, (NO_KEYS_TRACK.to_string(), true));
}

async fn with_nothing_selected_the_app_is_told_so_in_words_for_the_model(version: Version) {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(version, &session, &editor).await;

    let (seen, _) = cursor.call("selection_and_view", json!({})).await;
    let transformed = cursor
        .call("transform_notes", json!({ "target": "selection", "operations": [{ "operation": "set_velocity", "velocity": 120 }], "summary": "Louder." }))
        .await;

    assert!(seen.starts_with(NOTHING_SELECTED), "{seen}");
    assert_eq!(transformed, (NO_NOTES_SELECTED.to_string(), true));
    assert_eq!(open_proposal(&session), None);
}

async fn with_a_clip_selected_the_app_reads_the_clip_and_cannot_transform_it_as_notes(version: Version) {
    let session = shared();
    let clip = every_note(&session)[0].clip;
    let editor = FakeEditor::seeing(Selected::Clip(clip));
    let mut cursor = cursor_seeing(version, &session, &editor).await;

    let (seen, _) = cursor.call("selection_and_view", json!({})).await;
    let transformed = cursor
        .call("transform_notes", json!({ "target": "selection", "operations": [{ "operation": "transpose", "semitones": 2 }], "summary": "Up a step." }))
        .await;

    assert!(seen.starts_with("Selected: clip "), "{seen}");
    assert!(seen.contains("on \"Synth\", bars 1 to 4"), "{seen}");
    assert_eq!(transformed, (NO_NOTES_SELECTED.to_string(), true));
}

async fn notes_selected_that_are_gone_are_read_as_nothing_selected(version: Version) {
    let session = shared();
    let gone = NoteRef { clip: every_note(&session)[0].clip, note: saw_core::NoteId(99) };
    let editor = FakeEditor::seeing(Selected::Notes(vec![gone]));
    let mut cursor = cursor_seeing(version, &session, &editor).await;

    let (seen, _) = cursor.call("selection_and_view", json!({})).await;

    assert!(seen.starts_with(NOTHING_SELECTED), "{seen}");
}

async fn without_a_window_an_app_is_told_it_cannot_see_the_editor(version: Version) {
    let mut cursor = FakeApp::connect(version, "Cursor").await;
    cursor.open().await;

    let (seen, refused) = cursor.call("selection_and_view", json!({})).await;
    let (shown, shown_refused) = cursor.call("set_view", json!({ "grid": "1/8" })).await;
    let behind = cursor.call("set_notes_behind", json!({ "all": "off" })).await;

    assert_eq!((seen.as_str(), refused), (saw_mcp::NO_EDITOR, true));
    assert_eq!((shown.as_str(), shown_refused), (saw_mcp::NO_EDITOR_TO_SHOW, true));
    assert_eq!(behind, (saw_mcp::NO_EDITOR_TO_SHOW.to_string(), true));
}

#[tokio::test]
async fn over_2025_11_25_an_app_reads_the_selection_and_the_bars_in_view() {
    an_app_reads_the_selection_and_the_bars_in_view(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_an_app_reads_the_selection_and_the_bars_in_view() {
    an_app_reads_the_selection_and_the_bars_in_view(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_an_app_transforms_the_selected_notes() {
    an_app_transforms_the_selected_notes(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_an_app_transforms_the_selected_notes() {
    an_app_transforms_the_selected_notes(Version::Stateless).await;
}

#[tokio::test]
async fn an_app_switches_the_metronome_on_through_the_editor_as_true() {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(Version::Stateless, &session, &editor).await;

    let (told, refused) = cursor.call("set_view", json!({ "metronome": true })).await;

    assert!(!refused, "{told}");
    assert_eq!(editor
            .shown
            .lock()
            .unwrap()
            .iter()
            .map(|asked| match asked {
                ViewChangeAsked::View(view) => view.metronome,
                ViewChangeAsked::NotesBehind(_) => None,
            })
            .collect::<Vec<_>>(),
        [Some(true)]);
}

#[tokio::test]
async fn an_app_switches_the_count_in_off_through_the_editor_as_false() {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(Version::Stateless, &session, &editor).await;

    let (told, refused) = cursor.call("set_view", json!({ "count_in": false })).await;

    assert!(!refused, "{told}");
    assert_eq!(editor
            .shown
            .lock()
            .unwrap()
            .iter()
            .map(|asked| match asked {
                ViewChangeAsked::View(view) => view.count_in,
                ViewChangeAsked::NotesBehind(_) => None,
            })
            .collect::<Vec<_>>(),
        [Some(false)]);
}

#[tokio::test]
async fn an_app_switches_record_snap_on_through_the_editor_as_true() {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(Version::Stateless, &session, &editor).await;

    let (told, refused) = cursor.call("set_view", json!({ "record_snap": true })).await;

    assert!(!refused, "{told}");
    assert_eq!(editor
            .shown
            .lock()
            .unwrap()
            .iter()
            .map(|asked| match asked {
                ViewChangeAsked::View(view) => view.record_snap,
                ViewChangeAsked::NotesBehind(_) => None,
            })
            .collect::<Vec<_>>(),
        [Some(true)]);
}

#[tokio::test]
async fn an_app_shows_the_clips_strips_through_the_editor_as_true() {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(Version::Stateless, &session, &editor).await;

    let (told, refused) = cursor.call("set_view", json!({ "clips_strip": true })).await;

    assert!(!refused, "{told}");
    assert_eq!(editor
            .shown
            .lock()
            .unwrap()
            .iter()
            .map(|asked| match asked {
                ViewChangeAsked::View(view) => view.clips_shown,
                ViewChangeAsked::NotesBehind(_) => None,
            })
            .collect::<Vec<_>>(),
        [Some(true)]);
}

#[tokio::test]
async fn an_app_shows_the_sound_menus_through_the_editor_as_true() {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(Version::Stateless, &session, &editor).await;

    let (told, refused) = cursor.call("set_view", json!({ "sound_menus": true })).await;

    assert!(!refused, "{told}");
    assert_eq!(editor
            .shown
            .lock()
            .unwrap()
            .iter()
            .map(|asked| match asked {
                ViewChangeAsked::View(view) => view.sound_menus,
                ViewChangeAsked::NotesBehind(_) => None,
            })
            .collect::<Vec<_>>(),
        [Some(true)]);
}

#[tokio::test]
async fn an_app_sets_the_clicks_volume_pitch_and_length_through_the_editor() {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(Version::Stateless, &session, &editor).await;

    let (told, refused) = cursor.call("set_view", json!({ "click_volume": 40, "click_pitch": -3, "click_length": 60 })).await;

    assert!(!refused, "{told}");
    assert_eq!(editor
            .shown
            .lock()
            .unwrap()
            .iter()
            .map(|asked| match asked {
                ViewChangeAsked::View(view) => (view.click_volume, view.click_pitch, view.click_length),
                ViewChangeAsked::NotesBehind(_) => (None, None, None),
            })
            .collect::<Vec<_>>(),
        [(Some(40), Some(-3), Some(60))]);
}

#[tokio::test]
async fn an_app_widens_the_track_list_and_the_chat_through_the_editor() {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(Version::Stateless, &session, &editor).await;

    let (told, refused) = cursor.call("set_view", json!({ "track_list_width": 360, "chat_width": 420 })).await;

    assert!(!refused, "{told}");
    assert_eq!(editor
            .shown
            .lock()
            .unwrap()
            .iter()
            .map(|asked| match asked {
                ViewChangeAsked::View(view) => (view.track_list_width, view.chat_width),
                ViewChangeAsked::NotesBehind(_) => (None, None),
            })
            .collect::<Vec<_>>(),
        [(Some(360), Some(420))]);
}

#[tokio::test]
async fn an_app_makes_the_song_map_taller_through_the_editor() {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(Version::Stateless, &session, &editor).await;

    let (told, refused) = cursor.call("set_view", json!({ "song_map_height": 240 })).await;

    assert!(!refused, "{told}");
    assert_eq!(editor
            .shown
            .lock()
            .unwrap()
            .iter()
            .map(|asked| match asked {
                ViewChangeAsked::View(view) => view.song_map_height,
                ViewChangeAsked::NotesBehind(_) => None,
            })
            .collect::<Vec<_>>(),
        [Some(240)]);
}

#[tokio::test]
async fn an_app_hides_and_shows_the_parts_of_the_track_heads_through_the_editor() {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(Version::Stateless, &session, &editor).await;

    let (told, refused) = cursor.call("set_view", json!({ "pan_knobs": false, "notes_behind_switches": false })).await;

    assert!(!refused, "{told}");
    assert_eq!(editor
            .shown
            .lock()
            .unwrap()
            .iter()
            .map(|asked| match asked {
                ViewChangeAsked::View(view) => (view.pan_knobs, view.behind_switches),
                ViewChangeAsked::NotesBehind(_) => (None, None),
            })
            .collect::<Vec<_>>(),
        [(Some(false), Some(false))]);
}

#[tokio::test]
async fn an_app_sets_the_theme_through_the_editor() {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(Version::Stateless, &session, &editor).await;

    let (told, refused) = cursor.call("set_view", json!({ "theme": "dark" })).await;

    assert!(!refused, "{told}");
    assert_eq!(editor
            .shown
            .lock()
            .unwrap()
            .iter()
            .map(|asked| match asked {
                ViewChangeAsked::View(view) => view.theme,
                ViewChangeAsked::NotesBehind(_) => None,
            })
            .collect::<Vec<_>>(),
        [Some("dark")]);
}

#[tokio::test]
async fn an_app_applies_a_saved_layout_through_the_editor() {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(Version::Stateless, &session, &editor).await;

    let (told, refused) = cursor.call("set_view", json!({ "layout": "Mix" })).await;

    assert!(!refused, "{told}");
    assert_eq!(editor
            .shown
            .lock()
            .unwrap()
            .iter()
            .map(|asked| match asked {
                ViewChangeAsked::View(view) => view.layout.clone(),
                ViewChangeAsked::NotesBehind(_) => None,
            })
            .collect::<Vec<_>>(),
        [Some("Mix".to_string())]);
}

#[tokio::test]
async fn an_app_hides_toolbar_controls_through_the_editor() {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(Version::Stateless, &session, &editor).await;

    let (told, refused) = cursor.call("set_view", json!({ "toolbar_hidden": ["tempo"] })).await;

    assert!(!refused, "{told}");
    assert_eq!(editor
            .shown
            .lock()
            .unwrap()
            .iter()
            .map(|asked| match asked {
                ViewChangeAsked::View(view) => view.toolbar_hidden.clone(),
                ViewChangeAsked::NotesBehind(_) => None,
            })
            .collect::<Vec<_>>(),
        [Some(vec![ToolbarItem::Tempo])]);
}

#[tokio::test]
async fn over_2025_11_25_an_app_changes_the_view_through_the_editor() {
    an_app_changes_the_view_through_the_editor(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_an_app_changes_the_view_through_the_editor() {
    an_app_changes_the_view_through_the_editor(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_an_app_sets_the_notes_behind_through_the_editor_and_its_proposal_stays_open() {
    an_app_sets_the_notes_behind_through_the_editor_and_its_proposal_stays_open(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_an_app_sets_the_notes_behind_through_the_editor_and_its_proposal_stays_open() {
    an_app_sets_the_notes_behind_through_the_editor_and_its_proposal_stays_open(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_a_notes_behind_call_the_core_refuses_never_reaches_the_editor() {
    a_notes_behind_call_the_core_refuses_never_reaches_the_editor(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_a_notes_behind_call_the_core_refuses_never_reaches_the_editor() {
    a_notes_behind_call_the_core_refuses_never_reaches_the_editor(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_the_windows_refusal_of_an_unknown_track_reaches_the_app_in_its_words() {
    the_windows_refusal_of_an_unknown_track_reaches_the_app_in_its_words(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_the_windows_refusal_of_an_unknown_track_reaches_the_app_in_its_words() {
    the_windows_refusal_of_an_unknown_track_reaches_the_app_in_its_words(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_with_nothing_selected_the_app_is_told_so_in_words_for_the_model() {
    with_nothing_selected_the_app_is_told_so_in_words_for_the_model(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_with_nothing_selected_the_app_is_told_so_in_words_for_the_model() {
    with_nothing_selected_the_app_is_told_so_in_words_for_the_model(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_with_a_clip_selected_the_app_reads_the_clip_and_cannot_transform_it_as_notes() {
    with_a_clip_selected_the_app_reads_the_clip_and_cannot_transform_it_as_notes(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_with_a_clip_selected_the_app_reads_the_clip_and_cannot_transform_it_as_notes() {
    with_a_clip_selected_the_app_reads_the_clip_and_cannot_transform_it_as_notes(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_notes_selected_that_are_gone_are_read_as_nothing_selected() {
    notes_selected_that_are_gone_are_read_as_nothing_selected(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_notes_selected_that_are_gone_are_read_as_nothing_selected() {
    notes_selected_that_are_gone_are_read_as_nothing_selected(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_without_a_window_an_app_is_told_it_cannot_see_the_editor() {
    without_a_window_an_app_is_told_it_cannot_see_the_editor(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_without_a_window_an_app_is_told_it_cannot_see_the_editor() {
    without_a_window_an_app_is_told_it_cannot_see_the_editor(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_an_app_writes_notes_and_saw_holds_its_open_proposal() {
    an_app_writes_notes_and_saw_holds_its_open_proposal(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_an_app_writes_notes_and_saw_holds_its_open_proposal() {
    an_app_writes_notes_and_saw_holds_its_open_proposal(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_an_app_copies_and_transforms_into_the_same_proposal_then_finishes_it() {
    an_app_copies_and_transforms_into_the_same_proposal_then_finishes_it(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_an_app_copies_and_transforms_into_the_same_proposal_then_finishes_it() {
    an_app_copies_and_transforms_into_the_same_proposal_then_finishes_it(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_an_app_is_told_what_became_of_its_proposal() {
    an_app_is_told_what_became_of_its_proposal(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_an_app_is_told_what_became_of_its_proposal() {
    an_app_is_told_what_became_of_its_proposal(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_an_app_brings_a_set_aside_proposal_back() {
    an_app_brings_a_set_aside_proposal_back(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_an_app_brings_a_set_aside_proposal_back() {
    an_app_brings_a_set_aside_proposal_back(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_no_tool_accepts_a_proposal() {
    no_tool_accepts_a_proposal(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_no_tool_accepts_a_proposal() {
    no_tool_accepts_a_proposal(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_an_app_lists_the_tools_and_reads_the_overview_bars_and_proposals() {
    an_app_lists_the_tools_and_reads_the_overview_bars_and_proposals(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_an_app_lists_the_tools_and_reads_the_overview_bars_and_proposals() {
    an_app_lists_the_tools_and_reads_the_overview_bars_and_proposals(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_another_app_is_told_whose_proposal_is_open() {
    another_app_is_told_whose_proposal_is_open(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_another_app_is_told_whose_proposal_is_open() {
    another_app_is_told_whose_proposal_is_open(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_a_bad_request_gets_the_shared_checks_refusal_as_a_tool_error() {
    a_bad_request_gets_the_shared_checks_refusal_as_a_tool_error(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_a_bad_request_gets_the_shared_checks_refusal_as_a_tool_error() {
    a_bad_request_gets_the_shared_checks_refusal_as_a_tool_error(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_saw_agrees_the_version_asked_for() {
    let mut cursor = FakeApp::connect(Version::WithHandshake, "Cursor").await;

    let opened = cursor.open().await;

    assert_eq!(opened["result"]["protocolVersion"], json!("2025-11-25"), "{opened}");
}

#[tokio::test]
async fn over_2026_07_28_discovery_offers_both_versions() {
    let mut cursor = FakeApp::connect(Version::Stateless, "Cursor").await;

    let opened = cursor.open().await;

    assert_eq!(opened["result"]["supportedVersions"], json!(["2025-11-25", "2026-07-28"]), "{opened}");
}

#[tokio::test]
async fn over_2025_11_25_opening_another_project_tells_the_agent_and_its_next_read_is_of_it() {
    opening_another_project_tells_the_agent_and_its_next_read_is_of_it(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_opening_another_project_tells_the_agent_and_its_next_read_is_of_it() {
    opening_another_project_tells_the_agent_and_its_next_read_is_of_it(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_a_change_asked_just_after_another_project_opened_is_held() {
    a_change_asked_just_after_another_project_opened_is_held(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_a_change_asked_just_after_another_project_opened_is_held() {
    a_change_asked_just_after_another_project_opened_is_held(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_another_project_opened_while_the_window_answers_holds_the_change() {
    another_project_opened_while_the_window_answers_holds_the_change(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_another_project_opened_while_the_window_answers_holds_the_change() {
    another_project_opened_while_the_window_answers_holds_the_change(Version::Stateless).await;
}

#[derive(Default)]
struct Asking {
    questions: Mutex<Vec<(String, Answer)>>,
    asked: Mutex<Vec<String>>,
    kept: Mutex<Vec<BTreeSet<String>>>,
    shown: Mutex<Vec<Vec<Listed>>>,
    keeper: OnceLock<Doorkeeper<FakeUser>>,
}

#[derive(Clone, Default)]
struct FakeUser(Arc<Asking>);

impl FakeUser {
    fn keeper(&self) -> &Doorkeeper<FakeUser> {
        self.0.keeper.get().expect("the doorkeeper is set before any app connects")
    }

    fn no_lock_held(&self) {
        let keeper = self.keeper().clone();
        let (listed, heard) = std::sync::mpsc::channel();
        std::thread::spawn(move || listed.send(keeper.listed()));
        heard.recv_timeout(Duration::from_secs(1)).expect("the doorkeeper holds no lock while it tells the user");
    }

    fn answer(&self, yes: bool) {
        let (_, answer) = self.0.questions.lock().unwrap().remove(0);
        answer(yes);
    }

    fn asked(&self) -> Vec<String> {
        self.0.asked.lock().unwrap().clone()
    }

    fn last_shown(&self) -> Option<Vec<Listed>> {
        self.0.shown.lock().unwrap().last().cloned()
    }

    fn last_kept(&self) -> Option<BTreeSet<String>> {
        self.0.kept.lock().unwrap().last().cloned()
    }
}

impl User for FakeUser {
    fn ask(&self, app: &str, answer: Answer) {
        self.no_lock_held();
        self.0.asked.lock().unwrap().push(app.to_string());
        self.0.questions.lock().unwrap().push((app.to_string(), answer));
    }

    fn keep(&self, allowed: &BTreeSet<String>) {
        self.no_lock_held();
        self.0.kept.lock().unwrap().push(allowed.clone());
    }

    fn show(&self, listed: &[Listed]) {
        self.no_lock_held();
        self.0.shown.lock().unwrap().push(listed.to_vec());
    }
}

fn saw_asking(allowed: &[&str]) -> FakeUser {
    let user = FakeUser::default();
    let keeper = Doorkeeper::allowing(allowed.iter().map(|app| app.to_string()), user.clone());
    let _ = user.0.keeper.set(keeper);
    user
}

async fn knocking(version: Version, name: &'static str, user: &FakeUser) -> FakeApp {
    let saw = SawMcp::over(Arc::new(Mutex::new(test_session()))).guarded_by(user.keeper().clone());
    let mut app = FakeApp::connect_seeing(version, name, saw).await;
    app.open().await;
    app
}

fn overview_for(name: &str) -> (String, bool) {
    (overview(&test_session(), &app(name)), false)
}

fn waiting(name: &str) -> (String, bool) {
    (asking_in_words(name), true)
}

fn listed(name: &str, connected: bool) -> Listed {
    Listed { name: name.to_string(), connected }
}

async fn within_a_second<T>(answering: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(1), answering).await.expect("SAW answers without waiting for the user")
}

async fn a_new_apps_first_call_asks_the_user_and_its_calls_wait_until_the_user_answers(version: Version) {
    let user = saw_asking(&[]);
    let mut cursor = knocking(version, "Cursor", &user).await;

    assert_eq!(cursor.call("project_overview", json!({})).await, waiting("Cursor"));
    assert_eq!(user.asked(), ["Cursor"]);
    assert_eq!(cursor.call("write_notes", json!({ "track": "Synth", "start_bar": 2, "end_bar": 2, "notes": "2.1.000 C5 1/4 v100" })).await, waiting("Cursor"));
    assert_eq!(user.asked(), ["Cursor"], "asked once");

    user.answer(true);

    assert_eq!(cursor.call("project_overview", json!({})).await, overview_for("Cursor"));
    assert_eq!(user.last_kept(), Some(BTreeSet::from(["Cursor".to_string()])));
}

async fn no_refuses_the_app_and_it_is_asked_again_next_time(version: Version) {
    let user = saw_asking(&[]);
    let mut cursor = knocking(version, "Cursor", &user).await;
    cursor.call("project_overview", json!({})).await;

    user.answer(false);

    assert_eq!(cursor.call("project_overview", json!({})).await, (not_let_in_words("Cursor"), true));
    assert_eq!(user.asked(), ["Cursor"]);
    assert_eq!(user.last_kept(), None);
    let mut next_time = knocking(version, "Cursor", &user).await;
    assert_eq!(next_time.call("project_overview", json!({})).await, waiting("Cursor"));
    assert_eq!(user.asked(), ["Cursor", "Cursor"]);
}

async fn an_allowed_app_connects_later_without_a_prompt(version: Version) {
    let user = saw_asking(&["Cursor"]);
    let mut cursor = knocking(version, "Cursor", &user).await;

    assert_eq!(cursor.call("project_overview", json!({})).await, overview_for("Cursor"));
    assert!(user.asked().is_empty());
    assert_eq!(user.last_shown(), Some(vec![listed("Cursor", true)]));
}

async fn taking_permission_back_makes_the_app_be_asked_again(version: Version) {
    let user = saw_asking(&["Cursor"]);
    let mut cursor = knocking(version, "Cursor", &user).await;
    cursor.call("project_overview", json!({})).await;

    user.keeper().take_back("Cursor");

    assert_eq!(user.last_kept(), Some(BTreeSet::new()));
    assert_eq!(user.last_shown(), Some(vec![]));
    assert_eq!(cursor.call("project_overview", json!({})).await, waiting("Cursor"));
    assert_eq!(user.asked(), ["Cursor"]);
}

async fn no_lock_is_held_while_the_prompt_waits(version: Version) {
    let user = saw_asking(&["Zed"]);
    let mut cursor = knocking(version, "Cursor", &user).await;
    let mut zed = knocking(version, "Zed", &user).await;

    within_a_second(cursor.call("project_overview", json!({}))).await;

    assert_eq!(within_a_second(zed.call("project_overview", json!({}))).await, overview_for("Zed"));
    assert_eq!(within_a_second(cursor.call("project_overview", json!({}))).await, waiting("Cursor"));
    user.keeper().take_back("Zed");
    assert_eq!(user.keeper().listed(), []);
}

async fn the_list_shows_an_app_connected_until_its_connection_ends(version: Version) {
    let user = saw_asking(&["Cursor"]);
    let mut cursor = knocking(version, "Cursor", &user).await;
    cursor.call("project_overview", json!({})).await;
    assert_eq!(user.keeper().listed(), [listed("Cursor", true)]);

    drop(cursor);

    within_a_second(async {
        while user.keeper().listed() != [listed("Cursor", false)] {
            tokio::task::yield_now().await;
        }
    })
    .await;
    assert_eq!(user.last_shown(), Some(vec![listed("Cursor", false)]));
}

#[tokio::test]
async fn over_2025_11_25_a_new_apps_first_call_asks_the_user_and_its_calls_wait_until_the_user_answers() {
    a_new_apps_first_call_asks_the_user_and_its_calls_wait_until_the_user_answers(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_a_new_apps_first_call_asks_the_user_and_its_calls_wait_until_the_user_answers() {
    a_new_apps_first_call_asks_the_user_and_its_calls_wait_until_the_user_answers(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_no_refuses_the_app_and_it_is_asked_again_next_time() {
    no_refuses_the_app_and_it_is_asked_again_next_time(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_no_refuses_the_app_and_it_is_asked_again_next_time() {
    no_refuses_the_app_and_it_is_asked_again_next_time(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_an_allowed_app_connects_later_without_a_prompt() {
    an_allowed_app_connects_later_without_a_prompt(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_an_allowed_app_connects_later_without_a_prompt() {
    an_allowed_app_connects_later_without_a_prompt(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_taking_permission_back_makes_the_app_be_asked_again() {
    taking_permission_back_makes_the_app_be_asked_again(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_taking_permission_back_makes_the_app_be_asked_again() {
    taking_permission_back_makes_the_app_be_asked_again(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_no_lock_is_held_while_the_prompt_waits() {
    no_lock_is_held_while_the_prompt_waits(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_no_lock_is_held_while_the_prompt_waits() {
    no_lock_is_held_while_the_prompt_waits(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_the_list_shows_an_app_connected_until_its_connection_ends() {
    the_list_shows_an_app_connected_until_its_connection_ends(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_the_list_shows_an_app_connected_until_its_connection_ends() {
    the_list_shows_an_app_connected_until_its_connection_ends(Version::Stateless).await;
}

fn by_cursor() -> OutsideWork {
    OutsideWork { app: "Cursor".to_string(), proposal: None, brought_back_from: None, settings: vec![], mixed: vec![] }
}

fn worked(editor: &FakeEditor) -> Vec<OutsideWork> {
    editor.worked.lock().unwrap().clone()
}

async fn the_window_is_told_of_each_change_an_app_makes(version: Version) {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(version, &session, &editor).await;

    cursor.call("write_notes", a_g_in_bar(2)).await;
    cursor.call("write_notes", a_g_in_bar(3)).await;
    cursor.call("set_project", json!({ "tempo_bpm": 100 })).await;
    cursor.call("mix_track", json!({ "track": "Synth", "muted": true })).await;
    cursor.call("change_track", json!({ "operation": "add", "name": "Bass", "sound": "bass" })).await;
    cursor.call("change_clip", json!({ "operation": "split", "track": "Synth", "bar": 3 })).await;
    cursor.call("project_overview", json!({})).await;
    let (_, refused) = cursor.call("change_track", json!({ "operation": "rename", "track": "Nope", "name": "Lead" })).await;

    let steps = session.lock().unwrap().done_step_ids();
    let changes_at = |at: usize| session.lock().unwrap().app_changes()[at].changes.clone();
    let (added, split) = (changes_at(2), changes_at(3));
    assert!(refused);
    assert_eq!(
        worked(&editor),
        [
            OutsideWork { proposal: Some(1), ..by_cursor() },
            by_cursor(),
            OutsideWork { settings: vec![SteppedChange { step: steps[0], changes: vec!["Tempo 96 → 100 bpm".to_string()] }], ..by_cursor() },
            OutsideWork { mixed: vec!["Muted \"Synth\"".to_string()], ..by_cursor() },
            OutsideWork { settings: vec![SteppedChange { step: steps[1], changes: added }], ..by_cursor() },
            OutsideWork { settings: vec![SteppedChange { step: steps[2], changes: split }], ..by_cursor() },
            by_cursor(),
        ]
    );
}

async fn the_window_is_told_which_proposal_an_app_brought_back(version: Version) {
    let session = shared();
    let editor = FakeEditor::seeing(Selected::Notes(vec![]));
    let mut cursor = cursor_seeing(version, &session, &editor).await;
    cursor.call("write_notes", a_g_in_bar(2)).await;
    session.lock().unwrap().reject();

    let (told, refused) = cursor.call("bring_back", json!({ "id": 1 })).await;

    assert!(!refused, "{told}");
    assert_eq!(worked(&editor).last(), Some(&OutsideWork { proposal: Some(2), brought_back_from: Some(1), ..by_cursor() }));
}

#[tokio::test]
async fn over_2025_11_25_the_window_is_told_of_each_change_an_app_makes() {
    the_window_is_told_of_each_change_an_app_makes(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_the_window_is_told_of_each_change_an_app_makes() {
    the_window_is_told_of_each_change_an_app_makes(Version::Stateless).await;
}

#[tokio::test]
async fn over_2025_11_25_the_window_is_told_which_proposal_an_app_brought_back() {
    the_window_is_told_which_proposal_an_app_brought_back(Version::WithHandshake).await;
}

#[tokio::test]
async fn over_2026_07_28_the_window_is_told_which_proposal_an_app_brought_back() {
    the_window_is_told_which_proposal_an_app_brought_back(Version::Stateless).await;
}

#[tokio::test]
async fn an_app_sends_a_track_to_a_bus_draws_the_sends_curve_takes_it_off_and_a_loop_is_refused() {
    let session = shared();
    let mut cursor = cursor_on(Version::Stateless, &session).await;
    cursor.call("change_track", json!({ "operation": "add_bus", "name": "Reverb" })).await;
    cursor.call("change_track", json!({ "operation": "add_bus", "name": "Echo" })).await;

    let (sent, send_refused) = cursor.call("change_track", json!({ "operation": "set_send", "track": "Synth", "name": "Reverb", "amount": 25 })).await;
    let (curved, curve_refused) =
        cursor.call("change_track", json!({ "operation": "set_curve", "track": "Synth", "setting": "send", "name": "Reverb", "points": [{ "at": "1", "value": 0 }, { "at": "3", "value": 40 }] })).await;
    cursor.call("change_track", json!({ "operation": "set_send", "track": "Echo", "name": "Reverb", "amount": 30 })).await;
    let (looped, loop_refused) = cursor.call("change_track", json!({ "operation": "set_send", "track": "Reverb", "name": "Echo", "amount": 10 })).await;
    let (removed, remove_refused) = cursor.call("change_track", json!({ "operation": "remove_send", "track": "Synth", "name": "Reverb" })).await;

    assert!(!send_refused && sent.starts_with("Done: \"Synth\" sends 25% to the bus \"Reverb\""), "{sent}");
    assert!(!curve_refused && curved.starts_with("Done: Send to \"Reverb\" curve on \"Synth\": 0% at 1.1.000 → 40% at 3.1.000"), "{curved}");
    assert!(loop_refused && looped.contains("would make a loop"), "{looped}");
    assert!(!remove_refused && removed.starts_with("Done: \"Synth\" no longer sends to the bus \"Reverb\""), "{removed}");
    assert!(session.lock().unwrap().project().tracks()[0].strip.sends.is_empty());
}

#[tokio::test]
async fn an_app_makes_a_bus_routes_a_track_to_it_and_deletes_it_and_the_track_goes_back_to_master() {
    let session = shared();
    let mut cursor = cursor_on(Version::Stateless, &session).await;

    let (made, made_refused) = cursor.call("change_track", json!({ "operation": "add_bus", "name": "Keys" })).await;
    let (routed, route_refused) = cursor.call("change_track", json!({ "operation": "route", "track": "Synth", "name": "Keys" })).await;
    {
        let s = session.lock().unwrap();
        assert_eq!(s.project().tracks()[0].output, Output::Bus(s.project().buses()[0].id));
    }
    let (deleted, delete_refused) = cursor.call("change_track", json!({ "operation": "delete_bus", "track": "Keys" })).await;

    assert!(!made_refused && made.starts_with("Done: Made the bus \"Keys\""), "{made}");
    assert!(!route_refused && routed.starts_with("Done: \"Synth\" goes to the bus \"Keys\""), "{routed}");
    assert!(!delete_refused && deleted.starts_with("Done: Deleted the bus \"Keys\"; \"Synth\" goes to Master now"), "{deleted}");
    let s = session.lock().unwrap();
    assert!(s.project().buses().is_empty());
    assert_eq!(s.project().tracks()[0].output, Output::Master);
}

#[tokio::test]
async fn an_app_pans_a_track_and_sets_the_master_volume_and_is_refused_the_old_reverb_with_a_pointer_to_sends() {
    let session = shared();
    let mut cursor = cursor_on(Version::Stateless, &session).await;

    let (panned, pan_refused) = cursor.call("change_track", json!({ "operation": "set_pan", "track": "Synth", "amount": -50 })).await;
    let (mixed, mix_refused) = cursor.call("set_project", json!({ "master_volume": 80 })).await;
    let (sent, send_refused) = cursor.call("change_track", json!({ "operation": "set_send", "track": "Synth", "amount": 30 })).await;
    let (sized, size_refused) = cursor.call("set_project", json!({ "master_volume": 70, "reverb_size": 70 })).await;

    assert!(!pan_refused && panned.starts_with("Done: Panned \"Synth\""), "{panned}");
    assert!(!mix_refused && mixed.starts_with("Done: "), "{mixed}");
    for (refused, told) in [(send_refused, &sent), (size_refused, &sized)] {
        assert!(refused && told.contains("SAW's old shared reverb was taken out") && told.contains("send tracks to that bus with sends"), "{told}");
    }
    let s = session.lock().unwrap();
    assert_eq!(s.project().tracks()[0].strip.pan, Pan::of(-50).unwrap());
    assert_eq!(s.project().master_volume(), 80);
}

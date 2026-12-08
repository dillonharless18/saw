use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use saw_channel::{LOST, Listening, UNREACHABLE, help, listen, reach_saw};
use saw_core::{Clip, Note, PPQ, Project, Proposer, Session, TimeSignature};
use saw_mcp::{SawMcp, overview, serve, tools};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines, ReadHalf, WriteHalf};

const ROOM: usize = 1 << 20;

#[derive(Clone, Copy)]
enum Version {
    WithHandshake,
    Stateless,
}

fn a_session() -> Session {
    let mut p = Project::new(96.0, TimeSignature::new(4, 4));
    let track = p.add_track("Synth");
    let clip = p.add_clip(Clip::midi(16 * PPQ, vec![Note::new(60, 0, PPQ, 100)]));
    p.place_clip(track, clip, 0);
    Session::new(p)
}

fn socket_for(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-ch-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder.join("mcp.sock")
}

async fn saw_listening(socket: &Path, session: &Arc<Mutex<Session>>) -> Listening {
    let session = Arc::clone(session);
    listen(socket, move |stream| {
        let saw = SawMcp::over(Arc::clone(&session));
        async move {
            if let Ok(running) = serve(saw, stream).await {
                let _ = running.waiting().await;
            }
        }
    })
    .await
    .unwrap()
}

struct FakeApp {
    version: Version,
    to_helper: WriteHalf<DuplexStream>,
    from_helper: Lines<BufReader<ReadHalf<DuplexStream>>>,
    next_id: u64,
}

impl FakeApp {
    fn start_helper(version: Version, socket: &Path) -> FakeApp {
        let (app_end, helper_end) = tokio::io::duplex(ROOM);
        let socket = socket.to_path_buf();
        tokio::spawn(async move {
            let (app_in, app_out) = tokio::io::split(helper_end);
            let _ = help(app_in, app_out, || {
                let socket = socket.clone();
                async move { reach_saw(&socket).await }
            })
            .await;
        });
        let (from_helper, to_helper) = tokio::io::split(app_end);
        FakeApp { version, to_helper, from_helper: BufReader::new(from_helper).lines(), next_id: 1 }
    }

    async fn send(&mut self, message: Value) {
        self.to_helper.write_all(format!("{message}\n").as_bytes()).await.unwrap();
    }

    async fn ask(&mut self, method: &str, mut params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        if let Version::Stateless = self.version {
            params["_meta"] = json!({
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientCapabilities": {},
                "io.modelcontextprotocol/clientInfo": { "name": "Cursor", "version": "1.0" }
            });
        }
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).await;
        loop {
            let line = self.from_helper.next_line().await.unwrap().expect("the helper answers before closing");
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
                    .ask("initialize", json!({ "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": "Cursor", "version": "1.0" } }))
                    .await;
                self.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).await;
                opened
            }
            Version::Stateless => self.ask("server/discover", json!({})).await,
        }
    }

    async fn call(&mut self, tool: &str) -> (String, bool) {
        let called = self.ask("tools/call", json!({ "name": tool, "arguments": {} })).await;
        let result = &called["result"];
        (result["content"][0]["text"].as_str().unwrap_or_default().to_string(), result["isError"] == json!(true))
    }
}

fn cursor() -> Proposer {
    Proposer::App("Cursor".to_string())
}

async fn an_app_reads_the_overview_through_the_helper(version: Version, name: &str) {
    let socket = socket_for(name);
    let session = Arc::new(Mutex::new(a_session()));
    let _saw = saw_listening(&socket, &session).await;
    let mut app = FakeApp::start_helper(version, &socket);

    app.open().await;
    let read = app.call("project_overview").await;

    assert_eq!(read, (overview(&a_session(), &cursor()), false));
}

#[tokio::test]
async fn over_2025_11_25_an_app_reads_the_overview_through_the_helper() {
    an_app_reads_the_overview_through_the_helper(Version::WithHandshake, "reads-old").await;
}

#[tokio::test]
async fn over_2026_07_28_an_app_reads_the_overview_through_the_helper() {
    an_app_reads_the_overview_through_the_helper(Version::Stateless, "reads-new").await;
}

async fn with_saw_closed_or_switched_off_the_helper_says_so(version: Version, name: &str) {
    let mut app = FakeApp::start_helper(version, &socket_for(name));

    let opened = app.open().await;
    let listed = app.ask("tools/list", json!({})).await;
    let read = app.call("project_overview").await;

    assert!(opened["error"].is_null(), "{opened}");
    assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), tools().len());
    assert_eq!(read, (UNREACHABLE.to_string(), true));
}

#[tokio::test]
async fn over_2025_11_25_with_saw_closed_or_switched_off_the_helper_says_so() {
    with_saw_closed_or_switched_off_the_helper_says_so(Version::WithHandshake, "closed-old").await;
}

#[tokio::test]
async fn over_2026_07_28_with_saw_closed_or_switched_off_the_helper_says_so() {
    with_saw_closed_or_switched_off_the_helper_says_so(Version::Stateless, "closed-new").await;
}

async fn switched_off_mid_session_then_on_again_the_helper_follows(version: Version, name: &str) {
    let socket = socket_for(name);
    let session = Arc::new(Mutex::new(a_session()));
    let saw = saw_listening(&socket, &session).await;
    let mut app = FakeApp::start_helper(version, &socket);
    app.open().await;
    let first = app.call("project_overview").await;

    drop(saw);
    let (while_off, refused) = app.call("project_overview").await;
    let _saw = saw_listening(&socket, &session).await;
    let after = app.call("project_overview").await;

    assert_eq!(first, (overview(&a_session(), &cursor()), false));
    assert!(refused && (while_off == UNREACHABLE || while_off == LOST), "{while_off}");
    assert_eq!(after, first);
}

#[tokio::test]
async fn over_2025_11_25_switched_off_mid_session_then_on_again_the_helper_follows() {
    switched_off_mid_session_then_on_again_the_helper_follows(Version::WithHandshake, "again-old").await;
}

#[tokio::test]
async fn over_2026_07_28_switched_off_mid_session_then_on_again_the_helper_follows() {
    switched_off_mid_session_then_on_again_the_helper_follows(Version::Stateless, "again-new").await;
}

#[tokio::test]
async fn switched_on_after_the_app_started_the_helper_reaches_saw_with_the_handshake_replayed() {
    let socket = socket_for("later");
    let session = Arc::new(Mutex::new(a_session()));
    let mut app = FakeApp::start_helper(Version::WithHandshake, &socket);
    app.open().await;
    let before = app.call("project_overview").await;

    let _saw = saw_listening(&socket, &session).await;
    let after = app.call("project_overview").await;

    assert_eq!(before, (UNREACHABLE.to_string(), true));
    assert_eq!(after, (overview(&a_session(), &cursor()), false));
}

#[tokio::test]
async fn the_socket_is_the_owners_alone_and_goes_when_saw_stops_listening() {
    use std::os::unix::fs::PermissionsExt;
    let socket = socket_for("owner");
    let session = Arc::new(Mutex::new(a_session()));

    let saw = saw_listening(&socket, &session).await;
    let mode = std::fs::metadata(&socket).unwrap().permissions().mode() & 0o777;
    drop(saw);

    assert_eq!(mode, 0o600);
    assert!(!socket.exists());
}

#[tokio::test]
async fn a_socket_left_by_a_crash_is_cleared_and_a_live_one_is_not_taken() {
    let socket = socket_for("stale");
    let session = Arc::new(Mutex::new(a_session()));
    std::fs::create_dir_all(socket.parent().unwrap()).unwrap();
    drop(std::os::unix::net::UnixListener::bind(&socket).unwrap());

    let saw = saw_listening(&socket, &session).await;
    let second = listen(&socket, |_| async {}).await;

    assert_eq!(second.err().map(|error| error.kind()), Some(std::io::ErrorKind::AddrInUse));
    assert_eq!(saw.socket(), socket);
}

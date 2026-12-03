use std::future::Future;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::net::{UnixListener, UnixStream};
use tokio::task::{JoinHandle, JoinSet};

pub const ANOTHER_SAW_LISTENS: &str = "another copy of SAW already lets AI apps connect";

const OWNER_ONLY: u32 = 0o600;
const AFTER_A_FAILED_ACCEPT: Duration = Duration::from_millis(100);

pub struct Listening {
    socket: PathBuf,
    accepting: JoinHandle<()>,
}

impl Listening {
    pub fn socket(&self) -> &Path {
        &self.socket
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.accepting.abort();
        let _ = std::fs::remove_file(&self.socket);
    }
}

pub async fn listen<F, Served>(socket: &Path, serve_one: F) -> io::Result<Listening>
where
    F: Fn(UnixStream) -> Served + Send + 'static,
    Served: Future<Output = ()> + Send + 'static,
{
    if let Some(folder) = socket.parent() {
        std::fs::create_dir_all(folder)?;
    }
    clear_stale(socket).await?;
    let listener = UnixListener::bind(socket)?;
    std::fs::set_permissions(socket, std::fs::Permissions::from_mode(OWNER_ONLY))?;
    let accepting = tokio::spawn(accept_each(listener, serve_one));
    Ok(Listening { socket: socket.to_path_buf(), accepting })
}

async fn clear_stale(socket: &Path) -> io::Result<()> {
    if UnixStream::connect(socket).await.is_ok() {
        return Err(io::Error::new(io::ErrorKind::AddrInUse, ANOTHER_SAW_LISTENS));
    }
    match std::fs::remove_file(socket) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

async fn accept_each<F, Served>(listener: UnixListener, serve_one: F)
where
    F: Fn(UnixStream) -> Served,
    Served: Future<Output = ()> + Send + 'static,
{
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                match accepted {
                    Ok((stream, _)) => { connections.spawn(serve_one(stream)); }
                    Err(_) => tokio::time::sleep(AFTER_A_FAILED_ACCEPT).await,
                }
            }
            Some(_) = connections.join_next() => {}
        }
    }
}

use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};

use rmcp::ServiceExt;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader, Lines};
use tokio::net::UnixStream;

use crate::place::{home_folder, socket_in};
use crate::relay::{Relay, To, Server};
use crate::unreachable::Unreachable;

const ROOM_FOR_THE_STAND_IN: usize = 1 << 16;

type Incoming = Lines<BufReader<Box<dyn AsyncRead + Unpin + Send>>>;
type Outgoing = Box<dyn AsyncWrite + Unpin + Send>;

pub struct Behind {
    server: Server,
    from: Incoming,
    to: Outgoing,
}

impl Behind {
    fn over(server: Server, from: impl AsyncRead + Unpin + Send + 'static, to: impl AsyncWrite + Unpin + Send + 'static) -> Behind {
        let from: Box<dyn AsyncRead + Unpin + Send> = Box::new(from);
        Behind { server, from: BufReader::new(from).lines(), to: Box::new(to) }
    }
}

pub async fn reach_saw(socket: &Path) -> Option<Behind> {
    let (from, to) = UnixStream::connect(socket).await.ok()?.into_split();
    Some(Behind::over(Server::Saw, from, to))
}

pub fn stand_in() -> Behind {
    let (helper_end, stand_in_end) = tokio::io::duplex(ROOM_FOR_THE_STAND_IN);
    tokio::spawn(async move {
        if let Ok(running) = Unreachable.serve(stand_in_end).await {
            let _ = running.waiting().await;
        }
    });
    let (from, to) = tokio::io::split(helper_end);
    Behind::over(Server::StandIn, from, to)
}

async fn write_line(to: &mut (impl AsyncWrite + Unpin), line: &str) -> io::Result<()> {
    to.write_all(format!("{line}\n").as_bytes()).await?;
    to.flush().await
}

struct Helping<App> {
    relay: Relay,
    app: App,
    behind: Behind,
}

impl<App: AsyncWrite + Unpin> Helping<App> {
    async fn sent(&mut self, sending: Vec<To>) -> io::Result<bool> {
        let mut behind_took_all = true;
        for to in sending {
            match to {
                To::App(line) => write_line(&mut self.app, &line).await?,
                To::Behind(line) => behind_took_all &= write_line(&mut self.behind.to, &line).await.is_ok(),
            }
        }
        Ok(behind_took_all)
    }

    async fn now_behind(&mut self, now: Behind) -> io::Result<()> {
        let was = std::mem::replace(&mut self.behind, now).server;
        let sending = self.relay.behind_changed(was);
        self.sent(sending).await?;
        Ok(())
    }

    async fn line_from_app<Reached>(&mut self, line: &str, reach: impl Fn() -> Reached) -> io::Result<()>
    where
        Reached: Future<Output = Option<Behind>>,
    {
        if self.behind.server == Server::StandIn && let Some(saw) = reach().await {
            self.now_behind(saw).await?;
        }
        let to_behind = self.relay.from_app(line);
        if !self.sent(vec![to_behind]).await? {
            self.now_behind(stand_in()).await?;
        }
        Ok(())
    }

    async fn line_from_behind(&mut self, line: io::Result<Option<String>>) -> io::Result<()> {
        let Ok(Some(line)) = line else {
            return self.now_behind(stand_in()).await;
        };
        let to_app = self.relay.from_behind(&line).into_iter().collect();
        self.sent(to_app).await?;
        Ok(())
    }
}

pub async fn help<Reach, Reached>(app_in: impl AsyncRead + Unpin, app_out: impl AsyncWrite + Unpin, reach: Reach) -> io::Result<()>
where
    Reach: Fn() -> Reached,
    Reached: Future<Output = Option<Behind>>,
{
    let mut from_app = BufReader::new(app_in).lines();
    let behind = reach().await.unwrap_or_else(stand_in);
    let mut helping = Helping { relay: Relay::default(), app: app_out, behind };
    loop {
        tokio::select! {
            line = from_app.next_line() => {
                let Some(line) = line? else { return Ok(()) };
                helping.line_from_app(&line, &reach).await?;
            }
            line = helping.behind.from.next_line() => helping.line_from_behind(line).await?,
        }
    }
}

pub fn help_from_stdio(app_id: &str) -> io::Result<()> {
    let socket: Option<PathBuf> = home_folder(app_id).map(|folder| socket_in(&folder));
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    runtime.block_on(help(tokio::io::stdin(), tokio::io::stdout(), || {
        let socket = socket.clone();
        async move {
            match socket {
                Some(socket) => reach_saw(&socket).await,
                None => None,
            }
        }
    }))
}

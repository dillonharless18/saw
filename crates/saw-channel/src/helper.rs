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

async fn sent(sending: Vec<To>, app: &mut (impl AsyncWrite + Unpin), behind: &mut Behind) -> io::Result<bool> {
    let mut behind_took_all = true;
    for to in sending {
        match to {
            To::App(line) => write_line(app, &line).await?,
            To::Behind(line) => behind_took_all &= write_line(&mut behind.to, &line).await.is_ok(),
        }
    }
    Ok(behind_took_all)
}

async fn changed(relay: &mut Relay, app: &mut (impl AsyncWrite + Unpin), behind: &mut Behind, now: Behind) -> io::Result<()> {
    let was = std::mem::replace(behind, now).server;
    sent(relay.behind_changed(was), app, behind).await?;
    Ok(())
}

pub async fn help<Reach, Reached>(app_in: impl AsyncRead + Unpin, mut app_out: impl AsyncWrite + Unpin, reach: Reach) -> io::Result<()>
where
    Reach: Fn() -> Reached,
    Reached: Future<Output = Option<Behind>>,
{
    let mut relay = Relay::default();
    let mut from_app = BufReader::new(app_in).lines();
    let mut behind = reach().await.unwrap_or_else(stand_in);
    loop {
        tokio::select! {
            line = from_app.next_line() => {
                let Some(line) = line? else { return Ok(()) };
                if behind.server == Server::StandIn && let Some(saw) = reach().await {
                    changed(&mut relay, &mut app_out, &mut behind, saw).await?;
                }
                if !sent(vec![relay.from_app(&line)], &mut app_out, &mut behind).await? {
                    changed(&mut relay, &mut app_out, &mut behind, stand_in()).await?;
                }
            }
            line = behind.from.next_line() => match line {
                Ok(Some(line)) => sent(relay.from_behind(&line).into_iter().collect(), &mut app_out, &mut behind).await.map(|_| ())?,
                _ => changed(&mut relay, &mut app_out, &mut behind, stand_in()).await?,
            }
        }
    }
}

pub fn help_from_stdio() -> io::Result<()> {
    let socket: Option<PathBuf> = home_folder().map(|folder| socket_in(&folder));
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

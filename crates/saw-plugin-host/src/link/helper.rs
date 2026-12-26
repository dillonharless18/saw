use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::{Duration, Instant};
use std::thread;

use super::asker::Asker;
use super::region::Region;
use super::serve::ready_line;
use crate::host::{Edited, Reply, Request, Unasked};
use crate::keys::Pressed;
use crate::wire::{reply_from_line, request_line, unasked_from_line};

static STARTED: AtomicU32 = AtomicU32::new(0);

#[must_use]
pub struct Asked(());

#[derive(Clone)]
pub struct EditsHeard(Arc<Mutex<Receiver<Edited>>>);

impl EditsHeard {
    fn of(edits: Receiver<Edited>) -> EditsHeard {
        EditsHeard(Arc::new(Mutex::new(edits)))
    }

    pub fn taken(&self) -> Vec<Edited> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).try_iter().collect()
    }
}

pub struct Helper {
    child: Child,
    to_it: ChildStdin,
    replies: Receiver<String>,
    edits: EditsHeard,
    keys: Receiver<Pressed>,
    grabbed: Receiver<u32>,
    relisted: Receiver<()>,
    not_held: Receiver<()>,
    replies_owed: usize,
    sample_rate: u32,
}

enum Heard {
    Reply(String),
    Unasked(Unasked),
}

fn heard(line: String) -> Heard {
    unasked_from_line(&line).map_or(Heard::Reply(line), Heard::Unasked)
}

struct Sorted {
    replies: Sender<String>,
    edits: Sender<Edited>,
    keys: Sender<Pressed>,
    grabbed: Sender<u32>,
    relisted: Sender<()>,
    not_held: Sender<()>,
}

struct ReadAside {
    replies: Receiver<String>,
    edits: Receiver<Edited>,
    keys: Receiver<Pressed>,
    grabbed: Receiver<u32>,
    relisted: Receiver<()>,
    not_held: Receiver<()>,
}

fn sorted(from_it: ChildStdout, to: &Sorted) {
    for line in BufReader::new(from_it).lines() {
        let Ok(line) = line else { return };
        let sent = match heard(line) {
            Heard::Unasked(Unasked::Edited(edited)) => to.edits.send(edited).is_ok(),
            Heard::Unasked(Unasked::Pressed(pressed)) => to.keys.send(pressed).is_ok(),
            Heard::Unasked(Unasked::Grabbed { control }) => to.grabbed.send(control).is_ok(),
            Heard::Unasked(Unasked::Relisted) => to.relisted.send(()).is_ok(),
            Heard::Unasked(Unasked::ContentsNotHeld) => to.not_held.send(()).is_ok(),
            Heard::Reply(line) => to.replies.send(line).is_ok(),
        };
        if !sent {
            return;
        }
    }
}

fn read_aside(from_it: ChildStdout) -> ReadAside {
    let (send_reply, replies) = mpsc::channel();
    let (send_edit, edits) = mpsc::channel();
    let (send_key, keys) = mpsc::channel();
    let (send_grabbed, grabbed) = mpsc::channel();
    let (send_relisted, relisted) = mpsc::channel();
    let (send_not_held, not_held) = mpsc::channel();
    let to = Sorted { replies: send_reply, edits: send_edit, keys: send_key, grabbed: send_grabbed, relisted: send_relisted, not_held: send_not_held };
    thread::spawn(move || sorted(from_it, &to));
    ReadAside { replies, edits, keys, grabbed, relisted, not_held }
}

fn broken(what: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.into())
}

fn reply_in(line: &str) -> io::Result<Reply> {
    reply_from_line(line).map_err(|refused| broken(refused.0))
}

fn gone() -> io::Error {
    io::Error::new(io::ErrorKind::UnexpectedEof, "the helper has gone")
}

fn still_busy() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "the helper is still busy with an earlier request")
}

fn too_slow() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "it did not answer in time")
}

fn a_new_name() -> String {
    format!("saw-{}-{}", std::process::id(), STARTED.fetch_add(1, Ordering::Relaxed))
}

fn helper_command(program: &Path, name: &str, sample_rate: u32, log: Stdio) -> Command {
    let mut command = Command::new(program);
    command.arg(name).arg(sample_rate.to_string()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(log);
    command
}

impl Helper {
    pub fn start(program: &Path, sample_rate: u32) -> io::Result<(Helper, Asker)> {
        Helper::start_logging_to(program, sample_rate, Stdio::inherit())
    }

    pub fn start_logging_to(program: &Path, sample_rate: u32, log: Stdio) -> io::Result<(Helper, Asker)> {
        let name = a_new_name();
        let region = Arc::new(Region::create(&name)?);
        let started = helper_command(program, &name, sample_rate, log).spawn();
        let helper = started.and_then(|mut child| {
            let (to_it, from_it) = child.stdin.take().zip(child.stdout.take()).ok_or_else(|| broken("the helper's stdin and stdout were not piped"))?;
            let ReadAside { replies, edits, keys, grabbed, relisted, not_held } = read_aside(from_it);
            let mut helper = Helper { child, to_it, replies, edits: EditsHeard::of(edits), keys, grabbed, relisted, not_held, replies_owed: 0, sample_rate };
            match helper.read_line()? {
                ready if ready == ready_line() => Ok(helper),
                other => Err(broken(format!("the helper began with {other:?}, not {:?}: it is from another build of SAW", ready_line()))),
            }
        });
        region.unlink();
        Ok((helper?, Asker::new(region)))
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn has_stopped(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }

    pub fn answer(&mut self, request: &Request) -> io::Result<Reply> {
        while self.replies_owed > 0 {
            self.read_line()?;
            self.replies_owed -= 1;
        }
        self.send(request)?;
        reply_in(&self.read_line()?)
    }

    pub fn edits(&mut self) -> Vec<Edited> {
        self.edits.taken()
    }

    pub fn edits_heard(&self) -> EditsHeard {
        self.edits.clone()
    }

    pub fn keys(&mut self) -> Vec<Pressed> {
        self.keys.try_iter().collect()
    }

    pub fn knobs_grabbed(&mut self) -> Vec<u32> {
        self.grabbed.try_iter().collect()
    }

    pub fn controls_changed(&mut self) -> bool {
        self.relisted.try_iter().count() > 0
    }

    pub fn contents_not_held(&mut self) -> bool {
        self.not_held.try_iter().count() > 0
    }

    pub fn answer_within(&mut self, request: &Request, within: Duration) -> io::Result<Reply> {
        let asked = self.ask(request)?;
        self.answered_by(asked, Instant::now() + within)
    }

    pub fn ask(&mut self, request: &Request) -> io::Result<Asked> {
        self.caught_up()?;
        self.send(request)?;
        Ok(Asked(()))
    }

    pub fn answered_by(&mut self, _asked: Asked, by: Instant) -> io::Result<Reply> {
        match self.replies.recv_timeout(by.saturating_duration_since(Instant::now())) {
            Ok(line) => reply_in(&line),
            Err(RecvTimeoutError::Timeout) => {
                self.replies_owed += 1;
                Err(still_busy())
            }
            Err(RecvTimeoutError::Disconnected) => Err(gone()),
        }
    }

    pub fn answer_by(&mut self, request: &Request, by: Instant) -> io::Result<Reply> {
        while self.replies_owed > 0 {
            self.reply_by(by)?;
            self.replies_owed -= 1;
        }
        self.send(request)?;
        let reply = self.reply_by(by);
        if reply.as_ref().is_err_and(|error| error.kind() == io::ErrorKind::TimedOut) {
            self.replies_owed += 1;
        }
        reply_in(&reply?)
    }

    fn reply_by(&mut self, by: Instant) -> io::Result<String> {
        match self.replies.recv_timeout(by.saturating_duration_since(Instant::now())) {
            Ok(line) => Ok(line),
            Err(RecvTimeoutError::Timeout) => Err(too_slow()),
            Err(RecvTimeoutError::Disconnected) => Err(gone()),
        }
    }

    fn caught_up(&mut self) -> io::Result<()> {
        while self.replies_owed > 0 {
            match self.replies.try_recv() {
                Ok(_a_reply_given_up_on) => self.replies_owed -= 1,
                Err(TryRecvError::Empty) => return Err(still_busy()),
                Err(TryRecvError::Disconnected) => return Err(gone()),
            }
        }
        Ok(())
    }

    fn send(&mut self, request: &Request) -> io::Result<()> {
        writeln!(self.to_it, "{}", request_line(request))?;
        self.to_it.flush()
    }

    fn read_line(&mut self) -> io::Result<String> {
        self.replies.recv().map_err(|_| gone())
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _a_helper_already_gone_needs_no_kill = self.child.kill();
        let _its_exit_status_is_not_needed = self.child.wait();
    }
}

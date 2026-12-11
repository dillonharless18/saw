use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::Duration;
use std::thread;

use super::asker::Asker;
use super::region::Region;
use super::serve::READY;
use crate::host::{Edited, Reply, Request};
use crate::wire::{edited_from_line, reply_from_line, request_line};

static STARTED: AtomicU32 = AtomicU32::new(0);

pub struct Helper {
    child: Child,
    to_it: ChildStdin,
    replies: Receiver<String>,
    edits: Receiver<Edited>,
    replies_owed: usize,
    sample_rate: u32,
}

enum Heard {
    Reply(String),
    Edited(Edited),
}

fn heard(line: String) -> Heard {
    match edited_from_line(&line) {
        Some(edited) => Heard::Edited(edited),
        None => Heard::Reply(line),
    }
}

fn sorted(from_it: ChildStdout, replies: &Sender<String>, edits: &Sender<Edited>) {
    for line in BufReader::new(from_it).lines() {
        let Ok(line) = line else { return };
        let sent = match heard(line) {
            Heard::Edited(edited) => edits.send(edited).is_ok(),
            Heard::Reply(line) => replies.send(line).is_ok(),
        };
        if !sent {
            return;
        }
    }
}

fn read_aside(from_it: ChildStdout) -> (Receiver<String>, Receiver<Edited>) {
    let (send_reply, replies) = mpsc::channel();
    let (send_edit, edits) = mpsc::channel();
    thread::spawn(move || sorted(from_it, &send_reply, &send_edit));
    (replies, edits)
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
            let (replies, edits) = read_aside(from_it);
            let mut helper = Helper { child, to_it, replies, edits, replies_owed: 0, sample_rate };
            match helper.read_line()?.as_str() {
                READY => Ok(helper),
                other => Err(broken(format!("the helper began with {other:?}"))),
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
        self.edits.try_iter().collect()
    }

    pub fn answer_within(&mut self, request: &Request, within: Duration) -> io::Result<Reply> {
        self.caught_up()?;
        self.send(request)?;
        match self.replies.recv_timeout(within) {
            Ok(line) => reply_in(&line),
            Err(RecvTimeoutError::Timeout) => {
                self.replies_owed += 1;
                Err(still_busy())
            }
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

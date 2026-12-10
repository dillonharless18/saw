use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use super::asker::Asker;
use super::region::Region;
use super::serve::READY;
use crate::host::{Reply, Request};
use crate::wire::{reply_from_line, request_line};

static STARTED: AtomicU32 = AtomicU32::new(0);

pub struct Helper {
    child: Child,
    to_it: ChildStdin,
    from_it: BufReader<ChildStdout>,
    sample_rate: u32,
}

fn broken(what: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.into())
}

fn a_new_name() -> String {
    format!("saw-{}-{}", std::process::id(), STARTED.fetch_add(1, Ordering::Relaxed))
}

impl Helper {
    pub fn start(program: &Path, sample_rate: u32) -> io::Result<(Helper, Asker)> {
        let name = a_new_name();
        let region = Arc::new(Region::create(&name)?);
        let started = Command::new(program).arg(&name).arg(sample_rate.to_string()).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn();
        let helper = started.and_then(|mut child| {
            let (to_it, from_it) = child.stdin.take().zip(child.stdout.take()).ok_or_else(|| broken("the helper's stdin and stdout were not piped"))?;
            let mut helper = Helper { child, to_it, from_it: BufReader::new(from_it), sample_rate };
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
        writeln!(self.to_it, "{}", request_line(request))?;
        self.to_it.flush()?;
        let line = self.read_line()?;
        reply_from_line(&line).map_err(|refused| broken(refused.0))
    }

    fn read_line(&mut self) -> io::Result<String> {
        let mut line = String::new();
        match self.from_it.read_line(&mut line)? {
            0 => Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the helper has gone")),
            _ => Ok(line.trim_end_matches(['\n', '\r']).to_string()),
        }
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _a_helper_already_gone_needs_no_kill = self.child.kill();
        let _its_exit_status_is_not_needed = self.child.wait();
    }
}

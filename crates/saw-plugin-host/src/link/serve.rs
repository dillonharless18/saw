use std::io::{self, BufRead, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::answerer::{Answerer, Question};
use super::region::{MOST_FRAMES, Region};
use crate::host::{Format, Host, Reply, Request};
use crate::plugin::{Frame, Refused, Setup};
use crate::wire::{edited_line, reply_line, request_from_line};

pub(super) const READY: &str = "ready";
const PUMPED_EVERY: Duration = Duration::from_millis(10);

fn name_and_setup(args: &[String]) -> Result<(&str, Setup), Refused> {
    match args {
        [name, sample_rate] => {
            let sample_rate = sample_rate.parse().map_err(|_| Refused(format!("{sample_rate:?} is no sample rate")))?;
            Ok((name, Setup { sample_rate, most_frames_a_block: MOST_FRAMES }))
        }
        _ => Err(Refused("the helper is started with a region's name and a sample rate".to_string())),
    }
}

fn answered(host: &Mutex<Host>, question: Question<'_>, out: &mut [Frame]) {
    let mut host = held(host);
    if question.reset_first {
        host.answer(Request::Reset);
    }
    let _a_block_within_the_most_is_never_too_long = host.render(question.notes, out);
}

fn held(host: &Mutex<Host>) -> MutexGuard<'_, Host> {
    host.lock().unwrap_or_else(PoisonError::into_inner)
}

fn answer_line(host: &Mutex<Host>, line: &str) -> Reply {
    match request_from_line(line) {
        Ok(request) => held(host).answer(request),
        Err(refused) => Reply::from(refused),
    }
}

fn lines_read_aside() -> Receiver<io::Result<String>> {
    let (send, lines) = mpsc::channel();
    thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            if send.send(line).is_err() {
                return;
            }
        }
    });
    lines
}

fn write_edits(host: &Mutex<Host>, out: &mut impl Write) -> io::Result<()> {
    for edited in held(host).take_edited() {
        writeln!(out, "{}", edited_line(&edited))?;
    }
    Ok(())
}

pub fn serve(formats: impl IntoIterator<Item = Format>, args: &[String]) -> io::Result<()> {
    let (name, setup) = name_and_setup(args).map_err(|refused| io::Error::new(io::ErrorKind::InvalidInput, refused.0))?;
    let formats: Vec<Format> = formats.into_iter().collect();
    let mut answerer = Answerer::new(Region::open(name)?);
    let host = Arc::new(Mutex::new(Host::new(formats.iter().copied(), setup)));
    let rendering = Arc::clone(&host);
    thread::spawn(move || while answerer.answer_the_next(|question, out| answered(&rendering, question, out)).is_ok() {});
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{READY}")?;
    stdout.flush()?;
    let lines = lines_read_aside();
    loop {
        match lines.recv_timeout(PUMPED_EVERY) {
            Ok(line) => {
                let reply = answer_line(&host, &line?);
                write_edits(&host, &mut stdout)?;
                writeln!(stdout, "{}", reply_line(&reply))?;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        formats.iter().for_each(|format| (format.pump)());
        held(&host).tick(Instant::now());
        write_edits(&host, &mut stdout)?;
        stdout.flush()?;
    }
}

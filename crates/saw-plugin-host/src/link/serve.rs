use std::ffi::c_int;
use std::fs::File;
use std::io::{self, BufRead, BufWriter, Write};
use std::os::fd::{AsFd, AsRawFd};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::answerer::{Answerer, Question};
use super::region::{MOST_FRAMES, Region};
use crate::app::launched_as_an_app;
use crate::host::{Format, Host, Reply, Request};
use crate::plugin::{Frame, Refused, Setup};
use crate::keys::Pressed;
use crate::wire::{edited_line, pressed_line, reply_line, request_from_line};

pub(super) const READY: &str = "ready";
const PUMPED_EVERY: Duration = Duration::from_millis(10);

unsafe extern "C" {
    fn dup2(from: c_int, onto: c_int) -> c_int;
}

fn stdout_sent_to_stderr() -> io::Result<()> {
    match unsafe { dup2(io::stderr().as_raw_fd(), io::stdout().as_raw_fd()) } {
        -1 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    }
}

fn replies_out_of_the_plugins_reach() -> io::Result<BufWriter<File>> {
    let replies = io::stdout().as_fd().try_clone_to_owned()?;
    stdout_sent_to_stderr()?;
    Ok(BufWriter::new(File::from(replies)))
}

fn name_and_setup(args: &[String]) -> Result<(&str, Setup), Refused> {
    match args {
        [name, sample_rate] => {
            let sample_rate = sample_rate.parse().map_err(|_| Refused(format!("{sample_rate:?} is no sample rate")))?;
            Ok((name, Setup { sample_rate, most_frames_a_block: MOST_FRAMES }))
        }
        _ => Err(Refused("the helper is started with a region's name and a sample rate".to_string())),
    }
}

fn answered(host: &Mutex<Host>, question: Question<'_>, audio: &mut [Frame]) {
    let mut host = held(host);
    if question.reset_first {
        host.answer(Request::Reset);
    }
    let _a_block_within_the_most_is_never_too_long = host.render(question.notes, audio);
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

fn invalid_input(refused: Refused) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, refused.0)
}

fn not_launched(refused: Refused) -> io::Error {
    io::Error::other(refused.0)
}

fn answering_in_the_background(mut answerer: Answerer, host: Arc<Mutex<Host>>) {
    thread::spawn(move || while answerer.answer_the_next(|question, audio| answered(&host, question, audio)).is_ok() {});
}

fn said_ready(out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "{READY}")?;
    out.flush()
}

fn replied(host: &Mutex<Host>, line: &str, out: &mut impl Write) -> io::Result<()> {
    launched_as_an_app().map_err(not_launched)?;
    let reply = answer_line(host, line);
    write_edits(host, out)?;
    writeln!(out, "{}", reply_line(&reply))
}

fn write_presses(presses: &[Pressed], out: &mut impl Write) -> io::Result<()> {
    presses.iter().try_for_each(|pressed| writeln!(out, "{}", pressed_line(pressed)))
}

fn pumped(formats: &[Format], host: &Mutex<Host>, out: &mut impl Write) -> io::Result<()> {
    let presses: Vec<Pressed> = formats.iter().flat_map(|format| (format.pump)()).collect();
    write_presses(&presses, out)?;
    held(host).tick(Instant::now());
    write_edits(host, out)?;
    out.flush()
}

pub fn serve(formats: impl IntoIterator<Item = Format>, args: &[String]) -> io::Result<()> {
    let (name, setup) = name_and_setup(args).map_err(invalid_input)?;
    let mut replies = replies_out_of_the_plugins_reach()?;
    launched_as_an_app().map_err(not_launched)?;
    let formats: Vec<Format> = formats.into_iter().collect();
    let answerer = Answerer::new(Region::open(name)?);
    let host = Arc::new(Mutex::new(Host::new(formats.iter().copied(), setup)));
    answering_in_the_background(answerer, Arc::clone(&host));
    said_ready(&mut replies)?;
    let lines = lines_read_aside();
    loop {
        match lines.recv_timeout(PUMPED_EVERY) {
            Ok(line) => replied(&host, &line?, &mut replies)?,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        pumped(&formats, &host, &mut replies)?;
    }
}

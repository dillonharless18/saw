use std::ffi::c_int;
use std::fs::File;
use std::io::{self, BufRead, BufWriter, Write};
use std::os::fd::{AsFd, AsRawFd};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use super::answerer::{Answerer, Question};
use super::region::{MOST_FRAMES, Region};
use crate::app::launched_as_an_app;
use crate::host::{Format, Host, Renderer, Reply};
use crate::plugin::{Frame, Refused, Setup};
use crate::real_time::{this_thread_kept_to, time_constraint_of};
use crate::keys::Pressed;
use crate::wire::{edited_line, pressed_line, relisted_line, reply_line, request_from_line, contents_not_held_line};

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

fn answered(renderer: &Renderer, question: Question<'_>, audio: &mut [Frame]) {
    if question.reset_first {
        renderer.reset();
    }
    let _a_block_within_the_most_is_never_too_long = renderer.render_at(question.now, question.notes, audio);
}

fn answer_line(host: &mut Host, line: &str) -> Reply {
    match request_from_line(line) {
        Ok(request) => host.answer(request),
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

fn write_edits(host: &mut Host, out: &mut impl Write) -> io::Result<()> {
    for edited in host.take_edited() {
        writeln!(out, "{}", edited_line(&edited))?;
    }
    if host.take_relisted() {
        writeln!(out, "{}", relisted_line())?;
    }
    if host.take_contents_not_held() {
        writeln!(out, "{}", contents_not_held_line())?;
    }
    Ok(())
}

fn invalid_input(refused: Refused) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, refused.0)
}

fn not_launched(refused: Refused) -> io::Error {
    io::Error::other(refused.0)
}

fn answer_every_question(mut answerer: Answerer, renderer: &Renderer) {
    while answerer.answer_the_next(|question, audio| answered(renderer, question, audio)).is_ok() {}
}

fn kept_to_real_time(setup: Setup) {
    if let Err(refused) = this_thread_kept_to(time_constraint_of(setup)) {
        eprintln!("the plugin renders at normal priority, so a busy Mac may play it late: {refused}");
    }
}

fn answering_in_the_background(answerer: Answerer, renderer: Renderer, setup: Setup) {
    thread::spawn(move || {
        kept_to_real_time(setup);
        answer_every_question(answerer, &renderer);
    });
}

fn said_ready(out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "{READY}")?;
    out.flush()
}

fn replied(host: &mut Host, line: &str, out: &mut impl Write) -> io::Result<()> {
    launched_as_an_app().map_err(not_launched)?;
    let reply = answer_line(host, line);
    write_edits(host, out)?;
    writeln!(out, "{}", reply_line(&reply))
}

fn write_presses(presses: &[Pressed], out: &mut impl Write) -> io::Result<()> {
    presses.iter().try_for_each(|pressed| writeln!(out, "{}", pressed_line(pressed)))
}

fn pumped(formats: &[Format], host: &mut Host, out: &mut impl Write) -> io::Result<()> {
    let presses: Vec<Pressed> = formats.iter().flat_map(|format| (format.pump)()).collect();
    write_presses(&presses, out)?;
    host.tick(Instant::now());
    write_edits(host, out)?;
    out.flush()
}

pub fn serve(formats: impl IntoIterator<Item = Format>, args: &[String]) -> io::Result<()> {
    let (name, setup) = name_and_setup(args).map_err(invalid_input)?;
    let mut replies = replies_out_of_the_plugins_reach()?;
    launched_as_an_app().map_err(not_launched)?;
    let formats: Vec<Format> = formats.into_iter().collect();
    let answerer = Answerer::new(Region::open(name)?);
    let mut host = Host::new(formats.iter().copied(), setup);
    answering_in_the_background(answerer, host.renderer(), setup);
    said_ready(&mut replies)?;
    let lines = lines_read_aside();
    loop {
        match lines.recv_timeout(PUMPED_EVERY) {
            Ok(line) => replied(&mut host, &line?, &mut replies)?,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        pumped(&formats, &mut host, &mut replies)?;
    }
}

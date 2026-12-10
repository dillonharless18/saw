use std::io::{self, BufRead, Write};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use super::answerer::{Answerer, Question};
use super::region::{MOST_FRAMES, Region};
use crate::host::{Format, Host, Reply, Request};
use crate::plugin::{Frame, Refused, Setup};
use crate::wire::{reply_line, request_from_line};

pub(super) const READY: &str = "ready";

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
    let mut host = host.lock().unwrap_or_else(PoisonError::into_inner);
    if question.reset_first {
        host.answer(Request::Reset);
    }
    let _a_block_within_the_most_is_never_too_long = host.render(question.notes, out);
}

fn answer_line(host: &Mutex<Host>, line: &str) -> Reply {
    match request_from_line(line) {
        Ok(request) => host.lock().unwrap_or_else(PoisonError::into_inner).answer(request),
        Err(refused) => Reply::from(refused),
    }
}

pub fn serve(formats: impl IntoIterator<Item = Format>, args: &[String]) -> io::Result<()> {
    let (name, setup) = name_and_setup(args).map_err(|refused| io::Error::new(io::ErrorKind::InvalidInput, refused.0))?;
    let mut answerer = Answerer::new(Region::open(name)?);
    let host = Arc::new(Mutex::new(Host::new(formats, setup)));
    let rendering = Arc::clone(&host);
    thread::spawn(move || while answerer.answer_the_next(|question, out| answered(&rendering, question, out)).is_ok() {});
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{READY}")?;
    stdout.flush()?;
    for line in io::stdin().lock().lines() {
        let reply = answer_line(&host, &line?);
        writeln!(stdout, "{}", reply_line(&reply))?;
        stdout.flush()?;
    }
    Ok(())
}

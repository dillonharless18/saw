use std::io;
use std::path::Path;

use saw_engine::{Instrument, NoteEvent, Stereo};
use saw_plugin_host::link::{Asker, Helper, MOST_FRAMES};
use saw_plugin_host::{Deadline, NoteAt, Reply, Request};

pub struct InAHelper {
    asker: Asker,
    deadline: Deadline,
    sample_rate: u32,
    latency_frames: u32,
    tail_frames: u32,
}

fn at_the_runs_start(event: NoteEvent) -> NoteAt {
    let event = match event {
        NoteEvent::On { pitch, velocity } => saw_plugin_host::NoteEvent::On { pitch, velocity },
        NoteEvent::Off { pitch } => saw_plugin_host::NoteEvent::Off { pitch },
    };
    NoteAt { frame: 0, event }
}

fn unexpected(reply: Reply) -> io::Error {
    let words = match reply {
        Reply::Refused { reason } => reason,
        other => format!("the helper answered {other:?}"),
    };
    io::Error::other(words)
}

pub fn started_in_a_helper(program: &Path, id: &str, sample_rate: u32, deadline: Deadline) -> io::Result<(Helper, InAHelper)> {
    let (mut helper, asker) = Helper::start(program, sample_rate)?;
    match helper.answer(&Request::Load { id: id.to_string() })? {
        Reply::Loaded => {}
        other => return Err(unexpected(other)),
    }
    let (latency_frames, tail_frames) = match helper.answer(&Request::Report)? {
        Reply::Report { latency_frames, tail_frames } => (latency_frames, tail_frames),
        other => return Err(unexpected(other)),
    };
    Ok((helper, InAHelper { asker, deadline, sample_rate, latency_frames, tail_frames }))
}

impl Instrument for InAHelper {
    fn hear(&mut self, event: NoteEvent) {
        self.asker.hear(at_the_runs_start(event));
    }

    fn process(&mut self, out: &mut [Stereo]) {
        for piece in out.chunks_mut(MOST_FRAMES) {
            let deadline = self.deadline.for_run(piece.len(), self.sample_rate);
            match self.asker.ask(piece.len(), deadline) {
                Some(answer) => piece.iter_mut().zip(answer.frames()).for_each(|(to, frame)| *to = Stereo { left: frame.left, right: frame.right }),
                None => piece.fill(Stereo::SILENCE),
            }
        }
    }

    fn reset(&mut self) {
        self.asker.reset();
    }

    fn latency_frames(&self) -> u32 {
        self.latency_frames
    }

    fn tail_frames(&self) -> u32 {
        self.tail_frames
    }
}

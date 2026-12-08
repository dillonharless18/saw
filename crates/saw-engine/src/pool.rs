use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use crate::resample::at_rate;
use crate::sample_buffer::SampleBuffer;
use crate::stereo::Stereo;
use crate::wav::{ReadError, wav_frames};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AudioId(String);

impl AudioId {
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }
}

type Held = HashMap<AudioId, SampleBuffer>;

#[derive(Clone)]
pub struct AudioPool {
    held: Arc<Mutex<Held>>,
    device_rate: u32,
}

pub struct Reading(Outcome);

enum Outcome {
    Already(Result<SampleBuffer, ReadError>),
    Running(JoinHandle<Result<SampleBuffer, ReadError>>),
}

impl Reading {
    pub fn refused(error: ReadError) -> Self {
        Reading(Outcome::Already(Err(error)))
    }

    pub fn finished(self) -> Result<SampleBuffer, ReadError> {
        match self.0 {
            Outcome::Already(outcome) => outcome,
            Outcome::Running(thread) => thread.join().unwrap_or_else(|_| Err(ReadError::CannotDecode("the reader stopped part-way".into()))),
        }
    }
}

impl AudioPool {
    pub fn new(device_rate: u32) -> Self {
        Self { held: Arc::new(Mutex::new(Held::new())), device_rate }
    }

    pub fn read(&self, id: AudioId, path: PathBuf) -> Reading {
        self.read_from(id, move || File::open(path).map(BufReader::new))
    }

    pub fn read_from<R: Read>(&self, id: AudioId, open: impl FnOnce() -> io::Result<R> + Send + 'static) -> Reading {
        if let Some(buffer) = self.buffer(&id) {
            return Reading(Outcome::Already(Ok(buffer)));
        }
        let pool = self.clone();
        let reader = thread::Builder::new().name("audio-reader".into()).spawn(move || {
            let reader = open().map_err(cannot_open)?;
            let frames = decoded_at(reader, pool.device_rate)?;
            Ok(pool.kept(id, SampleBuffer::new(frames)))
        });
        match reader {
            Ok(thread) => Reading(Outcome::Running(thread)),
            Err(error) => Reading::refused(cannot_open(error)),
        }
    }

    pub fn buffer(&self, id: &AudioId) -> Option<SampleBuffer> {
        self.held().get(id).cloned()
    }

    fn kept(&self, id: AudioId, buffer: SampleBuffer) -> SampleBuffer {
        self.held().entry(id).or_insert(buffer).clone()
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn cannot_open(error: io::Error) -> ReadError {
    ReadError::CannotOpen(error.to_string())
}

fn decoded_at(reader: impl Read, device_rate: u32) -> Result<Vec<Stereo>, ReadError> {
    let decoded = wav_frames(reader)?;
    at_rate(decoded.frames, decoded.rate, device_rate).map_err(ReadError::CannotDecode)
}

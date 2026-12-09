use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use crate::peaks::{FRAMES_A_PEAK, Peak, peaks_of};
use crate::resample::at_rate;
use crate::sample_buffer::SampleBuffer;
use crate::stereo::Stereo;
use crate::wav::{ReadError, wav_frames};

pub const READERS_AT_ONCE: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AudioId(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileToRead {
    pub names: Vec<AudioId>,
    pub path: PathBuf,
}

impl AudioId {
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }
}

type Held = HashMap<AudioId, SampleBuffer>;

type PeaksHeld = HashMap<AudioId, Arc<[Peak]>>;

#[derive(Clone)]
pub struct AudioPool {
    held: Arc<Mutex<Held>>,
    peaks: Arc<Mutex<PeaksHeld>>,
    device_rate: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilePeaks {
    pub peaks: Arc<[Peak]>,
    pub peaks_a_second: f64,
}

pub struct Reading(Outcome);

enum Outcome {
    Already(Result<SampleBuffer, ReadError>),
    Running(JoinHandle<Result<SampleBuffer, ReadError>>),
}

impl Reading {
    fn refused(error: ReadError) -> Self {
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
        Self { held: Arc::new(Mutex::new(Held::new())), peaks: Arc::new(Mutex::new(PeaksHeld::new())), device_rate }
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

    pub fn read_each(&self, files: Vec<FileToRead>) -> Vec<ReadError> {
        self.read_each_from(files.into_iter().map(|file| {
            let path = file.path;
            (file.names, move || File::open(path).map(BufReader::new))
        }))
    }

    pub fn read_each_from<R: Read>(
        &self,
        files: impl IntoIterator<Item = (Vec<AudioId>, impl FnOnce() -> io::Result<R> + Send + 'static)>,
    ) -> Vec<ReadError> {
        let mut files = files.into_iter().filter_map(|(names, open)| Some((first_and_rest(names)?, open)));
        let mut refused = Vec::new();
        loop {
            let at_once: Vec<(Vec<AudioId>, Reading)> =
                files.by_ref().take(READERS_AT_ONCE).map(|((first, rest), open)| (rest, self.read_from(first, open))).collect();
            if at_once.is_empty() {
                return refused;
            }
            for (other_names, reading) in at_once {
                match reading.finished() {
                    Ok(buffer) => self.hold_under_each(other_names, &buffer),
                    Err(error) => refused.push(error),
                }
            }
        }
    }

    fn hold_under_each(&self, names: Vec<AudioId>, buffer: &SampleBuffer) {
        for name in names {
            self.kept(name, buffer.clone());
        }
    }

    pub fn buffer(&self, id: &AudioId) -> Option<SampleBuffer> {
        self.held().get(id).cloned()
    }

    pub fn peaks(&self, id: &AudioId) -> Option<FilePeaks> {
        let already = self.peaks_held().get(id).cloned();
        let peaks = match already {
            Some(peaks) => peaks,
            None => self.peaks_kept(id.clone(), peaks_of(self.buffer(id)?.frames(), FRAMES_A_PEAK).into()),
        };
        Some(FilePeaks { peaks, peaks_a_second: f64::from(self.device_rate) / FRAMES_A_PEAK as f64 })
    }

    fn peaks_kept(&self, id: AudioId, peaks: Arc<[Peak]>) -> Arc<[Peak]> {
        self.peaks_held().entry(id).or_insert(peaks).clone()
    }

    fn peaks_held(&self) -> MutexGuard<'_, PeaksHeld> {
        self.peaks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn kept(&self, id: AudioId, buffer: SampleBuffer) -> SampleBuffer {
        self.held().entry(id).or_insert(buffer).clone()
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn first_and_rest(mut names: Vec<AudioId>) -> Option<(AudioId, Vec<AudioId>)> {
    if names.is_empty() {
        return None;
    }
    let first = names.remove(0);
    Some((first, names))
}

fn cannot_open(error: io::Error) -> ReadError {
    ReadError::CannotOpen(error.to_string())
}

fn decoded_at(reader: impl Read, device_rate: u32) -> Result<Vec<Stereo>, ReadError> {
    let decoded = wav_frames(reader)?;
    at_rate(decoded.frames, decoded.rate, device_rate).map_err(ReadError::CannotDecode)
}

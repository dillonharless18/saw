use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use block2::RcBlock;
use objc2::AnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2_avf_audio::{AVAudioFormat, AVAudioPCMBuffer};
use objc2_foundation::NSError;
use objc2_speech::{SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask, SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus};

use crate::dictation::{Permission, Recognition, Recognizer};

pub(crate) struct AppleSpeech;

#[derive(Default)]
struct Heard {
    words: Option<String>,
    failed: bool,
}

struct AppleRecognition {
    request: Retained<SFSpeechAudioBufferRecognitionRequest>,
    task: Retained<SFSpeechRecognitionTask>,
    format: Retained<AVAudioFormat>,
    heard: Arc<Mutex<Heard>>,
}

unsafe impl Send for AppleRecognition {}

fn permission_of(status: SFSpeechRecognizerAuthorizationStatus) -> Option<Permission> {
    match status {
        SFSpeechRecognizerAuthorizationStatus::Authorized => Some(Permission::Granted),
        SFSpeechRecognizerAuthorizationStatus::NotDetermined => None,
        _ => Some(Permission::Refused),
    }
}

fn ask_for_permission() -> Permission {
    let (answer, answered) = mpsc::channel();
    let handler = RcBlock::new(move |status: SFSpeechRecognizerAuthorizationStatus| {
        let _ = answer.send(status);
    });
    unsafe { SFSpeechRecognizer::requestAuthorization(&handler) };
    answered.recv().ok().and_then(permission_of).unwrap_or(Permission::Refused)
}

fn recognizer() -> Option<Retained<SFSpeechRecognizer>> {
    unsafe { SFSpeechRecognizer::init(SFSpeechRecognizer::alloc()) }
}

impl Recognizer for AppleSpeech {
    fn permission(&mut self) -> Permission {
        permission_of(unsafe { SFSpeechRecognizer::authorizationStatus() }).unwrap_or_else(ask_for_permission)
    }

    fn on_device(&self) -> bool {
        autoreleasepool(|_| recognizer().is_some_and(|recognizer| unsafe { recognizer.isAvailable() && recognizer.supportsOnDeviceRecognition() }))
    }

    fn begin(&mut self, sample_rate: u32) -> Result<Box<dyn Recognition>, String> {
        autoreleasepool(|_| {
            let recognizer = recognizer().ok_or("this Mac has no speech recogniser for its language")?;
            let format = unsafe { AVAudioFormat::initStandardFormatWithSampleRate_channels(AVAudioFormat::alloc(), f64::from(sample_rate), 1) }.ok_or("the mic's audio format is not one speech recognition takes")?;
            let request = unsafe { SFSpeechAudioBufferRecognitionRequest::new() };
            unsafe {
                request.setShouldReportPartialResults(true);
                request.setRequiresOnDeviceRecognition(true);
            }
            let heard = Arc::new(Mutex::new(Heard::default()));
            let handler = result_handler(Arc::clone(&heard));
            let task = unsafe { recognizer.recognitionTaskWithRequest_resultHandler(&request, &handler) };
            Ok(Box::new(AppleRecognition { request, task, format, heard }) as Box<dyn Recognition>)
        })
    }
}

fn result_handler(heard: Arc<Mutex<Heard>>) -> RcBlock<dyn Fn(*mut SFSpeechRecognitionResult, *mut NSError)> {
    RcBlock::new(move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
        let Ok(mut heard) = heard.lock() else { return };
        if let Some(result) = unsafe { result.as_ref() } {
            heard.words = Some(autoreleasepool(|_| unsafe { result.bestTranscription().formattedString() }.to_string()));
        }
        heard.failed |= !error.is_null();
    })
}

impl AppleRecognition {
    fn buffer_of(&self, samples: &[f32]) -> Option<Retained<AVAudioPCMBuffer>> {
        let frames = u32::try_from(samples.len()).ok()?;
        let buffer = unsafe { AVAudioPCMBuffer::initWithPCMFormat_frameCapacity(AVAudioPCMBuffer::alloc(), &self.format, frames) }?;
        let channels = unsafe { buffer.floatChannelData() };
        if channels.is_null() {
            return None;
        }
        unsafe {
            let mono = (*channels).as_ptr();
            std::ptr::copy_nonoverlapping(samples.as_ptr(), mono, samples.len());
            buffer.setFrameLength(frames);
        }
        Some(buffer)
    }
}

impl Recognition for AppleRecognition {
    fn hear(&mut self, samples: &[f32]) {
        if samples.is_empty() {
            return;
        }
        autoreleasepool(|_| {
            if let Some(buffer) = self.buffer_of(samples) {
                unsafe { self.request.appendAudioPCMBuffer(&buffer) };
            }
        });
    }

    fn words(&self) -> Option<String> {
        self.heard.lock().ok()?.words.clone()
    }

    fn failed(&self) -> bool {
        self.heard.lock().is_ok_and(|heard| heard.failed)
    }

    fn end(self: Box<Self>) {
        autoreleasepool(|_| unsafe {
            self.request.endAudio();
            self.task.cancel();
        });
    }
}

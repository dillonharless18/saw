use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use block2::RcBlock;
use objc2::AnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2_avf_audio::{AVAudioFormat, AVAudioPCMBuffer};
use objc2_foundation::{NSArray, NSError, NSString};
use objc2_speech::{SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask, SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus};

use crate::dictation::{Availability, Ended, Permission, Recognition, RecogniserError, Recognizer};

pub(crate) struct AppleSpeech;

#[derive(Default)]
struct Heard {
    words: Option<String>,
    over: Option<Ended>,
}

struct Task {
    request: Retained<SFSpeechAudioBufferRecognitionRequest>,
    task: Retained<SFSpeechRecognitionTask>,
    heard: Arc<Mutex<Heard>>,
}

struct AppleRecognition {
    recognizer: Retained<SFSpeechRecognizer>,
    format: Retained<AVAudioFormat>,
    hints: Retained<NSArray<NSString>>,
    task: Task,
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

    fn begin(&mut self, sample_rate: u32, hints: &[String]) -> Result<Box<dyn Recognition>, String> {
        autoreleasepool(|_| {
            let recognizer = recognizer().ok_or("this Mac has no speech recogniser for its language")?;
            let format = unsafe { AVAudioFormat::initStandardFormatWithSampleRate_channels(AVAudioFormat::alloc(), f64::from(sample_rate), 1) }.ok_or("the mic's audio format is not one speech recognition takes")?;
            let hints = contextual_strings(hints);
            let task = Task::on(&recognizer, &hints);
            Ok(Box::new(AppleRecognition { recognizer, format, hints, task }) as Box<dyn Recognition>)
        })
    }
}

fn result_handler(heard: Arc<Mutex<Heard>>) -> RcBlock<dyn Fn(*mut SFSpeechRecognitionResult, *mut NSError)> {
    RcBlock::new(move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
        let Ok(mut heard) = heard.lock() else { return };
        if let Some(result) = unsafe { result.as_ref() } {
            heard.words = Some(autoreleasepool(|_| unsafe { result.bestTranscription().formattedString() }.to_string()));
            if unsafe { result.isFinal() } {
                heard.over.get_or_insert(Ended::Final);
            }
        }
        if let Some(error) = unsafe { error.as_ref() } {
            heard.over = Some(Ended::Error(recogniser_error(error)));
        }
    })
}

fn recogniser_error(error: &NSError) -> RecogniserError {
    autoreleasepool(|_| RecogniserError { domain: error.domain().to_string(), code: error.code(), reason: error.localizedDescription().to_string() })
}

fn contextual_strings(hints: &[String]) -> Retained<NSArray<NSString>> {
    NSArray::from_retained_slice(&hints.iter().map(|hint| NSString::from_str(hint)).collect::<Vec<_>>())
}

fn on_device_request(hints: &NSArray<NSString>) -> Retained<SFSpeechAudioBufferRecognitionRequest> {
    let request = unsafe { SFSpeechAudioBufferRecognitionRequest::new() };
    unsafe {
        request.setShouldReportPartialResults(true);
        request.setRequiresOnDeviceRecognition(true);
        request.setContextualStrings(hints);
    }
    request
}

impl Task {
    fn on(recognizer: &SFSpeechRecognizer, hints: &NSArray<NSString>) -> Self {
        let request = on_device_request(hints);
        let heard = Arc::new(Mutex::new(Heard::default()));
        let handler = result_handler(Arc::clone(&heard));
        let task = unsafe { recognizer.recognitionTaskWithRequest_resultHandler(&request, &handler) };
        Self { request, task, heard }
    }

    fn words(&self) -> Option<String> {
        self.heard.lock().ok()?.words.clone()
    }

    fn over(&self) -> Option<Ended> {
        self.heard.lock().ok()?.over.clone()
    }

    fn end(&self) {
        unsafe {
            self.request.endAudio();
            self.task.cancel();
        }
    }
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
                unsafe { self.task.request.appendAudioPCMBuffer(&buffer) };
            }
        });
    }

    fn words(&self) -> Option<String> {
        self.task.words()
    }

    fn over(&self) -> Option<Ended> {
        self.task.over()
    }

    fn start_again(&mut self) -> Availability {
        autoreleasepool(|_| {
            self.task.end();
            self.task = Task::on(&self.recognizer, &self.hints);
            if unsafe { self.recognizer.isAvailable() } { Availability::Available } else { Availability::Unavailable }
        })
    }

    fn end(self: Box<Self>) {
        autoreleasepool(|_| self.task.end());
    }
}

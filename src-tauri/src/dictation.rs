use saw_engine::{Listening, MicState, VoiceInput};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Permission {
    Granted,
    Refused,
}

pub(crate) trait Recognizer: Send {
    fn permission(&mut self) -> Permission;
    fn on_device(&self) -> bool;
    fn begin(&mut self, sample_rate: u32) -> Result<Box<dyn Recognition>, String>;
}

pub(crate) trait Recognition: Send {
    fn hear(&mut self, samples: &[f32]);
    fn words(&self) -> Option<String>;
    fn failed(&self) -> bool;
    fn end(self: Box<Self>);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum DictationAnswer {
    Listening,
    Refused,
    NotOnDevice,
    NoMicrophone,
    Recording,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum DictationEnded {
    MicRefused,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Dictated {
    Words(String),
    Ended(DictationEnded),
}

pub(crate) struct Dictation {
    recognizer: Box<dyn Recognizer>,
    mic: Box<dyn VoiceInput + Send>,
    live: Option<Live>,
}

struct Live {
    listening: Listening,
    recognition: Box<dyn Recognition>,
    told: Option<String>,
}

pub(crate) fn before_asking(recording: bool, has_a_mic: bool) -> Option<DictationAnswer> {
    if recording {
        return Some(DictationAnswer::Recording);
    }
    (!has_a_mic).then_some(DictationAnswer::NoMicrophone)
}

pub(crate) fn after_asking(permission: Permission, on_device: bool) -> Option<DictationAnswer> {
    if permission == Permission::Refused {
        return Some(DictationAnswer::Refused);
    }
    (!on_device).then_some(DictationAnswer::NotOnDevice)
}

pub(crate) fn untold_words(told: Option<&str>, words: Option<String>) -> Option<String> {
    words.filter(|words| told != Some(words.as_str()))
}

pub(crate) fn joined_words(kept: &str, current: Option<&str>) -> Option<String> {
    let current = current.map(str::trim).filter(|words| !words.is_empty());
    match (kept.trim(), current) {
        ("", None) => None,
        ("", Some(words)) => Some(words.to_string()),
        (kept, None) => Some(kept.to_string()),
        (kept, Some(words)) => Some(format!("{kept} {words}")),
    }
}

pub(crate) fn ending(mic: MicState, failed: bool) -> Option<DictationEnded> {
    if mic == MicState::Refused {
        return Some(DictationEnded::MicRefused);
    }
    failed.then_some(DictationEnded::Failed)
}

impl Dictation {
    pub(crate) fn from(recognizer: Box<dyn Recognizer>, mic: Box<dyn VoiceInput + Send>) -> Self {
        Self { recognizer, mic, live: None }
    }

    pub(crate) fn is_listening(&self) -> bool {
        self.live.is_some()
    }

    pub(crate) fn start(&mut self, recording: bool) -> Result<DictationAnswer, String> {
        if self.is_listening() {
            return Ok(DictationAnswer::Listening);
        }
        if let Some(refused) = before_asking(recording, self.mic.name().is_some()) {
            return Ok(refused);
        }
        if let Some(refused) = after_asking(self.recognizer.permission(), self.recognizer.on_device()) {
            return Ok(refused);
        }
        let listening = self.mic.open()?;
        let recognition = self.recognizer.begin(listening.info().sample_rate)?;
        self.live = Some(Live { listening, recognition, told: None });
        Ok(DictationAnswer::Listening)
    }

    pub(crate) fn listen(&mut self) -> Option<Dictated> {
        let live = self.live.as_mut()?;
        for block in live.listening.read() {
            live.recognition.hear(&block.samples);
        }
        if let Some(ended) = ending(live.listening.mic(), live.recognition.failed()) {
            self.stop();
            return Some(Dictated::Ended(ended));
        }
        let words = untold_words(live.told.as_deref(), live.recognition.words())?;
        live.told = Some(words.clone());
        Some(Dictated::Words(words))
    }

    pub(crate) fn stop(&mut self) {
        if let Some(live) = self.live.take() {
            live.recognition.end();
            live.listening.close();
        }
    }
}

#[cfg(test)]
pub(crate) mod fake {
    use std::sync::{Arc, Mutex};

    use super::{Permission, Recognition, Recognizer};

    #[derive(Debug, Default)]
    pub(crate) struct Heard {
        pub(crate) words: Option<String>,
        pub(crate) samples: usize,
        pub(crate) failed: bool,
        pub(crate) begun: usize,
        pub(crate) ended: usize,
    }

    #[derive(Clone)]
    pub(crate) struct FakeRecognizer {
        pub(crate) permission: Permission,
        pub(crate) on_device: bool,
        pub(crate) heard: Arc<Mutex<Heard>>,
    }

    impl FakeRecognizer {
        pub(crate) fn granted() -> Self {
            Self { permission: Permission::Granted, on_device: true, heard: Arc::default() }
        }

        pub(crate) fn says(&self, words: &str) {
            self.heard.lock().unwrap().words = Some(words.to_string());
        }

        pub(crate) fn fails(&self) {
            self.heard.lock().unwrap().failed = true;
        }

        pub(crate) fn begun(&self) -> usize {
            self.heard.lock().unwrap().begun
        }

        pub(crate) fn ended(&self) -> usize {
            self.heard.lock().unwrap().ended
        }

        pub(crate) fn samples_heard(&self) -> usize {
            self.heard.lock().unwrap().samples
        }
    }

    struct FakeRecognition(Arc<Mutex<Heard>>);

    impl Recognizer for FakeRecognizer {
        fn permission(&mut self) -> Permission {
            self.permission
        }

        fn on_device(&self) -> bool {
            self.on_device
        }

        fn begin(&mut self, _sample_rate: u32) -> Result<Box<dyn Recognition>, String> {
            let mut heard = self.heard.lock().unwrap();
            heard.begun += 1;
            heard.words = None;
            Ok(Box::new(FakeRecognition(Arc::clone(&self.heard))))
        }
    }

    impl Recognition for FakeRecognition {
        fn hear(&mut self, samples: &[f32]) {
            self.0.lock().unwrap().samples += samples.len();
        }

        fn words(&self) -> Option<String> {
            self.0.lock().unwrap().words.clone()
        }

        fn failed(&self) -> bool {
            self.0.lock().unwrap().failed
        }

        fn end(self: Box<Self>) {
            self.0.lock().unwrap().ended += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use saw_engine::{FakeVoice, InputInfo, Moment, PreparedBlock};

    use super::fake::FakeRecognizer;
    use super::*;

    const RATE: u32 = 16_000;
    const SPEECH: f32 = 0.2;

    fn mic_hearing(samples: Vec<f32>) -> FakeVoice {
        let at = Moment::from_nanos(0);
        FakeVoice { info: InputInfo { device_name: "Mic".to_string(), sample_rate: RATE, channels: 1 }, capacity: samples.len().max(1), blocks: vec![PreparedBlock { interleaved: samples, at }] }
    }

    fn speaking() -> FakeVoice {
        mic_hearing(vec![SPEECH; RATE as usize])
    }

    struct NoMic;

    impl VoiceInput for NoMic {
        fn name(&self) -> Option<String> {
            None
        }

        fn open(&mut self) -> Result<Listening, String> {
            Err("no default input device".to_string())
        }
    }

    fn dictation(recognizer: &FakeRecognizer, mic: impl VoiceInput + Send + 'static) -> Dictation {
        Dictation::from(Box::new(recognizer.clone()), Box::new(mic))
    }

    #[test]
    fn starts_streams_the_words_heard_and_stops() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());

        assert_eq!(dictation.start(false), Ok(DictationAnswer::Listening));
        recognizer.says("make the");
        let first = dictation.listen();
        recognizer.says("make the bass louder");
        let second = dictation.listen();
        dictation.stop();

        assert_eq!(first, Some(Dictated::Words("make the".to_string())));
        assert_eq!(second, Some(Dictated::Words("make the bass louder".to_string())));
        assert_eq!(recognizer.samples_heard(), RATE as usize, "the mic's blocks reach the recogniser");
        assert!(!dictation.is_listening());
        assert_eq!(recognizer.ended(), 1);
    }

    #[test]
    fn words_already_told_are_not_told_again() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());
        dictation.start(false).unwrap();

        recognizer.says("hello");
        dictation.listen();

        assert_eq!(dictation.listen(), None);
    }

    #[test]
    fn nothing_is_heard_when_not_listening() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());
        recognizer.says("hello");

        assert_eq!(dictation.listen(), None);
    }

    #[test]
    fn refuses_to_start_while_recording_and_asks_nothing() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());

        assert_eq!(dictation.start(true), Ok(DictationAnswer::Recording));
        assert!(!dictation.is_listening());
        assert_eq!(recognizer.begun(), 0);
    }

    #[test]
    fn a_refused_permission_starts_nothing() {
        let recognizer = FakeRecognizer { permission: Permission::Refused, ..FakeRecognizer::granted() };
        let mut dictation = dictation(&recognizer, speaking());

        assert_eq!(dictation.start(false), Ok(DictationAnswer::Refused));
        assert!(!dictation.is_listening());
    }

    #[test]
    fn a_mac_that_cannot_recognise_on_device_starts_nothing() {
        let recognizer = FakeRecognizer { on_device: false, ..FakeRecognizer::granted() };
        let mut dictation = dictation(&recognizer, speaking());

        assert_eq!(dictation.start(false), Ok(DictationAnswer::NotOnDevice));
        assert_eq!(recognizer.begun(), 0);
    }

    #[test]
    fn no_microphone_starts_nothing() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, NoMic);

        assert_eq!(dictation.start(false), Ok(DictationAnswer::NoMicrophone));
        assert_eq!(recognizer.begun(), 0);
    }

    #[test]
    fn starting_again_while_listening_keeps_the_one_session() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());

        dictation.start(false).unwrap();
        assert_eq!(dictation.start(false), Ok(DictationAnswer::Listening));
        assert_eq!(recognizer.begun(), 1);
    }

    #[test]
    fn a_refused_mic_ends_dictation() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, mic_hearing(vec![0.0; RATE as usize]));
        dictation.start(false).unwrap();

        assert_eq!(dictation.listen(), Some(Dictated::Ended(DictationEnded::MicRefused)));
        assert!(!dictation.is_listening());
        assert_eq!(recognizer.ended(), 1);
    }

    #[test]
    fn a_failed_recogniser_ends_dictation() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());
        dictation.start(false).unwrap();

        recognizer.fails();

        assert_eq!(dictation.listen(), Some(Dictated::Ended(DictationEnded::Failed)));
        assert!(!dictation.is_listening());
    }

    #[test]
    fn words_kept_from_ended_tasks_lead_the_words_heard_now() {
        assert_eq!(joined_words("", None), None);
        assert_eq!(joined_words("", Some("make it")), Some("make it".to_string()));
        assert_eq!(joined_words("make it", None), Some("make it".to_string()));
        assert_eq!(joined_words("make it", Some(" ")), Some("make it".to_string()));
        assert_eq!(joined_words("make it", Some("louder")), Some("make it louder".to_string()));
    }

    #[test]
    fn stopping_when_not_listening_does_nothing() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());

        dictation.stop();

        assert_eq!(recognizer.ended(), 0);
    }
}

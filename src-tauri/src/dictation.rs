use std::time::Duration;

use saw_core::{PADS, Project, SCALES, SOUNDS};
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
    fn begin(&mut self, sample_rate: u32, hints: &[String]) -> Result<Box<dyn Recognition>, String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Availability {
    Available,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RecognizerError {
    pub(crate) domain: String,
    pub(crate) code: isize,
    pub(crate) reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ended {
    Final,
    Error(RecognizerError),
}

const NO_SPEECH: (&str, isize) = ("kAFAssistantErrorDomain", 1110);
const DICTATION_OFF: [(&str, isize); 2] = [("kLSRErrorDomain", 201), ("kLSRErrorDomain", 102)];
const REFUSALS_THAT_END_DICTATION: usize = 2;

impl RecognizerError {
    fn is(&self, (domain, code): (&str, isize)) -> bool {
        self.domain == domain && self.code == code
    }

    fn heard_no_speech(&self) -> bool {
        self.is(NO_SPEECH)
    }

    fn ends_dictation_as(&self) -> DictationEnded {
        if DICTATION_OFF.into_iter().any(|off| self.is(off)) { DictationEnded::DictationOff } else { DictationEnded::Stopped(self.reason.clone()) }
    }

    pub(crate) fn for_the_terminal(&self) -> String {
        format!("dictation: {} {}: {}", self.domain, self.code, self.reason)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum NextTask {
    StartAgain { refusals: usize },
    Refused(RecognizerError),
}

fn next_task(refusals: usize, ended: Ended, heard_words: bool) -> NextTask {
    match ended {
        Ended::Error(error) if !heard_words && !error.heard_no_speech() => {
            if refusals + 1 >= REFUSALS_THAT_END_DICTATION { NextTask::Refused(error) } else { NextTask::StartAgain { refusals: refusals + 1 } }
        }
        _ => NextTask::StartAgain { refusals: 0 },
    }
}

fn heard_any_words(words: Option<&str>) -> bool {
    joined_words("", words).is_some()
}

pub(crate) trait Recognition: Send {
    fn hear(&mut self, samples: &[f32]);
    fn words(&self) -> Option<String>;
    fn over(&self) -> Option<Ended>;
    fn start_again(&mut self) -> Availability;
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum DictationEnded {
    MicRefused,
    Failed,
    DictationOff,
    Stopped(String),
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
    transcript: Transcript,
    refusals: usize,
    failure: Option<Failure>,
    told: Option<String>,
}

enum Failure {
    Unavailable,
    Refused(RecognizerError),
}

const MUSIC_TERMS: [&str; 6] = ["hi-hat", "bar", "beat", "chorus", "verse", "bpm"];
const NOTE_LETTERS: [&str; 7] = ["A", "B", "C", "D", "E", "F", "G"];
const ACCIDENTALS: [&str; 2] = ["sharp", "flat"];

fn note_names() -> impl Iterator<Item = String> {
    NOTE_LETTERS.into_iter().flat_map(|letter| ACCIDENTALS.into_iter().map(move |accidental| format!("{letter} {accidental}")))
}

fn sound_words() -> impl Iterator<Item = &'static str> {
    SOUNDS.iter().map(|sound| sound.track_name()).chain(PADS.iter().map(|pad| pad.name()))
}

fn scale_words() -> impl Iterator<Item = &'static str> {
    SCALES.iter().map(|scale| scale.name)
}

pub(crate) fn hints_from_track_names<'a>(track_names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let words = track_names.into_iter().map(str::to_string).chain(sound_words().map(str::to_string)).chain(scale_words().map(str::to_string)).chain(MUSIC_TERMS.map(str::to_string)).chain(note_names());
    words.fold(Vec::new(), |mut hints: Vec<String>, word| {
        let word = word.trim();
        if !word.is_empty() && !hints.iter().any(|hint| hint.eq_ignore_ascii_case(word)) {
            hints.push(word.to_string());
        }
        hints
    })
}

pub(crate) fn hints_for(project: &Project) -> Vec<String> {
    hints_from_track_names(project.tracks().iter().map(|track| track.name.as_str()))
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

fn joined_words(kept: &str, current: Option<&str>) -> Option<String> {
    let current = current.map(str::trim).filter(|words| !words.is_empty());
    match (kept.trim(), current) {
        ("", None) => None,
        ("", Some(words)) => Some(words.to_string()),
        (kept, None) => Some(kept.to_string()),
        (kept, Some(words)) => Some(format!("{kept} {words}")),
    }
}

fn spoken(words: Option<&str>) -> Option<&str> {
    words.map(str::trim).filter(|words| !words.is_empty())
}

fn first_word(words: &str) -> Option<String> {
    let from_its_first_letter = words.trim_start_matches(|c: char| !c.is_alphanumeric());
    let word: String = from_its_first_letter.chars().take_while(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    (!word.is_empty()).then_some(word)
}

const PAUSE: Duration = Duration::from_millis(1500);

fn word_keys(words: &str) -> Vec<String> {
    words.split_whitespace().filter_map(first_word).collect()
}

fn resumes_afresh(seen: &str, now: &str) -> bool {
    let (seen, now) = (word_keys(seen), word_keys(now));
    match (seen.first(), now.first()) {
        (Some(before), Some(after)) => before != after || now.len() * 2 <= seen.len(),
        _ => false,
    }
}

fn starts_afresh(seen: Option<&str>, now: &str, after_a_pause: bool) -> bool {
    let Some(seen) = spoken(seen) else { return false };
    if after_a_pause {
        return resumes_afresh(seen, now);
    }
    if seen.split_whitespace().nth(1).is_none() {
        return false;
    }
    match (first_word(seen), first_word(now)) {
        (Some(before), Some(after)) => before != after,
        _ => false,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Transcript {
    kept: String,
    seen: Option<String>,
    unchanged_for: Duration,
}

impl Transcript {
    fn listened(self, audio: Duration) -> Self {
        Self { unchanged_for: self.unchanged_for.saturating_add(audio), ..self }
    }

    fn heard(self, now: Option<&str>) -> Self {
        let Some(now) = spoken(now) else { return self };
        if self.seen.as_deref() == Some(now) {
            return self;
        }
        let kept = if starts_afresh(self.seen.as_deref(), now, self.unchanged_for >= PAUSE) { self.words().unwrap_or_default() } else { self.kept };
        Self { kept, seen: Some(now.to_string()), unchanged_for: Duration::ZERO }
    }

    fn task_ended(self, last: Option<&str>) -> Self {
        Self { kept: self.heard(last).words().unwrap_or_default(), ..Self::default() }
    }

    fn words(&self) -> Option<String> {
        joined_words(&self.kept, self.seen.as_deref())
    }
}

fn audio_length(samples: usize, sample_rate: u32) -> Duration {
    Duration::from_secs_f64(samples as f64 / f64::from(sample_rate.max(1)))
}

fn ending(mic: MicState, failure: Option<&Failure>) -> Option<DictationEnded> {
    if mic == MicState::Refused {
        return Some(DictationEnded::MicRefused);
    }
    failure.map(|failure| match failure {
        Failure::Unavailable => DictationEnded::Failed,
        Failure::Refused(error) => error.ends_dictation_as(),
    })
}

impl Live {
    fn on(listening: Listening, recognition: Box<dyn Recognition>) -> Self {
        Self { listening, recognition, transcript: Transcript::default(), refusals: 0, failure: None, told: None }
    }

    fn hear(&mut self, samples: &[f32]) {
        if samples.is_empty() || self.failure.is_some() {
            return;
        }
        if let Some(ended) = self.recognition.over() {
            let words = self.recognition.words();
            match next_task(self.refusals, ended, heard_any_words(words.as_deref())) {
                NextTask::Refused(error) => {
                    self.failure = Some(Failure::Refused(error));
                    return;
                }
                NextTask::StartAgain { refusals } => self.refusals = refusals,
            }
            self.update_transcript(|transcript| transcript.task_ended(words.as_deref()));
            if self.recognition.start_again() == Availability::Unavailable {
                self.failure = Some(Failure::Unavailable);
            }
        }
        self.recognition.hear(samples);
        let audio = audio_length(samples.len(), self.listening.info().sample_rate);
        self.update_transcript(|transcript| transcript.listened(audio));
    }

    fn catch_up(&mut self) {
        let now = self.recognition.words();
        self.update_transcript(|transcript| transcript.heard(now.as_deref()));
    }

    fn update_transcript(&mut self, step: impl FnOnce(Transcript) -> Transcript) {
        self.transcript = step(std::mem::take(&mut self.transcript));
    }
}

impl Dictation {
    pub(crate) fn from(recognizer: Box<dyn Recognizer>, mic: Box<dyn VoiceInput + Send>) -> Self {
        Self { recognizer, mic, live: None }
    }

    pub(crate) fn is_listening(&self) -> bool {
        self.live.is_some()
    }

    pub(crate) fn start(&mut self, recording: bool, hints: &[String]) -> Result<DictationAnswer, String> {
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
        let recognition = self.recognizer.begin(listening.info().sample_rate, hints)?;
        self.live = Some(Live::on(listening, recognition));
        Ok(DictationAnswer::Listening)
    }

    pub(crate) fn listen(&mut self) -> Option<Dictated> {
        let live = self.live.as_mut()?;
        for block in live.listening.read() {
            live.hear(&block.samples);
        }
        if let Some(ended) = ending(live.listening.mic(), live.failure.as_ref()) {
            if let Some(Failure::Refused(error)) = &live.failure {
                eprintln!("{}", error.for_the_terminal());
            }
            self.stop();
            return Some(Dictated::Ended(ended));
        }
        live.catch_up();
        let words = untold_words(live.told.as_deref(), live.transcript.words())?;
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

    use super::{Availability, Ended, Permission, Recognition, RecognizerError, Recognizer};

    #[derive(Debug, Default)]
    pub(crate) struct Heard {
        pub(crate) words: Option<String>,
        pub(crate) samples: usize,
        pub(crate) over: Option<Ended>,
        pub(crate) every_task_ends: Option<Ended>,
        pub(crate) unavailable: bool,
        pub(crate) begun: usize,
        pub(crate) restarted: usize,
        pub(crate) ended: usize,
        pub(crate) hints: Vec<String>,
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

        pub(crate) fn ends_the_task(&self) {
            self.heard.lock().unwrap().over = Some(Ended::Final);
        }

        pub(crate) fn ends_the_task_with(&self, error: RecognizerError) {
            self.heard.lock().unwrap().over = Some(Ended::Error(error));
        }

        pub(crate) fn ends_every_task_with(&self, error: RecognizerError) {
            self.ends_the_task_with(error);
            let mut heard = self.heard.lock().unwrap();
            heard.every_task_ends = heard.over.clone();
        }

        pub(crate) fn becomes_unavailable(&self) {
            self.heard.lock().unwrap().unavailable = true;
        }

        pub(crate) fn begun(&self) -> usize {
            self.heard.lock().unwrap().begun
        }

        pub(crate) fn restarted(&self) -> usize {
            self.heard.lock().unwrap().restarted
        }

        pub(crate) fn ended(&self) -> usize {
            self.heard.lock().unwrap().ended
        }

        pub(crate) fn hints(&self) -> Vec<String> {
            self.heard.lock().unwrap().hints.clone()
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

        fn begin(&mut self, _sample_rate: u32, hints: &[String]) -> Result<Box<dyn Recognition>, String> {
            let mut heard = self.heard.lock().unwrap();
            heard.begun += 1;
            heard.hints = hints.to_vec();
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

        fn over(&self) -> Option<Ended> {
            self.0.lock().unwrap().over.clone()
        }

        fn start_again(&mut self) -> Availability {
            let mut heard = self.0.lock().unwrap();
            heard.restarted += 1;
            heard.words = None;
            heard.over = heard.every_task_ends.clone();
            if heard.unavailable { Availability::Unavailable } else { Availability::Available }
        }

        fn end(self: Box<Self>) {
            self.0.lock().unwrap().ended += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use saw_engine::{FakeVoice, InputInfo, Moment, PreparedBlock};

    use saw_core::{Project, Sound, TimeSignature, TrackKind};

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

    fn speaking_in_blocks(blocks: usize) -> FakeVoice {
        let at = Moment::from_nanos(0);
        let block = PreparedBlock { interleaved: vec![SPEECH; RATE as usize / 10], at };
        FakeVoice { info: InputInfo { device_name: "Mic".to_string(), sample_rate: RATE, channels: 1 }, capacity: RATE as usize, blocks: vec![block; blocks] }
    }

    fn apple_error(domain: &str, code: isize, reason: &str) -> RecognizerError {
        RecognizerError { domain: domain.to_string(), code, reason: reason.to_string() }
    }

    fn siri_and_dictation_off() -> RecognizerError {
        apple_error("kLSRErrorDomain", 201, "Siri and Dictation are disabled")
    }

    fn no_on_device_model() -> RecognizerError {
        apple_error("kLSRErrorDomain", 102, "Assets are not installed")
    }

    fn recognizer_failed() -> RecognizerError {
        apple_error("kLSRErrorDomain", 300, "Failed to initialize recognizer")
    }

    fn no_speech_detected() -> RecognizerError {
        apple_error("kAFAssistantErrorDomain", 1110, "No speech detected")
    }

    fn refusing_every_task(error: RecognizerError) -> (FakeRecognizer, Dictation) {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking_in_blocks(4));
        dictation.start(false, &some_hints()).unwrap();
        recognizer.ends_every_task_with(error);
        (recognizer, dictation)
    }

    #[test]
    fn a_recogniser_that_refuses_every_task_because_dictation_is_off_ends_dictation_after_two() {
        for off in [siri_and_dictation_off(), no_on_device_model()] {
            let (recognizer, mut dictation) = refusing_every_task(off.clone());

            assert_eq!(dictation.listen(), Some(Dictated::Ended(DictationEnded::DictationOff)), "{off:?}");
            assert!(!dictation.is_listening());
            assert_eq!(recognizer.restarted(), 1, "the first refusal starts a task again, the second ends dictation");
            assert_eq!(recognizer.ended(), 1);
        }
    }

    #[test]
    fn a_recogniser_that_refuses_every_task_for_another_reason_ends_dictation_with_apples_reason() {
        let (_recognizer, mut dictation) = refusing_every_task(recognizer_failed());

        assert_eq!(dictation.listen(), Some(Dictated::Ended(DictationEnded::Stopped("Failed to initialize recognizer".to_string()))));
        assert!(!dictation.is_listening());
    }

    #[test]
    fn one_refused_task_starts_again_and_dictation_goes_on() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());
        dictation.start(false, &some_hints()).unwrap();

        recognizer.ends_the_task_with(siri_and_dictation_off());

        assert_eq!(dictation.listen(), None);
        assert!(dictation.is_listening());
        assert_eq!(recognizer.restarted(), 1);
    }

    #[test]
    fn tasks_that_hear_no_speech_start_again_and_keep_the_words_heard() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking_in_blocks(4));
        dictation.start(false, &some_hints()).unwrap();
        recognizer.says("make it");
        recognizer.ends_every_task_with(no_speech_detected());

        assert_eq!(dictation.listen(), Some(Dictated::Words("make it".to_string())));
        assert!(dictation.is_listening());
        assert_eq!(recognizer.restarted(), 4);
    }

    #[test]
    fn only_a_second_error_before_any_words_in_a_row_ends_dictation() {
        let refused = || Ended::Error(recognizer_failed());

        assert_eq!(next_task(0, refused(), false), NextTask::StartAgain { refusals: 1 });
        assert_eq!(next_task(1, refused(), false), NextTask::Refused(recognizer_failed()));
        assert_eq!(next_task(1, refused(), true), NextTask::StartAgain { refusals: 0 }, "a task that heard words before its error");
        assert_eq!(next_task(1, Ended::Error(no_speech_detected()), false), NextTask::StartAgain { refusals: 0 });
        assert_eq!(next_task(1, Ended::Final, false), NextTask::StartAgain { refusals: 0 });
    }

    #[test]
    fn the_page_is_told_an_ending_as_a_word_or_apples_reason() {
        assert_eq!(serde_json::to_value(DictationEnded::DictationOff).unwrap(), serde_json::json!("dictationOff"));
        assert_eq!(serde_json::to_value(DictationEnded::Stopped("Failed to initialize recognizer".to_string())).unwrap(), serde_json::json!({ "stopped": "Failed to initialize recognizer" }));
    }

    #[test]
    fn the_terminal_is_told_the_domain_code_and_reason() {
        assert_eq!(siri_and_dictation_off().for_the_terminal(), "dictation: kLSRErrorDomain 201: Siri and Dictation are disabled");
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

        assert_eq!(dictation.start(false, &some_hints()), Ok(DictationAnswer::Listening));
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
        dictation.start(false, &some_hints()).unwrap();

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

        assert_eq!(dictation.start(true, &some_hints()), Ok(DictationAnswer::Recording));
        assert!(!dictation.is_listening());
        assert_eq!(recognizer.begun(), 0);
    }

    #[test]
    fn a_refused_permission_starts_nothing() {
        let recognizer = FakeRecognizer { permission: Permission::Refused, ..FakeRecognizer::granted() };
        let mut dictation = dictation(&recognizer, speaking());

        assert_eq!(dictation.start(false, &some_hints()), Ok(DictationAnswer::Refused));
        assert!(!dictation.is_listening());
    }

    #[test]
    fn a_mac_that_cannot_recognise_on_device_starts_nothing() {
        let recognizer = FakeRecognizer { on_device: false, ..FakeRecognizer::granted() };
        let mut dictation = dictation(&recognizer, speaking());

        assert_eq!(dictation.start(false, &some_hints()), Ok(DictationAnswer::NotOnDevice));
        assert_eq!(recognizer.begun(), 0);
    }

    #[test]
    fn no_microphone_starts_nothing() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, NoMic);

        assert_eq!(dictation.start(false, &some_hints()), Ok(DictationAnswer::NoMicrophone));
        assert_eq!(recognizer.begun(), 0);
    }

    #[test]
    fn starting_again_while_listening_keeps_the_one_session() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());

        dictation.start(false, &some_hints()).unwrap();
        assert_eq!(dictation.start(false, &some_hints()), Ok(DictationAnswer::Listening));
        assert_eq!(recognizer.begun(), 1);
    }

    #[test]
    fn a_refused_mic_ends_dictation() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, mic_hearing(vec![0.0; RATE as usize]));
        dictation.start(false, &some_hints()).unwrap();

        assert_eq!(dictation.listen(), Some(Dictated::Ended(DictationEnded::MicRefused)));
        assert!(!dictation.is_listening());
        assert_eq!(recognizer.ended(), 1);
    }

    #[test]
    fn a_task_that_ends_on_a_recogniser_no_longer_there_ends_dictation_as_failed() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());
        dictation.start(false, &some_hints()).unwrap();

        recognizer.becomes_unavailable();
        recognizer.ends_the_task();

        assert_eq!(dictation.listen(), Some(Dictated::Ended(DictationEnded::Failed)));
        assert!(!dictation.is_listening());
        assert_eq!(recognizer.ended(), 1);
    }

    #[test]
    fn a_task_the_recogniser_ends_is_started_again_and_its_words_lead_the_next_tasks() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());
        dictation.start(false, &some_hints()).unwrap();

        recognizer.says("make it");
        recognizer.ends_the_task();
        let first = dictation.listen();
        recognizer.says("louder");
        let second = dictation.listen();

        assert_eq!(recognizer.restarted(), 1);
        assert_eq!(first, Some(Dictated::Words("make it".to_string())));
        assert_eq!(second, Some(Dictated::Words("make it louder".to_string())));
        assert!(dictation.is_listening());
    }

    #[test]
    fn a_task_still_going_is_not_started_again() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());
        dictation.start(false, &some_hints()).unwrap();

        recognizer.says("make it");
        dictation.listen();

        assert_eq!(recognizer.restarted(), 0);
    }

    #[test]
    fn a_task_that_ends_is_not_started_again_while_no_audio_comes() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, mic_hearing(Vec::new()));
        dictation.start(false, &some_hints()).unwrap();

        recognizer.ends_the_task();
        dictation.listen();

        assert_eq!(recognizer.restarted(), 0);
    }

    fn transcript_after(results: &[&str]) -> Transcript {
        results.iter().fold(Transcript::default(), |transcript, now| transcript.heard(Some(now)))
    }

    #[test]
    fn a_transcription_that_starts_afresh_after_a_pause_keeps_the_words_before_it() {
        let transcript = transcript_after(&["we were", "we were born", "With", "With nothing"]);

        assert_eq!(transcript.words(), Some("we were born With nothing".to_string()));
    }

    #[test]
    fn a_transcription_that_revises_its_own_words_replaces_them() {
        let transcript = transcript_after(&["make the", "make the base", "Make the bass louder"]);

        assert_eq!(transcript.words(), Some("Make the bass louder".to_string()));
    }

    #[test]
    fn each_pause_in_a_task_keeps_the_words_before_it() {
        let transcript = transcript_after(&["we were born", "with nothing", "and we", "and we still have it"]);

        assert_eq!(transcript.words(), Some("we were born with nothing and we still have it".to_string()));
    }

    #[test]
    fn a_result_with_no_words_keeps_what_was_seen() {
        let transcript = Transcript::default().heard(Some("we were born")).heard(None).heard(Some(" ")).heard(Some("with nothing"));

        assert_eq!(transcript.words(), Some("we were born with nothing".to_string()));
    }

    #[test]
    fn a_task_whose_last_result_starts_afresh_keeps_the_words_before_it_and_its_own() {
        let transcript = transcript_after(&["we were born"]).task_ended(Some("with nothing"));

        assert_eq!(transcript.words(), Some("we were born with nothing".to_string()));
        assert_eq!(transcript.heard(Some("again")).words(), Some("we were born with nothing again".to_string()), "the next task starts with nothing seen");
    }

    #[test]
    fn a_task_that_ends_with_no_words_keeps_the_words_it_showed() {
        let transcript = transcript_after(&["we were born"]).task_ended(None);

        assert_eq!(transcript.words(), Some("we were born".to_string()));
    }

    fn after_a_pause(transcript: Transcript) -> Transcript {
        transcript.listened(PAUSE)
    }

    #[test]
    fn a_fresh_transcription_after_a_pause_that_begins_with_the_same_word_keeps_the_words_before_it() {
        let transcript = after_a_pause(transcript_after(&["I want a drum loop"])).heard(Some("I")).heard(Some("I need more bass"));

        assert_eq!(transcript.words(), Some("I want a drum loop I need more bass".to_string()));
    }

    #[test]
    fn a_one_word_stretch_before_a_pause_is_kept() {
        let transcript = after_a_pause(transcript_after(&["Yes"])).heard(Some("make")).heard(Some("make it louder"));

        assert_eq!(transcript.words(), Some("Yes make it louder".to_string()));
    }

    #[test]
    fn without_a_pause_a_result_with_the_same_first_word_or_after_one_word_is_a_revision() {
        for (before, audio, after) in [("I want a drum loop", Duration::ZERO, "I need"), ("Yes", Duration::ZERO, "make it louder"), ("I want a drum loop", PAUSE / 2, "I need")] {
            assert_eq!(transcript_after(&[before]).listened(audio).heard(Some(after)).words(), Some(after.to_string()), "{before}, {audio:?}, then {after}");
        }
    }

    #[test]
    fn after_a_pause_a_result_that_keeps_its_first_word_and_most_of_its_words_is_a_revision() {
        for (before, after) in [("make the base", "Make the bass louder"), ("make the", "make the bass"), ("we are born", "We are born, with nothing."), ("Four", "four bars"), ("set the tempo to one twenty", "Set the tempo to 120 please"), ("set the tempo to one twenty", "set the tempo to 120")] {
            assert_eq!(after_a_pause(transcript_after(&[before])).heard(Some(after)).words(), Some(after.to_string()), "{before} then {after}");
        }
    }

    #[test]
    fn after_a_pause_a_one_word_stretch_is_kept_even_when_the_next_result_meant_to_revise_it() {
        assert_eq!(after_a_pause(transcript_after(&["Four"])).heard(Some("For the bass")).words(), Some("Four For the bass".to_string()));
    }

    #[test]
    fn the_time_unchanged_starts_again_whenever_the_words_change() {
        let transcript = transcript_after(&["I want"]).listened(PAUSE / 2).heard(Some("I want a drum loop")).listened(PAUSE / 2).heard(Some("I need"));

        assert_eq!(transcript.words(), Some("I need".to_string()));
    }

    #[test]
    fn the_same_words_again_do_not_start_the_time_unchanged_again() {
        let transcript = transcript_after(&["I want a drum loop"]).listened(PAUSE / 2).heard(Some("I want a drum loop")).listened(PAUSE / 2).heard(Some("I need"));

        assert_eq!(transcript.words(), Some("I want a drum loop I need".to_string()));
    }

    #[test]
    fn early_partial_results_that_revise_their_first_word_replace_it() {
        for (before, after) in [("I", "I'm going to"), ("we", "we're"), ("let", "let's go"), ("Four", "For the bass"), ("two", "2 bars"), ("drum", "drum-loop"), ("I", "I'm"), ("I'm", "I am going")] {
            assert_eq!(transcript_after(&[before, after]).words(), Some(after.to_string()), "{before} then {after}");
        }
    }

    #[test]
    fn a_contraction_of_the_first_word_is_the_same_word() {
        assert_eq!(transcript_after(&["we are", "we're born"]).words(), Some("we're born".to_string()));
        assert_eq!(transcript_after(&["make the", "\"Make the bass\""]).words(), Some("\"Make the bass\"".to_string()));
    }

    #[test]
    fn a_result_with_no_words_mid_task_still_shows_the_words_seen() {
        assert_eq!(transcript_after(&["we were born", " "]).words(), Some("we were born".to_string()));
    }

    #[test]
    fn first_words_are_compared_without_case_or_punctuation() {
        assert!(!starts_afresh(Some("well, then"), "Well then we go", false));
        assert!(starts_afresh(Some("we were born"), "with nothing", false));
        assert!(!starts_afresh(None, "with nothing", false));
        assert!(!starts_afresh(Some("  "), "with nothing", false));
        assert!(!starts_afresh(Some("we"), "with nothing", false), "one word is still an early partial");
    }

    #[test]
    fn after_a_pause_a_result_starts_afresh_when_its_first_word_differs_or_it_has_half_the_words_or_fewer() {
        assert!(starts_afresh(Some("we"), "with nothing", true));
        assert!(starts_afresh(Some("I want a drum loop"), "I need", true));
        assert!(starts_afresh(Some("make it louder"), "make", true));
        assert!(starts_afresh(Some("I'm going"), "We're", true), "a contraction's first word differs");
        assert!(!starts_afresh(Some("make it louder"), "make it", true), "more than half the words");
        assert!(!starts_afresh(Some("make the base"), "\"Make the bass\"", true));
        assert!(!starts_afresh(Some("I'm"), "I am going", true), "a contraction is its first word");
        assert!(!starts_afresh(None, "with nothing", true));
        assert!(!starts_afresh(Some(" ... "), "with nothing", true), "no words were seen");
    }

    fn feed(dictation: &mut Dictation, audio: Duration) {
        let samples = vec![0.0; (audio.as_secs_f64() * f64::from(RATE)) as usize];
        dictation.live.as_mut().expect("listening").hear(&samples);
    }

    fn words_after(audio_between: Duration) -> Option<Dictated> {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());
        dictation.start(false, &some_hints()).unwrap();
        recognizer.says("I want a drum loop");
        dictation.listen();
        feed(&mut dictation, audio_between);
        recognizer.says("I need");
        dictation.listen()
    }

    #[test]
    fn words_after_a_pause_that_begin_with_the_same_word_reach_the_page_after_the_earlier_ones() {
        assert_eq!(words_after(PAUSE), Some(Dictated::Words("I want a drum loop I need".to_string())));
        assert_eq!(words_after(PAUSE / 2), Some(Dictated::Words("I need".to_string())), "half a pause is a revision");
    }

    #[test]
    fn words_said_after_a_pause_in_one_task_reach_the_page_after_the_earlier_ones() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());
        dictation.start(false, &some_hints()).unwrap();

        recognizer.says("we were born");
        let first = dictation.listen();
        recognizer.says("with nothing");
        let second = dictation.listen();

        assert_eq!(first, Some(Dictated::Words("we were born".to_string())));
        assert_eq!(second, Some(Dictated::Words("we were born with nothing".to_string())));
        assert_eq!(recognizer.restarted(), 0, "the task never ended");
    }

    #[test]
    fn words_kept_from_ended_tasks_lead_the_words_heard_now() {
        assert_eq!(joined_words("", None), None);
        assert_eq!(joined_words("", Some("make it")), Some("make it".to_string()));
        assert_eq!(joined_words("make it", None), Some("make it".to_string()));
        assert_eq!(joined_words("make it", Some(" ")), Some("make it".to_string()));
        assert_eq!(joined_words("make it", Some("louder")), Some("make it louder".to_string()));
    }

    fn some_hints() -> Vec<String> {
        vec!["Lead Synth".to_string()]
    }

    #[test]
    fn the_hints_hold_every_track_name_the_sounds_and_the_music_terms_once_each() {
        let hints = hints_from_track_names(["Lead Synth", "Piano", "  ", "lead synth", "Hi-Hat"]);

        for word in ["Lead Synth", "Piano", "kick", "closed hat", "hi-hat", "snare", "bar", "beat", "chorus", "verse", "C sharp", "B flat", "major", "minor", "dorian", "bpm"] {
            assert!(hints.iter().any(|hint| hint.eq_ignore_ascii_case(word)), "{word} is a hint");
        }
        for word in sound_words().chain(scale_words()) {
            assert!(hints.iter().any(|hint| hint.eq_ignore_ascii_case(word)), "{word} is a hint");
        }
        let mut folded: Vec<String> = hints.iter().map(|hint| hint.to_lowercase()).collect();
        folded.sort();
        folded.dedup();
        assert_eq!(folded.len(), hints.len(), "no hint twice: {hints:?}");
        assert!(hints.iter().all(|hint| !hint.trim().is_empty()));
        assert_eq!(hints[0], "Lead Synth", "a track's own spelling comes first");
        assert!(hints.contains(&"Hi-Hat".to_string()), "a track's spelling wins over the term's");
    }

    #[test]
    fn a_projects_hints_name_its_tracks() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        project.add_track_of_kind("Lead Synth", TrackKind::Instrument(Sound::Synth));

        assert!(hints_for(&project).contains(&"Lead Synth".to_string()));
    }

    #[test]
    fn the_hints_reach_the_recogniser_when_dictation_starts() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());

        dictation.start(false, &some_hints()).unwrap();

        assert_eq!(recognizer.hints(), some_hints());
    }

    #[test]
    fn stopping_when_not_listening_does_nothing() {
        let recognizer = FakeRecognizer::granted();
        let mut dictation = dictation(&recognizer, speaking());

        dictation.stop();

        assert_eq!(recognizer.ended(), 0);
    }
}

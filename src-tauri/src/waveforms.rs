use std::hash::{DefaultHasher, Hash, Hasher};

use saw_core::{ClipOnTimeline, MissingAudio, Project};
use saw_engine::{AudioId, FilePeaks, Peak, audio_files, audio_window};
use serde::Serialize;

use crate::{AppState, lock, session_taken_now};

const WHOLE_NUMBERS_A_PAGE_COUNTS_EXACTLY: u64 = (1 << 53) - 1;
const FULL_SCALE_LEVEL: f32 = 127.0;

pub(crate) fn file_key(file: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    file.hash(&mut hasher);
    hasher.finish() & WHOLE_NUMBERS_A_PAGE_COUNTS_EXACTLY
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WaveformView {
    file_key: u64,
    rate: u32,
    source_start_frame: u64,
    first_frame: u64,
    end_frame: u64,
    frames_a_tick: f64,
}

impl WaveformView {
    pub(crate) fn of(project: &Project, on: &ClipOnTimeline<'_>, missing: &MissingAudio) -> Option<Self> {
        let source = on.clip.audio_source().filter(|_| !missing.silences(on.clip))?;
        let window = audio_window(project, source);
        Some(WaveformView {
            file_key: file_key(&source.file),
            rate: window.rate,
            source_start_frame: window.source_start_frame,
            first_frame: window.first_frame,
            end_frame: window.end_frame,
            frames_a_tick: window.frames_a_tick,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PeaksView {
    peaks_a_second: f64,
    lows: Vec<i8>,
    highs: Vec<i8>,
}

impl PeaksView {
    fn of(file: FilePeaks) -> Self {
        PeaksView {
            peaks_a_second: file.peaks_a_second,
            lows: file.peaks.iter().map(|peak: &Peak| level(peak.low)).collect(),
            highs: file.peaks.iter().map(|peak: &Peak| level(peak.high)).collect(),
        }
    }
}

fn level(sample: f32) -> i8 {
    (sample.clamp(-1.0, 1.0) * FULL_SCALE_LEVEL).round() as i8
}

#[tauri::command(async)]
pub(crate) fn audio_peaks(state: tauri::State<'_, AppState>, file_key: u64) -> Result<Option<PeaksView>, String> {
    peaks_for(&state, file_key)
}

pub(crate) fn peaks_for(state: &AppState, key: u64) -> Result<Option<PeaksView>, String> {
    let file = audio_files(session_taken_now(&state.session)?.project()).into_iter().find(|file| file_key(file) == key).map(str::to_string);
    let Some(file) = file else { return Ok(None) };
    let pool = lock(&state.audio, "audio")?.clone();
    Ok(pool.peaks(&AudioId::new(file)).map(PeaksView::of))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use saw_core::{AudioSource, Clip, Command, MissingAudio, Project, Session, TimeSignature, TrackKind};
    use saw_engine::{AudioId, FRAMES_A_PEAK, Stereo, wav_file};

    use super::*;
    use crate::ProjectView;
    use crate::testing::{app_state_on_an_engine, page_json};

    const DEVICE_RATE: u32 = 48_000;
    const TAKE: &str = "audio/take.wav";
    const BEAT: u64 = 960;
    const A_BEAT_OF_THE_TAKE_AT_120_BPM: u64 = 22_050;

    fn with_a_take(trimmed_frames: u64) -> Project {
        let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
        project.apply(Command::SetLength { bars: 4 }).unwrap();
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let bar = project.time_signature().ticks_per_bar();
        let take = project.add_clip(Clip::audio(bar, AudioSource { file: TAKE.to_string(), start_frame: 441, frames: 88_200, rate: 44_100, trimmed_frames }));
        project.place_clip(vocals, take, bar);
        project
    }

    fn the_takes_view(session: &Session) -> serde_json::Value {
        let view = page_json(ProjectView::of(session));
        let vocals = view["tracks"].as_array().unwrap().iter().find(|track| track["sound"] == "audio").unwrap().clone();
        vocals["clips"][0].clone()
    }

    #[test]
    fn an_audio_clip_tells_the_page_its_window_on_its_file_by_a_key_never_by_the_files_name() {
        let clip = the_takes_view(&Session::new(with_a_take(A_BEAT_OF_THE_TAKE_AT_120_BPM)));

        assert_eq!(
            clip["waveform"],
            serde_json::json!({ "fileKey": file_key(TAKE), "rate": 44_100, "sourceStartFrame": 441, "firstFrame": 441 + A_BEAT_OF_THE_TAKE_AT_120_BPM, "endFrame": 441 + 88_200, "framesATick": 44_100.0 / (2.0 * BEAT as f64) })
        );
        assert!(!clip.to_string().contains("take.wav"));
    }

    #[test]
    fn a_clip_whose_audio_is_missing_has_no_waveform() {
        let session = Session::new(with_a_take(0)).with_audio_missing(MissingAudio::of([TAKE.to_string()]));

        assert!(the_takes_view(&session)["waveform"].is_null());
    }

    #[test]
    fn a_files_key_fits_a_whole_number_the_page_counts_exactly_and_tells_files_apart() {
        assert!(file_key(TAKE) <= WHOLE_NUMBERS_A_PAGE_COUNTS_EXACTLY);
        assert_eq!(file_key(TAKE), file_key(TAKE));
        assert_ne!(file_key(TAKE), file_key("audio/take 2.wav"));
    }

    #[test]
    fn the_peaks_of_a_placed_file_are_handed_over_as_levels_from_minus_127_to_127() {
        let (state, _processor) = app_state_on_an_engine(Session::new(with_a_take(0)), DEVICE_RATE);
        let frames = vec![Stereo { left: 0.5, right: -1.0 }; 3 * FRAMES_A_PEAK];
        state.audio.lock().unwrap().read_from(AudioId::new(TAKE), move || Ok(Cursor::new(wav_file(&frames, DEVICE_RATE)))).finished().unwrap();

        let peaks = page_json(peaks_for(&state, file_key(TAKE)).unwrap());

        assert_eq!(peaks["peaksASecond"], f64::from(DEVICE_RATE) / FRAMES_A_PEAK as f64);
        assert_eq!(peaks["lows"], serde_json::json!([-127, -127, -127]));
        assert_eq!(peaks["highs"], serde_json::json!([64, 64, 64]));
    }

    #[test]
    fn a_key_no_placed_file_has_or_a_file_not_read_has_no_peaks() {
        let (state, _processor) = app_state_on_an_engine(Session::new(with_a_take(0)), DEVICE_RATE);

        assert!(peaks_for(&state, file_key(TAKE)).unwrap().is_none());
        assert!(peaks_for(&state, file_key("audio/never placed.wav")).unwrap().is_none());
    }
}

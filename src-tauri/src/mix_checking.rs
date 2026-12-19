use std::io;
use std::ops::Range;
use std::path::Path;

use saw_core::export::{Export, SilentTracks, export_of};
use saw_core::{Project, TrackId};
use saw_engine::{
    AudioRegion, BandLevels, Loudness, MOST_FRAMES_A_WAV_FILE_HOLDS, MixMeasured, RENDER_SAMPLE_RATE, Stereo, Target, TrackMeasured, mix_check_words, render_stem_playing_through_into,
    render_to_the_end_playing_through_into,
};

use crate::exporting::audio_at_the_render_rate;
use crate::files::known_folder;
use crate::plugin_helpers::{HeldWhileRendering, HelperStart, playing_the_mix_through, playing_through};
use crate::plugin_tracks::offline_helper_start;
use crate::{AppState, session_taken_now};

const WHOLE_SONG: u32 = 0;
const MOST_MINUTES_CHECKED_AT_ONCE: u64 = 20;
const SECONDS_A_MINUTE: u64 = 60;
const SECONDS_AN_HOUR: u64 = 60 * SECONDS_A_MINUTE;
const NOTHING_HEARD: &str = "Every track is silent or muted, so there is no mix to check.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BarsAsked {
    pub(crate) first: u32,
    pub(crate) last: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BarsChecked {
    first: u32,
    last: u32,
    whole_song: bool,
    frames: Range<u64>,
}

fn bars_checked(project: &Project, asked: BarsAsked) -> Result<BarsChecked, String> {
    let ticks_a_bar = project.time_signature().ticks_per_bar();
    let bars_in_the_song = u32::try_from(project.length_ticks().div_ceil(ticks_a_bar)).unwrap_or(u32::MAX).max(1);
    let (first, last) = match asked {
        BarsAsked { first: WHOLE_SONG, last: WHOLE_SONG } => (1, bars_in_the_song),
        BarsAsked { first: WHOLE_SONG, .. } | BarsAsked { last: WHOLE_SONG, .. } => {
            return Err("start_bar and end_bar must both be bars counted from 1, or both 0 for the whole song.".to_string());
        }
        BarsAsked { first, last } if last < first => return Err("end_bar must not come before start_bar.".to_string()),
        BarsAsked { first, .. } if first > bars_in_the_song => {
            return Err(format!("The song has {bars_in_the_song} bars, so bar {first} is past its end."));
        }
        BarsAsked { first, last } => (first, last.min(bars_in_the_song)),
    };
    let clock = project.clock(RENDER_SAMPLE_RATE);
    let frame_of_bar_start = |bar: u32| clock.frame_at(u64::from(bar - 1) * ticks_a_bar);
    let whole_song = first == 1 && last == bars_in_the_song;
    let frames = frame_of_bar_start(first)..frame_of_bar_start(last + 1);
    if let Some(refused) = too_long_to_check(first, last, &frames) {
        return Err(refused);
    }
    Ok(BarsChecked { first, last, whole_song, frames })
}

fn too_long_to_check(first: u32, last: u32, frames: &Range<u64>) -> Option<String> {
    let frames_a_second = u64::from(RENDER_SAMPLE_RATE);
    if frames.end - frames.start > MOST_MINUTES_CHECKED_AT_ONCE * SECONDS_A_MINUTE * frames_a_second {
        return Some(format!(
            "Bars {first} to {last} last longer than the {MOST_MINUTES_CHECKED_AT_ONCE} minutes SAW checks at once. Check fewer bars at a time, with start_bar and end_bar."
        ));
    }
    (frames.end > MOST_FRAMES_A_WAV_FILE_HOLDS).then(|| {
        let hours = MOST_FRAMES_A_WAV_FILE_HOLDS / frames_a_second / SECONDS_AN_HOUR;
        format!("Bar {last} ends more than {hours} hours into the song, further than SAW renders a song to check or export it.")
    })
}

struct PastTheBars;

fn kept_within(frames: Range<u64>, kept: &mut Vec<Stereo>) -> impl FnMut(&[Stereo]) -> Result<(), PastTheBars> + '_ {
    let mut rendered = 0u64;
    move |block| {
        let block_starts = rendered;
        rendered += block.len() as u64;
        let from = frames.start.saturating_sub(block_starts).min(block.len() as u64) as usize;
        let to = frames.end.saturating_sub(block_starts).min(block.len() as u64) as usize;
        kept.extend_from_slice(&block[from..to.max(from)]);
        if rendered >= frames.end { Err(PastTheBars) } else { Ok(()) }
    }
}

fn padded_to(mut kept: Vec<Stereo>, frames: &Range<u64>) -> Vec<Stereo> {
    kept.resize((frames.end - frames.start) as usize, Stereo::SILENCE);
    kept
}

fn rendered_between(frames: &Range<u64>, render: impl FnOnce(&mut dyn FnMut(&[Stereo]) -> Result<(), PastTheBars>) -> Result<u64, PastTheBars>) -> Vec<Stereo> {
    let mut kept = Vec::new();
    let _rendered_to_the_end_or_past_the_bars = render(&mut kept_within(frames.clone(), &mut kept));
    padded_to(kept, frames)
}

pub(crate) struct MixCheckJob {
    export: Export,
    bars: BarsChecked,
    target: Target,
    regions: Vec<AudioRegion>,
    helpers: HelperStart,
}

fn track_measured(project: &Project, track: TrackId, frames: &[Stereo]) -> TrackMeasured {
    let name = project.tracks().iter().find(|there| there.id == track).map_or_else(String::new, |there| there.name.clone());
    TrackMeasured { name, loudness: Loudness::of(frames, RENDER_SAMPLE_RATE), bands: BandLevels::of(frames, RENDER_SAMPLE_RATE) }
}

fn measured(job: &MixCheckJob, mix: &Project) -> io::Result<MixMeasured> {
    let MixCheckJob { export, bars, regions, helpers, .. } = job;
    let project = &export.project;
    let mut tracks = Vec::new();
    for stem in &export.stems {
        let HeldWhileRendering { helpers: _held_until_rendered, through } = playing_through(project, &[stem.track], helpers)?;
        let frames = rendered_between(&bars.frames, |put| render_stem_playing_through_into(project, stem.track, regions, through, put));
        tracks.push(track_measured(project, stem.track, &frames));
    }
    let HeldWhileRendering { helpers: _held_until_rendered, through } = playing_the_mix_through(mix, helpers)?;
    let frames = rendered_between(&bars.frames, |put| render_to_the_end_playing_through_into(mix, regions, through, put));
    Ok(MixMeasured { mix: Loudness::of(&frames, RENDER_SAMPLE_RATE), tracks })
}

fn place_of_window(project: &Project, first_frame: u64) -> impl Fn(usize) -> String {
    let clock = project.clock(RENDER_SAMPLE_RATE);
    let signature = project.time_signature();
    let frames_a_window = saw_engine::frames_a_window(RENDER_SAMPLE_RATE) as u64;
    move |window| {
        let tick = clock.tick_at(first_frame + window as u64 * frames_a_window);
        let bar = tick / signature.ticks_per_bar() + 1;
        let beat = tick % signature.ticks_per_bar() / signature.ticks_per_beat() + 1;
        format!("bar {bar} beat {beat}")
    }
}

fn checked_words(job: &MixCheckJob) -> Result<String, String> {
    let Some(mix) = &job.export.mix else {
        return Ok(NOTHING_HEARD.to_string());
    };
    let measured = measured(job, mix).map_err(|error| format!("Could not render the mix to check it: {error}"))?;
    let project = &job.export.project;
    let where_window = place_of_window(project, job.bars.frames.start);
    let bars = format!(
        "Bars {} to {}, as heard (muted tracks left out; each track measured alone after its own effects, the mix after the master's).{}",
        job.bars.first,
        job.bars.last,
        if job.bars.whole_song { "" } else { " A loudness target is for a whole song; some bars alone may read louder or quieter than the song does." },
    );
    Ok(format!("{bars}\n{}", mix_check_words(&measured, job.target, where_window)))
}

fn target_named(target: &str) -> Result<Target, String> {
    Target::named(target).ok_or_else(|| "target must be one of: streaming, broadcast, k20, k14, k12.".to_string())
}

fn job_of(project: &Project, project_folder: Option<&Path>, bars: BarsAsked, target: &str, helpers: HelperStart) -> Result<MixCheckJob, String> {
    let target = target_named(target)?;
    let bars = bars_checked(project, bars)?;
    let export = export_of(project, SilentTracks::LeaveOut);
    let regions = audio_at_the_render_rate(&export.project, project_folder).regions;
    Ok(MixCheckJob { export, bars, target, regions, helpers })
}

fn taken(state: &AppState, bars: BarsAsked, target: &str) -> Result<MixCheckJob, String> {
    let project_folder = known_folder(state)?;
    let project = session_taken_now(&state.session)?.project().clone();
    job_of(&project, project_folder.as_deref(), bars, target, offline_helper_start(RENDER_SAMPLE_RATE))
}

#[tauri::command(async)]
pub(crate) fn check_mix(state: tauri::State<'_, AppState>, start_bar: u32, end_bar: u32, target: String) -> Result<String, String> {
    let job = taken(&state, BarsAsked { first: start_bar, last: end_bar }, &target)?;
    checked_words(&job)
}

#[cfg(test)]
mod tests {
    use saw_core::{Clip, Command, Note, Session, Sound, TimeSignature};

    use super::*;
    use crate::testing::app_state_on_an_engine;

    const BAR: u64 = 3_840;
    const FOUR_BARS: u32 = 4;
    const LOUD: u8 = 110;
    const A1: u8 = 33;
    const C2: u8 = 36;
    const C7: u8 = 96;
    const BAR_FRAMES_AT_120_BPM: u64 = 2 * RENDER_SAMPLE_RATE as u64;

    fn four_bars_at_120_bpm() -> Project {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        project.apply(Command::SetLength { bars: FOUR_BARS }).expect("four bars is a valid length");
        project
    }

    fn with_a_held_note(mut project: Project, name: &str, sound: Sound, pitch: u8) -> Project {
        let clip = project.add_clip(Clip::midi(u64::from(FOUR_BARS) * BAR, vec![Note::new(pitch, 0, u64::from(FOUR_BARS) * BAR, LOUD)]));
        let track = project.add_track_playing(name, sound);
        project.place_clip(track, clip, 0);
        project
    }

    fn checked(project: &Project, bars: BarsAsked) -> String {
        checked_words(&job_of(project, None, bars, "streaming", offline_helper_start(RENDER_SAMPLE_RATE)).expect("a job")).expect("words")
    }

    const WHOLE: BarsAsked = BarsAsked { first: WHOLE_SONG, last: WHOLE_SONG };

    #[test]
    fn two_low_notes_in_the_same_band_on_two_tracks_are_reported_as_masking() {
        let project = with_a_held_note(with_a_held_note(four_bars_at_120_bpm(), "Bass", Sound::SubBass, A1), "Kick", Sound::SubBass, C2);
        let words = checked(&project, WHOLE);
        assert!(words.contains("Masking around 63 Hz (45 Hz–89 Hz): this band is among the loudest of both “Bass” ("), "{words}");
        assert!(words.contains("and “Kick” ("), "{words}");
        assert!(!words.contains("In stereo"), "{words}");
    }

    fn panned(mut project: Project, name: &str, pan: i8) -> Project {
        let track = project.tracks().iter().find(|track| track.name == name).expect("the track").id;
        project.apply(Command::SetTrackPan { track, pan }).expect("a pan in range");
        project
    }

    #[test]
    fn two_low_notes_panned_hard_apart_are_still_masking_and_the_finding_says_panning_keeps_them_apart() {
        let project = with_a_held_note(with_a_held_note(four_bars_at_120_bpm(), "Bass", Sound::SubBass, A1), "Kick", Sound::SubBass, C2);
        let project = panned(panned(project, "Bass", -100), "Kick", 100);
        let words = checked(&project, WHOLE);
        assert_eq!(words.matches("Masking around 63 Hz").count(), 1, "{words}");
        assert!(words.contains("In stereo, panning keeps them apart: “Bass” sits left and “Kick” right in this band, so the clash is heard mostly in mono."), "{words}");
    }

    #[test]
    fn a_low_note_and_a_high_note_on_two_tracks_are_not() {
        let project = with_a_held_note(with_a_held_note(four_bars_at_120_bpm(), "Bass", Sound::SubBass, A1), "Bell", Sound::Flute, C7);
        let words = checked(&project, WHOLE);
        assert!(!words.contains("Masking"), "{words}");
        assert!(words.contains("“Bass”: ") && words.contains("“Bell”: "), "{words}");
    }

    #[test]
    fn the_words_say_which_bars_and_give_the_mixs_numbers() {
        let project = with_a_held_note(four_bars_at_120_bpm(), "Organ", Sound::Organ, A1);
        let words = checked(&project, BarsAsked { first: 2, last: 3 });
        assert!(words.starts_with("Bars 2 to 3, as heard"), "{words}");
        assert!(words.contains("A loudness target is for a whole song"), "{words}");
        assert!(!checked(&project, WHOLE).contains("A loudness target is for a whole song"));
        assert!(words.contains("The mix: −"), "{words}");
        assert!(words.contains("Too quiet: the mix is "), "{words}");
    }

    #[test]
    fn a_song_with_nothing_heard_has_no_mix_to_check() {
        assert_eq!(checked(&four_bars_at_120_bpm(), WHOLE), NOTHING_HEARD);
    }

    #[test]
    fn the_bars_asked_become_the_frames_from_the_first_bars_start_to_the_last_bars_end() {
        let project = four_bars_at_120_bpm();
        let frames = |first: u64, after: u64| first * BAR_FRAMES_AT_120_BPM..after * BAR_FRAMES_AT_120_BPM;
        assert_eq!(bars_checked(&project, WHOLE), Ok(BarsChecked { first: 1, last: 4, whole_song: true, frames: frames(0, 4) }));
        assert_eq!(bars_checked(&project, BarsAsked { first: 2, last: 3 }), Ok(BarsChecked { first: 2, last: 3, whole_song: false, frames: frames(1, 3) }));
        assert_eq!(bars_checked(&project, BarsAsked { first: 3, last: 9 }), Ok(BarsChecked { first: 3, last: 4, whole_song: false, frames: frames(2, 4) }));
        assert!(bars_checked(&project, BarsAsked { first: 5, last: 6 }).unwrap_err().contains("past its end"));
        assert!(bars_checked(&project, BarsAsked { first: 3, last: 2 }).is_err());
        assert!(bars_checked(&project, BarsAsked { first: 0, last: 2 }).is_err());
    }

    #[test]
    fn bars_lasting_longer_than_a_check_takes_at_once_are_refused_and_fewer_of_them_are_checked() {
        let mut project = Project::new(20.0, TimeSignature::new(32, 2));
        project.apply(Command::SetLength { bars: 999 }).expect("the longest song a file may hold");
        let refused = bars_checked(&project, WHOLE).unwrap_err();
        assert_eq!(refused, "Bars 1 to 999 last longer than the 20 minutes SAW checks at once. Check fewer bars at a time, with start_bar and end_bar.");
        assert!(bars_checked(&project, BarsAsked { first: 990, last: 999 }).is_err());
        assert!(bars_checked(&project, BarsAsked { first: 72, last: 77 }).is_ok());
    }

    #[test]
    fn bars_ending_further_into_the_song_than_saw_renders_are_refused() {
        let mut project = Project::new(20.0, TimeSignature::new(32, 2));
        project.apply(Command::SetLength { bars: 999 }).expect("the longest song a file may hold");
        let refused = bars_checked(&project, BarsAsked { first: 73, last: 78 }).unwrap_err();
        assert_eq!(refused, "Bar 78 ends more than 4 hours into the song, further than SAW renders a song to check or export it.");
        assert!(bars_checked(&project, BarsAsked { first: 990, last: 995 }).is_err());
    }

    #[test]
    fn only_the_frames_within_the_bars_are_kept_and_rendering_stops_past_them() {
        let mut kept = Vec::new();
        let block = |from: u32| (from..from + 4).map(|n| Stereo::centred(n as f32)).collect::<Vec<_>>();
        let went_on = {
            let mut put = kept_within(3..7, &mut kept);
            [put(&block(0)).is_ok(), put(&block(4)).is_ok()]
        };
        assert_eq!(went_on, [true, false]);
        assert_eq!(kept.iter().map(|frame| frame.left).collect::<Vec<_>>(), vec![3.0, 4.0, 5.0, 6.0]);
    }

    #[test]
    fn a_mix_check_holds_no_lock_on_the_song_while_it_renders() {
        let session = Session::new(with_a_held_note(four_bars_at_120_bpm(), "Bass", Sound::SubBass, A1));
        let (state, _processor) = app_state_on_an_engine(session, RENDER_SAMPLE_RATE);
        let job = taken(&state, WHOLE, "streaming").expect("a job");
        assert!(state.session.try_lock().is_ok());
        assert!(checked_words(&job).expect("words").contains("“Bass”: "));
    }

    #[test]
    fn an_unknown_target_is_refused_with_the_ones_there_are() {
        assert_eq!(target_named("loud").err().as_deref(), Some("target must be one of: streaming, broadcast, k20, k14, k12."));
    }
}

use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use saw_disk as disk;
use saw_core::storage::PROJECT_FILE;
use saw_core::{BusId, Clip, Command, Note, NotRunning, Output, PluginAt, PluginRef, Project, Session, Sound, TimeSignature, StripKey, TrackId};
use saw_engine::{AudioProcessor, Effect, EngineHandle, RENDER_SAMPLE_RATE, ScaledAndRaised, Sequence, Stereo, create_engine, render_stem_playing_through_into};
use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN, PluginHelpers, PluginNotice, playing_through};
use saw_plugin_host::Deadline;
use saw_plugin_host::fake::BRITTLE_BREAKS_ON_RUN;
use serde_json::Value;

use crate::common::{A4, BEAT, BLOCK_FRAMES, C5, LONG_ENOUGH_FOR_A_BUSY_MACHINE, LOUD, SAMPLE_RATE, TWO_BARS, TWO_CHANNELS, project_playing, the_fake_helper};

const QUIETER: &str = "fake:quieter";
const BRITTLE: &str = "fake:brittle";
const NOT_INSTALLED: &str = "fake:nonesuch";
const APPLES_LOWPASS: &str = "au:aufx:lpas:appl";
const THE_QUIETER_FAKES_FIRST_LEVEL: f32 = 0.5;
const A_QUARTER: f32 = 0.25;
const SAVED_STATE: [u8; 3] = [1, 2, 3];
const A3: u8 = 57;
const HIGHEST_PITCH: u8 = 127;
const HALF_A_SECOND: usize = SAMPLE_RATE as usize / 2;
const A_SHORT_DEADLINE: Duration = Duration::from_millis(250);
const LONG_ENOUGH_TO_STOP: Duration = Duration::from_secs(5);
const A_WHILE: Duration = Duration::from_millis(10);

fn quieter_at(level: f32) -> PluginRef {
    PluginRef { id: QUIETER.to_string(), state: level.to_le_bytes().to_vec() }
}

fn plugin(id: &str) -> PluginRef {
    PluginRef { id: id.to_string(), state: Vec::new() }
}

fn scratch(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-effect-tracks-{}-{test}", std::process::id()));
    let _a_folder_left_by_an_earlier_run = std::fs::remove_dir_all(&folder);
    folder
}

fn saved_json(folder: &Path, project: &Project) -> Value {
    disk::save(folder, project).expect("the project is saved");
    serde_json::from_str(&std::fs::read_to_string(folder.join(PROJECT_FILE)).expect("the saved file")).expect("the saved file is JSON")
}

fn track_in(json: &mut Value, track: TrackId) -> &mut Value {
    json["tracks"].as_array_mut().expect("the tracks").iter_mut().find(|saved| saved["id"] == track.0).expect("the track is saved")
}

fn saved_as_a_plugin(folder: &Path, project: &Project, track: TrackId, plugin: &PluginRef) -> Value {
    let mut session = Session::new(project.clone());
    session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(plugin.clone()) }]).expect("the plugin is set");
    track_in(&mut saved_json(folder, session.project()), track)["instrument"].take()
}

fn opened_with_effects(test: &str, project: &Project, track: TrackId, effects: &[PluginRef]) -> Project {
    let folder = scratch(test);
    let saved: Vec<Value> = effects.iter().map(|effect| saved_as_a_plugin(&folder, project, track, effect)).collect();
    let mut json = saved_json(&folder, project);
    track_in(&mut json, track)["effects"] = Value::Array(saved);
    std::fs::write(folder.join(PROJECT_FILE), json.to_string()).expect("the file is written");
    let opened = disk::open(&folder).expect("the project opens");
    let _ = std::fs::remove_dir_all(&folder);
    opened
}

fn effects_of(project: &Project, track: TrackId) -> Vec<PluginRef> {
    project.tracks().iter().find(|t| t.id == track).map(|t| t.strip.effects.clone()).unwrap_or_default()
}

fn helpers_with(deadline: Deadline) -> PluginHelpers {
    PluginHelpers::new(HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline, starts_within: PLUGINS_START_WITHIN })
}

struct Playing {
    handle: EngineHandle,
    processor: AudioProcessor,
    helpers: PluginHelpers,
}

fn following_with(project: &Project, deadline: Deadline) -> Playing {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    let mut helpers = helpers_with(deadline);
    helpers.follow(project, &mut handle);
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    handle.play();
    Playing { handle, processor, helpers }
}

fn following(project: &Project) -> Playing {
    following_with(project, Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE))
}

fn next_from(processor: &mut AudioProcessor, frames: usize) -> Vec<Stereo> {
    let mut out = vec![0.0; frames * TWO_CHANNELS];
    for block in out.chunks_mut(BLOCK_FRAMES * TWO_CHANNELS) {
        processor.process(block, TWO_CHANNELS);
    }
    out.chunks(TWO_CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }).collect()
}

impl Playing {
    fn next(&mut self, frames: usize) -> Vec<Stereo> {
        next_from(&mut self.processor, frames)
    }

    fn follow(&mut self, project: &Project) {
        self.helpers.follow(project, &mut self.handle);
    }

    fn notices_once_stopped(&mut self, project: &Project) -> Vec<PluginNotice> {
        let started = Instant::now();
        loop {
            let notices = self.helpers.newly_stopped(project, &[]);
            if !notices.is_empty() || started.elapsed() > LONG_ENOUGH_TO_STOP {
                return notices;
            }
            thread::sleep(A_WHILE);
        }
    }
}

fn played_through_the_engines_own(project: &Project, effects: Vec<(TrackId, Box<dyn Effect>)>, frames: usize) -> Vec<Stereo> {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    for (track, effect) in effects {
        handle.put_effects_on(track, vec![effect]);
    }
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    handle.play();
    next_from(&mut processor, frames)
}

fn switched_off(project: &Project, track: TrackId) -> Project {
    let mut session = Session::new(project.clone());
    session.edit(vec![Command::SwitchEffect { strip: StripKey::Track(track), place: 0, on: false }]).expect("the effect is switched off");
    session.project().clone()
}

const PAST_THE_SWITCHS_FADE: usize = SAMPLE_RATE as usize / 25;

#[test]
fn an_effect_switched_off_is_followed_without_starting_it_again_and_after_the_fade_the_track_is_heard_dry() {
    let (plain, track) = a_tune();
    let effected = opened_with_effects("switched", &plain, track, &[quieter_at(A_QUARTER)]);
    let off = switched_off(&effected, track);
    let mut playing = following(&effected);
    playing.next(BLOCK_FRAMES);

    let Playing { handle, helpers, .. } = &mut playing;
    let starts = helpers.planned(&off, handle);

    assert!(starts.is_empty(), "nothing is started again");
    let heard = playing.next(PAST_THE_SWITCHS_FADE + BLOCK_FRAMES);
    let dry = played_through_the_engines_own(&plain, Vec::new(), 2 * BLOCK_FRAMES + PAST_THE_SWITCHS_FADE);
    assert_eq!(heard[PAST_THE_SWITCHS_FADE..], dry[BLOCK_FRAMES + PAST_THE_SWITCHS_FADE..]);

    let Playing { handle, helpers, .. } = &mut playing;
    assert!(helpers.planned(&effected, handle).is_empty(), "nothing is started again when it is switched back on");
    let heard = playing.next(PAST_THE_SWITCHS_FADE + BLOCK_FRAMES);
    let through_it = played_through_the_engines_own(&plain, vec![(track, scaled_by(A_QUARTER))], 3 * BLOCK_FRAMES + 2 * PAST_THE_SWITCHS_FADE);
    assert_eq!(heard[PAST_THE_SWITCHS_FADE..], through_it[2 * BLOCK_FRAMES + PAST_THE_SWITCHS_FADE + PAST_THE_SWITCHS_FADE..]);
}

#[test]
fn a_project_opened_with_an_effect_off_is_heard_dry_from_the_first_frame_and_exported_without_it() {
    let (plain, track) = a_tune();
    let off = switched_off(&opened_with_effects("opened-off", &plain, track, &[plugin(QUIETER)]), track);

    let heard = following(&off).next(HALF_A_SECOND);

    assert!(sounds(&heard));
    assert_eq!(heard, played_through_the_engines_own(&plain, Vec::new(), HALF_A_SECOND));
    assert_eq!(rendered_stem(&off, track), rendered_stem(&plain, track));
}

fn scaled_by(level: f32) -> Box<dyn Effect> {
    Box::new(ScaledAndRaised { scaled_by: level, then_raised_by: 0.0 })
}

fn a_held_note(pitch: u8) -> (Project, TrackId) {
    project_playing(vec![Note::new(pitch, 0, TWO_BARS, LOUD)])
}

fn with_saws_reverb_at(project: &Project, track: TrackId, state: Vec<u8>) -> Project {
    let mut session = Session::new(project.clone());
    session.edit(vec![Command::SetEffect { strip: StripKey::Track(track), place: 1, effect: PluginRef { id: "saw:reverb".to_string(), state } }]).expect("the reverb's settings are taken");
    session.project().clone()
}

#[test]
fn saws_reverb_given_new_settings_starts_nothing_again_not_even_the_plugin_beside_it() {
    let (plain, track) = a_tune();
    let effected = opened_with_effects("beside", &plain, track, &[quieter_at(A_QUARTER), plugin("saw:reverb")]);
    let mut playing = following(&effected);
    playing.next(BLOCK_FRAMES);

    let Playing { handle, helpers, .. } = &mut playing;
    let starts = helpers.planned(&with_saws_reverb_at(&effected, track, vec![80, 30]), handle);

    assert!(starts.is_empty(), "nothing is started again");
    assert_eq!(helpers.newly_stopped(&effected, &[]), Vec::new(), "the plugin beside it still runs");
}

fn a_tune() -> (Project, TrackId) {
    project_playing(vec![Note::new(A4, 0, BEAT, LOUD), Note::new(C5, BEAT, BEAT, LOUD)])
}

fn rms(frames: &[Stereo]) -> f32 {
    (frames.iter().map(|frame| frame.left * frame.left + frame.right * frame.right).sum::<f32>() / frames.len() as f32).sqrt()
}

fn sounds(frames: &[Stereo]) -> bool {
    frames.iter().any(|frame| *frame != Stereo::SILENCE)
}

#[test]
fn in_playback_a_track_is_heard_through_its_effect_in_a_helper_as_through_the_same_effect_in_the_engine() {
    let (plain, track) = a_tune();
    let effected = opened_with_effects("playback", &plain, track, &[plugin(QUIETER)]);

    let heard = following(&effected).next(HALF_A_SECOND);

    assert!(sounds(&heard));
    assert_eq!(heard, played_through_the_engines_own(&plain, vec![(track, scaled_by(THE_QUIETER_FAKES_FIRST_LEVEL))], HALF_A_SECOND));
}

fn loudness_through_apples_lowpass_against_dry(pitch: u8, test: &str) -> f32 {
    let (plain, track) = a_held_note(pitch);
    let effected = opened_with_effects(test, &plain, track, &[plugin(APPLES_LOWPASS)]);
    let skip_the_start = HALF_A_SECOND / 4;
    let heard = following(&effected).next(HALF_A_SECOND);
    let dry = played_through_the_engines_own(&plain, Vec::new(), HALF_A_SECOND);
    rms(&heard[skip_the_start..]) / rms(&dry[skip_the_start..])
}

#[test]
fn in_playback_a_track_through_apples_lowpass_keeps_a_low_note_and_loses_a_high_one() {
    let low = loudness_through_apples_lowpass_against_dry(A3, "lowpass-low");
    let high = loudness_through_apples_lowpass_against_dry(HIGHEST_PITCH, "lowpass-high");
    assert!(low > 0.7, "a low note keeps {low} of its loudness");
    assert!(high < 0.3, "a high note keeps {high} of its loudness");
}

fn rendered_stem(project: &Project, track: TrackId) -> Vec<Stereo> {
    let start = HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: RENDER_SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN };
    let held = playing_through(project, &[track], &start).expect("the plugins start");
    let mut frames = Vec::new();
    render_stem_playing_through_into(project, track, &[], held.through, |block| {
        frames.extend_from_slice(block);
        Ok::<(), ()>(())
    })
    .expect("the stem renders");
    frames
}

#[test]
fn in_an_offline_render_a_tracks_stem_is_heard_through_its_effects_in_helpers() {
    let (plain, track) = a_tune();
    let effected = opened_with_effects("offline", &plain, track, &[plugin(QUIETER)]);
    let mut through_the_engines_own = Vec::new();
    let mut engines_own = saw_engine::PlayingThrough::default();
    engines_own.effects.push((track, vec![scaled_by(THE_QUIETER_FAKES_FIRST_LEVEL)]));
    render_stem_playing_through_into(&plain, track, &[], engines_own, |block| {
        through_the_engines_own.extend_from_slice(block);
        Ok::<(), ()>(())
    })
    .expect("the stem renders");

    let heard = rendered_stem(&effected, track);

    assert!(sounds(&heard));
    assert_eq!(heard, through_the_engines_own);
}

#[test]
fn in_an_offline_render_apples_lowpass_loses_a_high_note() {
    let (plain, track) = a_held_note(HIGHEST_PITCH);
    let effected = opened_with_effects("offline-lowpass", &plain, track, &[plugin(APPLES_LOWPASS)]);
    let (heard, dry) = (rendered_stem(&effected, track), rendered_stem(&plain, track));
    let skip_the_start = HALF_A_SECOND / 4;
    let kept = rms(&heard[skip_the_start..HALF_A_SECOND]) / rms(&dry[skip_the_start..HALF_A_SECOND]);
    assert!(kept < 0.3, "a high note keeps {kept} of its loudness");
}

#[test]
fn an_offline_render_with_an_effect_that_cannot_start_fails_and_names_it() {
    let (plain, track) = a_tune();
    let effected = opened_with_effects("offline-missing", &plain, track, &[plugin(NOT_INSTALLED)]);
    let start = HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: RENDER_SAMPLE_RATE, deadline: Deadline::SharedInEachCallback, starts_within: PLUGINS_START_WITHIN };
    let Err(error) = playing_through(&effected, &[track], &start) else { panic!("the export starts with an effect missing") };
    assert!(error.to_string().contains(NOT_INSTALLED), "{error}");
}

#[test]
fn an_effects_saved_state_is_given_to_its_helper_when_the_project_opens_and_saved_again_unchanged() {
    let (plain, track) = a_tune();
    let opened = opened_with_effects("state", &plain, track, &[quieter_at(A_QUARTER)]);
    assert_eq!(effects_of(&opened, track), vec![quieter_at(A_QUARTER)]);

    let heard = following(&opened).next(HALF_A_SECOND);
    assert_eq!(heard, played_through_the_engines_own(&plain, vec![(track, scaled_by(A_QUARTER))], HALF_A_SECOND));

    let folder = scratch("state-again");
    disk::save(&folder, &opened).expect("saved again");
    assert_eq!(effects_of(&disk::open(&folder).expect("opens again"), track), vec![quieter_at(A_QUARTER)]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_changed_state_is_given_to_the_running_helper_and_a_chain_taken_off_leaves_the_track_dry() {
    let (plain, track) = a_tune();
    let at_first = opened_with_effects("restated-first", &plain, track, &[quieter_at(THE_QUIETER_FAKES_FIRST_LEVEL)]);
    let quieter_still = opened_with_effects("restated-then", &plain, track, &[quieter_at(A_QUARTER)]);
    let mut playing = following(&at_first);
    playing.next(BLOCK_FRAMES);

    playing.follow(&quieter_still);
    assert_eq!(playing.helpers.newly_stopped(&quieter_still, &[]), Vec::new(), "nothing was started again");
    let heard = playing.next(HALF_A_SECOND);
    let expected = played_through_the_engines_own(&plain, vec![(track, scaled_by(A_QUARTER))], BLOCK_FRAMES + HALF_A_SECOND);
    assert_eq!(heard, expected[BLOCK_FRAMES..]);

    playing.follow(&plain);
    let dry = played_through_the_engines_own(&plain, Vec::new(), 2 * BLOCK_FRAMES + HALF_A_SECOND);
    assert_eq!(playing.next(BLOCK_FRAMES), dry[BLOCK_FRAMES + HALF_A_SECOND..2 * BLOCK_FRAMES + HALF_A_SECOND]);
}

#[test]
fn a_missing_effect_is_told_with_its_slot_so_it_is_placed_where_it_stands_once_an_effect_above_it_is_removed() {
    let (plain, track) = a_tune();
    let not_installed = PluginRef { id: NOT_INSTALLED.to_string(), state: SAVED_STATE.to_vec() };
    let opened = opened_with_effects("missing-below", &plain, track, &[plugin(QUIETER), not_installed]);
    let mut playing = following(&opened);
    playing.next(BLOCK_FRAMES);
    let mut session = Session::new(opened.clone());

    session.edit(vec![Command::RemoveEffect { strip: StripKey::Track(track), place: 0 }]).expect("the effect above is removed");

    let placed = playing.helpers.not_running().placed_in(session.project());
    assert_eq!(placed.states().collect::<Vec<_>>(), vec![(PluginAt::Effect(StripKey::Track(track), 0), NotRunning::Missing)]);
}

#[test]
fn a_missing_effect_is_bypassed_shown_missing_and_leaves_its_saved_state_in_the_project() {
    let (plain, track) = a_tune();
    let not_installed = PluginRef { id: NOT_INSTALLED.to_string(), state: SAVED_STATE.to_vec() };
    let opened = opened_with_effects("missing", &plain, track, &[not_installed.clone(), plugin(QUIETER)]);
    let mut playing = following(&opened);

    let heard = playing.next(HALF_A_SECOND);
    assert_eq!(heard, played_through_the_engines_own(&plain, vec![(track, scaled_by(THE_QUIETER_FAKES_FIRST_LEVEL))], HALF_A_SECOND), "played through the other effect alone");
    assert_eq!(playing.helpers.missing_effects(), vec![(StripKey::Track(track), 0)]);
    assert_eq!(playing.helpers.missing(), Vec::new(), "its instrument is not missing");
    let notices = playing.helpers.newly_stopped(&opened, &[]);
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].strip, StripKey::Track(track));
    assert!(notices[0].words.starts_with(&format!("The effect “{NOT_INSTALLED}” on “Track” is missing or could not start")), "{}", notices[0].words);
    assert!(notices[0].words.contains("so the track plays without it"), "{}", notices[0].words);
    assert_eq!(playing.helpers.newly_stopped(&opened, &[]), Vec::new(), "told of once");

    playing.helpers.settle();
    let folder = scratch("missing-again");
    disk::save(&folder, &opened).expect("saved again");
    assert_eq!(effects_of(&disk::open(&folder).expect("opens again"), track), vec![not_installed, plugin(QUIETER)]);
    let _ = std::fs::remove_dir_all(&folder);
}

struct Band {
    project: Project,
    plain: Project,
    effected: TrackId,
    built_in: TrackId,
}

fn a_brittle_effect_beside_a_built_in_track() -> Band {
    let mut plain = Project::new(120.0, TimeSignature::new(4, 4));
    plain.set_loop(0, TWO_BARS);
    let effected_clip = plain.add_clip(Clip::midi(TWO_BARS, vec![Note::new(A4, 0, TWO_BARS, LOUD)]));
    let effected = plain.add_track_playing("Strings", Sound::Synth);
    plain.place_clip(effected, effected_clip, 0);
    let built_in_clip = plain.add_clip(Clip::midi(TWO_BARS, vec![Note::new(C5, 0, TWO_BARS, LOUD)]));
    let built_in = plain.add_track_playing("Lead", Sound::Synth);
    plain.place_clip(built_in, built_in_clip, 0);
    let project = opened_with_effects("brittle", &plain, effected, &[plugin(BRITTLE)]);
    Band { project, plain, effected, built_in }
}

const RUNS_BEFORE_IT_BREAKS: usize = BRITTLE_BREAKS_ON_RUN / 4;
const RUNS_PAST_THE_BREAK: usize = 2 * BRITTLE_BREAKS_ON_RUN;

#[test]
fn a_crashed_effects_helper_silences_only_its_track_shows_the_notice_and_a_restart_brings_it_back() {
    let band = a_brittle_effect_beside_a_built_in_track();
    let built_in_alone = played_through_the_engines_own(&band.plain.track_alone(band.built_in), Vec::new(), (RUNS_PAST_THE_BREAK + 2) * BLOCK_FRAMES);
    let mut playing = following_with(&band.project, Deadline::Fixed(A_SHORT_DEADLINE));

    let before = playing.next(RUNS_BEFORE_IT_BREAKS * BLOCK_FRAMES);
    assert_ne!(before, built_in_alone[..before.len()], "the effected track sounds before it breaks");

    playing.next((RUNS_PAST_THE_BREAK - RUNS_BEFORE_IT_BREAKS) * BLOCK_FRAMES);
    let notices = playing.notices_once_stopped(&band.project);
    assert_eq!(notices, vec![PluginNotice { strip: StripKey::Track(band.effected), words: "The effect “fake:brittle” on “Strings” stopped, so that track is silent. Restart it to hear it again.".to_string() }]);
    let after = playing.next(BLOCK_FRAMES);
    assert_eq!(after, built_in_alone[RUNS_PAST_THE_BREAK * BLOCK_FRAMES..(RUNS_PAST_THE_BREAK + 1) * BLOCK_FRAMES], "the built-in track plays on alone");

    let Playing { handle, helpers, .. } = &mut playing;
    helpers.restart(&band.project, StripKey::Track(band.effected), handle);
    let restarted = playing.next(BLOCK_FRAMES);
    assert_ne!(restarted, built_in_alone[(RUNS_PAST_THE_BREAK + 1) * BLOCK_FRAMES..], "the effected track sounds again once restarted");
    assert_eq!(playing.helpers.newly_stopped(&band.project, &[]), Vec::new(), "the new helper runs");
}

#[test]
fn a_missing_effect_a_scan_now_finds_is_tried_again() {
    let (plain, track) = a_tune();
    let opened = opened_with_effects("found", &plain, track, &[plugin(NOT_INSTALLED)]);
    let mut playing = following(&opened);
    assert_eq!(playing.helpers.newly_stopped(&opened, &[]).len(), 1);
    let found = [saw_plugin_host::Found { id: NOT_INSTALLED.to_string(), name: "Nonesuch".to_string(), maker: "Fakes".to_string(), kind: saw_plugin_host::PluginKind::Effect, declared: vec![] }];

    let Playing { handle, helpers, .. } = &mut playing;
    helpers.start_found(&opened, &found, handle);

    let notices = playing.helpers.newly_stopped(&opened, &found);
    assert_eq!(notices.len(), 1, "tried again, and told again under the name the scan found");
    assert!(notices[0].words.starts_with("The effect “Nonesuch” on “Track”"), "{}", notices[0].words);
}

fn with_master_effects(project: &Project, effects: &[PluginRef], on: bool) -> Project {
    let mut session = Session::new(project.clone());
    let added = effects.iter().map(|effect| Command::AddEffect { strip: StripKey::Master, effect: effect.clone() });
    let switched = (0..effects.len()).filter(|_| !on).map(|place| Command::SwitchEffect { strip: StripKey::Master, place, on: false });
    session.edit(added.chain(switched).collect()).expect("the master's effects are added");
    session.project().clone()
}

fn played_through_the_engines_own_master(project: &Project, effect: Box<dyn Effect>, frames: usize) -> Vec<Stereo> {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.put_switched_effects_on_master(vec![effect], &[true]);
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    handle.play();
    next_from(&mut processor, frames)
}

#[test]
fn in_playback_the_whole_mix_is_heard_through_a_master_effect_in_a_helper_as_through_the_same_effect_in_the_engine_and_dry_when_it_is_off() {
    let (plain, _) = a_tune();

    let heard = following(&with_master_effects(&plain, &[plugin(QUIETER)], true)).next(HALF_A_SECOND);
    let off = following(&with_master_effects(&plain, &[plugin(QUIETER)], false)).next(HALF_A_SECOND);

    assert!(sounds(&heard));
    assert_eq!(heard, played_through_the_engines_own_master(&plain, scaled_by(THE_QUIETER_FAKES_FIRST_LEVEL), HALF_A_SECOND));
    assert_eq!(off, played_through_the_engines_own(&plain, Vec::new(), HALF_A_SECOND));
}

#[test]
fn a_crashed_master_effects_helper_silences_the_mix_names_the_master_and_a_restart_brings_it_back() {
    let (plain, _) = a_held_note(A4);
    let project = with_master_effects(&plain, &[plugin(BRITTLE)], true);
    let mut playing = following_with(&project, Deadline::Fixed(A_SHORT_DEADLINE));

    assert!(sounds(&playing.next(RUNS_BEFORE_IT_BREAKS * BLOCK_FRAMES)), "the mix sounds before it breaks");
    playing.next((RUNS_PAST_THE_BREAK - RUNS_BEFORE_IT_BREAKS) * BLOCK_FRAMES);
    let notices = playing.notices_once_stopped(&project);
    assert_eq!(notices, vec![PluginNotice { strip: StripKey::Master, words: "The effect “fake:brittle” on Master stopped, so nothing is heard. Restart it to hear it again.".to_string() }]);
    assert!(!sounds(&playing.next(BLOCK_FRAMES)), "nothing is heard while the master's effect is stopped");

    let Playing { handle, helpers, .. } = &mut playing;
    helpers.restart(&project, StripKey::Master, handle);
    assert!(sounds(&playing.next(BLOCK_FRAMES)), "the mix sounds again once restarted");
    assert_eq!(playing.helpers.newly_stopped(&project, &[]), Vec::new(), "the new helper runs");
}

fn through_a_bus_with_effects(project: &Project, track: TrackId, effects: &[PluginRef]) -> (Project, BusId) {
    let mut session = Session::new(project.clone());
    session.edit(vec![Command::AddBus { name: "Drums".to_string() }]).expect("the bus is made");
    let bus = session.project().buses()[0].id;
    let added = effects.iter().map(|effect| Command::AddEffect { strip: StripKey::Bus(bus), effect: effect.clone() });
    session.edit([Command::RouteTrack { track, output: Output::Bus(bus) }].into_iter().chain(added).collect()).expect("the track goes through the bus's effects");
    (session.project().clone(), bus)
}

#[test]
fn in_playback_a_track_through_a_bus_is_heard_through_the_buses_effect_in_a_helper_as_through_the_same_effect_in_the_engine() {
    let (plain, track) = a_tune();
    let (routed, _) = through_a_bus_with_effects(&plain, track, &[]);
    let (project, bus) = through_a_bus_with_effects(&plain, track, &[plugin(QUIETER)]);

    let heard = following(&project).next(HALF_A_SECOND);

    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.put_switched_effects_on_bus(saw_engine::BusId(bus.0), vec![scaled_by(THE_QUIETER_FAKES_FIRST_LEVEL)], &[true]);
    handle.load(Sequence::from_project(&routed, SAMPLE_RATE));
    handle.play();
    assert!(sounds(&heard));
    assert_eq!(heard, next_from(&mut processor, HALF_A_SECOND));
    assert_ne!(heard, played_through_the_engines_own(&routed, Vec::new(), HALF_A_SECOND), "the bus is not heard dry");
}

#[test]
fn a_crashed_bus_effects_helper_silences_the_bus_names_it_and_a_restart_brings_it_back() {
    let (plain, track) = a_held_note(A4);
    let (project, bus) = through_a_bus_with_effects(&plain, track, &[plugin(BRITTLE)]);
    let mut playing = following_with(&project, Deadline::Fixed(A_SHORT_DEADLINE));

    assert!(sounds(&playing.next(RUNS_BEFORE_IT_BREAKS * BLOCK_FRAMES)), "the bus sounds before it breaks");
    playing.next((RUNS_PAST_THE_BREAK - RUNS_BEFORE_IT_BREAKS) * BLOCK_FRAMES);
    let notices = playing.notices_once_stopped(&project);
    assert_eq!(notices, vec![PluginNotice { strip: StripKey::Bus(bus), words: "The effect “fake:brittle” on “Drums” stopped, so that bus is silent. Restart it to hear it again.".to_string() }]);
    assert!(!sounds(&playing.next(BLOCK_FRAMES)), "the track through the bus is not heard while the bus's effect is stopped");

    let Playing { handle, helpers, .. } = &mut playing;
    helpers.restart(&project, StripKey::Bus(bus), handle);
    assert!(sounds(&playing.next(BLOCK_FRAMES)), "the bus sounds again once restarted");
    assert_eq!(playing.helpers.newly_stopped(&project, &[]), Vec::new(), "the new helper runs");
}

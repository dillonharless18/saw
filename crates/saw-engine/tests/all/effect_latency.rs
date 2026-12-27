use saw_core::{Clip, Note, Project, Sound, TimeSignature, TrackId};
use saw_engine::{
    AudioProcessor, AudioRegion, Effect, EngineHandle, HeardLater, Instrument, KeyEvent, PlayingThrough, SampleBuffer, ScaledAndRaised, Sequence, SinePerNote, Stereo,
    create_engine, render_to_the_end, render_to_the_end_through,
};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BEAT: u64 = 960;
const BAR: u64 = 4 * BEAT;
const FRAMES_A_BEAT: usize = 24_000;
const LOUD: u8 = 100;
const A3: u8 = 57;
const C4: u8 = 60;
const E4: u8 = 64;
const KICK: u8 = 36;
const SNARE: u8 = 38;
const TEN_MS: usize = 480;
const TWENTY_MS: usize = 960;
const A_CALL: usize = 700;
const HEARD: f32 = 1e-3;
const CLIP_SECONDS: usize = 1;
const A_FADE_IN: usize = 64;

fn latent(frames: usize) -> Vec<Box<dyn Effect>> {
    vec![Box::new(HeardLater::by(frames))]
}

fn latent_then_halved(frames: usize) -> Vec<Box<dyn Effect>> {
    vec![Box::new(ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 }), Box::new(HeardLater::by(frames))]
}

fn as_it_was() -> Vec<Box<dyn Effect>> {
    vec![Box::new(ScaledAndRaised { scaled_by: 1.0, then_raised_by: 0.0 })]
}

fn halved() -> Vec<Box<dyn Effect>> {
    vec![Box::new(ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 })]
}

fn track_of(p: &mut Project, sound: Sound, notes: Vec<Note>) -> TrackId {
    let clip = p.add_clip(Clip::midi(2 * BAR, notes));
    let track = p.add_track_playing("Track", sound);
    p.place_clip(track, clip, 0);
    track
}

fn notes_from_the_second_beat(pitch: u8) -> Vec<Note> {
    vec![Note::new(pitch, BEAT, BEAT / 2, LOUD), Note::new(pitch + 4, 2 * BEAT + 13, BEAT / 3, LOUD), Note::new(pitch + 7, 5 * BEAT, BEAT, LOUD)]
}

struct Band {
    project: Project,
    effected: TrackId,
    beside: TrackId,
}

fn a_band() -> Band {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let effected = track_of(&mut project, Sound::Synth, notes_from_the_second_beat(C4));
    let beside = track_of(&mut project, Sound::Bass, notes_from_the_second_beat(A3));
    track_of(&mut project, Sound::DrumKit, vec![Note::new(KICK, BEAT, BEAT / 4, LOUD), Note::new(SNARE, 3 * BEAT, BEAT / 4, LOUD)]);
    Band { project, effected, beside }
}

fn engine_for(project: &Project, effects: Vec<(TrackId, Vec<Box<dyn Effect>>)>) -> (EngineHandle, AudioProcessor) {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    for (track, chain) in effects {
        handle.put_effects_on(track, chain);
    }
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    handle.play();
    (handle, processor)
}

fn next(processor: &mut AudioProcessor, frames: usize) -> Vec<f32> {
    let mut heard = vec![f32::NAN; frames * CHANNELS];
    for call in heard.chunks_mut(A_CALL * CHANNELS) {
        processor.process(call, CHANNELS);
    }
    heard
}

fn played(project: &Project, effects: Vec<(TrackId, Vec<Box<dyn Effect>>)>, frames: usize) -> Vec<f32> {
    next(&mut engine_for(project, effects).1, frames)
}

fn sounds(samples: &[f32]) -> bool {
    samples.iter().any(|sample| sample.abs() > HEARD)
}

fn first_heard(samples: &[f32]) -> Option<usize> {
    samples.iter().position(|sample| sample.abs() > HEARD).map(|at| at / CHANNELS)
}

#[test]
fn a_track_through_an_effect_reporting_latency_plays_in_line_to_the_frame_with_one_reporting_none() {
    let band = a_band();
    let frames = 7 * FRAMES_A_BEAT;

    let on_time = played(&band.project, vec![(band.effected, as_it_was())], frames);
    let through_a_latent_effect = played(&band.project, vec![(band.effected, latent(TEN_MS))], frames);

    assert!(sounds(&on_time));
    assert_eq!(through_a_latent_effect, on_time);
}

#[test]
fn a_lone_track_through_an_effect_reporting_latency_plays_in_line_to_the_frame_with_itself_dry() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let track = track_of(&mut project, Sound::Synth, notes_from_the_second_beat(C4));
    let frames = 7 * FRAMES_A_BEAT;

    assert_eq!(played(&project, vec![(track, latent(TEN_MS))], frames), played(&project, Vec::new(), frames));
}

#[test]
fn an_offline_render_of_a_track_through_an_effect_reporting_latency_lines_up_with_it_dry() {
    let band = a_band();

    let through = |effects| PlayingThrough { instruments: Vec::new(), effects: vec![(band.effected, effects)], ..PlayingThrough::default() };

    assert_eq!(render_to_the_end_through(&band.project, &[], through(latent(TEN_MS))), render_to_the_end_through(&band.project, &[], through(as_it_was())));
}

#[test]
fn every_effect_in_a_chain_adds_its_latency_and_the_track_still_lines_up() {
    let band = a_band();
    let two_latent: Vec<Box<dyn Effect>> = vec![Box::new(HeardLater::by(TEN_MS)), Box::new(HeardLater::by(TWENTY_MS))];

    let through = |effects| PlayingThrough { instruments: Vec::new(), effects: vec![(band.effected, effects)], ..PlayingThrough::default() };

    assert_eq!(render_to_the_end_through(&band.project, &[], through(two_latent)), render_to_the_end_through(&band.project, &[], through(as_it_was())));
}

#[test]
fn a_one_note_sound_and_a_drum_kit_through_a_latent_effect_line_up_too() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let lead = track_of(&mut project, Sound::Lead, vec![Note::new(E4, BEAT, BEAT, LOUD), Note::new(E4 + 2, BEAT + BEAT / 2, BEAT, LOUD)]);
    let drums = track_of(&mut project, Sound::DrumKit, vec![Note::new(KICK, BEAT, BEAT / 4, LOUD), Note::new(SNARE, 2 * BEAT, BEAT / 4, LOUD)]);

    let through = PlayingThrough { instruments: Vec::new(), effects: vec![(lead, latent(TEN_MS)), (drums, latent(TWENTY_MS))], ..PlayingThrough::default() };
    let on_time = PlayingThrough { instruments: Vec::new(), effects: vec![(lead, as_it_was()), (drums, as_it_was())], ..PlayingThrough::default() };

    assert_eq!(render_to_the_end_through(&project, &[], through), render_to_the_end_through(&project, &[], on_time));
}

fn a_second_of_rising_audio() -> SampleBuffer {
    let frames: Vec<Stereo> = (0..SAMPLE_RATE as usize * CLIP_SECONDS).map(|at| Stereo::centred(0.5 * (at as f32 / 100.0).sin())).collect();
    SampleBuffer::new(frames)
}

#[test]
fn an_audio_clip_through_a_latent_effect_lines_up_with_it_dry() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let vocals = track_of(&mut project, Sound::Synth, Vec::new());
    let frames = SAMPLE_RATE as usize * CLIP_SECONDS;
    let region = AudioRegion { track: vocals, start_tick: BEAT, end_tick: 3 * BEAT, buffer: a_second_of_rising_audio(), source_start: 0, source_frames: frames, repeat: false, fades: saw_engine::RegionFades::NONE };
    let regions = [region];

    let through = PlayingThrough { instruments: Vec::new(), effects: vec![(vocals, latent(TEN_MS))], ..PlayingThrough::default() };

    let dry = render_to_the_end(&project, &regions);
    assert!(dry.frames.iter().any(|frame| frame.left.abs() > HEARD));
    assert_eq!(render_to_the_end_through(&project, &regions, through), dry);
}

#[test]
fn a_plugin_instruments_notes_are_sent_early_by_its_tracks_effects_latency_too() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let track = track_of(&mut project, Sound::Synth, notes_from_the_second_beat(C4));
    let sines = || -> Vec<(TrackId, Box<dyn Instrument>)> { vec![(track, Box::new(SinePerNote::new(SAMPLE_RATE)))] };

    let dry = render_to_the_end_through(&project, &[], PlayingThrough { instruments: sines(), effects: vec![(track, halved())], ..PlayingThrough::default() });
    let through = render_to_the_end_through(&project, &[], PlayingThrough { instruments: sines(), effects: vec![(track, latent_then_halved(TEN_MS))], ..PlayingThrough::default() });

    assert!(dry.frames.iter().any(|frame| frame.left.abs() > HEARD));
    assert_eq!(through, dry);
}

#[test]
fn a_track_through_a_latent_effect_lines_up_on_every_pass_round_a_cycle() {
    let mut band = a_band();
    band.project.set_loop(0, 2 * BAR);
    let three_passes = 3 * 8 * FRAMES_A_BEAT;

    assert_eq!(played(&band.project, vec![(band.effected, latent(TEN_MS))], three_passes), played(&band.project, vec![(band.effected, as_it_was())], three_passes));
}

#[test]
fn after_a_seek_while_playing_a_track_through_a_latent_effect_lines_up_again() {
    let band = a_band();
    let seeked = |effects| {
        let (mut handle, mut processor) = engine_for(&band.project, effects);
        next(&mut processor, FRAMES_A_BEAT / 2);
        handle.seek(FRAMES_A_BEAT as u64 / 2);
        next(&mut processor, 6 * FRAMES_A_BEAT)
    };

    assert_eq!(seeked(vec![(band.effected, latent(TEN_MS))]), seeked(vec![(band.effected, as_it_was())]));
}

#[test]
fn when_a_tracks_effects_report_a_new_latency_it_is_worked_ahead_by_the_new_one() {
    let band = a_band();
    let changed_after_the_first_note = |first: Vec<Box<dyn Effect>>, then: Vec<Box<dyn Effect>>| {
        let (mut handle, mut processor) = engine_for(&band.project, vec![(band.effected, first)]);
        next(&mut processor, FRAMES_A_BEAT * 3 / 2 + A_CALL);
        handle.put_effects_on(band.effected, then);
        next(&mut processor, 5 * FRAMES_A_BEAT)
    };

    let at_ten_then_twenty = changed_after_the_first_note(latent(TEN_MS), latent(TWENTY_MS));
    let at_ten_then_none = changed_after_the_first_note(latent(TEN_MS), as_it_was());

    let once_the_first_note_has_died_away = FRAMES_A_BEAT / 4 * CHANNELS;
    assert!(sounds(&at_ten_then_none[once_the_first_note_has_died_away..]));
    assert_eq!(at_ten_then_twenty[once_the_first_note_has_died_away..], at_ten_then_none[once_the_first_note_has_died_away..]);
}

fn latent_then_halved_switched(on: [bool; 2]) -> (Vec<Box<dyn Effect>>, [bool; 2]) {
    (vec![Box::new(HeardLater::by(TEN_MS)), Box::new(ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 })], on)
}

#[test]
fn a_track_through_a_latent_effect_switched_off_keeps_its_latency_and_plays_in_line_with_one_reporting_none() {
    let band = a_band();
    let frames = 7 * FRAMES_A_BEAT;
    let (effects, on) = latent_then_halved_switched([false, true]);
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.put_switched_effects_on(band.effected, effects, &on);
    handle.load(Sequence::from_project(&band.project, SAMPLE_RATE));
    handle.play();

    let with_the_latent_one_off = next(&mut processor, frames);

    assert!(sounds(&with_the_latent_one_off));
    assert_eq!(with_the_latent_one_off, played(&band.project, vec![(band.effected, halved())], frames));
}

#[test]
fn an_effect_switched_off_while_playing_fades_out_and_the_track_stays_in_line() {
    let band = a_band();
    let switched_after_the_first_note = |switched: bool| {
        let (mut handle, mut processor) = engine_for(&band.project, vec![(band.effected, latent_then_halved(TEN_MS))]);
        next(&mut processor, FRAMES_A_BEAT * 3 / 2 + A_CALL);
        if switched {
            handle.switch_effect(band.effected, 0, false);
        }
        next(&mut processor, 5 * FRAMES_A_BEAT)
    };
    let through_the_latent_effect_alone = {
        let (_handle, mut processor) = engine_for(&band.project, vec![(band.effected, latent(TEN_MS))]);
        next(&mut processor, FRAMES_A_BEAT * 3 / 2 + A_CALL);
        next(&mut processor, 5 * FRAMES_A_BEAT)
    };

    let halving_switched_off = switched_after_the_first_note(true);

    let once_faded = (TWENTY_MS + A_CALL) * CHANNELS;
    assert!(sounds(&halving_switched_off[once_faded..]));
    assert_ne!(halving_switched_off[once_faded..], switched_after_the_first_note(false)[once_faded..]);
    assert_eq!(halving_switched_off[once_faded..], through_the_latent_effect_alone[once_faded..]);
}

fn a_live_key_first_heard(latency: Option<usize>, on: impl Fn(&Band) -> TrackId) -> Option<usize> {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let effected = track_of(&mut project, Sound::Synth, Vec::new());
    let beside = track_of(&mut project, Sound::Synth, Vec::new());
    let band = Band { project, effected, beside };
    let effects = latency.map(|frames| (band.effected, latent(frames))).into_iter().collect();
    let (mut handle, mut processor) = engine_for(&band.project, effects);
    let mut keys = handle.take_live_keys().expect("the live keys");
    next(&mut processor, A_CALL);
    keys.key(on(&band), KeyEvent::Down { pitch: C4, velocity: LOUD });
    first_heard(&next(&mut processor, FRAMES_A_BEAT))
}

#[test]
fn a_live_key_on_another_track_is_not_delayed() {
    let on_the_other = |band: &Band| band.beside;

    let without = a_live_key_first_heard(None, on_the_other);

    assert!(without.is_some());
    assert_eq!(a_live_key_first_heard(Some(TEN_MS), on_the_other), without);
}

#[test]
fn a_live_key_on_the_effected_track_sounds_late_by_its_effects_latency() {
    let on_the_effected = |band: &Band| band.effected;

    let without = a_live_key_first_heard(None, on_the_effected).expect("the key is heard");

    assert_eq!(a_live_key_first_heard(Some(TEN_MS), on_the_effected), Some(without + TEN_MS));
}


#[test]
fn a_drum_struck_again_fades_its_old_sound_out_through_the_tracks_latent_effects_in_line() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let drums = track_of(&mut project, Sound::DrumKit, vec![Note::new(KICK, BEAT, BEAT / 4, LOUD), Note::new(KICK, 2 * BEAT, BEAT / 4, LOUD)]);
    let through = |effects| render_to_the_end_through(&project, &[], PlayingThrough { instruments: Vec::new(), effects: vec![(drums, effects)], ..PlayingThrough::default() }).frames;

    let (late, on_time) = (through(latent(TEN_MS)), through(as_it_was()));

    assert_eq!(late.len(), on_time.len());
    let first_apart = late.iter().zip(&on_time).position(|(late, on_time)| late != on_time);
    assert_eq!(first_apart, None, "the first kick's fading tail comes out with the second kick");
}

#[test]
fn an_audio_clip_on_a_plugin_instruments_track_still_plays_without_latent_effects() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let track = track_of(&mut project, Sound::Synth, Vec::new());
    let frames = SAMPLE_RATE as usize * CLIP_SECONDS;
    let regions = [AudioRegion { track, start_tick: BEAT, end_tick: 3 * BEAT, buffer: a_second_of_rising_audio(), source_start: 0, source_frames: frames, repeat: false, fades: saw_engine::RegionFades::NONE }];
    let with_sines = PlayingThrough { instruments: vec![(track, Box::new(SinePerNote::new(SAMPLE_RATE)))], effects: Vec::new(), ..PlayingThrough::default() };

    assert_eq!(render_to_the_end_through(&project, &regions, with_sines), render_to_the_end(&project, &regions));
}

fn a_kick_on_the_first_beat() -> (Project, TrackId) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let drums = track_of(&mut project, Sound::DrumKit, vec![Note::new(KICK, 0, BEAT / 4, LOUD)]);
    (project, drums)
}

#[test]
fn a_drum_hit_within_the_latency_of_where_playback_starts_is_struck_late_by_up_to_it_not_lost() {
    let (project, drums) = a_kick_on_the_first_beat();
    let frames = FRAMES_A_BEAT;

    let on_time = first_heard(&played(&project, vec![(drums, as_it_was())], frames)).expect("the kick is heard");

    let late = first_heard(&played(&project, vec![(drums, latent(TEN_MS))], frames)).expect("the kick is heard through the latent effect");

    assert!((TEN_MS..=on_time + TEN_MS).contains(&late), "heard at {late}, the plain kick at {on_time}");
}

#[test]
fn a_drum_hit_on_a_cycles_first_beat_is_struck_on_every_pass_through_a_latent_effect() {
    let (mut project, drums) = a_kick_on_the_first_beat();
    project.set_loop(0, BAR);
    let a_pass = 4 * FRAMES_A_BEAT;

    let three_passes = played(&project, vec![(drums, latent(TEN_MS))], 3 * a_pass);

    for pass in 0..3 {
        let start = pass * a_pass * CHANNELS;
        let heard = first_heard(&three_passes[start..start + a_pass * CHANNELS]).expect("the kick is heard");
        assert!((TEN_MS..TEN_MS + A_FADE_IN).contains(&heard), "pass {pass}: heard at {heard}");
    }
}

#[test]
fn a_load_while_playing_strikes_no_drum_hit_twice_through_a_latent_effect() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let drums = track_of(&mut project, Sound::DrumKit, vec![Note::new(KICK, BEAT, BEAT / 4, LOUD)]);
    let just_before_the_kick = FRAMES_A_BEAT - TEN_MS / 2;
    let effects = || vec![(drums, latent(TEN_MS))];

    let (mut handle, mut processor) = engine_for(&project, effects());
    let mut loaded_once_struck = next(&mut processor, just_before_the_kick);
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    loaded_once_struck.extend(next(&mut processor, FRAMES_A_BEAT));

    assert_eq!(loaded_once_struck, played(&project, effects(), just_before_the_kick + FRAMES_A_BEAT));
}

fn a_long_note() -> (Project, TrackId) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let track = track_of(&mut project, Sound::Synth, vec![Note::new(C4, 0, 2 * BAR, LOUD)]);
    (project, track)
}

const MID_NOTE: usize = 20 * A_CALL;
const SETTLED: usize = 10 * A_CALL * CHANNELS;

fn changed_mid_note(first: Vec<Box<dyn Effect>>, then: Vec<Box<dyn Effect>>) -> (Vec<f32>, Vec<f32>) {
    let (project, track) = a_long_note();
    let (mut handle, mut processor) = engine_for(&project, vec![(track, first)]);
    let before = next(&mut processor, MID_NOTE);
    handle.put_effects_on(track, then);
    (before, next(&mut processor, MID_NOTE))
}

fn loudest(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |loudest, sample| loudest.max(sample.abs()))
}

#[test]
fn latent_effects_put_on_while_a_note_sounds_leave_it_heard_once() {
    let (_, untouched) = changed_mid_note(Vec::new(), Vec::new());
    let (_, made_latent) = changed_mid_note(Vec::new(), latent(TEN_MS));

    assert!(sounds(&made_latent[SETTLED..]));
    assert!(loudest(&made_latent[SETTLED..]) < 1.1 * loudest(&untouched[SETTLED..]), "the held note plays only worked ahead");
}

#[test]
fn a_new_latency_while_a_note_sounds_leaves_it_heard_once() {
    let (_, untouched) = changed_mid_note(latent(TEN_MS), latent(TEN_MS));
    let (_, after) = changed_mid_note(latent(TEN_MS), latent(TWENTY_MS));

    assert!(sounds(&after[SETTLED..]));
    assert!(loudest(&after[SETTLED..]) < 1.1 * loudest(&untouched[SETTLED..]));
}

#[test]
fn the_same_latency_put_on_again_while_a_note_sounds_carries_the_note_on_once_its_latency_has_passed() {
    let (project, track) = a_long_note();
    let (_, again) = changed_mid_note(latent(TEN_MS), latent(TEN_MS));
    let left_alone = played(&project, vec![(track, latent(TEN_MS))], 2 * MID_NOTE);

    assert_eq!(again[TEN_MS * CHANNELS..], left_alone[(MID_NOTE + TEN_MS) * CHANNELS..]);
}

fn a_note_dying_away_then(first: Vec<Box<dyn Effect>>, then: Vec<Box<dyn Effect>>) -> Vec<f32> {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let track = track_of(&mut project, Sound::Synth, vec![Note::new(C4, 0, BEAT, LOUD)]);
    let (mut handle, mut processor) = engine_for(&project, vec![(track, first)]);
    next(&mut processor, JUST_AFTER_THE_NOTE_ENDS);
    handle.put_effects_on(track, then);
    next(&mut processor, 2 * TWENTY_MS)
}

const JUST_AFTER_THE_NOTE_ENDS: usize = FRAMES_A_BEAT + A_CALL / 2;

#[test]
fn latent_effects_taken_off_as_a_note_dies_away_let_it_die_away() {
    assert!(sounds(&a_note_dying_away_then(latent(TEN_MS), Vec::new())), "the note is cut");
}

#[test]
fn a_new_latency_as_a_note_dies_away_lets_it_die_away_once_the_new_latency_has_passed() {
    let tail = a_note_dying_away_then(latent(TEN_MS), latent(TWENTY_MS));

    assert!(sounds(&tail[TWENTY_MS * CHANNELS..]), "the note is cut");
}

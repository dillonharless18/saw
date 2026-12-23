use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use saw_core::{Clip, Note, PPQ, Project, Sound, TimeSignature, TrackId};
use saw_engine::{
    Effect, Filter, FilterMode, FilterSetting, Instrument, NoteEvent, PlayingThrough, RENDER_SAMPLE_RATE, Sequence, Stereo, Transport, Wobble, WobbleRate, WobbleShape, create_engine,
    render_stem_playing_through_into, render_to_the_end_through,
};

const RATE: u32 = RENDER_SAMPLE_RATE;
const CHANNELS: usize = 2;
const TEMPO: f64 = 140.0;
const BARS: u64 = 4;
const A_BAR_IN_TICKS: u64 = 4 * PPQ;
const A_CALL: usize = 700;
const SETTLED: u64 = RATE as u64 / 5;
const AGREE: f32 = 1e-5;
const HEARD_APART: f32 = 0.05;
const TONE: f64 = 0.3;
const TONE_HZ: f64 = 110.0;
const A2: u8 = 45;
const SOFT: u8 = 70;
const RUN: usize = 512;

const WOBBLING: FilterSetting =
    FilterSetting { mode: FilterMode::LowPass, cutoff_hz: 4_000.0, resonance: 0.4, wobble: Wobble { rate: WobbleRate::Eighth, depth: 0.6, shape: WobbleShape::Sine } };
const IN_DOTTED_EIGHTHS_THAT_DO_NOT_FILL_A_BAR: FilterSetting = FilterSetting { wobble: Wobble { rate: WobbleRate::DottedEighth, ..WOBBLING.wobble }, ..WOBBLING };
const STILL: FilterSetting = FilterSetting { wobble: Wobble::AS_ADDED, ..WOBBLING };

type Labels = Arc<Mutex<Vec<Transport>>>;

fn tone_at(frame: u64) -> Stereo {
    let along = (frame as f64 * TONE_HZ / f64::from(RATE)).fract();
    Stereo::centred((TONE * (2.0 * along - 1.0)) as f32)
}

struct ToneByTheSong {
    labels: Labels,
    now: Transport,
}

impl Instrument for ToneByTheSong {
    fn hear(&mut self, _at: usize, _event: NoteEvent) {}

    fn told(&mut self, now: Transport) {
        self.now = now;
    }

    fn process(&mut self, out: &mut [Stereo]) {
        let mut labels = self.labels.lock().unwrap();
        for (at, frame) in out.iter_mut().enumerate() {
            let now = self.now.moved_by(at as i64);
            labels.push(now);
            *frame = if now.playing { tone_at(now.frame) } else { Stereo::SILENCE };
        }
    }

    fn reset(&mut self) {}

    fn latency_frames(&self) -> u32 {
        0
    }
}

fn tone_by_the_song(labels: &Labels) -> Box<dyn Instrument> {
    Box::new(ToneByTheSong { labels: Arc::clone(labels), now: Transport::STOPPED_AT_THE_START })
}

fn filter(setting: FilterSetting) -> Vec<Box<dyn Effect>> {
    vec![Box::new(Filter::at(RATE, setting))]
}

fn four_bars_at_140() -> (Project, TrackId) {
    let mut project = Project::new(TEMPO, TimeSignature::new(4, 4));
    let notes = (0..BARS).map(|bar| Note::new(A2, bar * A_BAR_IN_TICKS, A_BAR_IN_TICKS / 2, SOFT)).collect();
    let clip = project.add_clip(Clip::midi(BARS * A_BAR_IN_TICKS, notes));
    let track = project.add_track_playing("Bass", Sound::Synth);
    project.place_clip(track, clip, 0);
    (project, track)
}

fn bar_starts(project: &Project, bar: u64) -> u64 {
    project.frame_at_tick(bar * A_BAR_IN_TICKS, RATE)
}

enum Heard {
    FromTheStart,
    AfterASeekTo(u64),
}

struct Played {
    labels: Vec<Transport>,
    heard: Vec<Stereo>,
}

impl Played {
    fn pass(&self, number: usize) -> HashMap<u64, Stereo> {
        let playing: Vec<(u64, Stereo)> = self.labels.iter().zip(&self.heard).filter(|(now, _)| now.playing).map(|(now, heard)| (now.frame, *heard)).collect();
        playing.chunk_by(|before, after| after.0 > before.0).nth(number).expect("played that often").iter().copied().collect()
    }
}

fn played(project: &Project, track: TrackId, setting: FilterSetting, heard: Heard, frames: u64) -> Played {
    let labels = Labels::default();
    let (mut handle, mut processor) = create_engine(RATE);
    handle.play_through(track, tone_by_the_song(&labels));
    handle.put_effects_on(track, filter(setting));
    handle.load(Sequence::from_project(project, RATE));
    handle.play();
    let mut call = vec![0.0; A_CALL * CHANNELS];
    let mut out = Vec::new();
    let mut each_call = |processor: &mut saw_engine::AudioProcessor, out: &mut Vec<Stereo>| {
        processor.process(&mut call, CHANNELS);
        out.extend(call.chunks(CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }));
    };
    if let Heard::AfterASeekTo(frame) = heard {
        each_call(&mut processor, &mut out);
        handle.seek(frame);
    }
    while (out.len() as u64) < frames {
        each_call(&mut processor, &mut out);
    }
    let labels = std::mem::take(&mut *labels.lock().unwrap());
    assert_eq!(labels.len(), out.len(), "the tone is played once for each frame heard");
    Played { labels, heard: out }
}

fn apart_over(one: &HashMap<u64, Stereo>, other: &HashMap<u64, Stereo>, frames: std::ops::Range<u64>) -> f32 {
    frames.map(|frame| (one[&frame].left - other[&frame].left).abs().max((one[&frame].right - other[&frame].right).abs())).fold(0.0, f32::max)
}

#[test]
fn a_bar_is_heard_the_same_from_the_songs_start_after_a_seek_into_it_and_on_the_cycles_second_pass() {
    let (project, track) = four_bars_at_140();
    let (second, third) = (bar_starts(&project, 1), bar_starts(&project, 2));
    let into_it = second + (third - second) / 3;
    let three_bars = bar_starts(&project, 3);

    let from_the_start = played(&project, track, IN_DOTTED_EIGHTHS_THAT_DO_NOT_FILL_A_BAR, Heard::FromTheStart, three_bars).pass(0);
    let after_a_seek = played(&project, track, IN_DOTTED_EIGHTHS_THAT_DO_NOT_FILL_A_BAR, Heard::AfterASeekTo(into_it), third - into_it + SETTLED).pass(0);
    let mut cycling = project.clone();
    cycling.set_loop(A_BAR_IN_TICKS, 2 * A_BAR_IN_TICKS);
    let second_pass = played(&cycling, track, IN_DOTTED_EIGHTHS_THAT_DO_NOT_FILL_A_BAR, Heard::FromTheStart, three_bars + SETTLED).pass(1);
    let still = played(&project, track, STILL, Heard::FromTheStart, three_bars).pass(0);

    assert!(second_pass.contains_key(&second) && !second_pass.contains_key(&(second - 1)), "the second pass starts again at the cycle's start");
    assert!(apart_over(&from_the_start, &still, second..third) > HEARD_APART, "the wobble is heard");
    assert!(apart_over(&from_the_start, &second_pass, second + SETTLED..third) < AGREE, "on the second pass: {}", apart_over(&from_the_start, &second_pass, second + SETTLED..third));
    assert!(apart_over(&from_the_start, &after_a_seek, into_it + SETTLED..third) < AGREE, "after a seek: {}", apart_over(&from_the_start, &after_a_seek, into_it + SETTLED..third));
}

fn through_the_tone(setting: FilterSetting) -> PlayingThrough {
    let (project, track) = four_bars_at_140();
    drop(project);
    PlayingThrough { instruments: vec![(track, tone_by_the_song(&Labels::default()))], effects: vec![(track, filter(setting))], ..PlayingThrough::default() }
}

fn stem(project: &Project, track: TrackId, setting: FilterSetting) -> Vec<Stereo> {
    let mut frames = Vec::new();
    render_stem_playing_through_into(project, track, &[], through_the_tone(setting), |run: &[Stereo]| {
        frames.extend_from_slice(run);
        Ok::<(), ()>(())
    })
    .expect("the stem renders");
    frames
}

#[test]
fn playback_a_stem_and_the_mix_file_hear_the_same_wobble_at_each_place_in_the_song() {
    let (project, track) = four_bars_at_140();
    let mix = render_to_the_end_through(&project, &[], through_the_tone(WOBBLING)).frames;
    let still_mix = render_to_the_end_through(&project, &[], through_the_tone(STILL)).frames;
    let heard = played(&project, track, WOBBLING, Heard::FromTheStart, bar_starts(&project, 2)).pass(0);
    let as_mixed: HashMap<u64, Stereo> = mix.iter().enumerate().map(|(frame, heard)| (frame as u64, *heard)).collect();
    let still: HashMap<u64, Stereo> = still_mix.iter().enumerate().map(|(frame, heard)| (frame as u64, *heard)).collect();

    let compared = SETTLED..bar_starts(&project, 2);
    assert_eq!(stem(&project, track, WOBBLING), mix, "the stem and the mix file");
    assert!(apart_over(&as_mixed, &still, compared.clone()) > HEARD_APART, "the mix file wobbles");
    assert!(apart_over(&as_mixed, &heard, compared.clone()) < AGREE, "playback and the mix file: {}", apart_over(&as_mixed, &heard, compared));
}

fn a_tone(frames: usize) -> Vec<Stereo> {
    (0..frames as u64).map(tone_at).collect()
}

fn through_told(mut filter: Filter, from: Transport, mut audio: Vec<Stereo>) -> Vec<Stereo> {
    for (at, run) in audio.chunks_mut(RUN).enumerate() {
        filter.told(from.moved_by((at * RUN) as i64));
        filter.process(run);
    }
    audio
}

fn playing_at(frame: u64, tempo_bpm: f64) -> Transport {
    Transport { playing: true, frame, tempo_bpm, meter: TimeSignature::new(4, 4), looped: None }
}

#[test]
fn with_its_rate_off_it_renders_bit_for_bit_as_a_filter_saved_before_it_could_wobble() {
    let saved_before = [vec![0, 40], 4_000.0f32.to_le_bytes().to_vec()].concat();
    let off_at_full_depth = FilterSetting { wobble: Wobble { rate: WobbleRate::Off, depth: 1.0, shape: WobbleShape::Square }, ..WOBBLING };
    let tone = a_tone(RATE as usize);

    let heard_before = through_told(Filter::from_state(RATE, &saved_before), playing_at(12_345, TEMPO), tone.clone());
    let heard_off = through_told(Filter::at(RATE, off_at_full_depth), playing_at(12_345, TEMPO), tone);

    assert_eq!(heard_off.iter().map(|frame| [frame.left.to_bits(), frame.right.to_bits()]).collect::<Vec<_>>(), heard_before.iter().map(|frame| [frame.left.to_bits(), frame.right.to_bits()]).collect::<Vec<_>>());
}

fn furthest_apart(one: &[Stereo], other: &[Stereo]) -> f32 {
    one.iter().zip(other).map(|(one, other)| (one.left - other.left).abs().max((one.right - other.right).abs())).fold(0.0, f32::max)
}

#[test]
fn the_wobble_follows_the_tempo_so_a_sixteenth_at_70_bpm_is_heard_as_an_eighth_at_140() {
    let tone = a_tone(RATE as usize / 2);
    let sixteenths = FilterSetting { wobble: Wobble { rate: WobbleRate::Sixteenth, ..WOBBLING.wobble }, ..WOBBLING };

    let at_140 = through_told(Filter::at(RATE, WOBBLING), playing_at(30_000, TEMPO), tone.clone());
    let at_70 = through_told(Filter::at(RATE, sixteenths), playing_at(30_000, TEMPO / 2.0), tone.clone());
    let still = through_told(Filter::at(RATE, STILL), playing_at(30_000, TEMPO), tone);

    assert!(furthest_apart(&at_140, &still) > HEARD_APART, "the wobble is heard");
    assert!(furthest_apart(&at_140, &at_70) < AGREE, "{}", furthest_apart(&at_140, &at_70));
}

#[test]
fn stopped_it_rests_at_its_cutoff() {
    let tone = a_tone(RATE as usize / 4);
    let stopped = Transport { playing: false, ..playing_at(30_000, TEMPO) };

    let wobbling = through_told(Filter::at(RATE, WOBBLING), stopped, tone.clone());
    let still = through_told(Filter::at(RATE, STILL), stopped, tone);

    assert_eq!(wobbling, still);
}

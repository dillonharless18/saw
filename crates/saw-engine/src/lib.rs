use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use rtrb::{Consumer, Producer, RingBuffer};
pub use saw_core::{Cycling, Metronome};
use saw_core::{Automated, ClickSound, FrameClock, GlideTime, Pad, Project, Sound, SoundSettings, TimeSignature, TimelineNote, TrackId};

mod alac;
mod audio_clips;
mod bands;
mod beatbox;
mod biquad;
mod buses;
mod by_tick;
mod callback;
mod capture;
mod clip_fades;
mod clip_heard;
mod count_in;
mod cycle;
mod decibels;
mod dial;
mod drum_habits;
mod drums;
mod effect;
mod effect_chain;
mod fft;
mod filter;
mod frame_curve;
mod heading;
mod gains;
mod heartbeat;
mod hundredths;
mod hum;
mod instrument;
mod key;
mod kept_runs;
mod keyboard;
mod knobs;
mod limiter;
mod live;
mod loudness;
mod master;
mod meters;
mod metronome;
mod mic;
mod midi;
mod mix_check;
mod offline;
mod owed;
pub mod output;
mod pan;
mod peaks;
mod pool;
mod recording;
mod refused;
mod regions;
mod rendered_positions;
mod resample;
mod reverb;
mod rhythm;
mod ringing_out;
mod route;
mod sample_buffer;
mod samples;
mod sends;
mod sides;
mod silent_clock;
mod slot_set;
mod used_up_to;
mod solos;
mod sources;
mod stereo;
mod strip_mix;
mod strips;
mod synth;
mod tone_example;
mod transport;
mod transport_fade;
mod taught_sounds_kept;
mod voice;
mod voice_take;
mod wav;
mod when_heard;

#[cfg(test)]
mod a_plugin_hears_the_controllers;
#[cfg(test)]
mod a_removed_send_fades_out_in_line;
#[cfg(test)]
mod a_seek_as_the_stop_fade_ends;
#[cfg(test)]
mod a_track_played_through_an_instrument;
#[cfg(test)]
mod counting_in_a_bar;
#[cfg(test)]
mod each_strip_pans;
#[cfg(test)]
mod each_track_on_its_own_strip;
#[cfg(test)]
mod every_chain_of_the_biggest_project_reaches_the_audio_thread;
#[cfg(test)]
mod live_notes;
#[cfg(test)]
mod recording_stamps_what_is_played;
#[cfg(test)]
mod the_master_volume;
#[cfg(test)]
mod the_metronome;
#[cfg(test)]
mod the_playhead_drawn_is_heard;
#[cfg(test)]
mod the_click_sound;
#[cfg(test)]
mod the_clip_heard;
#[cfg(test)]
mod the_strips_meet_on_the_master_bus;
#[cfg(test)]
mod the_master_strip_runs_effects;

pub use audio_clips::{AudioWindow, audio_files, audio_missing, audio_regions, audio_window, grouped_by_file};
pub use bands::{BandLevels, frames_a_window};
pub use beatbox::{Hit, HitSound, hits};
pub use buses::{Bus, BusId};
pub use callback::{CallbackSoFar, this_callback_so_far};
pub use clip_heard::clip_at_rate;
pub use capture::{Capture, Captured, CapturedBlock, voice_ring};
pub use drum_habits::{DrumHabits, DrumHabitsAtEachTempo, drum_habits, drum_habits_at_each_tempo};
pub use effect::{Effect, HeardLater, ScaledAndRaised};
pub use filter::{Filter, FilterDial, FilterMode, FilterSetting, LEAST_CUTOFF_HZ, MOST_CUTOFF_HZ, Wobble, WobbleRate, WobbleShape};
pub use heartbeat::STALLED_AFTER;
pub use hum::{Heard, SungNote, hear, hear_analysed_at, hear_latest};
pub use instrument::{AT_THE_RUNS_START, Instrument, MOST_FRAMES_A_BLOCK, NoteEvent, SinePerNote};
pub use key::{MeasuredKey, measure_key};
pub use keyboard::{FakeKeyboard, InputId, KeptOpen, KeyboardInput, Keyboards, KeysHeard, KeysRouted, KeysShowing, Listed, LiveEvent, MidiInputs, Port, play_keys};
pub use knobs::{EffectPlace, KnobFrameCurve, KnobStep, Knobs, Placed};
pub use live::LiveKeys;
pub use loudness::Loudness;
pub use meters::{BusLevel, MasterLevel, TrackLevel};
pub use mic::DefaultMic;
pub use midi::{Control, KeyEvent, MidiEvent, MidiReader, Pedal};
pub use mix_check::{MixMeasured, Target, TrackMeasured, mix_check_words};
pub use offline::{
    PlayingThrough, RENDER_SAMPLE_RATE, Render, most_frames_a_stem_runs, render_offline, render_stem,
    render_bounce_playing_through_into, render_stem_into, render_stem_playing_through_into, render_stems, render_to_the_end, render_to_the_end_playing_through_into, render_to_the_end_through,
};
pub use peaks::{FRAMES_A_PEAK, Peak, peaks_of};
pub use pool::{AudioId, AudioPool, FilePeaks, FileToRead, READERS_AT_ONCE, Reading};
pub use recording::{HeldNote, Recorded, RecordedNote, RecordedNotes};
pub use refused::MicState;
pub use clip_fades::RegionFades;
pub use regions::AudioRegion;
pub use reverb::{Reverb, ReverbDial, ReverbSetting};
pub use rhythm::{Rhythm, Swing, rhythm};
pub use sample_buffer::SampleBuffer;
pub use samples::EDGE_FADE_SECONDS;
use samples::SamplePlayer;
pub use sides::Sides;
pub use stereo::Stereo;
pub use tone_example::{EXAMPLE_ENDINGS, centroid_hz, decoded_example, measure_example, most_example_frames};
pub use transport::{Looped, Transport};
pub use voice::{FakeVoice, InputInfo, Listening, PreparedBlock, VoiceInput};
pub use voice_take::{SungPass, after_the_count_in, heard_lately, passes_sung, sung_in_frames};
pub use taught_sounds_kept::{CLIPS_FOLDER, KeptSounds, TAUGHT_SOUNDS_FOLDER, clip_of, clips_in_step, clips_of, keep_recording_removed, keep_split, keep_taught_sounds, taught_sounds_in};
pub use wav::{Decoded, MOST_FRAMES_A_FLOAT_WAV_FILE_HOLDS, MOST_FRAMES_A_WAV_FILE_HOLDS, MonoSound, ReadError, WavFileWriter, WavShape, float_wav_file, mono_float_wav_file, mono_wav, wav_file, wav_frames, wav_shape};
pub use when_heard::{Moment, OutputTimestamp, WhenHeard};
pub use silent_clock::{SILENT_CLOCK_THREAD, start_silent_clock};

use by_tick::starting_on;
use clip_heard::ClipPlaying;
use count_in::{BarOfClicks, CountIn};
use cycle::{Cycle, Step};
use drums::DrumKit;
use effect_chain::{EffectChain, MOST_FRAMES_A_RUN, Strip, WorkedAhead, start_side_by_side, work_side_by_side, work_the_started_side_by_side};
use owed::{OnAStrip, Owed, OwedTo, Settling, kept_and_handed_back, owed_to, settled_on_a_strip};
use heading::{Destination, Heading};
pub use frame_curve::FrameCurve;
use knobs::EffectsCurves;
use gains::Gains;
use heartbeat::Heartbeat;
use instrument::{PlayedThrough, Sampled, frames_of_the_engines_run};
use master::MasterBus;
use meters::{MasterMeter, Meters, NO_TRACK, PeaksSoFar};
use metronome::{Click, Count, count_on};
use live::{LiveKey, LiveVoices, Press, live_key_queue};
use pan::{Pan, PanLaw};
use recording::{HeardPlayhead, HeldStarts, KeyDown, Recorder, Recording, recorded_queue};
use regions::{SequenceRegion, regions_in_frames};
use route::Route;
use sources::Sources;
use buses::{BUS_SLOTS, BusMix, BusSlots, Feeding, held_back_by, latency_reached_from_each};
use kept_runs::KeptRuns;
use sends::{HeldSends, LetGo, SendMix, Sender, FromSlot, sent_into};
use slot_set::SlotSet;
use solos::{FromPlace, Switches, TrackSwitches};
use strip_mix::{StripCurves, StripMix, TrackMix};
use strips::{ChannelStrips, StripLevels};
use synth::{NoteKey, Place, takes_over};
use rendered_positions::RenderedPositions;
use ringing_out::{RINGING_OUT_AT_ONCE, RingingOut, rings_out_from};
use transport_fade::TransportFade;
use when_heard::HeardLatest;

pub const COMMAND_QUEUE_CAPACITY: usize = 256;
const HANDED_BACK_QUEUE_CAPACITY: usize = 16;

pub(crate) const FADE_SECONDS: f32 = 0.02;
const LEVEL_SLOTS: usize = saw_core::MAX_TRACKS;
const LAST_SLOT: usize = LEVEL_SLOTS - 1;
const INSTRUMENTS_AT_ONCE: usize = 64;
const INSTRUMENT_RUNS_OWED_AT_FIRST: usize = 8;
const INSTRUMENTS_HANDED_BACK_AT_ONCE: usize = COMMAND_QUEUE_CAPACITY;
const CHAINS_AT_ONCE: usize = LEVEL_SLOTS;
const BUS_CHAINS_AT_ONCE: usize = BUS_SLOTS;
const THE_MASTER_CHAIN: usize = 1;
const CHAINS_HELD: usize = CHAINS_AT_ONCE + BUS_CHAINS_AT_ONCE + THE_MASTER_CHAIN;
const CHAINS_LEAVING_AT_ONCE: usize = CHAINS_AT_ONCE + BUS_CHAINS_AT_ONCE;
const CHAINS_HANDED_BACK_AT_ONCE: usize = COMMAND_QUEUE_CAPACITY;
const ROOMS_HANDED_BACK_AT_ONCE: usize = COMMAND_QUEUE_CAPACITY;
const OWED_ROOMS_HANDED_BACK_AT_ONCE: usize = COMMAND_QUEUE_CAPACITY;
const FULL_LEVEL: f32 = 1.0;

type TrackStrips = ChannelStrips<LEVEL_SLOTS>;

#[derive(Debug, Clone, Copy, PartialEq)]
struct SequenceNote {
    key: NoteKey,
    level_slot: usize,
    played: Played,
    start_frame: u64,
    end_frame: u64,
    heard_until: u64,
    glides_in: bool,
    glide_frames: u32,
    velocity: u8,
}

impl SequenceNote {
    fn started_before_and_heard_at(&self, frame: u64) -> bool {
        self.start_frame < frame && frame < self.heard_until
    }

    fn is_heard_at(&self, frame: u64) -> bool {
        frame < self.heard_until
    }

    fn plays_one_at_a_time(&self) -> bool {
        matches!(self.played, Played::OneAtATime(_))
    }

    fn never_heard(&mut self) {
        self.heard_until = self.start_frame;
    }

    fn cut_off_at(&mut self, frame: u64) {
        self.heard_until = self.heard_until.min(frame);
    }

    fn is_written_past(&self, frame: u64) -> bool {
        self.end_frame > frame
    }

    fn place(&self) -> Option<Place> {
        self.played.voiced_by().map(|settings| Place { end_frame: self.end_frame, level_slot: self.level_slot, settings })
    }
}

const MS_A_SECOND: u64 = 1_000;

fn frames_of_a_glide(glide: GlideTime, sample_rate: u32) -> u32 {
    let thousandths = u64::from(glide.ms()) * u64::from(sample_rate);
    ((thousandths + MS_A_SECOND / 2) / MS_A_SECOND) as u32
}

fn as_heard_one_note_at_a_time(mut notes: Vec<SequenceNote>) -> Vec<SequenceNote> {
    let mut holding: HashMap<u32, usize> = HashMap::new();
    for this in 0..notes.len() {
        let note = notes[this];
        if !note.plays_one_at_a_time() {
            continue;
        }
        let held = holding.get(&note.key.track).copied();
        if !takes_over(held.map(|held| notes[held].key), note.key) {
            notes[this].never_heard();
            continue;
        }
        if let Some(held) = held {
            notes[this].glides_in = notes[held].is_written_past(note.start_frame);
            notes[held].cut_off_at(note.start_frame);
        }
        holding.insert(note.key.track, this);
    }
    notes
}

fn notes_in_frames(
    notes: &[TimelineNote],
    frame_at: impl Fn(u64) -> u64,
    slot_of: impl Fn(u32) -> usize,
    sound_of: impl Fn(u32) -> Option<TrackSound>,
) -> Vec<SequenceNote> {
    let placed = notes
        .iter()
        .filter_map(|n| note_in_frames(n, &frame_at, slot_of(n.track.0), sound_of(n.track.0)?))
        .collect();
    as_heard_one_note_at_a_time(placed)
}

fn note_in_frames(
    n: &TimelineNote,
    frame_at: impl Fn(u64) -> u64,
    level_slot: usize,
    sound: TrackSound,
) -> Option<SequenceNote> {
    let played = sound.plays(n.pitch)?;
    let end_frame = frame_at(n.start_tick.saturating_add(n.duration_ticks));
    Some(SequenceNote {
        key: NoteKey {
            track: n.track.0,
            pitch: n.pitch,
            start_tick: n.start_tick,
        },
        level_slot,
        played,
        start_frame: frame_at(n.start_tick),
        end_frame,
        heard_until: end_frame,
        glides_in: false,
        glide_frames: sound.glide_frames,
        velocity: n.velocity,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Played {
    Held(SoundSettings),
    OneAtATime(SoundSettings),
    Hit(Pad),
}

impl Played {
    fn of(sound: Sound, settings: Option<SoundSettings>, pitch: u8) -> Option<Played> {
        if sound.is_kit() {
            return Pad::at_pitch(pitch).map(Played::Hit);
        }
        let settings = settings?;
        Some(if sound.plays_one_note_at_a_time() { Played::OneAtATime(settings) } else { Played::Held(settings) })
    }

    fn voiced_by(self) -> Option<SoundSettings> {
        match self {
            Played::Held(settings) | Played::OneAtATime(settings) => Some(settings),
            Played::Hit(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct TrackSound {
    track: u32,
    sound: Sound,
    settings: Option<SoundSettings>,
    glide_frames: u32,
}

impl TrackSound {
    fn of(track: &saw_core::Track, sample_rate: u32) -> Option<TrackSound> {
        Some(TrackSound {
            track: track.id.0,
            sound: track.sound()?,
            settings: track.sound_settings(),
            glide_frames: frames_of_a_glide(track.glide_time, sample_rate),
        })
    }

    fn plays(self, pitch: u8) -> Option<Played> {
        Played::of(self.sound, self.settings, pitch)
    }
}

fn end_frame_of(project: &Project, sample_rate: u32) -> u64 {
    project.clock(sample_rate).frame_at(project.length_ticks())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sequence {
    notes: Vec<SequenceNote>,
    regions: Vec<SequenceRegion>,
    tracks: Vec<TrackMix>,
    buses: Vec<BusMix>,
    sends: Vec<SendMix>,
    sounds: Vec<TrackSound>,
    master_level: f32,
    master: FrameCurve,
    effect_curves: EffectsCurves,
    cycle: Cycle,
    song_end: u64,
    clock: Option<FrameClock>,
    tempo_bpm: f64,
    meter: TimeSignature,
}

impl Sequence {
    pub fn from_project(project: &Project, sample_rate: u32) -> Self {
        Self::from_project_with_audio(project, sample_rate, &[])
    }

    pub fn from_project_with_audio(project: &Project, sample_rate: u32, regions: &[AudioRegion]) -> Self {
        Self::from_project_cycling(project, sample_rate, regions, project.cycling())
    }

    pub fn from_project_cycling(project: &Project, sample_rate: u32, regions: &[AudioRegion], cycling: Cycling) -> Self {
        let cycle = match cycling {
            Cycling::On => {
                let clock = project.clock(sample_rate);
                let (cycle_start, cycle_end) = project.loop_range();
                Cycle::between(clock.frame_at(cycle_start), clock.frame_at(cycle_end))
            }
            Cycling::Off => Cycle::stopping_at(end_frame_of(project, sample_rate)),
        };
        Self::with_cycle(project, sample_rate, regions, cycle)
    }

    fn to_the_end_of(project: &Project, sample_rate: u32, regions: &[AudioRegion]) -> Self {
        Self::with_cycle(project, sample_rate, regions, Cycle::running_on_to(end_frame_of(project, sample_rate)))
    }

    fn for_a_stem(project: &Project, track: saw_core::TrackId, sample_rate: u32, regions: &[AudioRegion]) -> Self {
        Self::to_the_end_of(&project.track_alone(track), sample_rate, regions).dry().before_the_master()
    }

    fn dry(self) -> Self {
        Self { sends: Vec::new(), ..self }
    }

    fn before_the_master(self) -> Self {
        Self { master_level: MasterBus::LEVEL_AS_WRITTEN, master: FrameCurve::NONE, ..self }
    }

    fn with_cycle(project: &Project, sample_rate: u32, regions: &[AudioRegion], cycle: Cycle) -> Self {
        let clock = project.clock(sample_rate);
        let frame = |tick| clock.frame_at(tick);
        let tracks = mixes_of(project, regions, frame);
        let slots = slots_of(&tracks);
        let slot_or_the_first = |track: u32| slots.get(&track).copied().unwrap_or(0);
        let slot_if_listed = |track: u32| slots.get(&track).copied();
        let sounds = sounds_of(project, sample_rate);
        let sound_by_track: HashMap<u32, TrackSound> = sounds.iter().map(|sound| (sound.track, *sound)).collect();
        let sound_of = |track: u32| sound_by_track.get(&track).copied();
        let heard: Vec<TimelineNote> = project.heard_notes().into_iter().map(|heard| heard.note).collect();
        let notes = notes_in_frames(&heard, frame, slot_or_the_first, sound_of);
        let regions = regions_in_frames(regions, frame, slot_if_listed);
        Self {
            notes,
            regions,
            tracks,
            buses: Vec::new(),
            sends: sends::sends_of(project, frame),
            sounds,
            master_level: project.master_level(),
            master: curve_in_frames(project.curve(Automated::MasterVolume), frame),
            effect_curves: EffectsCurves::of(project, frame),
            cycle,
            song_end: end_frame_of(project, sample_rate),
            clock: Some(clock).filter(FrameClock::has_frames),
            tempo_bpm: project.tempo_bpm(),
            meter: project.time_signature(),
        }
        .through_buses(&buses::buses_of(project), &buses::outputs_of(project))
    }

    pub fn through_buses(self, buses: &[Bus], outputs: &[(TrackId, BusId)]) -> Self {
        let buses: Vec<BusMix> = buses.iter().map(BusMix::of).collect();
        let is_a_bus = |bus: &BusId| buses.iter().any(|mix| mix.bus == bus.0);
        let bus_named_for = |track: u32| outputs.iter().find(|(on, bus)| on.0 == track && is_a_bus(bus)).map(|(_, bus)| bus.0);
        let tracks = self.tracks.into_iter().map(|mix| TrackMix { bus: bus_named_for(mix.track), ..mix }).collect();
        Self { tracks, buses, ..self }.keeping_the_sends_between_its_strips().heard_through_the_solos().silencing_what_the_tracks_on_muted_buses_send()
    }

    fn keeping_the_sends_between_its_strips(self) -> Self {
        let sends = self.sends.iter().filter(|send| self.place_of_sender(send.from).is_some() && self.place_of_bus(send.to).is_some()).cloned().collect();
        Self { sends, ..self }
    }

    fn place_of_bus(&self, bus: u32) -> Option<usize> {
        self.buses.iter().position(|mix| mix.bus == bus)
    }

    fn place_of_sender(&self, from: Sender) -> Option<FromPlace> {
        match from {
            Sender::Track(track) => self.tracks.iter().position(|mix| mix.track == track).map(FromPlace::Track),
            Sender::Bus(bus) => self.place_of_bus(bus).map(FromPlace::Bus),
        }
    }

    pub fn buses_kept_heard_by_a_solo(&self) -> Vec<BusId> {
        let (tracks, buses, sends) = self.switches();
        solos::buses_kept_heard_by_a_solo(&tracks, &buses, &sends).into_iter().map(|place| BusId(self.buses[place].bus)).collect()
    }

    fn switches(&self) -> (Vec<TrackSwitches>, Vec<Switches>, Vec<(FromPlace, usize)>) {
        let place_of = |bus: u32| self.place_of_bus(bus);
        let tracks = self.tracks.iter().map(|mix| TrackSwitches { switches: mix.strip.switches, on_bus: mix.bus.and_then(place_of) }).collect();
        let sends = self.sends.iter().filter_map(|send| self.place_of_sender(send.from).zip(place_of(send.to))).collect();
        (tracks, self.buses.iter().map(|mix| mix.strip.switches).collect(), sends)
    }

    fn heard_through_the_solos(self) -> Self {
        let (switches_of_the_tracks, switches_of_the_buses, sends) = self.switches();
        let heard = solos::heard_through_the_solos(&switches_of_the_tracks, &switches_of_the_buses, &sends);
        let tracks = self.tracks.into_iter().zip(heard.tracks).map(|(mix, heard)| mix.with_strip(|strip| strip.heard_through_the_solos(heard))).collect();
        let buses = self.buses.into_iter().zip(heard.buses).map(|(mix, heard)| BusMix { strip: mix.strip.heard_through_the_solos(heard), ..mix }).collect();
        Self { tracks, buses, ..self }
    }

    fn silencing_what_the_tracks_on_muted_buses_send(self) -> Self {
        let (switches_of_the_tracks, switches_of_the_buses, _) = self.switches();
        let sending = solos::sending_past_their_buses_mutes(&switches_of_the_tracks, &switches_of_the_buses);
        let silenced: HashSet<u32> = self.tracks.iter().zip(&sending).filter(|(_, sending)| !**sending).map(|(mix, _)| mix.track).collect();
        let sends = self.sends.into_iter().map(|send| match send.from {
            Sender::Track(track) if silenced.contains(&track) => send.silenced(),
            Sender::Track(_) | Sender::Bus(_) => send,
        }).collect();
        Self { sends, ..self }
    }

    fn bus_mix(&self, bus: u32) -> Option<&BusMix> {
        self.buses.iter().find(|mix| mix.bus == bus)
    }

    fn bus_of(&self, slot: usize) -> Option<u32> {
        self.tracks.get(slot).and_then(|mix| mix.bus)
    }

    fn ends_a_pass_at_the_songs_end(&self, step: Step) -> bool {
        !matches!(step, Step::On(_)) && self.cycle.end() == self.song_end
    }

    fn empty() -> Self {
        Self {
            notes: Vec::new(),
            regions: Vec::new(),
            tracks: Vec::new(),
            buses: Vec::new(),
            sends: Vec::new(),
            sounds: Vec::new(),
            master_level: MasterBus::LEVEL_AS_WRITTEN,
            master: FrameCurve::NONE,
            effect_curves: EffectsCurves::NONE,
            cycle: Cycle::OFF,
            song_end: u64::MAX,
            clock: None,
            tempo_bpm: NO_TEMPO,
            meter: METER_OF_AN_EMPTY_SEQUENCE,
        }
    }

    fn note_of(&self, key: NoteKey) -> Option<&SequenceNote> {
        starting_on(&self.notes, key.start_tick, |n| n.key.start_tick)
            .find(|n| n.key == key && n.played.voiced_by().is_some())
    }

    fn place_of(&self, key: NoteKey) -> Option<Place> {
        self.note_of(key).and_then(SequenceNote::place)
    }

    fn heard_until_of(&self, key: NoteKey, frame: u64) -> Option<u64> {
        starting_on(&self.notes, key.start_tick, |n| n.key.start_tick)
            .find(|n| n.key == key && n.is_heard_at(frame))
            .map(|n| n.heard_until)
    }

    fn place_heard_at(&self, key: NoteKey, frame: u64) -> Option<Place> {
        self.note_of(key).filter(|n| n.is_heard_at(frame)).and_then(SequenceNote::place)
    }

    fn press(&self, track: u32, pitch: u8, velocity: u8) -> Option<Press> {
        let sound = self.sounds.iter().find(|sound| sound.track == track)?;
        Some(Press {
            track,
            pitch,
            velocity,
            level_slot: slot_among(&self.tracks, track)?,
            played: sound.plays(pitch)?,
            glide_frames: sound.glide_frames,
        })
    }

    #[cfg(test)]
    fn level_for(&self, slot: usize, frame: u64) -> f32 {
        self.tracks.get(slot).map_or(SILENT, |mix| mix.strip.level_at(frame))
    }

    fn gains_for(&self, slot: usize, frame: u64) -> Gains {
        self.tracks.get(slot).map_or(Gains::SILENT, |mix| mix.strip.gains_at(frame))
    }

    fn master_level_at(&self, frame: u64) -> f32 {
        self.master.value_at(frame).map_or(self.master_level, saw_core::level_of_the_master)
    }

    #[cfg(test)]
    fn panned(mut self, track: saw_core::TrackId, pan: Pan) -> Self {
        for mix in self.tracks.iter_mut().filter(|mix| mix.track == track.0) {
            mix.strip.panning = mix.strip.law.gains(pan);
        }
        self
    }

    fn is_silent_throughout(&self, slot: usize) -> bool {
        self.tracks.get(slot).is_none_or(|mix| mix.strip.is_silent_throughout())
    }

    fn carried_from(&self, old: &Sequence, frame: u64) -> u64 {
        match (old.clock, self.clock) {
            (Some(was), Some(now)) => was.carried_to(now, frame),
            _ => frame,
        }
    }

    fn tick_at(&self, frame: u64) -> u64 {
        self.clock.map_or(0, |clock| clock.tick_at(frame))
    }

    fn count_at(&self, frame: u64) -> Option<Count> {
        self.clock.and_then(|clock| count_on(clock, self.meter, frame))
    }

    fn first_note_at_or_after(&self, frame: u64) -> usize {
        self.notes.partition_point(|n| n.start_frame < frame)
    }

    fn first_region_at_or_after(&self, frame: u64) -> usize {
        self.regions.partition_point(|r| r.start_frame < frame)
    }

    fn note_due(&self, next: usize, frame: u64) -> Option<SequenceNote> {
        self.notes.get(next).copied().filter(|n| n.start_frame <= frame)
    }

    fn region_due(&self, next: usize, frame: u64) -> Option<&SequenceRegion> {
        self.regions.get(next).filter(|r| r.start_frame <= frame)
    }
}

fn place_among(tracks: &[TrackMix], track: u32) -> Option<usize> {
    tracks.iter().position(|mix| mix.track == track)
}

fn slot_among(tracks: &[TrackMix], track: u32) -> Option<usize> {
    slot_among_near(tracks, track, None)
}

fn slot_among_near(tracks: &[TrackMix], track: u32, near: Option<usize>) -> Option<usize> {
    let there = near.filter(|place| tracks.get(*place).is_some_and(|mix| mix.track == track));
    there.or_else(|| place_among(tracks, track)).map(|place| place.min(LAST_SLOT))
}

fn buses_reached_by_each_track(sequence: &Sequence, bus_sends: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let routed = sequence.tracks.iter().filter_map(|mix| Some((mix.track, mix.bus?)));
    let sent = sequence.sends.iter().filter_map(|send| match send.from {
        Sender::Track(track) => Some((track, send.to)),
        Sender::Bus(_) => None,
    });
    let mut reached: Vec<(u32, u32)> = routed.chain(sent).collect();
    let mut next = 0;
    while let Some(&(track, bus)) = reached.get(next) {
        for &(_, to) in bus_sends.iter().filter(|(from, _)| *from == bus) {
            if !reached.contains(&(track, to)) {
                reached.push((track, to));
            }
        }
        next += 1;
    }
    reached
}

fn sends_between_buses(sequence: &Sequence) -> Vec<(u32, u32)> {
    sequence.sends.iter().filter_map(|send| match send.from {
        Sender::Bus(from) => Some((from, send.to)),
        Sender::Track(_) => None,
    }).collect()
}

fn most_latency_reached(latent_buses: &HashMap<u32, u64>, bus_sends: &[(u32, u32)]) -> u64 {
    let mut buses: Vec<u32> = latent_buses.keys().copied().collect();
    buses.sort_unstable();
    for bus in bus_sends.iter().flat_map(|&(from, to)| [from, to]) {
        if !buses.contains(&bus) {
            buses.push(bus);
        }
    }
    buses.truncate(BUS_SLOTS);
    let place_of = |bus: u32| buses.iter().position(|held| *held == bus);
    let latencies = std::array::from_fn(|place| buses.get(place).and_then(|bus| latent_buses.get(bus)).copied().unwrap_or(0));
    let feeding = bus_sends.iter().filter_map(|&(from, to)| place_of(from).zip(place_of(to)));
    latency_reached_from_each(&latencies, feeding).into_iter().max().unwrap_or(0)
}

fn stand_in_chains_wanted(buses_reached: &[(u32, u32)], latent_buses: &HashMap<u32, u64>, with_effects: &HashSet<u32>) -> HashSet<u32> {
    buses_reached.iter().filter(|(track, bus)| latent_buses.contains_key(bus) && !with_effects.contains(track)).map(|(track, _)| *track).collect()
}

type KeptRunsOfEachBus = Box<[KeptRuns; BUS_SLOTS]>;

fn room_for_each_bus(frames: usize) -> KeptRunsOfEachBus {
    Box::new(std::array::from_fn(|_| KeptRuns::with_room(frames)))
}

fn ringing_out_as(ringing_out: &mut [RingingOut], route: Route) -> Option<&mut RingingOut> {
    let Route::Leftover(_, sent_as) = route else { return None };
    ringing_out.iter_mut().find(|ringing| ringing.sent_as() == sent_as)
}

fn rings_out_at_the_next_load(commands: &mut Consumer<Command>, chain: &EffectChain, tracks: &[TrackMix]) -> bool {
    let Ok(waiting) = commands.read_chunk(commands.slots()) else { return false };
    let (first, then) = waiting.as_slices();
    first_load_waiting(first.iter().chain(then)).is_some_and(|next| rings_out_from(chain, |track| slot_among(&next.tracks, track), |track| slot_among(tracks, track)).is_some())
}

fn first_load_waiting<'a>(mut waiting: impl Iterator<Item = &'a Command>) -> Option<&'a Sequence> {
    waiting.find_map(|command| match command {
        Command::Load(sequence) => Some(&**sequence),
        _ => None,
    })
}

fn mixed_and_sent_out_of_a_track_chain(chain: &EffectChain, at: usize, reached: &[u64; BUS_SLOTS], sent: impl Iterator<Item = (usize, f32)>, mixed: Stereo, bus_inputs: &mut [Stereo; BUS_SLOTS]) -> Stereo {
    let latency_at = |to: Destination| match to {
        Destination::Master => 0,
        Destination::Bus(slot) => reached[slot],
    };
    let mixed = chain.headed_in_line(at, latency_at).into_iter().fold(mixed, |mixed, (to, heard)| headed_to(to, heard, mixed, bus_inputs));
    for (to, amount) in sent {
        bus_inputs[to] = bus_inputs[to] + chain.heard_in_line_with(at, reached[to]) * amount;
    }
    mixed
}

fn headed_to(to: Destination, heard: Stereo, mixed: Stereo, bus_inputs: &mut [Stereo; BUS_SLOTS]) -> Stereo {
    match to {
        Destination::Master => mixed + heard,
        Destination::Bus(slot) => {
            bus_inputs[slot] = bus_inputs[slot] + heard;
            mixed
        }
    }
}

fn own_slot_of_the_track(sequence: &Sequence, track: u32) -> Option<usize> {
    place_among(&sequence.tracks, track).filter(|place| *place < LEVEL_SLOTS)
}

fn rerouted_after_a_load<'a>(sequence: &'a Sequence, strips: &'a TrackStrips) -> impl Fn(Route, u32) -> Route + Copy + 'a {
    |route, track| strips.after_a_load(route, slot_among(&sequence.tracks, track))
}

fn mixes_of(project: &Project, regions: &[AudioRegion], frame_at: impl Fn(u64) -> u64 + Copy) -> Vec<TrackMix> {
    let curves_of = |track: saw_core::TrackId| StripCurves {
        volume: curve_in_frames(project.curve(Automated::Volume(track)).filter(|curve| !curve.is_empty()), frame_at),
        pan: curve_in_frames(project.curve(Automated::Pan(track)), frame_at),
    };
    project.tracks().iter().map(|track| TrackMix { track: track.id.0, bus: None, strip: strip_of(track, pan_law_of(track, regions)).following(curves_of(track.id)) }).collect()
}

fn strip_of(track: &saw_core::Track, law: PanLaw) -> StripMix {
    StripMix::panned(saw_core::level_of_the_fader(track.strip.volume), law, Pan::of_the_project(track.strip.pan))
        .switched(Switches { muted: track.strip.muted, soloed: track.strip.soloed })
}

fn curve_in_frames(curve: Option<&saw_core::Curve>, frame_at: impl Fn(u64) -> u64) -> FrameCurve {
    curve.map_or(FrameCurve::NONE, |curve| FrameCurve::of(curve, frame_at))
}

fn pan_law_of(track: &saw_core::Track, regions: &[AudioRegion]) -> PanLaw {
    let plays_audio = regions.iter().any(|region| region.track == track.id);
    if plays_audio && !track.pans_as_an_instrument { PanLaw::Balance } else { PanLaw::ConstantPower }
}

fn sounds_of(project: &Project, sample_rate: u32) -> Vec<TrackSound> {
    project
        .tracks()
        .iter()
        .filter_map(|track| TrackSound::of(track, sample_rate))
        .collect()
}

fn slots_of(tracks: &[TrackMix]) -> HashMap<u32, usize> {
    let mut slots = HashMap::with_capacity(tracks.len());
    for (place, mix) in tracks.iter().enumerate() {
        slots.entry(mix.track).or_insert(place.min(LAST_SLOT));
    }
    slots
}

pub(crate) const SILENT: f32 = 0.0;
const NO_COUNT_IN_BEAT: u64 = 0;
const METER_OF_AN_EMPTY_SEQUENCE: TimeSignature = TimeSignature { numerator: 4, denominator: 4 };
const NO_TEMPO: f64 = 0.0;

const AUDITION_SLOT: usize = 0;
const AUDITION_SLOTS: usize = AUDITION_SLOT + 1;
const AUDITION: NoteKey = NoteKey {
    track: 0,
    pitch: 0,
    start_tick: 0,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct PlayNumber(u64);

impl PlayNumber {
    fn next(self) -> PlayNumber {
        PlayNumber(self.0 + 1)
    }
}

enum Command {
    Play(PlayNumber),
    Stop,
    Load(Box<Sequence>),
    Seek(u64),
    Audition(Pad, u8),
    Record(TrackId, PlayNumber),
    RecordCountingIn(TrackId, PlayNumber),
    Metronome(Metronome),
    ClickSound(ClickSound),
    TryTheClick,
    HearTheClip(SampleBuffer),
    PlayThrough(u32, Box<dyn Instrument>),
    PlayBuiltIn(u32),
    PutEffects(Box<EffectChain>),
    RoomToLineUp(u32, KeptRuns),
    RoomToLineUpTheBuses(KeptRunsOfEachBus),
    RoomForTheOwed(Vec<Owed>),
    TakeEffectsOff(Strip),
    SwitchEffect(Strip, usize, bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sent {
    Queued,
    Stalled,
}

fn sent_when(stalled: bool) -> Sent {
    if stalled { Sent::Stalled } else { Sent::Queued }
}

enum Waiting {
    Command(Command),
    TrackChain(Box<EffectChain>),
    RoomToLineUp(u32),
    RoomToLineUpTheBuses,
}

impl Waiting {
    fn is_a_room(&self) -> bool {
        matches!(self, Waiting::RoomToLineUp(_) | Waiting::RoomToLineUpTheBuses)
    }

    fn made_with_room(self, frames: usize) -> Command {
        match self {
            Waiting::Command(command) => command,
            Waiting::TrackChain(chain) => Command::PutEffects(chain.with_room_to_line_up(frames)),
            Waiting::RoomToLineUp(track) => Command::RoomToLineUp(track, KeptRuns::with_room(frames)),
            Waiting::RoomToLineUpTheBuses => Command::RoomToLineUpTheBuses(room_for_each_bus(frames)),
        }
    }
}

fn still_plays_as_asked(asked_to_play: bool, last_play_sent: PlayNumber, ran_to_the_end: PlayNumber) -> bool {
    asked_to_play && ran_to_the_end != last_play_sent
}

impl Published {
    fn ran_to_the_end(&self) -> PlayNumber {
        PlayNumber(self.ran_to_the_end.load(Ordering::Relaxed))
    }

    fn publish_ran_to_the_end(&self, play: PlayNumber) {
        self.ran_to_the_end.store(play.0, Ordering::Relaxed);
    }

    fn runs(&self) -> u64 {
        self.runs.load(Ordering::Relaxed)
    }
}

#[derive(Default)]
struct Published {
    playhead_frame: AtomicU64,
    playhead_tick: AtomicU64,
    playing: AtomicBool,
    recording: AtomicBool,
    count_in_beat: AtomicU64,
    ran_to_the_end: AtomicU64,
    runs: AtomicU64,
    when_heard: HeardLatest,
    meters: Meters<LEVEL_SLOTS>,
    bus_meters: Meters<BUS_SLOTS>,
    master_meter: MasterMeter,
}

pub struct EngineHandle {
    sample_rate: u32,
    commands: Producer<Command>,
    waiting: VecDeque<Waiting>,
    handed_back: HandedBack,
    published: Arc<Published>,
    asked_to_play: bool,
    last_play_sent: PlayNumber,
    heartbeat: Heartbeat,
    buffers_kept: Vec<SampleBuffer>,
    clips_kept: Vec<SampleBuffer>,
    live_keys: Option<LiveKeys>,
    recorded: Option<RecordedNotes>,
    click_sound: ClickSound,
    latent_buses: HashMap<u32, u64>,
    tracks_with_effects: HashSet<u32>,
    tracks_played_through: HashSet<u32>,
    instrument_runs_owed_room: usize,
    stand_in_chains: HashSet<u32>,
    buses_reached: Vec<(u32, u32)>,
    bus_sends: Vec<(u32, u32)>,
    room_to_line_up: usize,
}

pub struct AudioProcessor {
    commands: Consumer<Command>,
    live_keys: Consumer<LiveKey>,
    handed_back: Producer<Box<Sequence>>,
    instruments_handed_back: Producer<Box<dyn Instrument>>,
    chains_handed_back: Producer<Box<EffectChain>>,
    rooms_handed_back: Producer<KeptRuns>,
    bus_rooms_handed_back: Producer<KeptRunsOfEachBus>,
    owed_rooms_handed_back: Producer<Vec<Owed>>,
    published: Arc<Published>,
    sample_rate: u32,
    sequence: Box<Sequence>,
    position: u64,
    cue: Option<u64>,
    sources: Sources,
    instruments: Vec<PlayedThrough>,
    owed: Vec<Owed>,
    owed_by_each: [usize; INSTRUMENTS_AT_ONCE],
    chain_of_slot: [Option<usize>; LEVEL_SLOTS],
    owed_this_frame: Vec<(usize, usize, Route)>,
    chains: Vec<Box<EffectChain>>,
    leaving: Vec<Box<EffectChain>>,
    ringing_out: Vec<RingingOut>,
    chain_slots: [Option<usize>; CHAINS_HELD],
    chain_bus_slots: [Option<usize>; CHAINS_HELD],
    chain_of_bus_slot: [Option<usize>; BUS_SLOTS],
    peaks: PeaksSoFar<LEVEL_SLOTS>,
    bus_peaks: PeaksSoFar<BUS_SLOTS>,
    master_peak: MasterLevel,
    bus_slots: BusSlots,
    bus_strips: ChannelStrips<BUS_SLOTS>,
    sends: Box<HeldSends>,
    bus_inputs: Box<[[Stereo; BUS_SLOTS]; MOST_FRAMES_A_RUN]>,
    run: Box<[RunFrame; MOST_FRAMES_A_RUN]>,
    met_on_the_master: Box<[Stereo; MOST_FRAMES_A_RUN]>,
    from_each_bus: Box<[[Stereo; BUS_SLOTS]; MOST_FRAMES_A_RUN]>,
    out_of_each_bus: Box<[[Stereo; MOST_FRAMES_A_RUN]; BUS_SLOTS]>,
    kept_out_of_each_bus: KeptRunsOfEachBus,
    reached_from_each_bus: [u64; BUS_SLOTS],
    ahead_of_each_bus: [u64; BUS_SLOTS],
    auditioned: DrumKit,
    auditioned_strips: ChannelStrips<AUDITION_SLOTS>,
    live: LiveVoices,
    ringing_past_the_end: SamplePlayer,
    strips: TrackStrips,
    master: MasterBus,
    playing: bool,
    play_in_progress: PlayNumber,
    taking: PlayNumber,
    ran_to_the_end: PlayNumber,
    fade: TransportFade,
    held_at_the_end: bool,
    frames_rendered: u64,
    positions_rendered: RenderedPositions,
    latency_frames: u64,
    recording: Option<Recording>,
    counting_in: Option<CountIn>,
    recorder: Recorder,
    metronome: Metronome,
    click: Click,
    click_sound: ClickSound,
    trying: Option<BarOfClicks>,
    clip_heard: Option<ClipPlaying>,
}

pub fn create_engine(sample_rate: u32) -> (EngineHandle, AudioProcessor) {
    let (command_tx, command_rx) = RingBuffer::new(COMMAND_QUEUE_CAPACITY);
    let (handed_back_tx, handed_back_rx) = RingBuffer::new(HANDED_BACK_QUEUE_CAPACITY);
    let (instruments_handed_back_tx, instruments_handed_back_rx) = RingBuffer::new(INSTRUMENTS_HANDED_BACK_AT_ONCE);
    let (chains_handed_back_tx, chains_handed_back_rx) = RingBuffer::new(CHAINS_HANDED_BACK_AT_ONCE);
    let (rooms_handed_back_tx, rooms_handed_back_rx) = RingBuffer::new(ROOMS_HANDED_BACK_AT_ONCE);
    let (bus_rooms_handed_back_tx, bus_rooms_handed_back_rx) = RingBuffer::new(ROOMS_HANDED_BACK_AT_ONCE);
    let (owed_rooms_handed_back_tx, owed_rooms_handed_back_rx) = RingBuffer::new(OWED_ROOMS_HANDED_BACK_AT_ONCE);
    let published = Arc::new(Published::default());
    let (live_keys, played_live) = live_key_queue();
    let (recorder, recorded) = recorded_queue();
    (
        EngineHandle {
            sample_rate,
            commands: command_tx,
            waiting: VecDeque::new(),
            handed_back: HandedBack {
                sequences: handed_back_rx,
                instruments: instruments_handed_back_rx,
                chains: chains_handed_back_rx,
                rooms: rooms_handed_back_rx,
                bus_rooms: bus_rooms_handed_back_rx,
                owed_rooms: owed_rooms_handed_back_rx,
            },
            published: Arc::clone(&published),
            asked_to_play: false,
            last_play_sent: PlayNumber::default(),
            heartbeat: Heartbeat::first(0, Instant::now()),
            buffers_kept: Vec::new(),
            clips_kept: Vec::new(),
            live_keys: Some(live_keys),
            recorded: Some(recorded),
            click_sound: ClickSound::AS_BUILT,
            latent_buses: HashMap::new(),
            tracks_with_effects: HashSet::new(),
            tracks_played_through: HashSet::new(),
            instrument_runs_owed_room: INSTRUMENT_RUNS_OWED_AT_FIRST,
            stand_in_chains: HashSet::new(),
            buses_reached: Vec::new(),
            bus_sends: Vec::new(),
            room_to_line_up: 0,
        },
        AudioProcessor {
            commands: command_rx,
            live_keys: played_live,
            handed_back: handed_back_tx,
            instruments_handed_back: instruments_handed_back_tx,
            chains_handed_back: chains_handed_back_tx,
            rooms_handed_back: rooms_handed_back_tx,
            bus_rooms_handed_back: bus_rooms_handed_back_tx,
            owed_rooms_handed_back: owed_rooms_handed_back_tx,
            published,
            sample_rate,
            sequence: Box::new(Sequence::empty()),
            position: 0,
            cue: None,
            sources: Sources::new(sample_rate),
            instruments: Vec::with_capacity(INSTRUMENTS_AT_ONCE),
            owed: room_owed_for(INSTRUMENT_RUNS_OWED_AT_FIRST),
            owed_by_each: [0; INSTRUMENTS_AT_ONCE],
            chain_of_slot: [None; LEVEL_SLOTS],
            owed_this_frame: Vec::with_capacity(INSTRUMENTS_AT_ONCE),
            chains: Vec::with_capacity(CHAINS_HELD),
            leaving: Vec::with_capacity(CHAINS_LEAVING_AT_ONCE),
            ringing_out: Vec::with_capacity(RINGING_OUT_AT_ONCE),
            chain_slots: [None; CHAINS_HELD],
            chain_bus_slots: [None; CHAINS_HELD],
            chain_of_bus_slot: [None; BUS_SLOTS],
            peaks: PeaksSoFar::default(),
            bus_peaks: PeaksSoFar::default(),
            master_peak: MasterLevel::SILENT,
            bus_slots: BusSlots::NONE_HELD,
            bus_strips: ChannelStrips::new(sample_rate),
            sends: Box::new(HeldSends::new(sample_rate)),
            bus_inputs: Box::new([[Stereo::SILENCE; BUS_SLOTS]; MOST_FRAMES_A_RUN]),
            run: Box::new([RunFrame::SILENT; MOST_FRAMES_A_RUN]),
            met_on_the_master: Box::new([Stereo::SILENCE; MOST_FRAMES_A_RUN]),
            from_each_bus: Box::new([[Stereo::SILENCE; BUS_SLOTS]; MOST_FRAMES_A_RUN]),
            out_of_each_bus: Box::new([[Stereo::SILENCE; MOST_FRAMES_A_RUN]; BUS_SLOTS]),
            kept_out_of_each_bus: room_for_each_bus(0),
            reached_from_each_bus: [0; BUS_SLOTS],
            ahead_of_each_bus: [0; BUS_SLOTS],
            auditioned: DrumKit::new(sample_rate),
            auditioned_strips: ChannelStrips::as_written(sample_rate),
            live: LiveVoices::new(sample_rate),
            ringing_past_the_end: SamplePlayer::new(sample_rate),
            strips: ChannelStrips::new(sample_rate),
            master: MasterBus::new(sample_rate),
            playing: false,
            play_in_progress: PlayNumber::default(),
            taking: PlayNumber::default(),
            ran_to_the_end: PlayNumber::default(),
            fade: TransportFade::silent_at(sample_rate),
            held_at_the_end: false,
            frames_rendered: 0,
            positions_rendered: RenderedPositions::starting_at(0),
            latency_frames: 0,
            recording: None,
            counting_in: None,
            recorder,
            metronome: Metronome::Off,
            click: Click::SILENT,
            click_sound: ClickSound::AS_BUILT,
            trying: None,
            clip_heard: None,
        },
    )
}

impl EngineHandle {
    pub fn play(&mut self) -> Sent {
        let play = self.ask_to_play();
        self.send(Command::Play(play))
    }

    fn ask_to_play(&mut self) -> PlayNumber {
        self.asked_to_play = true;
        self.last_play_sent = self.last_play_sent.next();
        self.last_play_sent
    }

    pub fn stop(&mut self) -> Sent {
        self.asked_to_play = false;
        self.send(Command::Stop)
    }

    pub fn record(&mut self, track: TrackId) -> PlayNumber {
        let play = self.ask_to_play();
        self.send(Command::Record(track, play));
        play
    }

    pub fn record_counting_in(&mut self, track: TrackId) -> PlayNumber {
        let play = self.ask_to_play();
        self.send(Command::RecordCountingIn(track, play));
        play
    }

    pub fn is_still_taking(&self, take: PlayNumber) -> bool {
        self.plays_as_asked() && self.last_play_sent == take
    }

    pub fn toggle(&mut self) -> Sent {
        if self.plays_as_asked() { self.stop() } else { self.play() }
    }

    fn plays_as_asked(&self) -> bool {
        still_plays_as_asked(self.asked_to_play, self.last_play_sent, self.published.ran_to_the_end())
    }

    pub fn load(&mut self, sequence: Sequence) {
        self.keep_the_buffers_of(&sequence);
        self.note_the_routing_of(&sequence);
        self.send(Command::Load(Box::new(sequence)));
    }

    pub(crate) fn note_the_routing_of(&mut self, sequence: &Sequence) {
        self.bus_sends = sends_between_buses(sequence);
        self.buses_reached = buses_reached_by_each_track(sequence, &self.bus_sends);
        self.make_room_to_line_up();
        self.keep_a_stand_in_chain_on_each_track_on_a_latent_bus();
    }

    fn keep_a_stand_in_chain_on_each_track_on_a_latent_bus(&mut self) {
        let wanted = stand_in_chains_wanted(&self.buses_reached, &self.latent_buses, &self.tracks_with_effects);
        let to_put_on: Vec<u32> = wanted.difference(&self.stand_in_chains).copied().collect();
        let to_take_off: Vec<u32> = self.stand_in_chains.difference(&wanted).copied().collect();
        for track in to_put_on {
            self.wait_and_hand_over(Waiting::TrackChain(EffectChain::new(track, Vec::new(), &[], self.sample_rate)));
        }
        for track in to_take_off {
            self.send(Command::TakeEffectsOff(Strip::Track(track)));
        }
        self.stand_in_chains = wanted;
    }

    fn make_room_to_line_up(&mut self) {
        let frames = usize::try_from(most_latency_reached(&self.latent_buses, &self.bus_sends)).unwrap_or(usize::MAX);
        if frames <= self.room_to_line_up {
            return;
        }
        self.room_to_line_up = frames;
        self.waiting.retain(|waiting| !waiting.is_a_room());
        let chained: Vec<u32> = self.tracks_with_effects.union(&self.stand_in_chains).copied().collect();
        self.waiting.push_front(Waiting::RoomToLineUpTheBuses);
        chained.into_iter().for_each(|track| self.waiting.push_front(Waiting::RoomToLineUp(track)));
        self.hand_over_what_waits();
    }

    fn keep_the_buffers_of(&mut self, sequence: &Sequence) {
        for region in &sequence.regions {
            if !self.buffers_kept.iter().any(|kept| kept.is(&region.buffer)) {
                self.buffers_kept.push(region.buffer.clone());
            }
        }
    }

    pub fn seek(&mut self, frame: u64) {
        self.send(Command::Seek(frame));
    }

    pub fn play_through(&mut self, track: TrackId, instrument: Box<dyn Instrument>) {
        self.tracks_played_through.insert(track.0);
        self.make_room_for_what_the_instruments_owe();
        self.send(Command::PlayThrough(track.0, instrument));
    }

    fn make_room_for_what_the_instruments_owe(&mut self) {
        let Some(runs) = more_room_owed_for(self.tracks_played_through.len(), self.instrument_runs_owed_room) else { return };
        self.send(Command::RoomForTheOwed(room_owed_for(runs)));
        self.instrument_runs_owed_room = runs;
    }

    pub fn put_effects_on(&mut self, track: TrackId, effects: Vec<Box<dyn Effect>>) {
        self.put_switched_effects_on(track, effects, &[]);
    }

    pub fn put_switched_effects_on(&mut self, track: TrackId, effects: Vec<Box<dyn Effect>>, on: &[bool]) {
        let has_effects = !effects.is_empty();
        if has_effects {
            self.tracks_with_effects.insert(track.0);
        } else {
            self.tracks_with_effects.remove(&track.0);
        }
        let wanted = stand_in_chains_wanted(&self.buses_reached, &self.latent_buses, &self.tracks_with_effects);
        if has_effects || wanted.contains(&track.0) {
            self.wait_and_hand_over(Waiting::TrackChain(EffectChain::new(track.0, effects, on, self.sample_rate)));
        } else {
            self.send(Command::TakeEffectsOff(Strip::Track(track.0)));
        }
        self.stand_in_chains = wanted;
    }

    pub fn switch_effect(&mut self, track: TrackId, place: usize, on: bool) {
        self.send(Command::SwitchEffect(Strip::Track(track.0), place, on));
    }

    pub fn put_switched_effects_on_bus(&mut self, bus: BusId, effects: Vec<Box<dyn Effect>>, on: &[bool]) {
        let chain = (!effects.is_empty()).then(|| EffectChain::for_strip(Strip::Bus(bus.0), effects, on, self.sample_rate));
        let latency = chain.as_ref().map_or(0, |chain| chain.latency());
        if latency > 0 {
            self.latent_buses.insert(bus.0, latency);
        } else {
            self.latent_buses.remove(&bus.0);
        }
        self.make_room_to_line_up();
        self.keep_a_stand_in_chain_on_each_track_on_a_latent_bus();
        self.send(chain.map_or(Command::TakeEffectsOff(Strip::Bus(bus.0)), Command::PutEffects));
    }

    pub fn switch_bus_effect(&mut self, bus: BusId, place: usize, on: bool) {
        self.send(Command::SwitchEffect(Strip::Bus(bus.0), place, on));
    }

    pub fn put_switched_effects_on_master(&mut self, effects: Vec<Box<dyn Effect>>, on: &[bool]) {
        let chain = (!effects.is_empty()).then(|| EffectChain::for_strip(Strip::Master, effects, on, self.sample_rate));
        self.send(chain.map_or(Command::TakeEffectsOff(Strip::Master), Command::PutEffects));
    }

    pub fn switch_master_effect(&mut self, place: usize, on: bool) {
        self.send(Command::SwitchEffect(Strip::Master, place, on));
    }

    pub fn play_built_in(&mut self, track: TrackId) {
        self.tracks_played_through.remove(&track.0);
        self.send(Command::PlayBuiltIn(track.0));
    }

    pub fn metronome(&mut self, metronome: Metronome) {
        self.send(Command::Metronome(metronome));
    }

    pub fn sound_the_click(&mut self, sound: ClickSound) {
        self.click_sound = sound;
        self.send(Command::ClickSound(sound));
    }

    pub fn click_sound(&self) -> ClickSound {
        self.click_sound
    }

    pub fn try_the_click(&mut self) {
        self.send(Command::TryTheClick);
    }

    pub fn hear_the_clip(&mut self, buffer: SampleBuffer) {
        self.clips_kept.retain(|kept| !kept.held_only_here());
        self.clips_kept.push(buffer.clone());
        self.send(Command::HearTheClip(buffer));
    }

    pub fn audition(&mut self, pad: Pad, velocity: u8) {
        self.send(Command::Audition(pad, velocity));
    }

    pub fn take_live_keys(&mut self) -> Option<LiveKeys> {
        self.live_keys.take()
    }

    pub fn take_recorded(&mut self) -> Option<RecordedNotes> {
        self.recorded.take()
    }

    pub fn playhead_frame(&self) -> u64 {
        self.published.playhead_frame.load(Ordering::Relaxed)
    }

    pub fn playhead_tick(&self) -> u64 {
        self.published.playhead_tick.load(Ordering::Relaxed)
    }

    pub fn is_playing(&self) -> bool {
        self.published.playing.load(Ordering::Relaxed)
    }

    pub fn is_recording(&self) -> bool {
        self.published.recording.load(Ordering::Relaxed)
    }

    pub fn count_in_beat(&self) -> Option<u32> {
        let beat = self.published.count_in_beat.load(Ordering::Relaxed);
        (beat != NO_COUNT_IN_BEAT).then_some(beat as u32)
    }

    pub fn when_heard(&self) -> Option<WhenHeard> {
        self.published.when_heard.read()
    }

    pub fn take_levels(&self) -> Vec<TrackLevel> {
        self.published.meters.take()
    }

    pub fn take_bus_levels(&self) -> Vec<BusLevel> {
        self.published.bus_meters.take_buses()
    }

    pub fn take_master_level(&self) -> MasterLevel {
        self.published.master_meter.take()
    }

    fn send(&mut self, command: Command) -> Sent {
        self.wait_and_hand_over(Waiting::Command(command));
        let now = Instant::now();
        let heartbeat = self.heartbeat_felt_at(now);
        sent_when(heartbeat.has_stalled(now))
    }

    pub fn sound_stopped_at(&mut self, now: Instant) -> bool {
        self.heartbeat_felt_at(now).has_stalled(now)
    }

    fn heartbeat_felt_at(&mut self, now: Instant) -> Heartbeat {
        self.heartbeat = self.heartbeat.felt(self.published.runs(), now);
        self.heartbeat
    }

    pub fn free_what_the_audio_thread_handed_back(&mut self) {
        self.handed_back.free_all();
    }

    fn wait_and_hand_over(&mut self, waiting: Waiting) {
        self.waiting.push_back(waiting);
        self.hand_over_what_waits();
    }

    pub fn hand_over_what_waits(&mut self) {
        self.free_what_the_audio_thread_handed_back();
        let room = self.commands.slots().min(self.waiting.len());
        for waiting in self.waiting.drain(..room) {
            let _always_fits_in_the_room_counted = self.commands.push(waiting.made_with_room(self.room_to_line_up));
        }
    }

    pub fn has_handed_everything_over(&self) -> bool {
        self.waiting.is_empty()
    }

    #[cfg(test)]
    fn how_many_wait(&self) -> usize {
        self.waiting.len()
    }
}

struct HandedBack {
    sequences: Consumer<Box<Sequence>>,
    instruments: Consumer<Box<dyn Instrument>>,
    chains: Consumer<Box<EffectChain>>,
    rooms: Consumer<KeptRuns>,
    bus_rooms: Consumer<KeptRunsOfEachBus>,
    owed_rooms: Consumer<Vec<Owed>>,
}

impl HandedBack {
    fn free_all(&mut self) {
        while self.sequences.pop().is_ok() {}
        while self.instruments.pop().is_ok() {}
        while self.chains.pop().is_ok() {}
        while self.rooms.pop().is_ok() {}
        while self.bus_rooms.pop().is_ok() {}
        while self.owed_rooms.pop().is_ok() {}
    }
}

fn room_owed_for(instrument_runs: usize) -> Vec<Owed> {
    Vec::with_capacity(MOST_FRAMES_A_RUN * instrument_runs)
}

fn more_room_owed_for(instruments: usize, instrument_runs_with_room: usize) -> Option<usize> {
    let instruments = instruments.min(INSTRUMENTS_AT_ONCE);
    (instruments > instrument_runs_with_room).then_some(instruments.next_power_of_two().min(INSTRUMENTS_AT_ONCE))
}

fn hand_back<T>(queue: &mut Producer<T>, handed: T) {
    if let Err(rtrb::PushError::Full(handed)) = queue.push(handed) {
        std::mem::forget(handed);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct RunFrame {
    mixed: Stereo,
    beside_the_strips: Stereo,
    master_level: f32,
}

impl RunFrame {
    const SILENT: RunFrame =
        RunFrame { mixed: Stereo::SILENCE, beside_the_strips: Stereo::SILENCE, master_level: MasterBus::LEVEL_AS_WRITTEN };
}

impl AudioProcessor {
    pub fn process(&mut self, out: &mut [f32], channels: usize) {
        self.apply_pending_commands();
        self.fill(out, channels);
    }

    pub fn process_heard_at(&mut self, out: &mut [f32], channels: usize, timestamp: OutputTimestamp) {
        self.latency_frames = self.heard_past_the_master(timestamp).latency_frames(self.sample_rate);
        self.apply_pending_commands();
        let heard = self.heard_past_the_master(timestamp);
        self.published.when_heard.write(WhenHeard { at: heard.playback, frame: self.position, sample_rate: self.sample_rate });
        self.fill(out, channels);
    }

    fn fill(&mut self, out: &mut [f32], channels: usize) {
        self.each_frame_of_a_call(out.chunks_mut(channels), |frame, heard| heard.write_to(frame, channels));
        self.publish();
    }

    fn render(&mut self, out: &mut [Stereo]) {
        self.each_frame_of_a_call(out.iter_mut(), |frame, heard| *frame = heard);
    }

    fn each_frame_of_a_call<F>(&mut self, frames: impl ExactSizeIterator<Item = F>, write: impl FnMut(F, Stereo)) {
        callback::during_a_callback(frames.len(), || self.each_run_of_a_call(frames, write));
    }

    fn each_run_of_a_call<F>(&mut self, mut frames: impl ExactSizeIterator<Item = F>, mut write: impl FnMut(F, Stereo)) {
        let mut frames_left = frames.len();
        while frames_left > 0 {
            self.tell_the_chains_where_the_run_begins();
            let run = self.gather_a_run(frames_left.min(MOST_FRAMES_A_RUN), frames_left);
            self.work_the_track_chains_beside_the_instruments(run);
            self.through_the_buses(run);
            for at in 0..run {
                self.met_on_the_master[at] = self.what_meets_the_master(at);
            }
            self.through_the_master_effects(run);
            for (at, frame) in frames.by_ref().take(run).enumerate() {
                write(frame, self.past_the_master_fader(at));
            }
            frames_left -= run;
        }
    }

    fn tell_the_chains_where_the_run_begins(&mut self) {
        let now = self.transport(self.playing);
        for chain in every_chain_at_work(&mut self.chains, &mut self.ringing_out) {
            chain.told(now);
        }
    }

    fn work_the_track_chains_beside_the_instruments(&mut self, run: usize) {
        let waiting = self.chains_owed_by_an_instrument();
        start_side_by_side(&mut self.chains, |place, chain| chain.track().is_some() && !waiting[place], run, &self.sequence.effect_curves);
        self.settle_what_is_owed(None, Some(run));
        start_side_by_side(&mut self.chains, |place, chain| chain.track().is_some() && waiting[place], run, &self.sequence.effect_curves);
        work_the_started_side_by_side(&mut self.chains, |_, chain| chain.track().is_some(), run, &self.sequence.effect_curves);
        for ringing in &mut self.ringing_out {
            ringing.work(run, &self.sequence.effect_curves);
        }
    }

    fn chains_owed_by_an_instrument(&self) -> [bool; CHAINS_HELD] {
        let mut owed = [false; CHAINS_HELD];
        for to in self.owed.iter().map(|owed| owed.to) {
            if let OwedTo::Chain(place) = to {
                owed[place] = true;
            }
        }
        owed
    }

    fn settle_what_is_owed(&mut self, by: Option<usize>, run_ends_at: Option<usize>) {
        let owed_by = |place: usize| by.is_none_or(|by| by == place);
        let mut any_owed = false;
        for place in (0..self.instruments.len()).filter(|place| owed_by(*place)) {
            self.instruments[place].render_the_run_begun();
            any_owed |= std::mem::take(&mut self.owed_by_each[place]) > 0;
        }
        if !any_owed {
            return;
        }
        let mut owed = std::mem::take(&mut self.owed);
        owed.retain(|debt| {
            let settled = owed_by(debt.by);
            if settled {
                self.settle(*debt, run_ends_at);
            }
            !settled
        });
        self.owed = owed;
    }

    fn settle(&mut self, owed: Owed, run_ends_at: Option<usize>) {
        let played = self.instruments[owed.by].rendered(owed.rendered_at);
        match owed.to.settled_by() {
            Settling::Chain(chain) => self.chains[chain].adds(owed.at, played),
            Settling::Strip(on) => self.settle_on_a_strip(owed.at, on, played, run_ends_at),
        }
    }

    fn settle_on_a_strip(&mut self, at: usize, on: OnAStrip, played: Stereo, run_ends_at: Option<usize>) {
        if let Some(ringing) = ringing_out_as(&mut self.ringing_out, on.route) {
            return ringing.adds(at, played);
        }
        let settled = settled_on_a_strip(on, played);
        let frame = &mut self.run[at];
        frame.mixed = settled.headed.into_iter().fold(frame.mixed, |mixed, (to, heard)| headed_to(to, heard, mixed, &mut self.bus_inputs[at]));
        if let Some(sent_as) = self.strips.still_sent(on.route.sent_as()) {
            sent_into(&mut self.bus_inputs[at], on.levels.heard(played), self.sends.sent_as(sent_as, at));
        }
        if let Some((slot, heard)) = settled.metered.filter(|(slot, _)| *slot < self.sequence.tracks.len().min(LEVEL_SLOTS)) {
            self.peaks.reach(slot, heard);
        }
        if run_ends_at == Some(at + 1) {
            self.strips.take(on.route, played);
        }
    }

    fn transport(&self, playing: bool) -> Transport {
        let sequence = &self.sequence;
        Transport { playing, frame: self.position, tempo_bpm: sequence.tempo_bpm, meter: sequence.meter, looped: sequence.cycle.looped() }
    }

    fn take_the_instruments(&mut self, playing: bool, frames_left: usize) {
        let now = self.transport(playing);
        for place in 0..self.instruments.len() {
            if !self.instruments[place].needs_a_run() {
                continue;
            }
            self.settle_what_is_owed(Some(place), None);
            let through = &mut self.instruments[place];
            if playing {
                through.play_a_run_of(&self.sequence.notes, now, self.sequence.cycle, frames_left);
            } else {
                through.begin_a_run(frames_left, now);
            }
        }
        if !self.room_for_a_frame_owed() {
            self.settle_what_is_owed(None, None);
        }
        for place in 0..self.instruments.len() {
            match self.instruments[place].next_sample() {
                (route, Sampled::Heard(sample)) => self.strips.take(route, sample),
                (route, Sampled::Owed(rendered_at)) => self.owed_this_frame.push((place, rendered_at, route)),
            }
        }
    }

    fn place_what_is_owed(&mut self, at: usize) -> SlotSet {
        let mut owed_slots = SlotSet::default();
        for (place, rendered_at, route) in self.owed_this_frame.drain(..) {
            let strips = &self.strips;
            let to = owed_to(route, &self.chain_of_slot, |slot| (strips.levels_of(slot), strips.signal(slot)));
            if let OwedTo::Strip { slot, .. } = to {
                owed_slots.add(slot);
            }
            self.owed.push(Owed { by: place, at, rendered_at, to });
            self.owed_by_each[place] += 1;
        }
        owed_slots
    }

    fn gather_a_run(&mut self, most: usize, frames_left: usize) -> usize {
        self.place_the_sends();
        self.sends.following_their_curves(&self.sequence.sends, self.position);
        let slots = self.place_the_chains_on_their_slots();
        self.run[0] = self.gathered(0, frames_left, &slots);
        let run = frames_of_the_engines_run(most, self.instruments.iter().map(PlayedThrough::frames_left_in_its_run));
        let mut gathered = 1;
        while gathered < run && self.room_for_a_frame_owed() {
            self.run[gathered] = self.gathered(gathered, frames_left - gathered, &slots);
            gathered += 1;
        }
        gathered
    }

    fn room_for_a_frame_owed(&self) -> bool {
        self.owed.len() + self.instruments.len() <= self.owed.capacity()
    }

    fn place_the_chains_on_their_slots(&mut self) -> [Option<usize>; CHAINS_HELD] {
        let (tracks, was) = (&self.sequence.tracks, &self.chain_slots);
        let slots: [Option<usize>; CHAINS_HELD] = std::array::from_fn(|place| self.chains.get(place).and_then(|chain| chain.track()).and_then(|track| slot_among_near(tracks, track, was[place])));
        self.chain_slots = slots;
        self.chain_of_slot = [None; LEVEL_SLOTS];
        for (place, slot) in slots.iter().enumerate() {
            if let Some(slot) = slot.filter(|slot| *slot < LEVEL_SLOTS) {
                self.chain_of_slot[slot] = Some(place);
            }
        }
        self.chain_bus_slots = std::array::from_fn(|place| self.chains.get(place).and_then(|chain| chain.bus()).and_then(|bus| self.bus_slots.slot_of(bus)));
        self.chain_of_bus_slot = [None; BUS_SLOTS];
        for (place, slot) in self.chain_bus_slots.iter().enumerate().take(self.chains.len()) {
            if let Some(slot) = *slot {
                self.chain_of_bus_slot[slot].get_or_insert(place);
            }
        }
        slots
    }

    fn what_meets_the_master(&mut self, at: usize) -> Stereo {
        let frame = self.run[at];
        self.measure_the_chains(at);
        let held_back = |place: usize| self.chain_bus_slots[place].is_some_and(|slot| self.ahead_of_each_bus[slot] > 0);
        let bus_chains = self.chains.iter().enumerate().filter(|(place, chain)| chain.bus().is_some() && !held_back(*place));
        let mixed = bus_chains.fold(frame.mixed, |mixed, (_, chain)| mixed + chain.heard(at));
        mixed + frame.beside_the_strips
    }

    fn through_the_master_effects(&mut self, run: usize) {
        let Some(chain) = self.chains.iter_mut().find(|chain| chain.strip() == Strip::Master) else { return };
        for (at, met) in self.met_on_the_master[..run].iter().enumerate() {
            chain.take(at, *met, StripLevels::UNITY);
        }
        chain.work(run, &self.sequence.effect_curves);
        for (at, met) in self.met_on_the_master[..run].iter_mut().enumerate() {
            *met = chain.heard(at);
        }
    }

    fn past_the_master_fader(&mut self, at: usize) -> Stereo {
        let (master, carried) = self.master.carrying(self.met_on_the_master[at], self.run[at].master_level);
        self.master = master;
        self.master_peak = self.master_peak.reaching(carried.into_the_limiter);
        carried.heard
    }

    fn play_at_full_level(&mut self, sequence: Sequence) {
        self.load(Box::new(sequence));
        self.play();
        self.fade = self.fade.at_full_level();
    }

    fn open_the_master(&mut self) {
        self.master = self.master.opened();
    }

    #[cfg(test)]
    fn next_frame(&mut self) -> Stereo {
        let mut one = [Stereo::SILENCE];
        self.render(&mut one);
        one[0]
    }

    fn gathered(&mut self, at: usize, frames_left: usize, slots: &[Option<usize>; CHAINS_HELD]) -> RunFrame {
        self.positions_rendered.rendered(self.frames_rendered, self.position);
        let master_level = self.master_level_heard_past_the_master();
        self.frames_rendered += 1;
        self.strips.clear();
        let was_silent = self.music_is_silent();
        self.advance_fade();
        let click = self.next_click();
        self.strips.take_all(self.ringing_past_the_end.next_samples());
        if self.music_is_silent() {
            self.take_the_instruments(false, frames_left);
            self.rewind_when_silent(!was_silent);
            self.glide_the_mix();
        } else if self.held_at_the_end {
            self.ring_on_held_at_the_end(frames_left);
        } else {
            self.fill_the_strips_from_the_sequence(frames_left);
        }
        self.strips.take_all(self.live.next_samples());
        let beside_the_strips = self.next_beside_the_strips(click);
        self.hand_the_chains_their_strips(at, slots);
        let owed_slots = self.place_what_is_owed(at);
        self.measure_the_strips(owed_slots);
        self.record_once_counted_in();
        self.bus_inputs[at] = [Stereo::SILENCE; BUS_SLOTS];
        let mixed = self.strips.each_headed().fold(Stereo::SILENCE, |mixed, (to, heard)| headed_to(to, heard, mixed, &mut self.bus_inputs[at]));
        self.send_what_each_track_heard(at);
        RunFrame { mixed, beside_the_strips, master_level }
    }

    fn send_what_each_track_heard(&mut self, at: usize) {
        for (slot, to, amount) in self.sends.sent_by_each_track(at) {
            sent_into(&mut self.bus_inputs[at], self.strips.heard(slot), std::iter::once((to, amount)));
        }
        for &(sent_as, heard) in self.strips.left_to_send() {
            sent_into(&mut self.bus_inputs[at], heard, self.sends.sent_as(sent_as, at));
        }
    }

    fn through_the_buses(&mut self, run: usize) {
        let latencies = self.latency_at_each_bus_slot();
        let reached = self.latency_reached_from_each_bus_slot();
        self.reached_from_each_bus = reached;
        self.ahead_of_each_bus = std::array::from_fn(|slot| reached[slot].saturating_sub(latencies[slot]));
        for at in 0..run {
            let frame = self.run[at];
            let mixed = self.through_the_track_chains(at, frame.mixed, &reached);
            self.run[at] = RunFrame { mixed, ..frame };
        }
        self.chains.iter_mut().filter(|chain| chain.track().is_some()).for_each(|chain| chain.keeps_the_run(run));
        self.let_go_of_the_chains_rung_out(run);
        if self.bus_slots.in_use() > 0 {
            self.each_bus_over_the_run(run);
        } else {
            work_side_by_side(&mut self.chains, |chain| chain.bus().is_some(), run, &self.sequence.effect_curves);
        }
        self.free_the_buses_gone_quiet();
        if self.sends.ran(run) == LetGo::AtLeastOne {
            self.lead_each_track_through_its_bus();
        }
    }

    fn each_bus_over_the_run(&mut self, run: usize) {
        let targets = self.bus_targets();
        let order = self.bus_slots.in_the_order(self.sequence.buses.iter().map(|mix| mix.bus), self.sends.between_buses());
        self.the_bus_chains_without_a_slot_take_silence(run);
        for (wave, slots) in order.in_waves().enumerate() {
            for &slot in slots {
                self.a_bus_over_the_run(slot, targets[slot], run);
            }
            let chain_bus_slots = &self.chain_bus_slots;
            let in_this_wave = |place: usize, chain: &EffectChain| chain.bus().is_some() && chain_bus_slots[place].map_or(wave == 0, |slot| slots.contains(&slot));
            start_side_by_side(&mut self.chains, in_this_wave, run, &self.sequence.effect_curves);
            work_the_started_side_by_side(&mut self.chains, in_this_wave, run, &self.sequence.effect_curves);
            for &slot in slots {
                self.send_from_the_bus(slot, run);
            }
        }
        let in_use = self.bus_slots.in_use();
        let held = |slot: &usize| self.bus_slots.held_in(*slot).is_some();
        for (frame, from_each_bus) in self.run[..run].iter_mut().zip(self.from_each_bus.iter()) {
            let from_the_buses = (0..in_use).filter(held).fold(Stereo::SILENCE, |all, slot| all + from_each_bus[slot]);
            frame.mixed = frame.mixed + from_the_buses;
        }
    }

    fn a_bus_over_the_run(&mut self, slot: usize, target: StripLevels, run: usize) {
        let its_chain = self.chain_of_the_bus_slot(slot);
        for at in 0..run {
            let levels = self.bus_strips.glide_one_to(slot, target.gains);
            let mut signal = self.bus_inputs[at][slot];
            if let Some(place) = its_chain {
                self.chains[place].take(at, std::mem::replace(&mut signal, Stereo::SILENCE), levels);
            }
            let heard = levels.heard(signal);
            self.bus_peaks.reach(slot, heard);
            self.from_each_bus[at][slot] = heard;
        }
    }

    fn send_from_the_bus(&mut self, slot: usize, run: usize) {
        if self.kept_out_of_each_bus[slot].room() > 0 {
            return self.send_from_the_bus_held_back(slot, run);
        }
        if self.sends.sent_by(FromSlot::Bus(slot), 0).next().is_none() {
            return;
        }
        let its_chain = self.chain_of_the_bus_slot(slot);
        for at in 0..run {
            let heard = self.heard_out_of_the_bus(slot, its_chain, at);
            sent_into(&mut self.bus_inputs[at], heard, self.sends.sent_by(FromSlot::Bus(slot), at));
        }
    }

    fn send_from_the_bus_held_back(&mut self, slot: usize, run: usize) {
        let its_chain = self.chain_of_the_bus_slot(slot);
        for at in 0..run {
            self.out_of_each_bus[slot][at] = self.heard_out_of_the_bus(slot, its_chain, at);
        }
        let (out, kept, ahead) = (&self.out_of_each_bus[slot][..run], &self.kept_out_of_each_bus[slot], self.ahead_of_each_bus[slot]);
        for at in 0..run {
            for (to, amount) in self.sends.sent_by(FromSlot::Bus(slot), at) {
                let held_back = kept.later(out, at, held_back_by(ahead, self.reached_from_each_bus[to]));
                sent_into(&mut self.bus_inputs[at], held_back, std::iter::once((to, amount)));
            }
            if ahead > 0 {
                self.from_each_bus[at][slot] = kept.later(out, at, ahead);
            }
        }
        self.kept_out_of_each_bus[slot].keep(&self.out_of_each_bus[slot][..run]);
    }

    fn heard_out_of_the_bus(&self, slot: usize, its_chain: Option<usize>, at: usize) -> Stereo {
        its_chain.map_or(self.from_each_bus[at][slot], |place| self.from_each_bus[at][slot] + self.chains[place].heard(at))
    }

    fn chain_of_the_bus_slot(&self, slot: usize) -> Option<usize> {
        self.chain_of_bus_slot[slot].filter(|place| *place < self.chains.len())
    }

    fn the_bus_chains_without_a_slot_take_silence(&mut self, run: usize) {
        for (chain, _) in self.chains.iter_mut().zip(&self.chain_bus_slots).filter(|(chain, slot)| chain.bus().is_some() && slot.is_none()) {
            (0..run).for_each(|at| chain.take(at, Stereo::SILENCE, StripLevels::SILENT));
        }
    }

    fn through_the_track_chains(&mut self, at: usize, mut mixed: Stereo, reached: &[u64; BUS_SLOTS]) -> Stereo {
        for place in 0..self.chains.len() {
            let chain = &self.chains[place];
            if chain.track().is_none() {
                continue;
            }
            let sent = self.chain_slots[place].into_iter().flat_map(|slot| self.sends.sent_by(FromSlot::Track(slot), at));
            mixed = mixed_and_sent_out_of_a_track_chain(chain, at, reached, sent, mixed, &mut self.bus_inputs[at]);
        }
        for ringing in &self.ringing_out {
            let sent = self.sends.sent_as(ringing.sent_as(), at);
            mixed = mixed_and_sent_out_of_a_track_chain(ringing.chain(), at, reached, sent, mixed, &mut self.bus_inputs[at]);
        }
        mixed
    }

    fn latency_at_each_bus_slot(&self) -> [u64; BUS_SLOTS] {
        std::array::from_fn(|slot| self.bus_slots.held_in(slot).map_or(0, |bus| self.latency_of_the_bus(bus)))
    }

    fn settle_the_buses(&mut self) {
        let targets = self.bus_targets();
        self.bus_strips.settle_at(|slot| targets[slot].gains);
    }

    fn bus_targets(&self) -> [StripLevels; BUS_SLOTS] {
        let (seq, position, strips) = (&self.sequence, self.position, &self.bus_strips);
        std::array::from_fn(|slot| {
            let held_open = StripLevels { gains: strips.gains()[slot], heading: Heading::TO_THE_MASTER };
            match self.bus_slots.held_in(slot).map(|bus| seq.bus_mix(bus)) {
                Some(Some(mix)) => StripLevels { gains: mix.strip.gains_at(position), heading: Heading::TO_THE_MASTER },
                Some(None) if self.a_track_goes_through(slot) => held_open,
                Some(None) | None => StripLevels::SILENT,
            }
        })
    }

    fn a_track_goes_through(&self, bus_slot: usize) -> bool {
        self.strips.headings().iter().take(self.sequence.tracks.len().min(LEVEL_SLOTS)).any(|heading| heading.goes_through(bus_slot))
    }

    fn free_the_buses_gone_quiet(&mut self) {
        let gone_quiet = |slot: usize, bus: u32| {
            self.sequence.bus_mix(bus).is_none()
                && self.bus_strips.gains()[slot] == Gains::SILENT
                && !self.a_track_goes_through(slot)
                && !self.sends.reach_or_leave(slot)
        };
        let freed = self.bus_slots.freeing(gone_quiet);
        for slot in (0..BUS_SLOTS).filter(|slot| self.bus_slots.held_in(*slot).is_some() && freed.held_in(*slot).is_none()) {
            self.kept_out_of_each_bus[slot].forget();
        }
        self.bus_slots = freed;
    }

    fn destination_of(&self, slot: usize) -> Destination {
        self.sequence.bus_of(slot).and_then(|bus| self.bus_slots.slot_of(bus)).map_or(Destination::Master, Destination::Bus)
    }

    fn hand_the_chains_their_strips(&mut self, at: usize, slots: &[Option<usize>; CHAINS_HELD]) {
        for (chain, slot) in self.chains.iter_mut().zip(slots).filter(|(chain, _)| chain.track().is_some()) {
            let (dry, levels) = slot.map_or((Stereo::SILENCE, StripLevels::SILENT), |slot| self.strips.taken_out(slot));
            chain.take(at, dry, levels);
        }
        for ringing in &mut self.ringing_out {
            let dry = self.strips.rung_out_as(ringing.sent_as()).unwrap_or(Stereo::SILENCE);
            ringing.take(at, dry);
        }
    }

    fn measure_the_strips(&mut self, owed_slots: SlotSet) {
        let tracks = self.sequence.tracks.len();
        for slot in self.strips.sounding().filter(|slot| *slot < tracks && !owed_slots.holds(*slot)) {
            self.peaks.reach(slot, self.strips.heard(slot));
        }
    }

    fn measure_the_chains(&mut self, at: usize) {
        for ((chain, slot), bus_slot) in self.chains.iter().zip(&self.chain_slots).zip(&self.chain_bus_slots) {
            if let Some(slot) = *slot {
                self.peaks.reach(slot, chain.heard(at));
            }
            if let Some(slot) = *bus_slot {
                self.bus_peaks.reach(slot, chain.heard(at));
            }
        }
    }


    fn next_beside_the_strips(&mut self, click: f32) -> Stereo {
        self.next_auditioned_sample() + self.next_clip_sample() + Stereo::centred(click)
    }

    fn next_clip_sample(&mut self) -> Stereo {
        let Some(clip) = self.clip_heard.as_mut() else { return Stereo::SILENCE };
        clip.next().unwrap_or_else(|| {
            self.clip_heard = None;
            Stereo::SILENCE
        })
    }

    fn next_click(&mut self) -> f32 {
        let count = self.next_count();
        let (click, sample) = self.click.struck_on(count, self.click_sound, self.sample_rate).next();
        self.click = click;
        sample
    }

    fn next_count(&mut self) -> Option<Count> {
        if let Some(count_in) = self.counting_in {
            let (counted_on, count) = count_in.step();
            self.counting_in = Some(counted_on);
            return count;
        }
        if let Some(tried) = self.trying {
            let (counted_on, count) = tried.step();
            self.trying = (!counted_on.is_over()).then_some(counted_on);
            return count;
        }
        let counted = self.playing && self.metronome == Metronome::On;
        if counted { self.sequence.count_at(self.position) } else { None }
    }

    fn next_auditioned_sample(&mut self) -> Stereo {
        self.auditioned_strips.clear();
        self.auditioned_strips.take_all(self.auditioned.next_samples());
        self.auditioned_strips.mixed()
    }

    fn publish(&mut self) {
        self.peaks.handed_to(&self.published.meters, self.sequence.tracks.iter().map(|mix| mix.track));
        self.bus_peaks.handed_to(&self.published.bus_meters, self.bus_slots.each_held().map(|held| held.unwrap_or(NO_TRACK)));
        self.master_peak.handed_to(&self.published.master_meter);
        self.publish_the_transport();
        self.published.runs.fetch_add(1, Ordering::Relaxed);
    }

    fn note_the_position_and_forget_what_is_heard(&mut self) {
        self.positions_rendered.rendered(self.frames_rendered, self.position);
        self.positions_rendered.forget_before(self.earliest_rendered_frame_still_heard());
    }

    fn publish_the_transport(&mut self) {
        self.note_the_position_and_forget_what_is_heard();
        let tick_heard = self.sequence.tick_at(self.positions_rendered.heard_at(self.rendered_frame_heard_now()));
        let published = &self.published;
        published.playhead_frame.store(self.position, Ordering::Relaxed);
        published.playhead_tick.store(tick_heard, Ordering::Relaxed);
        published.playing.store(self.playing, Ordering::Relaxed);
        published.recording.store(self.recording.is_some(), Ordering::Relaxed);
        let beat = self.counting_in.map_or(NO_COUNT_IN_BEAT, |count_in| u64::from(count_in.beat()));
        published.count_in_beat.store(beat, Ordering::Relaxed);
        published.publish_ran_to_the_end(self.ran_to_the_end);
    }

    fn apply_pending_commands(&mut self) {
        self.end_the_passes_heard();
        while let Ok(command) = self.commands.pop() {
            self.apply(command);
        }
        while let Ok(key) = self.live_keys.pop() {
            self.play_live(key);
        }
    }

    fn play_live(&mut self, key: LiveKey) {
        match key {
            LiveKey::Key { track, event: KeyEvent::Down { pitch, velocity } } => self.live_key_down(track, pitch, velocity),
            LiveKey::Key { track, event: KeyEvent::Up { pitch } } => self.live_key_up(track, pitch),
            LiveKey::Control { track, control } => {
                if let Some(through) = self.played_through(track) {
                    through.live_control(control);
                }
            }
            LiveKey::AllUp => {
                self.live.all_up();
                self.instruments.iter_mut().for_each(PlayedThrough::let_go_of_every_live_note);
                if let Some(tick) = self.tick_heard_while_recording() {
                    self.end_every_held_note_at(tick);
                }
            }
        }
    }

    fn live_key_down(&mut self, track: u32, pitch: u8, velocity: u8) {
        let Some(press) = self.sequence.press(track, pitch, velocity) else { return };
        match self.played_through(track) {
            Some(through) => through.live_on(pitch, velocity, Route::Track(press.level_slot)),
            None => self.live.down(press),
        }
        if self.recording_stamps_a_key_now() {
            self.stamp(TrackId(track), |held, tick| held.down(pitch, velocity, tick).into_iter().flat_map(KeyDown::recorded));
        }
    }

    fn live_key_up(&mut self, track: u32, pitch: u8) {
        match self.played_through(track) {
            Some(through) => through.live_off(pitch),
            None => self.live.up(track, pitch),
        }
        self.stamp(TrackId(track), |held, tick| held.up(pitch, tick).map(Recorded::Note));
    }

    fn rendered_frame_heard_now(&self) -> u64 {
        self.frames_rendered.saturating_sub(self.latency_frames)
    }

    fn recording_stamps_a_key_now(&self) -> bool {
        let heard_now = self.rendered_frame_heard_now();
        self.recording.as_ref().is_some_and(|recording| recording.stamps_a_key_heard_at(heard_now))
    }

    fn tick_heard_while_recording(&self) -> Option<u64> {
        let recording = self.recording.as_ref()?;
        Some(self.sequence.tick_at(recording.heard.frame_heard_at(self.rendered_frame_heard_now())))
    }

    fn stamp<Sent: IntoIterator<Item = Recorded>>(&mut self, track: TrackId, stamped: impl FnOnce(&mut HeldStarts, u64) -> Sent) {
        let Some(tick) = self.tick_heard_while_recording() else { return };
        let Some(recording) = self.recording.as_mut().filter(|recording| recording.is_of(track)) else { return };
        for recorded in stamped(&mut recording.held, tick) {
            self.recorder.send(recorded);
        }
    }

    fn end_every_held_note_at(&mut self, tick: u64) {
        let Some(recording) = self.recording.as_mut() else { return };
        self.recorder.send_notes(recording.held.all_ended_at(tick));
    }

    fn heard_playhead(&mut self) -> Option<&mut HeardPlayhead> {
        self.recording.as_mut().map(|recording| &mut recording.heard)
    }

    fn end_the_pass_at(&mut self, tick: u64) {
        self.end_with(tick, Recorded::EndOfPass(self.taking));
    }

    fn end_the_take_at(&mut self, tick: u64) {
        self.end_with(tick, Recorded::EndOfTake(self.taking));
    }

    fn end_with(&mut self, tick: u64, marker: Recorded) {
        self.end_every_held_note_at(tick);
        self.recorder.send(marker);
    }

    fn end_the_passes_heard(&mut self) {
        let heard_now = self.rendered_frame_heard_now();
        while let Some(tick) = self.heard_playhead().and_then(|heard| heard.next_pass_ended_by(heard_now)) {
            self.end_the_pass_at(tick);
        }
    }

    fn record(&mut self, track: TrackId) {
        if self.recording.is_some() {
            return;
        }
        self.taking = self.play_in_progress;
        self.move_to_where_play_starts();
        self.begin(Recording::of(track, self.frames_rendered, self.position));
    }

    fn begin(&mut self, recording: Recording) {
        self.play();
        self.recording = Some(recording);
    }

    fn record_counting_in(&mut self, track: TrackId) {
        if self.counting_in.is_some() || self.recording.is_some() {
            return;
        }
        match self.sequence.clock {
            Some(clock) if !self.playing => {
                self.taking = self.play_in_progress;
                self.move_to_where_play_starts();
                self.counting_in = Some(CountIn::a_bar(track, clock, self.sequence.meter));
            }
            _ => self.record(track),
        }
    }

    fn record_once_counted_in(&mut self) {
        let Some(count_in) = self.counting_in.filter(|count_in| count_in.is_over()) else { return };
        self.counting_in = None;
        self.begin(Recording::after_a_count_in(count_in.track(), self.frames_rendered, self.position));
    }

    fn stop(&mut self) {
        self.stop_ending_any_take_at(self.tick_heard_while_recording());
        self.held_at_the_end = false;
        self.fade = self.fade.heading_for(SILENT, self.furthest_lead());
    }

    fn stop_ending_any_take_at(&mut self, take_ends_at: Option<u64>) {
        if let Some(tick) = take_ends_at {
            self.end_the_take_at(tick);
        }
        self.recording = None;
        self.playing = false;
        self.instruments.iter_mut().for_each(PlayedThrough::let_go_of_every_note);
    }

    fn apply(&mut self, command: Command) {
        match command {
            Command::Play(play) => self.numbered(play).ending_any_try().ending_any_count_in().play(),
            Command::Stop => self.ending_any_try().ending_any_count_in().stop(),
            Command::Record(track, play) => self.numbered(play).ending_any_try().without_a_count_in().record(track),
            Command::RecordCountingIn(track, play) => self.numbered(play).ending_any_try().record_counting_in(track),
            Command::Load(sequence) => self.load(sequence),
            Command::Audition(pad, velocity) => {
                self.auditioned.strike(pad, AUDITION, AUDITION_SLOT, velocity)
            }
            Command::Seek(frame) => self.seek(frame),
            Command::Metronome(metronome) => self.metronome = metronome,
            Command::ClickSound(sound) => self.click_sound = sound,
            Command::TryTheClick => self.try_the_click(),
            Command::HearTheClip(buffer) => self.clip_heard = Some(ClipPlaying::from_the_start(buffer)),
            Command::PlayThrough(track, instrument) => self.play_through(track, instrument),
            Command::PlayBuiltIn(track) => self.play_built_in(track),
            Command::PutEffects(chain) => self.put_effects(chain),
            Command::RoomToLineUp(track, room) => self.give_room_to_line_up(track, room),
            Command::RoomToLineUpTheBuses(rooms) => self.give_the_buses_room_to_line_up(rooms),
            Command::RoomForTheOwed(room) => self.make_room_for_the_owed(room),
            Command::TakeEffectsOff(strip) => self.take_effects_off_as_asked(strip),
            Command::SwitchEffect(strip, place, on) => self.switch_effect(strip, place, on),
        }
    }

    fn play(&mut self) {
        if self.playing {
            return;
        }
        self.playing = true;
        self.held_at_the_end = false;
        let turns_after = if self.music_is_silent() { 0 } else { self.furthest_lead() };
        self.fade = self.fade.heading_for(FULL_LEVEL, turns_after);
        self.ringing_past_the_end.release_all();
        self.move_to_where_play_starts();
        if self.nothing_is_sounding() {
            self.settle_the_mix();
        }
        self.sound_what_is_under_the_playhead();
    }

    fn move_to_where_play_starts(&mut self) {
        let from = self.sequence.cycle.play_from(self.position, self.cue);
        if from != self.position {
            self.move_to(from);
        }
    }

    fn load(&mut self, sequence: Box<Sequence>) {
        let old = std::mem::replace(&mut self.sequence, sequence);
        self.position = self.sequence.carried_from(&old, self.position);
        self.cue = self.cue.map(|cue| self.sequence.carried_from(&old, cue));
        self.carry_the_mix_over_from(&old);
        self.ring_out_the_chains_of_the_tracks_gone(&old);
        if self.nothing_is_sounding() && self.ringing_out.is_empty() {
            self.sends.forget_what_deleted_tracks_sent();
        }
        self.live.reroute(rerouted_after_a_load(&self.sequence, &self.strips));
        self.ringing_past_the_end.reroute(rerouted_after_a_load(&self.sequence, &self.strips));
        self.carry_the_recording_over_from(&old);
        self.carry_the_positions_rendered_over_from(&old);
        self.hand_back_to_be_freed(old);
        self.place_at(self.position);
        self.lead_each_track_through_its_bus();
        if !self.music_is_silent() {
            self.keep_the_worked_ahead_where_they_reached();
        }
        if self.held_at_the_end {
            self.keep_what_is_still_there();
        } else {
            self.sound_what_is_under_the_playhead();
        }
    }

    fn keep_the_worked_ahead_where_they_reached(&mut self) {
        for ahead in worked_ahead_at(&mut self.chains, self.position, self.sequence.cycle) {
            ahead.sources.placed_at(&self.sequence, ahead.at);
        }
    }

    fn carry_the_recording_over_from(&mut self, old: &Sequence) {
        let (heard_now, rendered, position) = (self.rendered_frame_heard_now(), self.frames_rendered, self.position);
        let Some(recording) = self.recording.as_mut() else { return };
        recording.heard.carried(heard_now, |frame| self.sequence.carried_from(old, frame));
        recording.heard.jumped(rendered, position);
    }

    fn carry_the_positions_rendered_over_from(&mut self, old: &Sequence) {
        let still_heard = self.earliest_rendered_frame_still_heard();
        let sequence = &self.sequence;
        self.positions_rendered.carried(still_heard, |frame| sequence.carried_from(old, frame));
    }

    fn play_through(&mut self, track: u32, instrument: Box<dyn Instrument>) {
        match self.instruments.iter().position(|through| through.plays(track)) {
            Some(place) => {
                let old = self.instruments[place].swapped_for(instrument);
                self.hand_back_the_instrument(old);
            }
            None if self.instruments.len() < INSTRUMENTS_AT_ONCE => {
                let mut through = PlayedThrough::new(track, Route::AS_HEARD, instrument);
                through.placed_at(self.sources.next_note);
                self.instruments.push(through);
            }
            None => return self.hand_back_the_instrument(instrument),
        }
        self.work_the_instrument_ahead_for_its_effects(track);
        if self.playing {
            self.hold_the_notes_running_at(self.position);
        }
    }

    fn play_built_in(&mut self, track: u32) {
        let Some(place) = self.instruments.iter().position(|through| through.plays(track)) else { return };
        let instrument = self.instruments.swap_remove(place).handed_back();
        self.hand_back_the_instrument(instrument);
        if self.playing {
            self.hold_the_notes_running_at(self.position);
        }
    }

    fn put_effects(&mut self, chain: Box<EffectChain>) {
        let strip = chain.strip();
        match self.chains.iter().position(|held| held.strip() == strip) {
            Some(place) if rings_out_at_the_next_load(&mut self.commands, &self.chains[place], &self.sequence.tracks) => return self.hand_back_the_chain(chain),
            Some(place) => {
                let mut chain = chain;
                chain.carries_on_from(&mut self.chains[place]);
                let old = std::mem::replace(&mut self.chains[place], chain);
                self.hand_back_the_chain(old);
            }
            None if self.room_for(strip) => self.chains.push(chain),
            None => return self.hand_back_the_chain(chain),
        }
        self.after_the_effects_change_on(strip);
    }

    fn room_for(&self, strip: Strip) -> bool {
        room_for_a_chain_on(strip, self.chains.iter().map(|held| held.strip()))
    }

    fn switch_effect(&mut self, strip: Strip, place: usize, on: bool) {
        if let Some(chain) = self.chains.iter_mut().find(|chain| chain.strip() == strip) {
            chain.switch(place, on);
        }
    }

    fn take_effects_off(&mut self, strip: Strip) {
        let Some(place) = self.chains.iter().position(|held| held.strip() == strip) else { return };
        if matches!(strip, Strip::Track(_)) && self.chains[place].stands_in_while_it_leads() {
            return self.chains[place].waits_to_leave_until_it_leads_by_nothing();
        }
        let mut old = self.chains.remove(place);
        let led = old.leads();
        old.lets_go();
        self.let_it_leave(old);
        match strip {
            Strip::Track(track) if led => self.after_the_lead_changes_on(track),
            Strip::Track(_) | Strip::Master => {}
            Strip::Bus(_) => self.lead_each_track_through_its_bus(),
        }
    }

    fn take_effects_off_as_asked(&mut self, strip: Strip) {
        let (commands, tracks) = (&mut self.commands, &self.sequence.tracks);
        let chain = self.chains.iter().find(|held| held.strip() == strip);
        if !chain.is_some_and(|chain| rings_out_at_the_next_load(commands, chain, tracks)) {
            self.take_effects_off(strip);
        }
    }

    fn ring_out_the_chains_of_the_tracks_gone(&mut self, old: &Sequence) {
        let mut place = 0;
        while place < self.chains.len() {
            let gone = rings_out_from(&self.chains[place], |track| slot_among(&self.sequence.tracks, track), |track| slot_among(&old.tracks, track));
            match gone {
                Some(slot) => {
                    let chain = self.chains.remove(place);
                    self.ring_out(chain, slot);
                }
                None => place += 1,
            }
        }
    }

    fn ring_out(&mut self, chain: Box<EffectChain>, slot: usize) {
        let Route::Leftover(levels, sent_as) = self.strips.after_a_load(Route::Track(slot), None) else { return self.hand_back_the_chain(chain) };
        if self.ringing_out.len() == RINGING_OUT_AT_ONCE {
            return self.hand_back_the_chain(chain);
        }
        self.ringing_out.push(RingingOut::new(chain, levels, sent_as, self.sample_rate));
        self.strips.ring_out_as(self.ringing_out.iter().map(RingingOut::sent_as));
    }

    fn let_go_of_the_chains_rung_out(&mut self, run: usize) {
        self.ringing_out.iter_mut().for_each(|ringing| ringing.after_a_run(run));
        if !self.ringing_out.iter().any(RingingOut::is_over) {
            return;
        }
        let mut place = 0;
        while place < self.ringing_out.len() {
            if self.ringing_out[place].is_over() {
                let rung_out = self.ringing_out.swap_remove(place);
                self.hand_back_the_chain(rung_out.into_chain());
            } else {
                place += 1;
            }
        }
        self.strips.ring_out_as(self.ringing_out.iter().map(RingingOut::sent_as));
    }

    fn let_it_leave(&mut self, chain: Box<EffectChain>) {
        if chain.is_letting_go() && self.leaving.len() < CHAINS_LEAVING_AT_ONCE {
            self.leaving.push(chain);
        } else {
            self.hand_back_the_chain(chain);
        }
    }

    fn after_the_effects_change_on(&mut self, strip: Strip) {
        match strip {
            Strip::Track(track) => {
                let place = self.chains.iter().position(|chain| chain.strip() == strip);
                if place.is_some_and(|place| self.lead_the_chain_at(place)) {
                    self.after_the_lead_changes_on(track);
                }
            }
            Strip::Bus(_) => self.lead_each_track_through_its_bus(),
            Strip::Master => {}
        }
    }

    fn lead_each_track_through_its_bus(&mut self) {
        for place in 0..self.chains.len() {
            let Some(track) = self.chains[place].track() else { continue };
            if self.lead_the_chain_at(place) {
                self.after_the_lead_changes_on(track);
            }
        }
        self.let_the_stand_ins_no_longer_leading_leave();
    }

    fn let_the_stand_ins_no_longer_leading_leave(&mut self) {
        while let Some(place) = self.chains.iter().position(|chain| chain.has_waited_long_enough()) {
            let strip = self.chains[place].strip();
            self.take_effects_off(strip);
        }
    }

    fn lead_the_chain_at(&mut self, place: usize) -> bool {
        let Some(track) = self.chains[place].track() else { return false };
        let after_it = self.latency_after(track, &self.latency_reached_from_each_bus_slot());
        self.chains[place].leads_also_by(after_it)
    }

    fn latency_after(&self, track: u32, reached: &[u64; BUS_SLOTS]) -> u64 {
        let routed = slot_among(&self.sequence.tracks, track).and_then(|slot| self.sequence.bus_of(slot));
        routed.into_iter().chain(self.buses_sent_to_by(Sender::Track(track))).filter_map(|bus| self.bus_slots.slot_of(bus)).map(|slot| reached[slot]).max().unwrap_or(0)
    }

    fn sends_made_or_still_held(&self) -> impl Iterator<Item = (Sender, u32)> + Clone + '_ {
        self.sequence.sends.iter().map(|send| (send.from, send.to)).chain(self.sends.each_send())
    }

    fn buses_sent_to_by(&self, sender: Sender) -> impl Iterator<Item = u32> + Clone + '_ {
        self.sends_made_or_still_held().filter(move |(from, _)| *from == sender).map(|(_, to)| to)
    }

    fn bus_slots_fed(&self) -> impl Iterator<Item = (usize, usize)> + Clone + '_ {
        let bus_slots = &self.bus_slots;
        self.sends_made_or_still_held().filter_map(move |(from, to)| match from {
            Sender::Bus(from) => bus_slots.slot_of(from).zip(bus_slots.slot_of(to)),
            Sender::Track(_) => None,
        })
    }

    fn latency_reached_from_each_bus_slot(&self) -> [u64; BUS_SLOTS] {
        latency_reached_from_each(&self.latency_at_each_bus_slot(), Feeding::of(self.bus_slots_fed()).each())
    }

    fn latency_of_the_bus(&self, bus: u32) -> u64 {
        self.chain_on(Strip::Bus(bus)).map_or(0, |chain| chain.latency())
    }

    fn master_level_heard_past_the_master(&self) -> f32 {
        self.sequence.master_level_at(self.position_heard_past_the_master())
    }

    fn position_heard_past_the_master(&self) -> u64 {
        self.positions_rendered.heard_at(self.rendered_frame_past_the_master())
    }

    fn earliest_rendered_frame_still_heard(&self) -> u64 {
        self.rendered_frame_heard_now().min(self.rendered_frame_past_the_master())
    }

    fn rendered_frame_past_the_master(&self) -> u64 {
        self.frames_rendered.saturating_sub(self.master_latency())
    }

    fn heard_past_the_master(&self, timestamp: OutputTimestamp) -> OutputTimestamp {
        timestamp.heard_later_by(self.master_latency(), self.sample_rate)
    }

    pub(crate) fn master_latency(&self) -> u64 {
        self.chain_on(Strip::Master).map_or(0, |chain| chain.latency())
    }

    fn chain_on(&self, strip: Strip) -> Option<&EffectChain> {
        self.chains.iter().find(|chain| chain.strip() == strip).map(|chain| &**chain)
    }

    fn after_the_lead_changes_on(&mut self, track: u32) {
        self.work_the_instrument_ahead_for_its_effects(track);
        if worked_ahead(&self.chains, track) {
            self.sources.release_the_voices_of(track);
        }
        let (sequence, position) = (&self.sequence, self.position);
        for ahead in worked_ahead_at(&mut self.chains, position, sequence.cycle).filter(|ahead| ahead.track == track) {
            ahead.sources.placed_at(sequence, position);
        }
        if self.playing {
            self.start_what_is_running_under_the_playhead();
        }
    }

    fn work_the_instrument_ahead_for_its_effects(&mut self, track: u32) {
        let latency = self.chains.iter().find(|chain| chain.strip() == Strip::Track(track)).map_or(0, |chain| chain.lead());
        if let Some(through) = self.played_through(track) {
            through.ahead_also_by(latency);
        }
    }

    fn give_room_to_line_up(&mut self, track: u32, room: KeptRuns) {
        let old = match self.chains.iter_mut().find(|chain| chain.strip() == Strip::Track(track)) {
            Some(chain) => chain.given_room_to_line_up(room),
            None => room,
        };
        hand_back(&mut self.rooms_handed_back, old);
    }

    fn give_the_buses_room_to_line_up(&mut self, mut rooms: KeptRunsOfEachBus) {
        rooms.iter_mut().zip(self.kept_out_of_each_bus.iter()).for_each(|(room, old)| room.carries_on_from(old));
        let old = std::mem::replace(&mut self.kept_out_of_each_bus, rooms);
        hand_back(&mut self.bus_rooms_handed_back, old);
    }

    fn make_room_for_the_owed(&mut self, given: Vec<Owed>) {
        let (kept, handed_back) = kept_and_handed_back(std::mem::take(&mut self.owed), given);
        self.owed = kept;
        hand_back(&mut self.owed_rooms_handed_back, handed_back);
    }

    fn hand_back_the_chain(&mut self, chain: Box<EffectChain>) {
        hand_back(&mut self.chains_handed_back, chain);
    }

    fn hand_back_the_instrument(&mut self, instrument: Box<dyn Instrument>) {
        hand_back(&mut self.instruments_handed_back, instrument);
    }

    fn hand_back_to_be_freed(&mut self, old: Box<Sequence>) {
        hand_back(&mut self.handed_back, old);
    }

    fn seek(&mut self, frame: u64) {
        let frame = self.sequence.cycle.reachable(frame);
        self.ringing_past_the_end.release_all();
        self.cue = Some(frame);
        self.jump_to(frame);
        let rendered = self.frames_rendered;
        if let Some(heard) = self.heard_playhead() {
            heard.jumped(rendered, frame);
        }
    }

    fn jump_to(&mut self, frame: u64) {
        self.move_to(frame);
        if self.playing {
            self.sound_what_is_under_the_playhead();
        }
    }

    fn sound_what_is_under_the_playhead(&mut self) {
        self.keep_what_is_still_there();
        self.start_what_is_running_under_the_playhead();
    }

    fn keep_what_is_still_there(&mut self) {
        let (seq, position) = (&self.sequence, self.position);
        let rerouted = rerouted_after_a_load(seq, &self.strips);
        self.sources.keep_what_is_still_there(seq, position, rerouted);
        each_chains_set_heard_at(position, seq.cycle, &mut self.chains, &mut self.leaving, &mut self.ringing_out, |set| {
            set.sources.keep_what_is_still_there(seq, set.at, rerouted);
        });
        for through in &mut self.instruments {
            through.keep(|key| seq.heard_until_of(key, position), rerouted);
        }
    }

    fn start_what_is_running_under_the_playhead(&mut self) {
        self.hold_the_notes_running_at(self.position);
        self.start_the_regions_running_at(self.position);
    }

    fn hold_the_notes_running_at(&mut self, frame: u64) {
        for n in 0..self.sources.next_note {
            let note = self.sequence.notes[n];
            if note.started_before_and_heard_at(frame) {
                self.send_to_its_instrument(note);
            }
        }
        let (instruments, chains) = (&self.instruments, &self.chains);
        self.sources.hold_the_notes_running_at(&self.sequence, frame, |track| played_by_the_sources(instruments, chains, track));
        for ahead in worked_ahead_at(&mut self.chains, frame, self.sequence.cycle) {
            ahead.sources.hold_the_notes_running_at(&self.sequence, ahead.at, played_ahead_on(instruments, ahead.track));
        }
    }

    fn start_the_regions_running_at(&mut self, frame: u64) {
        let chains = &self.chains;
        self.sources.start_the_regions_running_at(&self.sequence, frame, |track| !worked_ahead(chains, track));
        for ahead in worked_ahead_at(&mut self.chains, frame, self.sequence.cycle) {
            let track = ahead.track;
            ahead.sources.start_the_regions_running_at(&self.sequence, ahead.at, |region_on| region_on == track);
        }
    }

    fn carry_the_mix_over_from(&mut self, old: &Sequence) {
        let (seq, position) = (&self.sequence, self.position);
        let nothing_sounding = self.nothing_is_sounding();
        let gains = carried(seq, old, self.strips.gains(), nothing_sounding, |slot| seq.gains_for(slot, position));
        self.strips.carry_over_to(gains);
        let bus_slots = &self.bus_slots;
        self.sends.left_behind_by_the_tracks_gone(|track| own_slot_of_the_track(old, track), |track| own_slot_of_the_track(seq, track), |bus| bus_slots.slot_of(bus), self.strips.loads());
        self.bus_slots = self.bus_slots.holding(seq.buses.iter().map(|mix| mix.bus));
        self.sends.aimed_at(&seq.sends);
        let headings = carried(seq, old, self.strips.headings(), nothing_sounding, |slot| Heading::settled_at(self.destination_of(slot)));
        self.strips.head_to(std::array::from_fn(|slot| headings[slot].turned_to(self.destination_of(slot))));
        if nothing_sounding {
            self.settle_the_sends();
            self.settle_the_buses();
            self.free_the_buses_gone_quiet();
        }
    }

    fn music_is_silent(&self) -> bool {
        self.fade.is_silent()
    }

    fn nothing_is_sounding(&self) -> bool {
        self.music_is_silent() && self.live.is_silent() && self.ringing_past_the_end.is_silent()
    }

    fn settle_the_mix(&mut self) {
        let (seq, position) = (&self.sequence, self.position);
        self.strips.settle_at(|slot| seq.gains_for(slot, position));
        self.master = self.master.settled_at(seq.master_level_at(position));
        self.strips.head_to(std::array::from_fn(|slot| Heading::settled_at(self.destination_of(slot))));
        let let_go = self.settle_the_sends();
        self.settle_the_buses();
        self.free_the_buses_gone_quiet();
        if let_go == LetGo::AtLeastOne {
            self.lead_each_track_through_its_bus();
        }
    }

    fn settle_the_sends(&mut self) -> LetGo {
        self.sends.aimed_at(&self.sequence.sends);
        self.sends.following_their_curves(&self.sequence.sends, self.position);
        self.sends.settle()
    }

    fn place_the_sends(&mut self) {
        let (sequence, bus_slots) = (&self.sequence, &self.bus_slots);
        self.sends.placed_by(|track| own_slot_of_the_track(sequence, track), |bus| bus_slots.slot_of(bus));
    }

    fn move_to(&mut self, frame: u64) {
        self.place_at(frame);
        if self.music_is_silent() {
            self.reset_every_source();
        } else {
            self.release_every_held_voice();
        }
    }

    fn place_at(&mut self, frame: u64) {
        self.position = frame;
        self.sources.placed_at(&self.sequence, frame);
        let next_note = self.sources.next_note;
        self.instruments.iter_mut().for_each(|through| through.placed_at(next_note));
        self.place_the_worked_ahead_at(frame);
    }

    fn place_the_worked_ahead_at(&mut self, frame: u64) {
        for ahead in worked_ahead_at(&mut self.chains, frame, self.sequence.cycle) {
            ahead.sources.placed_at(&self.sequence, frame);
        }
    }

    fn every_set_of_sources(&mut self) -> impl Iterator<Item = &mut Sources> {
        every_set_of(&mut self.sources, &mut self.chains, &mut self.leaving, &mut self.ringing_out).map(|(_, sources)| sources)
    }

    fn furthest_lead(&mut self) -> u64 {
        let position = self.position;
        worked_ahead_at(&mut self.chains, position, self.sequence.cycle).map(|ahead| ahead.at - position).max().unwrap_or(0)
    }

    fn release_every_held_voice(&mut self) {
        self.every_set_of_sources().for_each(Sources::release_every_held_voice);
        self.instruments.iter_mut().for_each(PlayedThrough::let_go_of_every_note);
    }

    fn reset_every_source(&mut self) {
        self.every_set_of_sources().for_each(Sources::reset);
        self.instruments.iter_mut().for_each(PlayedThrough::let_go_of_every_note);
    }

    fn home(&self) -> u64 {
        self.sequence.cycle.home(self.cue)
    }

    fn advance_fade(&mut self) {
        self.fade = self.fade.stepped();
    }

    fn fill_the_strips_from_the_sequence(&mut self, frames_left: usize) {
        self.start_due_notes();
        self.start_due_regions();
        self.glide_the_mix();
        let position = self.position;
        self.strips.take_all(self.sources.next_samples(position, self.fade.now()));
        self.fill_the_strips_worked_ahead_of(position);
        self.take_the_instruments(self.playing, frames_left);
        self.step_on_round_the_cycle();
    }

    fn start_due_notes(&mut self) {
        while let Some(note) = self.sequence.note_due(self.sources.next_note, self.position) {
            if note.start_frame == self.position {
                self.start_note(note);
            }
            self.sources.next_note += 1;
        }
    }

    fn start_due_regions(&mut self) {
        let chains = &self.chains;
        self.sources.start_due_regions(&self.sequence, self.position, |track| !worked_ahead(chains, track));
    }

    fn fill_the_strips_worked_ahead_of(&mut self, position: u64) {
        let (seq, instruments, fade, strips) = (&self.sequence, &self.instruments, self.fade, &mut self.strips);
        each_chains_set_heard_at(position, seq.cycle, &mut self.chains, &mut self.leaving, &mut self.ringing_out, |set| {
            if let Some(track) = set.worked_ahead_for {
                set.sources.catch_up_to(seq, set.at, played_ahead_on(instruments, track));
            }
            strips.take_all(set.sources.next_samples(set.at, fade.heard_after_a_lead(set.at - position)));
        });
        self.free_the_chains_gone_quiet();
    }

    fn ring_on_held_at_the_end(&mut self, frames_left: usize) {
        self.glide_the_mix();
        let (position, fade) = (self.position, self.fade.now());
        for sources in every_set_of(&mut self.sources, &mut self.chains, &mut self.leaving, &mut self.ringing_out).map(|(_, sources)| sources) {
            self.strips.take_all(sources.next_samples(position, fade));
        }
        self.free_the_chains_gone_quiet();
        self.take_the_instruments(false, frames_left);
        if self.every_set_of_sources().all(|sources| sources.is_silent()) {
            self.held_at_the_end = false;
            self.fade = self.fade.silenced();
        }
    }

    fn free_the_chains_gone_quiet(&mut self) {
        self.chains.iter_mut().filter(|chain| chain.is_letting_go()).for_each(|chain| chain.stops_letting_go_once_silent());
        let mut place = 0;
        while place < self.leaving.len() {
            self.leaving[place].stops_letting_go_once_silent();
            if self.leaving[place].is_letting_go() {
                place += 1;
            } else {
                let gone_quiet = self.leaving.swap_remove(place);
                self.hand_back_the_chain(gone_quiet);
            }
        }
    }

    fn played_through(&mut self, track: u32) -> Option<&mut PlayedThrough> {
        self.instruments.iter_mut().find(|through| through.plays(track))
    }

    fn send_to_its_instrument(&mut self, note: SequenceNote) {
        let Some(through) = self.played_through(note.key.track) else { return };
        if note.heard_until > note.start_frame {
            through.note_on(note.key, note.velocity, note.heard_until, Route::Track(note.level_slot));
        }
    }

    fn start_note(&mut self, note: SequenceNote) {
        if played_by_the_sources(&self.instruments, &self.chains, note.key.track) {
            self.sources.start(note, &self.sequence);
        }
    }

    fn glide_the_mix(&mut self) {
        let (seq, position) = (&self.sequence, self.position);
        self.strips.glide_to(|slot| seq.gains_for(slot, position), seq.tracks.len());
        self.strips.glide_headings(seq.tracks.len());
    }

    fn step_on_round_the_cycle(&mut self) {
        let step = self.sequence.cycle.after(self.position);
        if self.sequence.ends_a_pass_at_the_songs_end(step) {
            self.hand_over_what_rings_on();
        }
        match step {
            Step::On(next) => self.position = next,
            Step::Wrap(start) => self.wrap_to(start),
            Step::End(next) => self.run_on_past_the_end(next),
            Step::Stop(next) => self.stop_at_the_end(next),
        }
    }

    fn hand_over_what_rings_on(&mut self) {
        let ringing = &mut self.ringing_past_the_end;
        let every_set = every_set_of(&mut self.sources, &mut self.chains, &mut self.leaving, &mut self.ringing_out);
        for (_, sources) in every_set.filter(|(holder, _)| holder.can_hold_a_held_voice()) {
            sources.hand_over_what_rings_on(ringing);
        }
    }

    fn ending_any_try(&mut self) -> &mut Self {
        self.trying = None;
        self
    }

    fn try_the_click(&mut self) {
        if self.playing || self.counting_in.is_some() {
            return;
        }
        self.trying = self.sequence.clock.map(|clock| BarOfClicks::new(clock, self.sequence.meter));
    }

    fn without_a_count_in(&mut self) -> &mut Self {
        self.counting_in = None;
        self
    }

    fn ending_any_count_in(&mut self) -> &mut Self {
        if self.counting_in.take().is_some() {
            self.recorder.send(Recorded::EndOfTake(self.taking));
        }
        self
    }

    fn numbered(&mut self, play: PlayNumber) -> &mut Self {
        self.play_in_progress = play;
        self
    }

    fn stop_at_the_end(&mut self, next: u64) {
        self.run_on_past_the_end(next);
        if self.playing {
            self.ran_to_the_end = self.play_in_progress;
            let take_ends_at = self.recording.is_some().then(|| self.cycle_end_tick());
            self.stop_ending_any_take_at(take_ends_at);
            self.held_at_the_end = true;
        }
    }

    fn wrap_to(&mut self, start: u64) {
        self.jump_to(start);
        let (rendered, pass_ends_at) = (self.frames_rendered, self.cycle_end_tick());
        if let Some(heard) = self.heard_playhead() {
            heard.wrapped(rendered, start, pass_ends_at);
        }
    }

    fn cycle_end_tick(&self) -> u64 {
        self.sequence.tick_at(self.sequence.cycle.end())
    }

    fn run_on_past_the_end(&mut self, next: u64) {
        self.release_every_held_voice();
        self.position = next;
    }

    fn rewind_when_silent(&mut self, just_gone_silent: bool) {
        let home = self.home();
        if rewinds(self.playing, just_gone_silent, self.position == home) {
            self.place_at(home);
            self.reset_every_source();
        }
    }
}

fn places_for_chains_like(strip: Strip) -> usize {
    match strip {
        Strip::Master => THE_MASTER_CHAIN,
        Strip::Track(_) => CHAINS_AT_ONCE,
        Strip::Bus(_) => BUS_CHAINS_AT_ONCE,
    }
}

fn room_for_a_chain_on(strip: Strip, held: impl Iterator<Item = Strip>) -> bool {
    let alike = |held: &Strip| std::mem::discriminant(held) == std::mem::discriminant(&strip);
    held.filter(alike).count() < places_for_chains_like(strip)
}

fn rewinds(playing: bool, just_gone_silent: bool, at_home: bool) -> bool {
    !playing && (just_gone_silent || !at_home)
}

fn played_by_the_sources(instruments: &[PlayedThrough], chains: &[Box<EffectChain>], track: u32) -> bool {
    !played_through_an_instrument(instruments, track) && !worked_ahead(chains, track)
}

fn worked_ahead(chains: &[Box<EffectChain>], track: u32) -> bool {
    chains.iter().any(|chain| chain.works_ahead_of(track))
}

fn played_ahead_on<'a>(instruments: &'a [PlayedThrough], track: u32) -> impl Fn(u32) -> bool + 'a {
    move |note_on| note_on == track && !played_through_an_instrument(instruments, track)
}

fn played_through_an_instrument(instruments: &[PlayedThrough], track: u32) -> bool {
    instruments.iter().any(|through| through.plays(track))
}

#[derive(Debug, Clone, Copy)]
enum Holder {
    ThePlayhead,
    AChain,
    AChainLeaving,
    AChainRingingOut,
}

impl Holder {
    fn can_hold_a_held_voice(self) -> bool {
        matches!(self, Holder::ThePlayhead | Holder::AChain)
    }
}

fn every_set_of<'a>(
    sources: &'a mut Sources,
    chains: &'a mut [Box<EffectChain>],
    leaving: &'a mut [Box<EffectChain>],
    ringing_out: &'a mut [RingingOut],
) -> impl Iterator<Item = (Holder, &'a mut Sources)> {
    let chains = chains.iter_mut().filter_map(|chain| Some((Holder::AChain, chain.sources_heard()?)));
    let leaving = leaving.iter_mut().filter_map(|chain| Some((Holder::AChainLeaving, chain.sources_heard()?)));
    let ringing_out = ringing_out.iter_mut().filter_map(|ringing| Some((Holder::AChainRingingOut, ringing.chain_mut().sources_heard()?)));
    std::iter::once((Holder::ThePlayhead, sources)).chain(chains).chain(leaving).chain(ringing_out)
}

struct SetHeardAt<'a> {
    sources: &'a mut Sources,
    at: u64,
    worked_ahead_for: Option<u32>,
}

fn each_chains_set_heard_at(
    position: u64,
    cycle: Cycle,
    chains: &mut [Box<EffectChain>],
    leaving: &mut [Box<EffectChain>],
    ringing_out: &mut [RingingOut],
    mut each: impl FnMut(SetHeardAt<'_>),
) {
    for ahead in worked_ahead_at(chains, position, cycle) {
        each(SetHeardAt { sources: ahead.sources, at: ahead.at, worked_ahead_for: Some(ahead.track) });
    }
    for sources in chains.iter_mut().chain(leaving.iter_mut()).filter_map(|chain| chain.sources_letting_go()) {
        each(SetHeardAt { sources, at: position, worked_ahead_for: None });
    }
    for (at, sources) in ringing_out.iter_mut().filter_map(|ringing| ringing.sources_at(position, cycle)) {
        each(SetHeardAt { sources, at, worked_ahead_for: None });
    }
}

fn every_chain_at_work<'a>(chains: &'a mut [Box<EffectChain>], ringing_out: &'a mut [RingingOut]) -> impl Iterator<Item = &'a mut EffectChain> {
    chains.iter_mut().map(|chain| &mut **chain).chain(ringing_out.iter_mut().map(RingingOut::chain_mut))
}

fn worked_ahead_at(chains: &mut [Box<EffectChain>], frame: u64, cycle: Cycle) -> impl Iterator<Item = WorkedAhead<'_>> {
    chains.iter_mut().filter_map(move |chain| chain.worked_ahead_of(frame, cycle))
}

pub(crate) fn faded_towards(gain: f32, target: f32, step: f32) -> f32 {
    if gain < target {
        (gain + step).min(target)
    } else if gain > target {
        (gain - step).max(target)
    } else {
        gain
    }
}

fn carried<T: Copy>(
    new: &Sequence,
    old: &Sequence,
    was: &[T; LEVEL_SLOTS],
    nothing_sounding: bool,
    target_of: impl Fn(usize) -> T,
) -> [T; LEVEL_SLOTS] {
    std::array::from_fn(|slot| {
        let target = target_of(slot);
        let before = new.tracks.get(slot).and_then(|mix| what_it_had(old, was, mix.track, slot));
        if nothing_sounding { target } else { before.unwrap_or(target) }
    })
}

fn what_it_had<T: Copy>(old: &Sequence, was: &[T; LEVEL_SLOTS], track: u32, near: usize) -> Option<T> {
    slot_among_near(&old.tracks, track, Some(near)).map(|slot| was[slot])
}

#[cfg(test)]
mod tests {
    use super::*;
    use saw_core::{Clip, ClipPlacement, MIDI_MAX, Note, PADS, PPQ, SOUNDS, TimeSignature};

    const SYNTH: SoundSettings = Sound::Synth.default_settings().unwrap();
    const BASS: SoundSettings = Sound::Bass.default_settings().unwrap();

    #[test]
    fn a_command_always_counts_as_queued_unless_the_audio_thread_has_stalled() {
        assert_eq!(sent_when(false), Sent::Queued);
        assert_eq!(sent_when(true), Sent::Stalled);
    }

    #[test]
    fn the_owed_buffer_is_given_twice_the_room_past_the_room_it_has_and_never_past_every_instrument() {
        assert_eq!(more_room_owed_for(INSTRUMENT_RUNS_OWED_AT_FIRST, INSTRUMENT_RUNS_OWED_AT_FIRST), None);
        assert_eq!(more_room_owed_for(INSTRUMENT_RUNS_OWED_AT_FIRST + 1, INSTRUMENT_RUNS_OWED_AT_FIRST), Some(16));
        assert_eq!(more_room_owed_for(16, 16), None);
        assert_eq!(more_room_owed_for(20, 16), Some(32));
        assert_eq!(more_room_owed_for(12, 32), None);
        assert_eq!(more_room_owed_for(INSTRUMENTS_AT_ONCE + 5, 32), Some(INSTRUMENTS_AT_ONCE));
        assert_eq!(more_room_owed_for(INSTRUMENTS_AT_ONCE + 5, INSTRUMENTS_AT_ONCE), None);
    }

    #[test]
    fn handing_an_engine_every_instrument_it_holds_sends_room_for_the_owed_at_most_three_times() {
        let mut room = INSTRUMENT_RUNS_OWED_AT_FIRST;
        let mut rooms_sent = 0;
        for instruments in 1..=INSTRUMENTS_AT_ONCE {
            if let Some(runs) = more_room_owed_for(instruments, room) {
                room = runs;
                rooms_sent += 1;
            }
        }
        assert_eq!((room, rooms_sent), (INSTRUMENTS_AT_ONCE, 3));
    }

    #[test]
    fn room_owed_for_every_instrument_holds_no_more_than_adr_92_counts_on() {
        let bytes = std::mem::size_of::<Owed>() * MOST_FRAMES_A_RUN * INSTRUMENTS_AT_ONCE;
        assert!(bytes <= 3_500_000, "{bytes} bytes");
    }

    #[test]
    fn room_owed_for_some_instrument_runs_holds_a_largest_run_of_each() {
        assert!(room_owed_for(3).capacity() >= 3 * MOST_FRAMES_A_RUN);
    }

    #[test]
    fn the_engine_still_plays_as_asked_until_stopped_or_until_the_play_last_sent_runs_to_the_end() {
        let (first, second) = (PlayNumber(1), PlayNumber(2));
        assert!(!still_plays_as_asked(false, PlayNumber::default(), PlayNumber::default()));
        assert!(still_plays_as_asked(true, first, PlayNumber::default()));
        assert!(!still_plays_as_asked(true, first, first));
        assert!(still_plays_as_asked(true, second, first));
        assert!(!still_plays_as_asked(false, second, first));
    }

    #[test]
    fn the_fade_steps_towards_its_target_never_past_it_and_stays_once_there() {
        assert_eq!(faded_towards(SILENT, FULL_LEVEL, 0.25), 0.25);
        assert_eq!(faded_towards(0.9, FULL_LEVEL, 0.25), FULL_LEVEL);
        assert_eq!(faded_towards(0.5, SILENT, 0.25), 0.25);
        assert_eq!(faded_towards(0.1, SILENT, 0.25), SILENT);
        assert_eq!(faded_towards(0.5, 0.5, 0.25), 0.5);
    }

    const PLAYING: bool = true;
    const STOPPED: bool = false;
    const JUST_GONE_SILENT: bool = true;
    const SILENT_A_WHILE: bool = false;
    const AT_HOME: bool = true;
    const AWAY: bool = false;

    #[test]
    fn a_silent_stopped_engine_rewinds_when_away_from_home() {
        assert!(rewinds(STOPPED, SILENT_A_WHILE, AWAY));
        assert!(!rewinds(STOPPED, SILENT_A_WHILE, AT_HOME));
    }

    #[test]
    fn the_music_going_silent_after_stop_starts_afresh_even_at_home() {
        assert!(rewinds(STOPPED, JUST_GONE_SILENT, AT_HOME));
        assert!(rewinds(STOPPED, JUST_GONE_SILENT, AWAY));
    }

    #[test]
    fn a_track_finds_a_place_for_its_chain_with_every_bus_place_taken_and_a_bus_with_every_track_place_taken_but_neither_past_its_own_places() {
        let every_bus = (0..BUS_SLOTS as u32).map(Strip::Bus);
        let every_track = (0..CHAINS_AT_ONCE as u32).map(Strip::Track);
        assert!(room_for_a_chain_on(Strip::Track(7), every_bus.clone().chain(std::iter::once(Strip::Master))));
        assert!(room_for_a_chain_on(Strip::Bus(7), every_track.clone()));
        assert!(!room_for_a_chain_on(Strip::Track(u32::MAX), every_track.clone().chain(every_bus.clone())));
        assert!(!room_for_a_chain_on(Strip::Bus(u32::MAX), every_bus.chain(every_track)));
        assert!(room_for_a_chain_on(Strip::Master, std::iter::empty()));
    }

    #[test]
    fn a_playing_engine_never_rewinds() {
        assert!(!rewinds(PLAYING, JUST_GONE_SILENT, AWAY));
        assert!(!rewinds(PLAYING, SILENT_A_WHILE, AWAY));
    }

    #[test]
    fn a_looped_clip_is_played_once_for_each_time_through_its_loop() {
        const A_BAR: u64 = 4 * PPQ;
        const A4: u8 = 69;
        let mut p = Project::new(120.0, TimeSignature::new(4, 4));
        let track = p.add_track("Synth");
        let clip = p.add_clip(Clip::midi(A_BAR, vec![Note::new(A4, 0, PPQ, 100)]));
        p.place(track, ClipPlacement::at(clip, 0).looping_over(4 * A_BAR));

        let sequence = Sequence::from_project(&p, 48_000);

        let starts: Vec<u64> = sequence.notes.iter().map(|n| n.key.start_tick).collect();
        assert_eq!(starts, [0, A_BAR, 2 * A_BAR, 3 * A_BAR]);
    }

    #[test]
    fn every_sound_the_core_lists_is_played_with_a_voice_or_a_pad() {
        for sound in SOUNDS {
            let pitch = if sound == Sound::DrumKit { Pad::Kick.pitch() } else { 60 };
            assert!(Played::of(sound, sound.default_settings(), pitch).is_some(), "{sound:?}");
        }
        for pad in PADS {
            assert_eq!(Played::of(Sound::DrumKit, None, pad.pitch()), Some(Played::Hit(pad)));
        }
    }

    const BASS_TRACK: u32 = 1;
    const OTHER_BASS_TRACK: u32 = 2;
    const SYNTH_TRACK: u32 = 11;
    const KIT_TRACK: u32 = 12;
    const A1: u8 = 33;
    const D2: u8 = 38;
    const E2: u8 = 40;

    fn note(played: Played, track: u32, pitch: u8, start: u64, end: u64) -> SequenceNote {
        SequenceNote {
            key: NoteKey { track, pitch, start_tick: start },
            level_slot: 0,
            played,
            start_frame: start,
            end_frame: end,
            heard_until: end,
            glides_in: false,
            glide_frames: 0,
            velocity: 100,
        }
    }

    fn bass(track: u32, pitch: u8, start: u64, end: u64) -> SequenceNote {
        note(Played::OneAtATime(BASS), track, pitch, start, end)
    }

    fn two_bass_tracks_beside_a_synth_and_a_kit() -> Vec<SequenceNote> {
        vec![
            bass(BASS_TRACK, A1, 0, 100),
            note(Played::Held(SYNTH), SYNTH_TRACK, A1, 0, 100),
            note(Played::Hit(Pad::Kick), KIT_TRACK, Pad::Kick.pitch(), 0, 100),
            bass(OTHER_BASS_TRACK, D2, 10, 50),
            note(Played::Held(SYNTH), SYNTH_TRACK, D2, 10, 50),
            note(Played::Hit(Pad::Kick), KIT_TRACK, Pad::Kick.pitch(), 10, 50),
        ]
    }

    fn heard_until(notes: Vec<SequenceNote>) -> Vec<u64> {
        as_heard_one_note_at_a_time(notes).iter().map(|n| n.heard_until).collect()
    }

    #[test]
    fn a_one_note_track_hears_each_note_until_the_next_starts_or_it_ends_if_that_is_sooner() {
        let long_a1_taken_over = bass(BASS_TRACK, A1, 0, 100);
        let d2_touching_the_next = bass(BASS_TRACK, D2, 10, 30);
        let e2_after_a_gap = bass(BASS_TRACK, E2, 30, 40);
        let a1_alone_after_a_gap = bass(BASS_TRACK, A1, 50, 60);

        let heard = heard_until(vec![long_a1_taken_over, d2_touching_the_next, e2_after_a_gap, a1_alone_after_a_gap]);

        assert_eq!(heard, vec![10, 30, 40, 60]);
    }

    #[test]
    fn of_notes_starting_together_on_a_one_note_track_only_the_lowest_is_heard() {
        let chord_in_timeline_order = vec![bass(BASS_TRACK, A1, 0, 100), bass(BASS_TRACK, D2, 0, 100), bass(BASS_TRACK, E2, 0, 100)];

        assert_eq!(heard_until(chord_in_timeline_order), vec![100, 0, 0]);
    }

    #[test]
    fn a_note_is_taken_over_only_on_its_own_track_and_notes_that_play_chords_or_hit_pads_are_heard_to_their_end() {
        assert_eq!(heard_until(two_bass_tracks_beside_a_synth_and_a_kit()), vec![100, 100, 100, 50, 50, 50]);
    }

    #[test]
    fn a_glide_lasts_its_milliseconds_in_frames_to_the_nearest_frame() {
        let glide = |ms| GlideTime::of_ms(ms).unwrap();
        assert_eq!(frames_of_a_glide(GlideTime::AT_REST, 48_000), 2_400);
        assert_eq!(frames_of_a_glide(glide(0), 48_000), 0);
        assert_eq!(frames_of_a_glide(glide(1_000), 44_100), 44_100);
        assert_eq!(frames_of_a_glide(glide(1), 44_100), 44);
        assert_eq!(frames_of_a_glide(glide(1), 22_500), 23);
    }

    fn glides_in(notes: Vec<SequenceNote>) -> Vec<bool> {
        as_heard_one_note_at_a_time(notes).iter().map(|n| n.glides_in).collect()
    }

    #[test]
    fn a_note_glides_in_only_when_the_note_it_takes_over_is_written_to_end_after_it_starts() {
        let a1 = bass(BASS_TRACK, A1, 0, 20);
        let d2_overlapping = bass(BASS_TRACK, D2, 10, 30);
        let e2_touching = bass(BASS_TRACK, E2, 30, 40);
        let a1_after_a_gap = bass(BASS_TRACK, A1, 50, 60);

        assert_eq!(glides_in(vec![a1, d2_overlapping, e2_touching, a1_after_a_gap]), vec![false, true, false, false]);
    }

    #[test]
    fn a_note_after_one_that_took_over_and_ended_does_not_glide_though_the_note_taken_over_is_written_to_run_on() {
        let long_a1 = bass(BASS_TRACK, A1, 0, 100);
        let d2_taking_over = bass(BASS_TRACK, D2, 10, 20);
        let e2_after_d2_ended = bass(BASS_TRACK, E2, 30, 40);

        assert_eq!(glides_in(vec![long_a1, d2_taking_over, e2_after_d2_ended]), vec![false, true, false]);
    }

    #[test]
    fn of_a_chord_overlapping_the_note_before_only_its_lowest_glides_in() {
        let chord_after_a1 = vec![bass(BASS_TRACK, A1, 0, 100), bass(BASS_TRACK, D2, 50, 100), bass(BASS_TRACK, E2, 50, 100)];

        assert_eq!(glides_in(chord_after_a1), vec![false, true, false]);
    }

    #[test]
    fn a_note_never_glides_from_another_tracks_and_notes_that_play_chords_or_hit_pads_never_glide() {
        assert_eq!(glides_in(two_bass_tracks_beside_a_synth_and_a_kit()), vec![false; 6]);
    }

    #[test]
    fn a_drum_tracks_note_on_no_pad_is_left_out() {
        for pitch in (0..=MIDI_MAX).filter(|pitch| PADS.iter().all(|pad| pad.pitch() != *pitch)) {
            assert_eq!(Played::of(Sound::DrumKit, None, pitch), None, "{pitch}");
        }
    }

    fn with_levels(levels: &[(u32, f32)]) -> Sequence {
        Sequence { tracks: mixes(levels), ..Sequence::empty() }
    }

    fn mixes(levels: &[(u32, f32)]) -> Vec<TrackMix> {
        levels.iter().map(|&(track, level)| TrackMix::centred(track, level, PanLaw::ConstantPower)).collect()
    }

    #[test]
    fn a_track_keeps_the_level_it_was_at_in_its_new_slot_while_sounding_and_takes_its_own_when_silent() {
        let old = with_levels(&[(7, 1.0), (8, 0.5)]);
        let new = with_levels(&[(8, 0.5), (9, 0.25)]);
        let mut was = [Gains::SILENT; LEVEL_SLOTS];
        was[..2].copy_from_slice(&[Gains::both(0.9), Gains { left: 0.3, right: 0.15 }]);

        let sounding = carried(&new, &old, &was, false, |slot| new.gains_for(slot, 0));
        assert_eq!(sounding[..3], [Gains { left: 0.3, right: 0.15 }, Gains::both(0.25), Gains::SILENT]);
        let silent = carried(&new, &old, &was, true, |slot| new.gains_for(slot, 0));
        assert_eq!(silent[..3], [Gains::both(0.5), Gains::both(0.25), Gains::SILENT]);
    }

    fn two_tracks_past_the_last_slot_quieter() -> Sequence {
        let levels: Vec<(u32, f32)> = (0..LEVEL_SLOTS as u32 + 2).map(|place| (place + 10, if place < LEVEL_SLOTS as u32 { 1.0 } else { 0.25 })).collect();
        with_levels(&levels)
    }

    fn without_the_first(old: &Sequence) -> Sequence {
        Sequence { tracks: old.tracks[1..].to_vec(), ..Sequence::empty() }
    }

    #[test]
    fn a_track_that_reaches_the_last_slot_from_past_the_64th_while_sounding_starts_from_the_gain_that_slot_was_heard_at() {
        let old = two_tracks_past_the_last_slot_quieter();
        let new = without_the_first(&old);
        let was = [Gains::both(0.9); LEVEL_SLOTS];

        let sounding = carried(&new, &old, &was, false, |slot| new.gains_for(slot, 0));

        assert_eq!(new.gains_for(LAST_SLOT, 0), Gains::both(0.25));
        assert_eq!(sounding[LAST_SLOT - 1], Gains::both(0.9));
        assert_eq!(sounding[LAST_SLOT], Gains::both(0.9));
    }

    #[test]
    fn a_track_that_reaches_the_last_slot_from_past_the_64th_while_sounding_keeps_the_heading_that_slot_was_heard_on() {
        let old = two_tracks_past_the_last_slot_quieter();
        let new = without_the_first(&old);
        let was = [Heading::settled_at(Destination::Bus(1)); LEVEL_SLOTS];

        let sounding = carried(&new, &old, &was, false, |_| Heading::TO_THE_MASTER);

        assert_eq!(sounding[LAST_SLOT], Heading::settled_at(Destination::Bus(1)));
    }

    #[test]
    fn a_track_audio_regions_play_on_is_balanced_even_while_its_audio_has_no_frames_and_any_other_pans_with_constant_power() {
        let mut p = Project::new(120.0, saw_core::TimeSignature::new(4, 4));
        let audio = p.add_track("Audio");
        let instrument = p.add_track("Synth");
        let no_frames_yet = AudioRegion {
            track: audio,
            start_tick: 0,
            end_tick: 960,
            buffer: SampleBuffer::new(Vec::<Stereo>::new()),
            source_start: 0,
            source_frames: 0,
            repeat: false,
            fades: crate::clip_fades::RegionFades::NONE,
        };
        let sequence = Sequence::from_project_with_audio(&p, SAMPLE_RATE, &[no_frames_yet])
            .panned(audio, Pan::HARD_RIGHT)
            .panned(instrument, Pan::HARD_RIGHT);

        assert!(sequence.regions.is_empty());
        assert_eq!(sequence.tracks[0].strip.panning, PanLaw::Balance.gains(Pan::HARD_RIGHT));
        assert_eq!(sequence.tracks[1].strip.panning, PanLaw::ConstantPower.gains(Pan::HARD_RIGHT));
    }

    #[test]
    fn a_stems_sequence_is_its_track_alone_panned_and_at_its_level_but_before_the_master() {
        let mut p = Project::new(120.0, saw_core::TimeSignature::new(4, 4));
        let other = p.add_track("Other");
        let track = p.add_track("Synth");
        p.apply(saw_core::Command::SetTrackPan { track, pan: -40 }).unwrap();
        p.apply(saw_core::Command::SetMasterVolume { percent: 30 }).unwrap();
        p.set_track_setting(track, saw_core::TrackSetting::Muted(true)).unwrap();
        p.set_track_setting(other, saw_core::TrackSetting::Soloed(true)).unwrap();

        let as_played = Sequence::to_the_end_of(&p.track_alone(track), SAMPLE_RATE, &[]);
        let stem = Sequence::for_a_stem(&p, track, SAMPLE_RATE, &[]);

        assert_eq!(stem.tracks, as_played.tracks);
        assert_eq!(stem.master_level, MasterBus::LEVEL_AS_WRITTEN);
        assert!(as_played.master_level < MasterBus::LEVEL_AS_WRITTEN);
        assert_eq!(Sequence { tracks: as_played.tracks.clone(), master_level: as_played.master_level, ..stem }, as_played);
    }

    #[test]
    fn every_track_beyond_the_last_level_slot_shares_it() {
        let levels: Vec<(u32, f32)> = (0..LEVEL_SLOTS as u32 + 3).map(|id| (id + 10, 1.0)).collect();
        let tracks = mixes(&levels);
        let slots = slots_of(&tracks);
        assert_eq!(slot_among(&tracks, 10), Some(0));
        assert_eq!(slot_among(&tracks, 10 + LEVEL_SLOTS as u32 + 2), Some(LAST_SLOT));
        assert_eq!(slots[&(10 + LEVEL_SLOTS as u32 + 2)], LAST_SLOT);
        assert_eq!(slot_among(&tracks, 3), None);
    }

    const SAMPLE_RATE: u32 = 48_000;
    const A_GLIDE_AT_REST: u32 = SAMPLE_RATE / 20;
    const A_SLOW_GLIDE: u32 = SAMPLE_RATE;
    const C4: u8 = 60;
    const LOUD: u8 = 110;

    fn synth_bass_and_drums() -> (Sequence, [u32; 3]) {
        let mut p = Project::new(120.0, saw_core::TimeSignature::new(4, 4));
        let tracks = [Sound::Synth, Sound::Bass, Sound::DrumKit].map(|sound| p.add_track_playing("Track", sound).0);
        (Sequence::from_project(&p, SAMPLE_RATE), tracks)
    }

    #[test]
    fn a_key_pressed_on_a_track_plays_its_sound_in_its_strip_with_its_glide_time() {
        let (sequence, [synth, bass, drums]) = synth_bass_and_drums();
        let press = |track, played, level_slot| Some(Press { track, pitch: C4, velocity: LOUD, level_slot, played, glide_frames: A_GLIDE_AT_REST });

        assert_eq!(sequence.press(synth, C4, LOUD), press(synth, Played::Held(SYNTH), 0));
        assert_eq!(sequence.press(bass, C4, LOUD), press(bass, Played::OneAtATime(BASS), 1));
        let kick = Pad::Kick.pitch();
        assert_eq!(sequence.press(drums, kick, LOUD), Some(Press { pitch: kick, ..press(drums, Played::Hit(Pad::Kick), 2).unwrap() }));
    }

    #[test]
    fn a_key_on_a_drum_track_that_is_no_pad_or_on_a_track_the_sequence_does_not_list_plays_nothing() {
        let (sequence, [_, _, drums]) = synth_bass_and_drums();
        assert_eq!(sequence.press(drums, Pad::Kick.pitch() - 1, LOUD), None);
        assert_eq!(sequence.press(drums + 1, C4, LOUD), None);
        assert_eq!(Sequence::empty().press(0, C4, LOUD), None);
    }

    #[test]
    fn a_key_on_an_audio_track_plays_nothing_while_the_track_beside_it_plays() {
        let mut p = Project::new(120.0, saw_core::TimeSignature::new(4, 4));
        let synth = p.add_track_playing("Synth", Sound::Synth).0;
        let audio = p.add_track_of_kind("Audio", saw_core::TrackKind::Audio).0;
        let sequence = Sequence::from_project(&p, SAMPLE_RATE);

        assert_eq!(sequence.press(audio, C4, LOUD), None);
        assert!(sequence.press(synth, C4, LOUD).is_some());
    }

    #[test]
    fn a_key_glides_by_its_own_tracks_glide_time() {
        let (mut sequence, [synth, bass, _]) = synth_bass_and_drums();
        for sound in sequence.sounds.iter_mut().filter(|sound| sound.track == bass) {
            sound.glide_frames = A_SLOW_GLIDE;
        }
        assert_eq!(sequence.press(bass, C4, LOUD).map(|press| press.glide_frames), Some(A_SLOW_GLIDE));
        assert_eq!(sequence.press(synth, C4, LOUD).map(|press| press.glide_frames), Some(A_GLIDE_AT_REST));
    }

    #[test]
    fn a_tracks_notes_and_keys_are_voiced_with_its_own_settings_and_the_other_tracks_with_theirs() {
        const A_BAR: u64 = 4 * PPQ;
        let mut p = Project::new(120.0, saw_core::TimeSignature::new(4, 4));
        p.set_loop(0, A_BAR);
        let [synth, other] = [0, 1].map(|_| p.add_track_playing("Track", Sound::Synth));
        for track in [synth, other] {
            let clip = p.add_clip(Clip::midi(A_BAR, vec![Note::new(C4, 0, A_BAR, LOUD)]));
            p.place_clip(track, clip, 0);
        }
        let darker = SoundSettings { settled_cutoff_hz: 600.0, ..SYNTH };
        p.apply(saw_core::Command::SetSoundSettings { track: synth, settings: Some(darker) }).unwrap();

        let sequence = Sequence::from_project(&p, SAMPLE_RATE);

        let played_on = |track: TrackId| sequence.notes.iter().find(|n| n.key.track == track.0).map(|n| n.played);
        assert_eq!(played_on(synth), Some(Played::Held(darker)));
        assert_eq!(played_on(other), Some(Played::Held(SYNTH)));
        assert_eq!(sequence.press(synth.0, C4, LOUD).map(|press| press.played), Some(Played::Held(darker)));
        assert_eq!(sequence.press(other.0, C4, LOUD).map(|press| press.played), Some(Played::Held(SYNTH)));
    }

    const BPM_OF_25_FRAMES_A_TICK: f64 = 120.0;
    const BPM_OF_50_FRAMES_A_TICK: f64 = 60.0;

    fn at(tempo_bpm: f64) -> Sequence {
        Sequence { clock: Some(FrameClock::new(tempo_bpm, SAMPLE_RATE)), ..Sequence::empty() }
    }

    #[test]
    fn a_frame_is_carried_to_the_same_tick_at_a_new_tempo_and_kept_from_an_empty_sequence() {
        assert_eq!(at(BPM_OF_50_FRAMES_A_TICK).carried_from(&at(BPM_OF_25_FRAMES_A_TICK), 1_000), 2_000);
        assert_eq!(at(BPM_OF_25_FRAMES_A_TICK).carried_from(&at(BPM_OF_25_FRAMES_A_TICK), 1_001), 1_001);
        assert_eq!(at(BPM_OF_50_FRAMES_A_TICK).carried_from(&Sequence::empty(), 1_001), 1_001);
    }

    #[test]
    fn an_empty_sequence_puts_every_frame_at_tick_zero() {
        assert_eq!(Sequence::empty().tick_at(123_456), 0);
        assert_eq!(at(BPM_OF_25_FRAMES_A_TICK).tick_at(1_249), 49);
    }
}

use std::collections::HashMap;

use midly::num::{u4, u7, u15, u24, u28};
use midly::{Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};

use crate::{HeardNote, Lyric, PPQ, Project, TimeSignature, TimelineNote, Track, TrackId};

const MICROSECONDS_A_MINUTE: f64 = 60_000_000.0;
const MIDI_CLOCKS_A_QUARTER: u8 = 24;
const THIRTY_SECONDS_A_QUARTER: u8 = 8;
const DRUM_CHANNEL: u8 = 9;
const PITCHED_CHANNELS: [u8; 15] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15];
const RELEASE_VELOCITY: u8 = 0;
const QUIETEST_NOTE_ON: u8 = 1;

type Timed<'a> = (u64, TrackEventKind<'a>);
type EdgeEvent<'a> = (u64, Edge, TrackEventKind<'a>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Edge {
    Release,
    Strike,
}

pub fn midi_file(project: &Project, name: &str) -> Vec<u8> {
    let instruments: Vec<&Track> = project.tracks().iter().filter(|track| track.takes_notes()).collect();
    let played: Vec<Vec<Sounding>> = instruments.iter().map(|track| played_through(project.heard_notes_on(track), project.length_ticks())).collect();
    let tracks = std::iter::once(conductor(project, name))
        .chain(instruments.iter().zip(&played).zip(channels_of(&instruments)).map(|((track, soundings), channel)| instrument(track, soundings, channel)))
        .map(in_deltas)
        .collect();
    written(Format::Parallel, tracks)
}

pub fn track_midi_file(project: &Project, track: TrackId) -> Option<Vec<u8>> {
    let track = project.tracks().iter().find(|there| there.id == track).filter(|track| track.takes_notes())?;
    let soundings = played_through(project.heard_notes_on(track), project.length_ticks());
    let channel = channels_of(&[track])[0];
    let mut events = song_start(project, &track.name);
    events.extend(note_events(&soundings, channel));
    events.push((project.length_ticks(), meta(MetaMessage::EndOfTrack)));
    Some(written(Format::SingleTrack, vec![in_deltas(events)]))
}

fn written(format: Format, tracks: Vec<Vec<TrackEvent<'_>>>) -> Vec<u8> {
    let smf = Smf { header: Header::new(format, Timing::Metrical(u15::new(PPQ as u16))), tracks };
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes).expect("writing to memory cannot fail");
    bytes
}

fn song_start<'a>(project: &Project, name: &'a str) -> Vec<Timed<'a>> {
    vec![
        (0, meta(MetaMessage::TrackName(name.as_bytes()))),
        (0, meta(MetaMessage::Tempo(u24::new(microseconds_a_quarter(project.tempo_bpm()))))),
        (0, meta(time_signature(project.time_signature()))),
    ]
}

fn conductor<'a>(project: &Project, name: &'a str) -> Vec<Timed<'a>> {
    let mut events = song_start(project, name);
    events.push((project.length_ticks(), meta(MetaMessage::EndOfTrack)));
    events
}

fn microseconds_a_quarter(bpm: f64) -> u32 {
    (MICROSECONDS_A_MINUTE / bpm).round() as u32
}

fn time_signature<'a>(signature: TimeSignature) -> MetaMessage<'a> {
    MetaMessage::TimeSignature(
        signature.numerator,
        signature.denominator.trailing_zeros() as u8,
        MIDI_CLOCKS_A_QUARTER * 4 / signature.denominator,
        THIRTY_SECONDS_A_QUARTER,
    )
}

fn channels_of(instruments: &[&Track]) -> Vec<u8> {
    instruments
        .iter()
        .scan(0, |pitched_so_far, track| {
            if track.sound().is_some_and(|sound| sound.is_kit()) {
                return Some(DRUM_CHANNEL);
            }
            let channel = PITCHED_CHANNELS[*pitched_so_far % PITCHED_CHANNELS.len()];
            *pitched_so_far += 1;
            Some(channel)
        })
        .collect()
}

fn instrument<'a>(track: &'a Track, soundings: &'a [Sounding], channel: u8) -> Vec<Timed<'a>> {
    let notes = note_events(soundings, channel);
    let end = notes.last().map_or(0, |(tick, _)| *tick);
    std::iter::once((0, meta(MetaMessage::TrackName(track.name.as_bytes()))))
        .chain(notes)
        .chain(std::iter::once((end, meta(MetaMessage::EndOfTrack))))
        .collect()
}

fn note_events(soundings: &[Sounding], channel: u8) -> Vec<Timed<'_>> {
    let mut notes: Vec<EdgeEvent<'_>> = soundings.iter().flat_map(|sounding| events_of(sounding, channel)).collect();
    notes.sort_by_key(|(tick, edge, _)| (*tick, *edge));
    notes.into_iter().map(|(tick, _, kind)| (tick, kind)).collect()
}

#[derive(Debug, Clone, Copy)]
struct Sounding {
    pitch: u8,
    on: u64,
    off: u64,
    velocity: u8,
    lyric: Lyric,
}

impl Sounding {
    fn stopped_by(note: &TimelineNote, project_end: u64) -> Self {
        Sounding {
            pitch: note.pitch,
            on: note.start_tick,
            off: (note.start_tick + note.duration_ticks).min(project_end),
            velocity: note.velocity.max(QUIETEST_NOTE_ON),
            lyric: note.lyric,
        }
    }

    fn length(&self) -> u64 {
        self.off.saturating_sub(self.on)
    }

    fn sounds(&self) -> bool {
        self.length() > 0
    }
}

fn played_through(heard: impl Iterator<Item = HeardNote>, project_end: u64) -> Vec<Sounding> {
    let mut soundings: Vec<Sounding> = heard.map(|heard| Sounding::stopped_by(&heard.note, project_end)).filter(Sounding::sounds).collect();
    soundings.sort_by_key(|sounding| (sounding.on, sounding.length(), sounding.velocity));
    let mut held: HashMap<u8, usize> = HashMap::new();
    for place in 0..soundings.len() {
        let struck = soundings[place];
        if let Some(&holding) = held.get(&struck.pitch) {
            soundings[holding].off = soundings[holding].off.min(struck.on);
            if !soundings[holding].sounds() && struck.lyric.is_none() {
                soundings[place].lyric = soundings[holding].lyric;
            }
        }
        held.insert(struck.pitch, place);
    }
    soundings.retain(Sounding::sounds);
    soundings
}

fn events_of(sounding: &Sounding, channel: u8) -> Vec<EdgeEvent<'_>> {
    lyric_of(sounding).into_iter().chain([strike(*sounding, channel), release(*sounding, channel)]).collect()
}

fn lyric_of(sounding: &Sounding) -> Option<EdgeEvent<'_>> {
    sounding.lyric.is_sung().then(|| (sounding.on, Edge::Strike, meta(MetaMessage::Lyric(sounding.lyric.as_str().as_bytes()))))
}

fn strike<'a>(sounding: Sounding, channel: u8) -> EdgeEvent<'a> {
    let message = MidiMessage::NoteOn { key: u7::new(sounding.pitch), vel: u7::new(sounding.velocity) };
    (sounding.on, Edge::Strike, on_channel(channel, message))
}

fn release<'a>(sounding: Sounding, channel: u8) -> EdgeEvent<'a> {
    let message = MidiMessage::NoteOff { key: u7::new(sounding.pitch), vel: u7::new(RELEASE_VELOCITY) };
    (sounding.off, Edge::Release, on_channel(channel, message))
}

fn on_channel<'a>(channel: u8, message: MidiMessage) -> TrackEventKind<'a> {
    TrackEventKind::Midi { channel: u4::new(channel), message }
}

fn meta(message: MetaMessage<'_>) -> TrackEventKind<'_> {
    TrackEventKind::Meta(message)
}

fn in_deltas(events: Vec<Timed<'_>>) -> Vec<TrackEvent<'_>> {
    events
        .into_iter()
        .scan(0u64, |previous, (tick, kind)| {
            let delta = tick - *previous;
            *previous = tick;
            Some(TrackEvent { delta: u28::new(delta as u32), kind })
        })
        .collect()
}

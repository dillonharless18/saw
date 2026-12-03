use midly::num::{u4, u7, u15, u24, u28};
use midly::{Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};

use crate::{PPQ, Project, TimeSignature, TimelineNote, Track};

const MICROSECONDS_A_MINUTE: f64 = 60_000_000.0;
const MIDI_CLOCKS_A_QUARTER: u8 = 24;
const THIRTY_SECONDS_A_QUARTER: u8 = 8;
const FIRST_CHANNEL: u8 = 0;
const RELEASE_VELOCITY: u8 = 0;

type Timed<'a> = (u64, TrackEventKind<'a>);

pub fn midi_file(project: &Project, name: &str) -> Vec<u8> {
    let tracks = std::iter::once(conductor(project, name))
        .chain(project.tracks().iter().filter(|track| track.takes_notes()).map(|track| instrument(project, track)))
        .map(in_deltas)
        .collect();
    let smf = Smf { header: Header::new(Format::Parallel, Timing::Metrical(u15::new(PPQ as u16))), tracks };
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes).expect("writing to memory cannot fail");
    bytes
}

fn conductor<'a>(project: &Project, name: &'a str) -> Vec<Timed<'a>> {
    vec![
        (0, meta(MetaMessage::TrackName(name.as_bytes()))),
        (0, meta(MetaMessage::Tempo(u24::new(microseconds_a_quarter(project.tempo_bpm()))))),
        (0, meta(time_signature(project.time_signature()))),
        (project.length_ticks(), meta(MetaMessage::EndOfTrack)),
    ]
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

fn instrument<'a>(project: &Project, track: &'a Track) -> Vec<Timed<'a>> {
    let mut notes: Vec<Timed<'a>> = project.heard_notes_on(track).map(|heard| Sounding::from(&heard.note)).flat_map(events_of).collect();
    notes.sort_by_key(|(tick, _)| *tick);
    let end = notes.last().map_or(0, |(tick, _)| *tick);
    std::iter::once((0, meta(MetaMessage::TrackName(track.name.as_bytes()))))
        .chain(notes)
        .chain(std::iter::once((end, meta(MetaMessage::EndOfTrack))))
        .collect()
}

struct Sounding {
    pitch: u8,
    on: u64,
    off: u64,
    velocity: u8,
}

impl From<&TimelineNote> for Sounding {
    fn from(note: &TimelineNote) -> Self {
        Sounding { pitch: note.pitch, on: note.start_tick, off: note.start_tick + note.duration_ticks, velocity: note.velocity }
    }
}

fn events_of<'a>(sounding: Sounding) -> [Timed<'a>; 2] {
    let key = u7::new(sounding.pitch);
    [
        (sounding.on, on_first_channel(MidiMessage::NoteOn { key, vel: u7::new(sounding.velocity) })),
        (sounding.off, on_first_channel(MidiMessage::NoteOff { key, vel: u7::new(RELEASE_VELOCITY) })),
    ]
}

fn on_first_channel<'a>(message: MidiMessage) -> TrackEventKind<'a> {
    TrackEventKind::Midi { channel: u4::new(FIRST_CHANNEL), message }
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

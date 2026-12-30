use crate::common;

use common::{BAR, C4, E4, G4, QUARTER, four_four_bars_long, quarter_note};
use midly::{Format, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};
use saw_core::{Clip, ClipPlacement, Lyric, Note, PADS, Project, Sound, TimeSignature, TrackId, TrackKind, TrackSetting, midi_file, track_midi_file};

const PROJECT_NAME: &str = "Night Drive";
const BARS: u32 = 8;
const PROJECT_END: u64 = BARS as u64 * BAR;
const HALF: u64 = 2 * QUARTER;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Played {
    pitch: u8,
    on_tick: u64,
    off_tick: u64,
    velocity: u8,
}

fn played(pitch: u8, on_tick: u64, length: u64, velocity: u8) -> Played {
    Played { pitch, on_tick, off_tick: on_tick + length, velocity }
}

fn written(project: &Project) -> Vec<u8> {
    midi_file(project, PROJECT_NAME)
}

fn read(bytes: &[u8]) -> Smf<'_> {
    Smf::parse(bytes).expect("the file reads back as a Standard MIDI File")
}

fn timed<'a>(track: &'a [TrackEvent<'a>]) -> impl Iterator<Item = (u64, TrackEventKind<'a>)> + 'a {
    track.iter().scan(0u64, |tick, event| {
        *tick += u64::from(event.delta.as_int());
        Some((*tick, event.kind))
    })
}

fn metas<'a>(track: &'a [TrackEvent<'a>]) -> Vec<(u64, MetaMessage<'a>)> {
    timed(track)
        .filter_map(|(tick, kind)| match kind {
            TrackEventKind::Meta(meta) => Some((tick, meta)),
            _ => None,
        })
        .collect()
}

fn name_of(track: &[TrackEvent]) -> String {
    metas(track)
        .into_iter()
        .find_map(|(_, meta)| match meta {
            MetaMessage::TrackName(name) => Some(String::from_utf8_lossy(name).into_owned()),
            _ => None,
        })
        .expect("every track is named")
}

fn notes_in(track: &[TrackEvent]) -> Vec<Played> {
    let mut held: Vec<(u8, u64, u8)> = Vec::new();
    let mut notes = Vec::new();
    for (tick, kind) in timed(track) {
        let TrackEventKind::Midi { message, .. } = kind else { continue };
        match message {
            MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => held.push((key.as_int(), tick, vel.as_int())),
            MidiMessage::NoteOn { key, .. } | MidiMessage::NoteOff { key, .. } => {
                let at = held.iter().position(|(pitch, ..)| *pitch == key.as_int()).expect("a note-off ends a held note");
                let (pitch, on_tick, velocity) = held.remove(at);
                notes.push(Played { pitch, on_tick, off_tick: tick, velocity });
            }
            _ => {}
        }
    }
    assert!(held.is_empty(), "every note is ended");
    notes.sort_by_key(|note| (note.on_tick, note.pitch));
    notes
}

fn channels_in(track: &[TrackEvent]) -> Vec<u8> {
    let mut channels: Vec<u8> = timed(track)
        .filter_map(|(_, kind)| match kind {
            TrackEventKind::Midi { channel, .. } => Some(channel.as_int() + 1),
            _ => None,
        })
        .collect();
    channels.dedup();
    channels
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sent {
    On(u8),
    Off(u8),
}

fn sent_in(track: &[TrackEvent]) -> Vec<(u64, Sent)> {
    timed(track)
        .filter_map(|(tick, kind)| match kind {
            TrackEventKind::Midi { message: MidiMessage::NoteOn { key, vel }, .. } if vel.as_int() > 0 => Some((tick, Sent::On(key.as_int()))),
            TrackEventKind::Midi { message: MidiMessage::NoteOn { key, .. } | MidiMessage::NoteOff { key, .. }, .. } => Some((tick, Sent::Off(key.as_int()))),
            _ => None,
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Sung {
    tick: u64,
    lyric: String,
    pitch: u8,
}

fn sung(tick: u64, lyric: &str, pitch: u8) -> Sung {
    Sung { tick, lyric: lyric.to_string(), pitch }
}

fn sung_in(track: &[TrackEvent]) -> Vec<Sung> {
    let events: Vec<(u64, TrackEventKind)> = timed(track).collect();
    events
        .iter()
        .enumerate()
        .filter_map(|(place, (tick, kind))| match kind {
            TrackEventKind::Meta(MetaMessage::Lyric(text)) => {
                let lyric = String::from_utf8(text.to_vec()).expect("a lyric is written as UTF-8");
                let pitch = match events.get(place + 1) {
                    Some((next_tick, TrackEventKind::Midi { message: MidiMessage::NoteOn { key, vel }, .. })) if next_tick == tick && vel.as_int() > 0 => key.as_int(),
                    next => panic!("the lyric {lyric:?} at {tick} is followed by {next:?}, not its note-on"),
                };
                Some(Sung { tick: *tick, lyric, pitch })
            }
            _ => None,
        })
        .collect()
}

fn sung_note(pitch: u8, start: u64, length: u64, lyric: &str) -> Note {
    Note::new(pitch, start, length, 100).sung(Lyric::new(lyric).unwrap())
}

fn instrument_tracks<'a>(smf: &'a Smf<'a>) -> &'a [Vec<TrackEvent<'a>>] {
    &smf.tracks[1..]
}

fn project_at(bpm: f64, numerator: u8, denominator: u8) -> Project {
    Project::new(bpm, TimeSignature::new(numerator, denominator))
}

fn tempo_of(project: &Project) -> u32 {
    let bytes = written(project);
    let smf = read(&bytes);
    metas(&smf.tracks[0])
        .into_iter()
        .find_map(|(tick, meta)| match meta {
            MetaMessage::Tempo(micros) if tick == 0 => Some(micros.as_int()),
            _ => None,
        })
        .expect("the first track sets the tempo at the start")
}

fn time_signature_of(project: &Project) -> (u8, u8, u8, u8) {
    let bytes = written(project);
    let smf = read(&bytes);
    metas(&smf.tracks[0])
        .into_iter()
        .find_map(|(tick, meta)| match meta {
            MetaMessage::TimeSignature(numerator, power_of_two, clocks, thirty_seconds) if tick == 0 => Some((numerator, power_of_two, clocks, thirty_seconds)),
            _ => None,
        })
        .expect("the first track sets the time signature at the start")
}

fn place(project: &mut Project, track: TrackId, length: u64, notes: Vec<Note>, at: u64) {
    let clip = project.add_clip(Clip::midi(length, notes));
    project.place_clip(track, clip, at);
}

#[test]
fn the_file_is_format_1_at_960_ticks_a_quarter_with_the_first_track_named_after_the_project() {
    let bytes = written(&four_four_bars_long(BARS));
    let smf = read(&bytes);

    assert_eq!(smf.header.format, Format::Parallel);
    assert_eq!(smf.header.timing, Timing::Metrical(960.into()));
    assert_eq!(name_of(&smf.tracks[0]), PROJECT_NAME);
}

#[test]
fn the_tempo_is_written_to_the_microsecond_a_quarter_note() {
    assert_eq!(tempo_of(&project_at(120.0, 4, 4)), 500_000);
    assert_eq!(tempo_of(&project_at(97.5, 4, 4)), 615_385);
}

#[test]
fn the_time_signature_stores_its_denominator_as_a_power_of_two_and_clicks_on_the_beat() {
    assert_eq!(time_signature_of(&project_at(120.0, 4, 4)), (4, 2, 24, 8));
    assert_eq!(time_signature_of(&project_at(120.0, 3, 4)), (3, 2, 24, 8));
    assert_eq!(time_signature_of(&project_at(120.0, 6, 8)), (6, 3, 12, 8));
    assert_eq!(time_signature_of(&project_at(120.0, 2, 2)), (2, 1, 48, 8));
    assert_eq!(time_signature_of(&project_at(120.0, 7, 16)), (7, 4, 6, 8));
}

#[test]
fn a_song_whose_time_signature_was_changed_is_written_in_its_new_one() {
    let mut project = four_four_bars_long(BARS);
    project.apply(saw_core::Command::SetTimeSignature { time_signature: TimeSignature::new(6, 8) }).unwrap();
    assert_eq!(time_signature_of(&project), (6, 3, 12, 8));
}

#[test]
fn the_first_track_ends_at_the_projects_end() {
    let bytes = written(&four_four_bars_long(BARS));
    let smf = read(&bytes);

    assert_eq!(metas(&smf.tracks[0]).last(), Some(&(PROJECT_END, MetaMessage::EndOfTrack)));
}

#[test]
fn each_instrument_track_is_one_named_midi_track_in_order_with_its_notes_where_they_play() {
    let mut p = four_four_bars_long(BARS);
    let bass = p.add_track_playing("Bass", Sound::Bass);
    p.add_track_of_kind("Vocals", TrackKind::Audio);
    p.add_track("Pad");
    let keys = p.add_track("Keys");
    place(&mut p, bass, BAR, vec![Note::new(C4, 0, HALF, 90), Note::new(G4, HALF, QUARTER, 40)], BAR);
    place(&mut p, keys, BAR, vec![Note::new(E4, QUARTER, QUARTER, 127)], 3 * BAR);

    let bytes = written(&p);
    let smf = read(&bytes);
    let tracks = instrument_tracks(&smf);

    assert_eq!(tracks.iter().map(|t| name_of(t)).collect::<Vec<_>>(), ["Bass", "Pad", "Keys"]);
    assert_eq!(notes_in(&tracks[0]), [played(C4, BAR, HALF, 90), played(G4, BAR + HALF, QUARTER, 40)]);
    assert_eq!(notes_in(&tracks[1]), []);
    assert_eq!(notes_in(&tracks[2]), [played(E4, 3 * BAR + QUARTER, QUARTER, 127)]);
}

#[test]
fn a_bass_tracks_chords_and_overlaps_are_written_as_they_stand() {
    let mut p = four_four_bars_long(BARS);
    let bass = p.add_track_playing("Bass", Sound::Bass);
    place(&mut p, bass, BAR, vec![Note::new(C4, 0, HALF, 100), Note::new(E4, 0, HALF, 100), Note::new(G4, QUARTER, HALF, 100)], 0);

    let bytes = written(&p);
    let smf = read(&bytes);

    assert_eq!(notes_in(&instrument_tracks(&smf)[0]), [played(C4, 0, HALF, 100), played(E4, 0, HALF, 100), played(G4, QUARTER, HALF, 100)]);
}

#[test]
fn a_one_bar_clip_looping_to_bar_4_is_written_pass_by_pass() {
    let mut p = four_four_bars_long(BARS);
    let keys = p.add_track("Keys");
    let riff = p.add_clip(Clip::midi(BAR, vec![quarter_note(C4, 0), quarter_note(E4, 3 * QUARTER)]));
    p.place(keys, ClipPlacement::at(riff, 0).looping_over(4 * BAR));

    let bytes = written(&p);
    let smf = read(&bytes);

    let passes: Vec<Played> = (0..4).flat_map(|pass| [played(C4, pass * BAR, QUARTER, 100), played(E4, pass * BAR + 3 * QUARTER, QUARTER, 100)]).collect();
    assert_eq!(notes_in(&instrument_tracks(&smf)[0]), passes);
}

#[test]
fn a_muted_track_and_a_track_left_out_by_anothers_solo_are_both_written() {
    let mut p = four_four_bars_long(BARS);
    let muted = p.add_track("Muted");
    let soloed = p.add_track("Soloed");
    let silenced = p.add_track("Silenced");
    for track in [muted, soloed, silenced] {
        place(&mut p, track, BAR, vec![quarter_note(C4, 0)], 0);
    }
    p.set_track_setting(muted, TrackSetting::Muted(true)).unwrap();
    p.set_track_setting(soloed, TrackSetting::Soloed(true)).unwrap();

    let bytes = written(&p);
    let smf = read(&bytes);
    let tracks = instrument_tracks(&smf);

    assert_eq!(tracks.iter().map(|t| name_of(t)).collect::<Vec<_>>(), ["Muted", "Soloed", "Silenced"]);
    assert!(tracks.iter().all(|t| notes_in(t) == [played(C4, 0, QUARTER, 100)]));
}

const DRUM_CHANNEL: u8 = 10;
const KICK: u8 = 36;
const RIM: u8 = 37;
const SNARE: u8 = 38;
const CLAP: u8 = 39;
const CLOSED_HAT: u8 = 42;
const LOW_TOM: u8 = 45;
const OPEN_HAT: u8 = 46;
const MID_TOM: u8 = 47;
const CRASH: u8 = 49;
const HIGH_TOM: u8 = 50;
const RIDE: u8 = 51;
const CHINA: u8 = 52;
const TAMBOURINE: u8 = 54;
const SPLASH: u8 = 55;
const COWBELL: u8 = 56;
const HIGH_BONGO: u8 = 60;
const LOW_BONGO: u8 = 61;
const HIGH_CONGA: u8 = 63;
const LOW_CONGA: u8 = 64;
const HIGH_TIMBALE: u8 = 65;
const LOW_TIMBALE: u8 = 66;
const MARACAS_PLAYED_BY_THE_SHAKER: u8 = 70;
const CLAVES: u8 = 75;

#[test]
fn a_drum_tracks_hits_are_on_channel_10_at_their_general_midi_notes() {
    let mut p = four_four_bars_long(BARS);
    let drums = p.add_track_playing("Drums", Sound::DrumKit);
    let hits = PADS.iter().enumerate().map(|(step, pad)| quarter_note(pad.pitch(), step as u64 * QUARTER)).collect();
    place(&mut p, drums, 6 * BAR, hits, 0);

    let bytes = written(&p);
    let smf = read(&bytes);
    let track = &instrument_tracks(&smf)[0];

    assert_eq!(channels_in(track), [DRUM_CHANNEL]);
    let mut pitches: Vec<u8> = notes_in(track).iter().map(|note| note.pitch).collect();
    pitches.sort();
    assert_eq!(
        pitches,
        [
            KICK, RIM, SNARE, CLAP, CLOSED_HAT, LOW_TOM, OPEN_HAT, MID_TOM, CRASH, HIGH_TOM, RIDE, CHINA, TAMBOURINE, SPLASH, COWBELL, HIGH_BONGO, LOW_BONGO, HIGH_CONGA, LOW_CONGA,
            HIGH_TIMBALE, LOW_TIMBALE, MARACAS_PLAYED_BY_THE_SHAKER, CLAVES
        ]
    );
}

#[test]
fn pitched_tracks_take_channels_in_order_skipping_10_and_going_round_after_16() {
    let mut p = four_four_bars_long(BARS);
    let drums = p.add_track_playing("Drums", Sound::DrumKit);
    place(&mut p, drums, BAR, vec![quarter_note(KICK, 0)], 0);
    for number in 1..=17 {
        let track = p.add_track(&format!("Keys {number}"));
        place(&mut p, track, BAR, vec![quarter_note(C4, 0)], 0);
    }

    let bytes = written(&p);
    let smf = read(&bytes);
    let channels: Vec<Vec<u8>> = instrument_tracks(&smf).iter().map(|track| channels_in(track)).collect();

    let pitched = [1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 13, 14, 15, 16, 1, 2];
    let expected: Vec<Vec<u8>> = std::iter::once(DRUM_CHANNEL).chain(pitched).map(|channel| vec![channel]).collect();
    assert_eq!(channels, expected);
}

#[test]
fn a_note_ringing_past_its_clips_end_keeps_its_full_length() {
    let mut p = four_four_bars_long(BARS);
    let keys = p.add_track("Keys");
    place(&mut p, keys, BAR, vec![Note::new(C4, 3 * QUARTER, 2 * BAR, 100)], 0);

    let bytes = written(&p);
    let smf = read(&bytes);

    assert_eq!(notes_in(&instrument_tracks(&smf)[0]), [played(C4, 3 * QUARTER, 2 * BAR, 100)]);
}

#[test]
fn a_note_starting_past_the_projects_end_is_left_out_and_one_crossing_it_stops_there() {
    let mut p = four_four_bars_long(BARS);
    let keys = p.add_track("Keys");
    place(&mut p, keys, 2 * BAR, vec![Note::new(C4, 0, BAR + HALF, 100), Note::new(E4, BAR, QUARTER, 100)], PROJECT_END - BAR + HALF);

    let bytes = written(&p);
    let smf = read(&bytes);

    let start = PROJECT_END - BAR + HALF;
    assert_eq!(notes_in(&instrument_tracks(&smf)[0]), [played(C4, start, PROJECT_END - start, 100)]);
}

#[test]
fn a_note_starting_while_its_pitch_is_held_ends_the_held_one_first() {
    let mut p = four_four_bars_long(BARS);
    let keys = p.add_track("Keys");
    place(&mut p, keys, BAR, vec![Note::new(C4, 0, HALF, 90), Note::new(C4, QUARTER, HALF, 70)], 0);

    let bytes = written(&p);
    let smf = read(&bytes);
    let track = &instrument_tracks(&smf)[0];

    assert_eq!(sent_in(track), [(0, Sent::On(C4)), (QUARTER, Sent::Off(C4)), (QUARTER, Sent::On(C4)), (QUARTER + HALF, Sent::Off(C4))]);
    assert_eq!(notes_in(track), [played(C4, 0, QUARTER, 90), played(C4, QUARTER, HALF, 70)]);
}

#[test]
fn a_held_note_longer_than_the_one_starting_over_it_ends_there_and_is_not_ended_again() {
    let mut p = four_four_bars_long(BARS);
    let keys = p.add_track("Keys");
    place(&mut p, keys, BAR, vec![Note::new(C4, 0, BAR, 90), Note::new(C4, QUARTER, QUARTER, 70)], 0);

    let bytes = written(&p);
    let smf = read(&bytes);

    assert_eq!(sent_in(&instrument_tracks(&smf)[0]), [(0, Sent::On(C4)), (QUARTER, Sent::Off(C4)), (QUARTER, Sent::On(C4)), (HALF, Sent::Off(C4))]);
}

#[test]
fn two_notes_of_one_pitch_starting_together_are_written_once_at_the_longer_length() {
    let mut p = four_four_bars_long(BARS);
    let keys = p.add_track("Keys");
    place(&mut p, keys, BAR, vec![Note::new(C4, 0, HALF, 90), Note::new(C4, 0, QUARTER, 70)], 0);

    let bytes = written(&p);
    let smf = read(&bytes);

    assert_eq!(notes_in(&instrument_tracks(&smf)[0]), [played(C4, 0, HALF, 90)]);
}

#[test]
fn at_one_tick_note_offs_come_before_note_ons() {
    let mut p = four_four_bars_long(BARS);
    let keys = p.add_track("Keys");
    place(&mut p, keys, BAR, vec![Note::new(E4, QUARTER, QUARTER, 100), Note::new(C4, 0, QUARTER, 100)], 0);

    let bytes = written(&p);
    let smf = read(&bytes);

    assert_eq!(sent_in(&instrument_tracks(&smf)[0]), [(0, Sent::On(C4)), (QUARTER, Sent::Off(C4)), (QUARTER, Sent::On(E4)), (HALF, Sent::Off(E4))]);
}

#[test]
fn a_note_of_no_length_is_left_out() {
    let mut p = four_four_bars_long(BARS);
    let keys = p.add_track("Keys");
    place(&mut p, keys, BAR, vec![Note::new(C4, 0, 0, 100), Note::new(E4, 0, QUARTER, 100)], 0);

    let bytes = written(&p);
    let smf = read(&bytes);

    assert_eq!(notes_in(&instrument_tracks(&smf)[0]), [played(E4, 0, QUARTER, 100)]);
}

#[test]
fn a_velocity_0_note_is_written_at_velocity_1() {
    let mut p = four_four_bars_long(BARS);
    let keys = p.add_track("Keys");
    place(&mut p, keys, BAR, vec![Note::new(C4, 0, QUARTER, 0)], 0);

    let bytes = written(&p);
    let smf = read(&bytes);

    assert_eq!(notes_in(&instrument_tracks(&smf)[0]), [played(C4, 0, QUARTER, 1)]);
}

#[test]
fn a_note_of_no_length_does_not_end_its_pitch_held_over_it() {
    let mut p = four_four_bars_long(BARS);
    let keys = p.add_track("Keys");
    place(&mut p, keys, BAR, vec![Note::new(C4, 0, HALF, 100), Note::new(C4, QUARTER, 0, 100)], 0);

    let bytes = written(&p);
    let smf = read(&bytes);

    assert_eq!(notes_in(&instrument_tracks(&smf)[0]), [played(C4, 0, HALF, 100)]);
}

#[test]
fn a_note_with_a_lyric_has_a_lyric_event_at_its_start_just_before_its_note_on() {
    let mut p = four_four_bars_long(BARS);
    let voice = p.add_track("Voice");
    place(&mut p, voice, BAR, vec![sung_note(C4, 0, QUARTER, "twin"), sung_note(C4, QUARTER, QUARTER, "kle"), Note::new(G4, HALF, QUARTER, 100)], 0);

    let bytes = written(&p);
    let smf = read(&bytes);

    assert_eq!(sung_in(&instrument_tracks(&smf)[0]), [sung(0, "twin", C4), sung(QUARTER, "kle", C4)]);
}

#[test]
fn a_track_with_no_lyrics_has_no_lyric_events() {
    let mut p = four_four_bars_long(BARS);
    let keys = p.add_track("Keys");
    place(&mut p, keys, BAR, vec![quarter_note(C4, 0), quarter_note(E4, QUARTER)], 0);

    let bytes = written(&p);
    let smf = read(&bytes);

    assert_eq!(sung_in(&instrument_tracks(&smf)[0]), []);
}

#[test]
fn a_looping_clips_lyrics_are_written_on_every_pass() {
    let mut p = four_four_bars_long(BARS);
    let voice = p.add_track("Voice");
    let line = p.add_clip(Clip::midi(BAR, vec![sung_note(C4, 0, QUARTER, "la"), sung_note(E4, HALF, QUARTER, "di")]));
    p.place(voice, ClipPlacement::at(line, 0).looping_over(3 * BAR));

    let bytes = written(&p);
    let smf = read(&bytes);

    let passes: Vec<Sung> = (0..3).flat_map(|pass| [sung(pass * BAR, "la", C4), sung(pass * BAR + HALF, "di", E4)]).collect();
    assert_eq!(sung_in(&instrument_tracks(&smf)[0]), passes);
}

#[test]
fn in_a_chord_each_notes_lyric_comes_just_before_its_own_note_on() {
    let mut p = four_four_bars_long(BARS);
    let voices = p.add_track("Voices");
    place(&mut p, voices, BAR, vec![sung_note(G4, 0, QUARTER, "ah"), sung_note(C4, 0, QUARTER, "oh"), Note::new(E4, 0, QUARTER, 100)], 0);

    let bytes = written(&p);
    let smf = read(&bytes);

    let mut lyrics = sung_in(&instrument_tracks(&smf)[0]);
    lyrics.sort_by_key(|sung| sung.pitch);
    assert_eq!(lyrics, [sung(0, "oh", C4), sung(0, "ah", G4)]);
}

#[test]
fn a_lyric_starting_where_another_note_ends_comes_after_that_note_off() {
    let mut p = four_four_bars_long(BARS);
    let voice = p.add_track("Voice");
    place(&mut p, voice, BAR, vec![sung_note(C4, 0, QUARTER, "twin"), sung_note(E4, QUARTER, QUARTER, "kle")], 0);

    let bytes = written(&p);
    let smf = read(&bytes);

    let at_the_join: Vec<String> = timed(&instrument_tracks(&smf)[0])
        .filter(|(tick, _)| *tick == QUARTER)
        .map(|(_, kind)| match kind {
            TrackEventKind::Meta(MetaMessage::Lyric(text)) => format!("lyric {}", String::from_utf8_lossy(text)),
            TrackEventKind::Midi { message: MidiMessage::NoteOn { key, .. }, .. } => format!("on {key}"),
            TrackEventKind::Midi { message: MidiMessage::NoteOff { key, .. }, .. } => format!("off {key}"),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(at_the_join, [format!("off {C4}"), "lyric kle".to_string(), format!("on {E4}")]);
}

#[test]
fn two_notes_of_one_pitch_starting_together_are_written_with_the_kept_notes_lyric_or_else_the_dropped_ones() {
    let mut p = four_four_bars_long(BARS);
    let voice = p.add_track("Voice");
    place(&mut p, voice, BAR, vec![Note::new(C4, 0, HALF, 90), sung_note(C4, 0, QUARTER, "star")], 0);
    place(&mut p, voice, BAR, vec![sung_note(E4, 0, HALF, "how"), sung_note(E4, 0, QUARTER, "I")], BAR);

    let bytes = written(&p);
    let smf = read(&bytes);

    assert_eq!(sung_in(&instrument_tracks(&smf)[0]), [sung(0, "star", C4), sung(BAR, "how", E4)]);
}

#[test]
fn a_dropped_notes_lyric_is_dropped_with_it() {
    let mut p = four_four_bars_long(BARS);
    let voice = p.add_track("Voice");
    place(&mut p, voice, BAR, vec![sung_note(C4, 0, 0, "gone"), sung_note(E4, 0, QUARTER, "kept")], 0);
    place(&mut p, voice, BAR, vec![sung_note(G4, 0, QUARTER, "late")], PROJECT_END);

    let bytes = written(&p);
    let smf = read(&bytes);

    assert_eq!(sung_in(&instrument_tracks(&smf)[0]), [sung(0, "kept", E4)]);
}

#[test]
fn a_lyric_in_any_script_is_written_as_its_utf8_bytes() {
    let mut p = four_four_bars_long(BARS);
    let voice = p.add_track("Voice");
    place(&mut p, voice, BAR, vec![sung_note(C4, 0, QUARTER, "きら")], 0);

    let bytes = written(&p);
    let smf = read(&bytes);

    let lyric_bytes: Vec<&[u8]> = metas(&instrument_tracks(&smf)[0])
        .into_iter()
        .filter_map(|(_, meta)| match meta {
            MetaMessage::Lyric(text) => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(lyric_bytes, ["きら".as_bytes()]);
}

fn one_track(project: &Project, track: TrackId) -> Vec<u8> {
    track_midi_file(project, track).expect("a track of notes makes a file")
}

fn first_at_the_start<'a, T>(track: &'a [TrackEvent<'a>], pick: impl Fn(MetaMessage<'a>) -> Option<T>) -> Option<T> {
    metas(track).into_iter().filter(|(tick, _)| *tick == 0).find_map(|(_, meta)| pick(meta))
}

#[test]
fn a_track_alone_is_one_midi_track_named_after_it_with_only_its_notes() {
    let mut p = four_four_bars_long(BARS);
    let bass = p.add_track_playing("Bass", Sound::Bass);
    let voice = p.add_track("Vocal Guide");
    place(&mut p, bass, BAR, vec![Note::new(C4, 0, HALF, 90)], 0);
    place(&mut p, voice, BAR, vec![Note::new(E4, QUARTER, QUARTER, 70), Note::new(G4, HALF, QUARTER, 80)], BAR);

    let bytes = one_track(&p, voice);
    let smf = read(&bytes);

    assert_eq!(smf.header.format, Format::SingleTrack);
    assert_eq!(smf.header.timing, Timing::Metrical(960.into()));
    assert_eq!(smf.tracks.len(), 1);
    assert_eq!(name_of(&smf.tracks[0]), "Vocal Guide");
    assert_eq!(notes_in(&smf.tracks[0]), [played(E4, BAR + QUARTER, QUARTER, 70), played(G4, BAR + HALF, QUARTER, 80)]);
    assert_eq!(metas(&smf.tracks[0]).last(), Some(&(PROJECT_END, MetaMessage::EndOfTrack)));
}

#[test]
fn a_track_alone_carries_the_songs_tempo_and_time_signature_from_the_start() {
    let mut p = project_at(97.5, 6, 8);
    let voice = p.add_track("Voice");

    let bytes = one_track(&p, voice);
    let smf = read(&bytes);

    let tempo = first_at_the_start(&smf.tracks[0], |meta| match meta {
        MetaMessage::Tempo(micros) => Some(micros.as_int()),
        _ => None,
    });
    let signature = first_at_the_start(&smf.tracks[0], |meta| match meta {
        MetaMessage::TimeSignature(numerator, power_of_two, clocks, thirty_seconds) => Some((numerator, power_of_two, clocks, thirty_seconds)),
        _ => None,
    });
    assert_eq!(tempo, Some(615_385));
    assert_eq!(signature, Some((6, 3, 12, 8)));
}

#[test]
fn a_track_alone_with_words_has_each_word_just_before_its_note_and_without_words_has_none() {
    let mut p = four_four_bars_long(BARS);
    let voice = p.add_track("Voice");
    let keys = p.add_track("Keys");
    place(&mut p, voice, BAR, vec![sung_note(C4, 0, QUARTER, "noth-"), sung_note(E4, QUARTER, QUARTER, "ing"), sung_note(G4, HALF, QUARTER, "corazón")], 0);
    place(&mut p, keys, BAR, vec![quarter_note(C4, 0), quarter_note(E4, QUARTER)], 0);

    let sung_voice = one_track(&p, voice);
    let plain_keys = one_track(&p, keys);

    assert_eq!(sung_in(&read(&sung_voice).tracks[0]), [sung(0, "noth-", C4), sung(QUARTER, "ing", E4), sung(HALF, "corazón", G4)]);
    assert_eq!(sung_in(&read(&plain_keys).tracks[0]), []);
}

#[test]
fn a_kit_alone_plays_on_channel_10_and_any_other_track_alone_on_channel_1() {
    let mut p = four_four_bars_long(BARS);
    let keys = p.add_track("Keys");
    let kit = p.add_track_playing("Drums", Sound::DrumKit);
    place(&mut p, keys, BAR, vec![quarter_note(C4, 0)], 0);
    place(&mut p, kit, BAR, vec![quarter_note(PADS[0].pitch(), 0)], 0);

    assert_eq!(channels_in(&read(&one_track(&p, kit)).tracks[0]), [10]);
    assert_eq!(channels_in(&read(&one_track(&p, keys)).tracks[0]), [1]);
}

#[test]
fn an_audio_track_or_a_track_not_in_the_song_makes_no_file() {
    let mut p = four_four_bars_long(BARS);
    let audio = p.add_track_of_kind("Vocals", TrackKind::Audio);

    assert_eq!(track_midi_file(&p, audio), None);
    assert_eq!(track_midi_file(&p, TrackId(999)), None);
}

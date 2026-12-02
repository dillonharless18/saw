mod common;

use common::{BAR, C4, E4, G4, QUARTER, four_four_bars_long, quarter_note};
use midly::{Format, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};
use saw_core::{Clip, ClipPlacement, Note, Project, Sound, TimeSignature, TrackId, TrackKind, TrackSetting, midi_file};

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

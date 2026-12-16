use std::sync::{Arc, Mutex};

use saw_core::{Project, Sound, TimeSignature, TrackId};
use saw_engine::{
    AudioProcessor, EngineHandle, FakeKeyboard, Instrument, KeysShowing, Keyboards, NoteEvent, Recorded, RecordedNote, RecordedNotes, Sequence, Stereo,
    create_engine, play_keys,
};

const NOTE_ON: u8 = 0x90;
const NOTE_OFF: u8 = 0x80;
const CONTROLLER: u8 = 0xB0;
const SUSTAIN_PEDAL: u8 = 64;
const DOWN: u8 = 127;
const UP: u8 = 0;

const C4: u8 = 60;
const E4: u8 = 64;
const FIRM: u8 = 100;
const SOFT: u8 = 40;
const RELEASE: u8 = 64;

const PEDAL_DOWN: [u8; 3] = [CONTROLLER, SUSTAIN_PEDAL, DOWN];
const PEDAL_UP: [u8; 3] = [CONTROLLER, SUSTAIN_PEDAL, UP];

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BLOCK_FRAMES: usize = 100;
const FRAMES_A_TICK: usize = 25;
const A_BLOCK_OF_TICKS: u64 = (BLOCK_FRAMES / FRAMES_A_TICK) as u64;
const BEAT: u64 = 960;
const BAR: u64 = 4 * BEAT;
const A_BEAT_OF_FRAMES: usize = SAMPLE_RATE as usize / 2;
const PAST_A_RELEASE: usize = SAMPLE_RATE as usize / 4;
const A_LISTEN: usize = SAMPLE_RATE as usize / 50;
const HEARD: f32 = 1e-3;
const PIANO: &str = "Piano";
const MOD_WHEEL: u8 = 1;
const HALF_WAY: u8 = 64;

fn key_down(pitch: u8, velocity: u8) -> [u8; 3] {
    [NOTE_ON, pitch, velocity]
}

fn key_up(pitch: u8) -> [u8; 3] {
    [NOTE_OFF, pitch, RELEASE]
}

struct Pianist {
    handle: EngineHandle,
    processor: AudioProcessor,
    keyboard: FakeKeyboard,
    keys: KeysShowing,
    _keyboards: Keyboards,
    recorded: RecordedNotes,
    track: TrackId,
}

impl Pianist {
    fn at(bars: u64) -> Pianist {
        let mut p = Project::new(120.0, TimeSignature::new(4, 4));
        p.set_loop(0, bars * BAR);
        let track = p.add_track_playing(PIANO, Sound::Synth);
        let (mut handle, processor) = create_engine(SAMPLE_RATE);
        let recorded = handle.take_recorded().expect("the recorded notes are handed out once");
        let keyboard = FakeKeyboard::named(&[PIANO]);
        let (keys, keyboards) = play_keys(keyboard.clone(), handle.take_live_keys().expect("the live keys are handed out once"));
        keys.show(Some(track));
        handle.load(Sequence::from_project(&p, SAMPLE_RATE));
        Pianist { handle, processor, keyboard, keys, _keyboards: keyboards, recorded, track }
    }

    fn recording(bars: u64) -> Pianist {
        let mut pianist = Pianist::at(bars);
        pianist.keys.record_onto(pianist.track);
        pianist.handle.record(pianist.track);
        pianist
    }

    fn plays(&mut self, bytes: [u8; 3]) -> &mut Self {
        self.keyboard.send(PIANO, &bytes);
        self
    }

    fn run(&mut self, frames: usize) -> f32 {
        let mut block = vec![0.0; BLOCK_FRAMES * CHANNELS];
        (0..frames / BLOCK_FRAMES).fold(0.0, |loudest, _| {
            self.processor.process(&mut block, CHANNELS);
            block.iter().fold(loudest, |loudest, sample| loudest.max(sample.abs()))
        })
    }

    fn loudest_after(&mut self, wait: usize) -> f32 {
        self.run(wait);
        self.run(A_LISTEN)
    }

    fn notes(&mut self) -> Vec<RecordedNote> {
        self.run(BLOCK_FRAMES);
        self.recorded
            .by_ref()
            .filter_map(|recorded| match recorded {
                Recorded::Note(note) => Some(note),
                _ => None,
            })
            .collect()
    }
}

fn note(track: TrackId, pitch: u8, velocity: u8, start_tick: u64, duration_ticks: u64) -> RecordedNote {
    RecordedNote { track, pitch, velocity, start_tick, duration_ticks }
}

#[test]
fn with_the_pedal_down_a_released_key_keeps_sounding_until_the_pedal_comes_up() {
    let mut pianist = Pianist::at(1);
    pianist.plays(PEDAL_DOWN).plays(key_down(C4, FIRM)).run(A_BEAT_OF_FRAMES);

    pianist.plays(key_up(C4));
    assert!(pianist.loudest_after(PAST_A_RELEASE) > HEARD, "the pedal holds it");

    pianist.plays(PEDAL_UP);
    assert_eq!(pianist.loudest_after(PAST_A_RELEASE), 0.0, "let go with the pedal");
}

#[test]
fn a_take_made_with_the_pedal_holds_each_notes_length_to_the_pedals_release() {
    let mut pianist = Pianist::recording(2);
    pianist.plays(PEDAL_DOWN).plays(key_down(C4, FIRM)).run(A_BEAT_OF_FRAMES);
    pianist.plays(key_up(C4)).plays(key_down(E4, SOFT)).run(A_BEAT_OF_FRAMES);
    pianist.plays(key_up(E4)).run(A_BEAT_OF_FRAMES);
    assert_eq!(pianist.notes(), vec![], "both are held by the pedal");

    pianist.plays(PEDAL_UP);

    let pedal_up_at = 3 * BEAT + A_BLOCK_OF_TICKS;
    assert_eq!(pianist.notes(), vec![note(pianist.track, C4, FIRM, 0, pedal_up_at), note(pianist.track, E4, SOFT, BEAT, pedal_up_at - BEAT)]);
}

#[test]
fn a_note_struck_again_while_the_pedal_holds_it_ends_the_held_one_and_starts_again() {
    let mut pianist = Pianist::recording(2);
    pianist.plays(PEDAL_DOWN).plays(key_down(C4, FIRM)).run(A_BEAT_OF_FRAMES);
    pianist.plays(key_up(C4)).run(A_BEAT_OF_FRAMES);

    pianist.plays(key_down(C4, SOFT));
    assert_eq!(pianist.notes(), vec![note(pianist.track, C4, FIRM, 0, 2 * BEAT)], "the held one ends where it is struck again");

    pianist.run(A_BEAT_OF_FRAMES - BLOCK_FRAMES);
    pianist.plays(key_up(C4)).plays(PEDAL_UP);
    assert_eq!(pianist.notes(), vec![note(pianist.track, C4, SOFT, 2 * BEAT, BEAT)], "and starts again, held to the pedal");
}

#[test]
fn stop_ends_a_note_the_pedal_holds_where_it_stops_and_it_sounds_on_until_the_pedal_comes_up() {
    let mut pianist = Pianist::recording(2);
    pianist.plays(PEDAL_DOWN).plays(key_down(C4, FIRM)).run(A_BEAT_OF_FRAMES);
    pianist.plays(key_up(C4)).run(A_BEAT_OF_FRAMES);

    pianist.handle.stop();

    assert_eq!(pianist.notes(), vec![note(pianist.track, C4, FIRM, 0, 2 * BEAT)]);
    assert!(pianist.loudest_after(PAST_A_RELEASE) > HEARD, "still held by the pedal after Stop");

    pianist.plays(PEDAL_UP);
    assert_eq!(pianist.notes(), vec![], "the pedal coming up after Stop adds no note");
    assert_eq!(pianist.loudest_after(PAST_A_RELEASE), 0.0, "let go with the pedal");
}

#[test]
fn the_cycles_end_ends_a_note_the_pedal_holds_and_starts_none_in_the_next_pass() {
    let mut pianist = Pianist::recording(1);
    pianist.run(3 * A_BEAT_OF_FRAMES);
    pianist.plays(PEDAL_DOWN).plays(key_down(C4, FIRM)).run(A_BEAT_OF_FRAMES / 2);
    pianist.plays(key_up(C4)).run(A_BEAT_OF_FRAMES);

    assert_eq!(pianist.notes(), vec![note(pianist.track, C4, FIRM, 3 * BEAT, BEAT)], "ended at the cycle's end");

    pianist.plays(PEDAL_UP);
    assert_eq!(pianist.notes(), vec![], "nothing in the next pass");
}

#[derive(Clone, Default)]
struct Heard(Arc<Mutex<Vec<NoteEvent>>>);

impl Instrument for Heard {
    fn hear(&mut self, _at: usize, event: NoteEvent) {
        self.0.lock().unwrap().push(event);
    }

    fn process(&mut self, out: &mut [Stereo]) {
        out.fill(Stereo::SILENCE);
    }

    fn reset(&mut self) {}

    fn latency_frames(&self) -> u32 {
        0
    }
}

#[test]
fn while_recording_a_plugin_track_its_plugin_hears_the_controllers_whichever_track_shows_and_the_take_keeps_only_the_notes() {
    let mut pianist = Pianist::recording(2);
    let heard = Heard::default();
    pianist.handle.play_through(pianist.track, Box::new(heard.clone()));
    pianist.keys.show(None);
    pianist.run(BLOCK_FRAMES);

    pianist.plays(key_down(C4, FIRM)).plays([CONTROLLER, MOD_WHEEL, HALF_WAY]).plays(PEDAL_DOWN).run(A_BEAT_OF_FRAMES);
    pianist.plays(key_up(C4)).plays(PEDAL_UP).run(BLOCK_FRAMES);

    assert_eq!(
        *heard.0.lock().unwrap(),
        vec![
            NoteEvent::On { pitch: C4, velocity: FIRM },
            NoteEvent::Control { controller: MOD_WHEEL, value: HALF_WAY },
            NoteEvent::Control { controller: SUSTAIN_PEDAL, value: DOWN },
            NoteEvent::Control { controller: SUSTAIN_PEDAL, value: UP },
            NoteEvent::Off { pitch: C4 },
        ]
    );
    let take = pianist.notes();
    assert_eq!(take.len(), 1, "{take:?}");
    assert_eq!((take[0].pitch, take[0].velocity, take[0].start_tick), (C4, FIRM, A_BLOCK_OF_TICKS));
}

use saw_core::{Project, Sound, TimeSignature, TrackId};
use saw_engine::{
    AudioProcessor, EngineHandle, FakeKeyboard, KeyEvent, KeysRouted, KeysShowing, Keyboards, Port, Recorded, RecordedNote, RecordedNotes, Sequence, create_engine, play_keys,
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

const FIRST_PORT: Port = 0;
const SECOND_PORT: Port = 1;
const SYNTH: TrackId = TrackId(1);
const BASS: TrackId = TrackId(2);

const PEDAL_DOWN: [u8; 3] = [CONTROLLER, SUSTAIN_PEDAL, DOWN];
const PEDAL_UP: [u8; 3] = [CONTROLLER, SUSTAIN_PEDAL, UP];

fn key_down(pitch: u8, velocity: u8) -> [u8; 3] {
    [NOTE_ON, pitch, velocity]
}

fn key_up(pitch: u8) -> [u8; 3] {
    [NOTE_OFF, pitch, RELEASE]
}

fn down(pitch: u8, velocity: u8) -> KeyEvent {
    KeyEvent::Down { pitch, velocity }
}

fn up(pitch: u8) -> KeyEvent {
    KeyEvent::Up { pitch }
}

struct Routed {
    routed: KeysRouted,
    sent: Vec<(TrackId, KeyEvent)>,
}

impl Routed {
    fn new() -> Self {
        Routed { routed: KeysRouted::default(), sent: Vec::new() }
    }

    fn heard(self, bytes: [u8; 3], showing: TrackId) -> Self {
        self.heard_on(FIRST_PORT, bytes, showing)
    }

    fn heard_on(mut self, port: Port, bytes: [u8; 3], showing: TrackId) -> Self {
        let (routed, sent) = self.routed.after(port, &bytes, Some(showing));
        self.routed = routed;
        self.sent.extend(sent);
        self
    }

    fn all_up(mut self) -> Self {
        self.routed = self.routed.all_up();
        self
    }

    fn sent_since(&mut self) -> Vec<(TrackId, KeyEvent)> {
        std::mem::take(&mut self.sent)
    }
}

#[test]
fn with_the_pedal_down_a_key_let_go_is_held_until_the_pedal_comes_up() {
    let mut routed = Routed::new().heard(PEDAL_DOWN, SYNTH).heard(key_down(C4, FIRM), SYNTH).heard(key_up(C4), SYNTH);
    assert_eq!(routed.sent_since(), vec![(SYNTH, down(C4, FIRM))], "the key-up waits for the pedal");

    let mut routed = routed.heard(PEDAL_UP, SYNTH);
    assert_eq!(routed.sent_since(), vec![(SYNTH, up(C4))]);
}

#[test]
fn with_the_pedal_up_a_key_up_goes_at_once_as_before() {
    let routed = Routed::new().heard(PEDAL_DOWN, SYNTH).heard(PEDAL_UP, SYNTH).heard(key_down(C4, FIRM), SYNTH).heard(key_up(C4), SYNTH);

    assert_eq!(routed.sent, vec![(SYNTH, down(C4, FIRM)), (SYNTH, up(C4))]);
}

#[test]
fn a_key_still_down_when_the_pedal_comes_up_is_let_go_by_its_own_key_up() {
    let mut routed = Routed::new().heard(PEDAL_DOWN, SYNTH).heard(key_down(C4, FIRM), SYNTH).heard(PEDAL_UP, SYNTH);
    assert_eq!(routed.sent_since(), vec![(SYNTH, down(C4, FIRM))], "still held by its key");

    let mut routed = routed.heard(key_up(C4), SYNTH);
    assert_eq!(routed.sent_since(), vec![(SYNTH, up(C4))]);
}

#[test]
fn a_key_struck_again_while_the_pedal_holds_it_is_let_go_and_goes_down_again() {
    let mut routed = Routed::new().heard(PEDAL_DOWN, SYNTH).heard(key_down(C4, FIRM), SYNTH).heard(key_up(C4), SYNTH);
    routed.sent_since();

    let mut routed = routed.heard(key_down(C4, SOFT), SYNTH);
    assert_eq!(routed.sent_since(), vec![(SYNTH, up(C4)), (SYNTH, down(C4, SOFT))]);

    let mut routed = routed.heard(key_up(C4), SYNTH).heard(PEDAL_UP, SYNTH);
    assert_eq!(routed.sent_since(), vec![(SYNTH, up(C4))], "the second strike is held by the pedal too, and let go once");
}

#[test]
fn a_key_the_pedal_holds_is_let_go_on_the_track_it_went_down_on() {
    let routed = Routed::new()
        .heard(PEDAL_DOWN, SYNTH)
        .heard(key_down(C4, FIRM), SYNTH)
        .heard(key_up(C4), SYNTH)
        .heard(key_down(E4, FIRM), BASS)
        .heard(key_up(E4), BASS)
        .heard(PEDAL_UP, BASS);

    assert_eq!(routed.sent, vec![(SYNTH, down(C4, FIRM)), (BASS, down(E4, FIRM)), (SYNTH, up(C4)), (BASS, up(E4))]);
}

#[test]
fn the_pedal_on_one_keyboard_holds_the_keys_of_every_keyboard() {
    let routed = Routed::new()
        .heard_on(SECOND_PORT, PEDAL_DOWN, SYNTH)
        .heard_on(FIRST_PORT, key_down(C4, FIRM), SYNTH)
        .heard_on(FIRST_PORT, key_up(C4), SYNTH);

    assert_eq!(routed.sent, vec![(SYNTH, down(C4, FIRM))]);
}

#[test]
fn after_all_keys_up_the_pedal_holds_nothing_and_is_up() {
    let mut routed = Routed::new().heard(PEDAL_DOWN, SYNTH).heard(key_down(C4, FIRM), SYNTH).heard(key_up(C4), SYNTH).all_up();
    routed.sent_since();

    let routed = routed.heard(PEDAL_UP, SYNTH).heard(key_down(E4, FIRM), SYNTH).heard(key_up(E4), SYNTH);

    assert_eq!(routed.sent, vec![(SYNTH, down(E4, FIRM)), (SYNTH, up(E4))]);
}

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BLOCK_FRAMES: usize = 100;
const BEAT: u64 = 960;
const BAR: u64 = 4 * BEAT;
const A_BEAT_OF_FRAMES: usize = SAMPLE_RATE as usize / 2;
const PAST_A_RELEASE: usize = SAMPLE_RATE as usize / 4;
const A_LISTEN: usize = SAMPLE_RATE as usize / 50;
const HEARD: f32 = 1e-3;
const PIANO: &str = "Piano";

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
        let track = p.add_track_playing("Piano", Sound::Synth);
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

    fn sent<R>(&mut self, then: impl FnOnce(&mut EngineHandle) -> R) -> &mut Self {
        let _answer = then(&mut self.handle);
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

    let pedal_up_at = 3 * BEAT + 4;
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
fn stop_ends_a_note_the_pedal_holds_where_it_stops() {
    let mut pianist = Pianist::recording(2);
    pianist.plays(PEDAL_DOWN).plays(key_down(C4, FIRM)).run(A_BEAT_OF_FRAMES);
    pianist.plays(key_up(C4)).run(A_BEAT_OF_FRAMES);

    pianist.sent(EngineHandle::stop);

    assert_eq!(pianist.notes(), vec![note(pianist.track, C4, FIRM, 0, 2 * BEAT)]);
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

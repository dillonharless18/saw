use saw_core::{Command, Pad, Project, Sound, TimeSignature, TrackId, TrackSetting};

use crate::each_track_on_its_own_strip::{
    A_FEW_MS, A_QUARTER_SECOND, A1, BEAT, C4, E2, E4, FIRST, Frame, G4, HALF_A_SECOND, HEARD, LOUD, SAMPLE_RATE, SECOND, frames, peak,
    with_muted,
};
use crate::pan::Pan;
use crate::stereo::Stereo;
use crate::{AudioProcessor, EngineHandle, KeyEvent, LiveKeys, Sequence, create_engine};

const A_LISTEN: usize = SAMPLE_RATE as usize / 50;
const PAST_A_RELEASE: usize = A_QUARTER_SECOND;
const A_GLIDE_AT_REST: usize = SAMPLE_RATE as usize / 20;
const A_ONE_BEAT_CYCLE: usize = SAMPLE_RATE as usize / 2;
const SOMEWHERE_IN_THE_CYCLE: u64 = SAMPLE_RATE as u64 / 5;

struct Live {
    handle: EngineHandle,
    processor: AudioProcessor,
    keys: LiveKeys,
}

impl Live {
    fn of(sequence: Sequence, playing: bool) -> Live {
        let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
        let keys = handle.take_live_keys().expect("the live keys are handed out once");
        handle.load(sequence);
        if playing {
            handle.play();
        }
        processor.apply_pending_commands();
        Live { handle, processor, keys }
    }

    fn down(&mut self, track: TrackId, pitch: u8) {
        self.keys.key(track, KeyEvent::Down { pitch, velocity: LOUD });
        self.processor.apply_pending_commands();
    }

    fn up(&mut self, track: TrackId, pitch: u8) {
        self.keys.key(track, KeyEvent::Up { pitch });
        self.processor.apply_pending_commands();
    }

    fn all_up(&mut self) {
        self.keys.all_keys_up();
        self.processor.apply_pending_commands();
    }

    fn sent(&mut self, then: impl FnOnce(&mut EngineHandle)) {
        then(&mut self.handle);
        self.processor.apply_pending_commands();
    }

    fn frames(&mut self, count: usize) -> Vec<Frame> {
        frames(&mut self.processor, count)
    }

    fn loudest_after(&mut self, wait: usize) -> f32 {
        self.frames(wait);
        peak(self.frames(A_LISTEN).iter().map(|frame| frame.out))
    }
}

fn cycling_one_beat() -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, BEAT);
    p
}

fn with_a_track(sound: Sound) -> (Project, TrackId) {
    let mut p = cycling_one_beat();
    let track = p.add_track_playing("Live", sound);
    (p, track)
}

fn sequence_of(p: &Project) -> Sequence {
    Sequence::from_project(p, SAMPLE_RATE)
}

const STOPPED_AND_PLAYING: [bool; 2] = [false, true];

#[test]
fn a_key_down_sounds_at_once_stopped_or_playing_and_its_key_up_releases_it_to_silence() {
    for playing in STOPPED_AND_PLAYING {
        let (p, track) = with_a_track(Sound::Synth);
        let mut live = Live::of(sequence_of(&p), playing);
        assert_eq!(live.loudest_after(0), 0.0, "playing {playing}: silent before a key");

        live.down(track, C4);
        let first = live.frames(A_FEW_MS);
        assert!(peak(first.iter().map(|frame| frame.out)) > HEARD, "playing {playing}: heard at once");
        assert!(live.loudest_after(HALF_A_SECOND) > HEARD, "playing {playing}: heard while held");

        live.up(track, C4);
        assert_eq!(live.loudest_after(PAST_A_RELEASE), 0.0, "playing {playing}: silent once released");
    }
}

#[test]
fn a_key_up_for_another_pitch_or_track_leaves_a_held_key_sounding() {
    let (mut p, track) = with_a_track(Sound::Synth);
    let other = p.add_track_playing("Other", Sound::Synth);
    let mut live = Live::of(sequence_of(&p), false);

    live.down(track, C4);
    live.up(track, E4);
    live.up(other, C4);

    assert!(live.loudest_after(PAST_A_RELEASE) > HEARD);
}

fn strip_heard_after(live: &mut Live, wait: usize, slot: usize) -> f32 {
    live.frames(wait);
    peak(live.frames(A_LISTEN).iter().map(|frame| frame.strips[slot]))
}

#[test]
fn a_held_live_note_keeps_sounding_through_a_load_a_seek_a_wrap_and_stop_with_its_fade() {
    let mut p = cycling_one_beat();
    let first = p.add_track_playing("Taken away", Sound::Synth);
    let track = p.add_track_playing("Live", Sound::Synth);
    let mut live = Live::of(sequence_of(&p), true);
    live.down(track, C4);
    assert!(strip_heard_after(&mut live, A_FEW_MS, SECOND) > HEARD, "in its track's strip");

    p.apply(Command::RemoveTrack { track: first }).unwrap();
    live.sent(|handle| handle.load(sequence_of(&p)));
    assert!(strip_heard_after(&mut live, PAST_A_RELEASE, FIRST) > HEARD, "a Load: in its track's new strip");
    assert_eq!(peak(live.frames(A_LISTEN).iter().map(|frame| frame.leftover)), 0.0, "a Load: not on the leftover path");

    live.sent(|handle| handle.seek(SOMEWHERE_IN_THE_CYCLE));
    assert!(strip_heard_after(&mut live, PAST_A_RELEASE, FIRST) > HEARD, "a seek");

    assert!(strip_heard_after(&mut live, A_ONE_BEAT_CYCLE, FIRST) > HEARD, "a wrap");

    live.sent(EngineHandle::stop);
    assert!(strip_heard_after(&mut live, HALF_A_SECOND, FIRST) > HEARD, "Stop, its fade and the rewind");
    assert!(!live.handle.is_playing(), "stopped");

    live.up(track, C4);
    assert_eq!(live.loudest_after(PAST_A_RELEASE), 0.0, "released by its key-up alone");
}

#[test]
fn a_muted_tracks_live_notes_are_silent_and_a_load_that_unmutes_it_lets_them_be_heard() {
    let (p, track) = with_a_track(Sound::Synth);
    let mut live = Live::of(sequence_of(&with_muted(p.clone(), track)), false);

    live.down(track, C4);
    assert_eq!(live.loudest_after(A_QUARTER_SECOND), 0.0, "muted");

    live.sent(|handle| handle.load(sequence_of(&p)));
    assert!(live.loudest_after(A_QUARTER_SECOND) > HEARD, "unmuted, the held key is heard");
}

#[test]
fn a_held_live_note_whose_track_a_load_takes_away_rings_on_off_its_strip_until_its_key_up() {
    let mut p = cycling_one_beat();
    let track = p.add_track_playing("Taken away", Sound::Synth);
    p.add_track_playing("Kept", Sound::Synth);
    let mut live = Live::of(sequence_of(&p), true);
    live.down(track, C4);
    live.frames(A_FEW_MS);

    p.apply(Command::RemoveTrack { track }).unwrap();
    live.sent(|handle| handle.load(sequence_of(&p)));
    let after = live.frames(PAST_A_RELEASE);

    assert!(peak(after.iter().rev().take(A_LISTEN).map(|frame| frame.leftover)) > HEARD, "it rings on, on the leftover path");
    assert_eq!(peak(after.iter().map(|frame| frame.strips[FIRST])), 0.0, "never through the strip its track's slot went to");
    live.up(track, C4);
    assert_eq!(live.loudest_after(PAST_A_RELEASE), 0.0, "released by its key-up");
}

#[test]
fn a_live_note_on_a_track_a_solo_elsewhere_silences_is_silent_and_on_the_soloed_track_is_heard() {
    let (mut p, track) = with_a_track(Sound::Synth);
    let soloed = p.add_track_playing("Soloed", Sound::Synth);
    p.set_track_setting(soloed, TrackSetting::Soloed(true)).unwrap();
    let mut live = Live::of(sequence_of(&p), false);

    live.down(track, C4);
    assert_eq!(live.loudest_after(A_QUARTER_SECOND), 0.0, "silenced by the solo");

    live.down(soloed, C4);
    assert!(live.loudest_after(0) > HEARD, "the soloed track is heard");
}

#[test]
fn a_drum_tracks_key_that_is_no_pad_is_silent_and_a_pad_strikes() {
    for playing in STOPPED_AND_PLAYING {
        let (p, track) = with_a_track(Sound::DrumKit);
        let mut live = Live::of(sequence_of(&p), playing);

        live.down(track, Pad::Kick.pitch() - 1);
        assert_eq!(live.loudest_after(0), 0.0, "playing {playing}: no pad");

        live.down(track, Pad::Kick.pitch());
        assert!(live.loudest_after(0) > HEARD, "playing {playing}: the kick");
    }
}

#[test]
fn a_live_note_on_a_track_panned_hard_left_is_silent_on_the_right() {
    for playing in STOPPED_AND_PLAYING {
        let (p, track) = with_a_track(Sound::Synth);
        let mut live = Live::of(sequence_of(&p).panned(track, Pan::HARD_LEFT), playing);

        live.down(track, C4);
        let heard = live.frames(HALF_A_SECOND);

        assert_eq!(peak(heard.iter().map(|frame| Stereo { left: 0.0, ..frame.out })), 0.0, "playing {playing}: the right");
        assert!(peak(heard.iter().map(|frame| Stereo { right: 0.0, ..frame.out })) > HEARD, "playing {playing}: the left");
    }
}

fn pitches_each_frame(live: &mut Live, track: TrackId, count: usize) -> Vec<Vec<f32>> {
    (0..count)
        .map(|_| {
            live.processor.next_frame();
            live.processor.live.pitches_on(track.0)
        })
        .collect()
}

#[test]
fn two_overlapping_live_keys_on_a_bass_track_are_never_heard_together_and_the_second_glides_to_its_pitch() {
    let (p, track) = with_a_track(Sound::Bass);
    let mut live = Live::of(sequence_of(&p), false);
    live.down(track, A1);
    assert!(pitches_each_frame(&mut live, track, A_FEW_MS).iter().all(|pitches| pitches == &[f32::from(A1)]));

    live.down(track, E2);
    let gliding = pitches_each_frame(&mut live, track, A_GLIDE_AT_REST + A_FEW_MS);

    assert!(gliding.iter().all(|pitches| pitches.len() == 1), "one note at a time on every frame");
    let pitch: Vec<f32> = gliding.iter().map(|pitches| pitches[0]).collect();
    assert!(f32::from(A1) < pitch[0] && pitch[0] < f32::from(E2), "it glides from the first: {}", pitch[0]);
    assert!(pitch.windows(2).all(|pair| pair[0] <= pair[1]), "up all the way");
    assert!(pitch[A_GLIDE_AT_REST - 2] < f32::from(E2), "still gliding just before the glide time");
    assert!(pitch[A_GLIDE_AT_REST - 1..].iter().all(|&at| at == f32::from(E2)), "there by the glide time");

    live.up(track, A1);
    assert_eq!(pitches_each_frame(&mut live, track, PAST_A_RELEASE).last(), Some(&vec![f32::from(E2)]), "the first key's up leaves the second");
}

#[test]
fn all_keys_up_releases_every_live_voice() {
    let mut p = cycling_one_beat();
    let chords = p.add_track_playing("Chords", Sound::Synth);
    let bass = p.add_track_playing("Bass", Sound::Bass);
    for playing in STOPPED_AND_PLAYING {
        let mut live = Live::of(sequence_of(&p), playing);
        for pitch in [C4, E4, G4] {
            live.down(chords, pitch);
        }
        live.down(bass, A1);
        assert!(live.loudest_after(A_FEW_MS) > HEARD, "playing {playing}: held");

        live.all_up();

        assert_eq!(live.loudest_after(PAST_A_RELEASE), 0.0, "playing {playing}: all released");
        assert!(live.processor.live.pitches_on(chords.0).is_empty() && live.processor.live.pitches_on(bass.0).is_empty());
    }
}

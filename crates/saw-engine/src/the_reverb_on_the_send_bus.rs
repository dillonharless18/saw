use saw_core::{Command, Pad, Project, ReverbPart, Sound, TrackId, TrackSetting};

use crate::counting::allocations_and_frees_while;
use crate::each_track_on_its_own_strip::{
    A_QUARTER_SECOND, BEAT, HALF_A_SECOND, HEARD, SAMPLE_RATE, TWO_CHANNELS, add_track_playing, hits, left_side, looping_two_bars, notes_for, peak,
    right_side, sequence_of, with_muted,
};
use crate::reverb::ReverbSetting;
use crate::reverb::given::{BELOW_HEARING, LARGE, LARGE_AND_LOUD, SILENT_MIX, SMALL, SMOOTH, apart, last_heard, largest_step, steps_allowed_after_a_change};
use crate::stereo::Stereo;
use crate::{AudioProcessor, EngineHandle, Sequence, create_engine};

const A_SECOND: usize = SAMPLE_RATE as usize;
const A_TENTH: usize = A_SECOND / 10;
const PAST_THE_STOP_FADE: usize = A_SECOND / 20;
const SENDING_ALL: f32 = 1.0;
const EVERY_SETTING_CHANGED_TO: [ReverbSetting; 4] = [SMALL, LARGE, SILENT_MIX, LARGE_AND_LOUD];
const BELOW_FULL_SCALE: f32 = 1.0;
const THREE_AND_A_HALF_BEATS_IN: u64 = 7 * BEAT;
const TWO_SECONDS_IN: u64 = 2 * SAMPLE_RATE as u64;

type Engine = (EngineHandle, AudioProcessor);

fn a_snare_at(start: u64) -> (Project, TrackId) {
    let mut p = looping_two_bars();
    let track = add_track_playing(&mut p, Sound::DrumKit, hits(&[(Pad::Snare, start)]));
    (p, track)
}

fn sending_all(p: &Project, track: TrackId) -> Sequence {
    sequence_of(p).sending(track, SENDING_ALL)
}

fn settled_then_playing(sequence: Sequence) -> Engine {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.load(sequence);
    processor.apply_pending_commands();
    played(&mut processor, A_QUARTER_SECOND);
    handle.play();
    processor.apply_pending_commands();
    (handle, processor)
}

fn played(processor: &mut AudioProcessor, frames: usize) -> Vec<Stereo> {
    (0..frames).map(|_| processor.next_frame()).collect()
}

fn told<R>(engine: &mut Engine, tell: impl FnOnce(&mut EngineHandle) -> R) -> R {
    let answered = tell(&mut engine.0);
    engine.1.apply_pending_commands();
    answered
}

struct Twins {
    wet: Engine,
    dry: Engine,
}

impl Twins {
    fn of(wet: Sequence, dry: Sequence) -> Twins {
        Twins { wet: settled_then_playing(wet), dry: settled_then_playing(dry) }
    }

    fn sending_against_not(sequence: Sequence, track: TrackId) -> Twins {
        Twins::of(sequence.clone().sending(track, SENDING_ALL), sequence)
    }

    fn told(&mut self, tell: impl Fn(&mut EngineHandle)) {
        told(&mut self.wet, &tell);
        told(&mut self.dry, &tell);
    }

    fn returned(&mut self, frames: usize) -> Vec<Stereo> {
        let wet = played(&mut self.wet.1, frames);
        let dry = played(&mut self.dry.1, frames);
        assert!(peak(wet.iter().copied()) < BELOW_FULL_SCALE, "the limiter stays out of the way");
        apart(&wet, &dry)
    }
}

fn peak_of(audio: &[Stereo]) -> f32 {
    peak(audio.iter().copied())
}

fn assert_sends_nothing_and_is_heard_dry(processor: &mut AudioProcessor, frames: usize, label: &str) {
    for at in 0..frames {
        let out = processor.next_frame();
        assert_eq!(processor.strips.sent(), 0.0, "{label}: frame {at} sends nothing");
        assert_eq!(out, processor.strips.mixed(), "{label}: frame {at} is the strips alone");
    }
}

#[test]
fn a_hit_on_a_track_sending_all_of_it_leaves_a_decaying_tail_on_both_channels() {
    let (p, track) = a_snare_at(0);
    let returned = Twins::sending_against_not(sequence_of(&p), track).returned(3 * A_SECOND);

    let first_second = &returned[..A_SECOND];
    assert!(peak(first_second.iter().copied().map(left_side)) > HEARD, "the left rings");
    assert!(peak(first_second.iter().copied().map(right_side)) > HEARD, "the right rings");
    assert!(first_second.iter().any(|s| (s.left - s.right).abs() > HEARD), "the two channels differ");
    assert!(peak_of(&returned[A_SECOND..2 * A_SECOND]) < peak_of(first_second) / 4.0, "it decays");
    assert!(peak_of(&returned[2 * A_SECOND..]) < peak_of(&returned[A_SECOND..2 * A_SECOND]), "and goes on decaying");
}

#[test]
fn with_every_send_at_zero_the_send_bus_stays_silent_and_the_output_is_the_strips_alone() {
    let (p, _) = a_snare_at(0);
    assert_sends_nothing_and_is_heard_dry(&mut settled_then_playing(sequence_of(&p)).1, A_SECOND, "send 0");
}

#[test]
fn a_larger_size_gives_a_longer_tail() {
    let (p, track) = a_snare_at(0);
    let sending = sending_all(&p, track);
    let small = Twins::of(sending.clone().with_reverb(SMALL), sequence_of(&p)).returned(3 * A_SECOND);
    let large = Twins::of(sending.with_reverb(LARGE), sequence_of(&p)).returned(3 * A_SECOND);
    assert!(last_heard(&large) > 2 * last_heard(&small), "{} frames against {}", last_heard(&large), last_heard(&small));
}

#[test]
fn at_mix_zero_no_reverb_is_heard_at_all() {
    let (p, track) = a_snare_at(0);
    let silent_mix = sending_all(&p, track).with_reverb(SILENT_MIX);
    let returned = Twins::of(silent_mix, sequence_of(&p)).returned(A_SECOND);
    assert!(returned.iter().all(|s| s.left == 0.0 && s.right == 0.0));
}

#[test]
fn a_muted_track_sends_nothing_to_the_reverb() {
    let mut p = looping_two_bars();
    let track = add_track_playing(&mut p, Sound::Synth, notes_for(Sound::Synth));
    let muted = with_muted(p.clone(), track);
    assert_sends_nothing_and_is_heard_dry(&mut settled_then_playing(sending_all(&muted, track)).1, HALF_A_SECOND, "muted");
    let unmuted = Twins::sending_against_not(sequence_of(&p), track).returned(HALF_A_SECOND);
    assert!(peak_of(&unmuted) > HEARD, "unmuted, it sends");
}

#[test]
fn a_track_silenced_by_another_tracks_solo_sends_nothing_to_the_reverb() {
    let mut p = looping_two_bars();
    let silenced = add_track_playing(&mut p, Sound::Synth, notes_for(Sound::Synth));
    let soloed = add_track_playing(&mut p, Sound::Bass, notes_for(Sound::Bass));
    p.set_track_setting(soloed, TrackSetting::Soloed(true)).unwrap();
    let mut engine = settled_then_playing(sending_all(&p, silenced));
    for at in 0..HALF_A_SECOND {
        engine.1.next_frame();
        assert_eq!(engine.1.strips.sent(), 0.0, "frame {at}");
    }
    let soloed_sending = Twins::sending_against_not(sequence_of(&p), soloed).returned(HALF_A_SECOND);
    assert!(peak_of(&soloed_sending) > HEARD, "the soloed track sends");
}

#[test]
fn the_tail_still_sounds_just_after_stop_then_dies_away_below_hearing() {
    let (p, track) = a_snare_at(0);
    let mut engine = settled_then_playing(sending_all(&p, track));
    played(&mut engine.1, A_TENTH);
    told(&mut engine, EngineHandle::stop);
    played(&mut engine.1, PAST_THE_STOP_FADE);

    let mut after_stop = Vec::new();
    for at in 0..4 * A_SECOND {
        after_stop.push(engine.1.next_frame());
        assert_eq!(engine.1.strips.mixed(), Stereo::SILENCE, "frame {at}: the music itself has stopped");
    }
    assert!(peak_of(&after_stop[..A_TENTH]) > HEARD, "the tail still sounds just after Stop");
    assert!(peak_of(&after_stop[3 * A_SECOND..]) < BELOW_HEARING, "then dies away below hearing");
}

#[test]
fn the_tail_rings_on_across_a_seek() {
    let (p, track) = a_snare_at(0);
    let mut twins = Twins::sending_against_not(sequence_of(&p), track);
    twins.returned(A_TENTH);
    twins.told(|handle| handle.seek(TWO_SECONDS_IN));
    assert!(peak_of(&twins.returned(A_TENTH)) > HEARD);
}

#[test]
fn the_tail_rings_on_across_the_cycle_wrap() {
    let (p, track) = a_snare_at(THREE_AND_A_HALF_BEATS_IN);
    let mut twins = Twins::sending_against_not(sequence_of(&p), track);
    let beats_to_the_wrap = 8 * BEAT;
    let frames_to_the_wrap = p.frame_at_tick(beats_to_the_wrap, SAMPLE_RATE) as usize;
    twins.returned(frames_to_the_wrap);
    assert!(twins.wet.1.position < frames_to_the_wrap as u64 / 2, "the cycle has wrapped");
    assert!(peak_of(&twins.returned(A_TENTH)) > HEARD);
}

fn ringing_then_loaded(sending: &Sequence, changed: &Sequence) -> (Vec<Stereo>, Vec<Stereo>) {
    let mut unchanged_engine = settled_then_playing(sending.clone());
    let mut changed_engine = settled_then_playing(sending.clone());
    played(&mut unchanged_engine.1, A_TENTH);
    played(&mut changed_engine.1, A_TENTH);
    told(&mut unchanged_engine, |handle| handle.load(sending.clone()));
    told(&mut changed_engine, |handle| handle.load(changed.clone()));
    (played(&mut unchanged_engine.1, A_TENTH), played(&mut changed_engine.1, A_TENTH))
}

#[test]
fn changing_size_or_mix_while_playing_makes_no_jump_in_the_output() {
    let (p, track) = a_snare_at(0);
    let sending = sending_all(&p, track);
    for setting in EVERY_SETTING_CHANGED_TO {
        let (unchanged, changed) = ringing_then_loaded(&sending, &sending.clone().with_reverb(setting));
        let difference = apart(&changed, &unchanged);
        assert!(peak_of(&difference) > HEARD, "{setting:?} is heard");
        assert!(peak_of(&difference[..1]) < SMOOTH, "{setting:?} starts from where it was");
        let steps_allowed = steps_allowed_after_a_change(&unchanged, ReverbSetting::AT_REST, setting);
        assert!(largest_step(&changed) <= steps_allowed, "{setting:?} steps by {} against {steps_allowed}", largest_step(&changed));
    }
}

#[test]
fn changing_size_or_mix_while_playing_allocates_nothing_on_the_audio_thread() {
    let (p, track) = a_snare_at(0);
    let sending = sending_all(&p, track);
    let (mut handle, mut processor) = settled_then_playing(sending.clone());
    let mut out = vec![0.0; A_TENTH * TWO_CHANNELS];
    for setting in EVERY_SETTING_CHANGED_TO {
        handle.load(sending.clone().with_reverb(setting));
        let counted = allocations_and_frees_while(|| processor.process(&mut out, TWO_CHANNELS));
        assert_eq!(counted, 0, "{setting:?}");
        handle.free_what_the_audio_thread_handed_back();
    }
}

#[test]
fn a_tracks_reverb_send_in_the_project_is_what_its_strip_sends() {
    let (mut p, track) = a_snare_at(0);
    let set_by_hand = sequence_of(&p).sending(track, 0.25);
    p.apply(saw_core::Command::SetTrackSend { track, send: 25 }).unwrap();

    let from_the_project = played(&mut settled_then_playing(sequence_of(&p)).1, HALF_A_SECOND);
    let as_set = played(&mut settled_then_playing(set_by_hand).1, HALF_A_SECOND);

    assert_eq!(from_the_project, as_set);
    let dry = played(&mut settled_then_playing(sequence_of(&a_snare_at(0).0)).1, HALF_A_SECOND);
    assert_ne!(from_the_project, dry, "the reverb is heard");
}

#[test]
fn a_track_muted_in_the_project_takes_its_reverb_with_it() {
    let (mut p, track) = a_snare_at(0);
    p.apply(saw_core::Command::SetTrackSend { track, send: 100 }).unwrap();
    p.set_track_setting(track, TrackSetting::Muted(true)).unwrap();

    let muted = played(&mut settled_then_playing(sequence_of(&p)).1, HALF_A_SECOND);

    assert_eq!(peak(muted.iter().copied()), 0.0, "neither the snare nor its reverb is heard");
}

fn with_the_reverb_at(mut p: Project, size: u8, mix: u8) -> Project {
    p.apply(Command::SetReverb { part: ReverbPart::Size, percent: size }).unwrap();
    p.apply(Command::SetReverb { part: ReverbPart::Mix, percent: mix }).unwrap();
    p
}

#[test]
fn the_reverbs_size_and_mix_in_the_project_are_what_the_reverb_plays_at() {
    let (mut p, track) = a_snare_at(0);
    p.apply(Command::SetTrackSend { track, send: 100 }).unwrap();
    for (size, mix, as_set) in [(0, 50, SMALL), (100, 50, LARGE), (50, 0, SILENT_MIX), (100, 100, LARGE_AND_LOUD), (50, 50, ReverbSetting::AT_REST)] {
        let from_the_project = with_the_reverb_at(p.clone(), size, mix);
        let heard = played(&mut settled_then_playing(sequence_of(&from_the_project)).1, A_SECOND);
        let set_by_hand = played(&mut settled_then_playing(sequence_of(&p).with_reverb(as_set)).1, A_SECOND);
        assert_eq!(heard, set_by_hand, "size {size}, mix {mix}");
    }
}

#[test]
fn a_larger_size_in_the_project_gives_a_longer_tail_and_a_lower_mix_a_quieter_one() {
    let (p, track) = a_snare_at(0);
    let sending = |size, mix| sending_all(&with_the_reverb_at(p.clone(), size, mix), track);
    let tail = |size, mix| Twins::of(sending(size, mix), sequence_of(&p)).returned(3 * A_SECOND);

    assert!(last_heard(&tail(90, 50)) > last_heard(&tail(10, 50)), "the larger room rings on longer");
    assert!(peak_of(&tail(50, 20)) < peak_of(&tail(50, 80)), "the lower mix is quieter");
}

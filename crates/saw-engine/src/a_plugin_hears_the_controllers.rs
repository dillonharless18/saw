use saw_core::{Pad, Project, Sound, TimeSignature, TrackId};

use crate::a_track_played_through_an_instrument::{
    A_FEW_FRAMES, TWO_BARS, WhatItHeard, project_playing, stopped_and_played_through_what_hears, strip,
};
use crate::each_track_on_its_own_strip::{C4, E4, HALF_A_SECOND, LOUD, SAMPLE_RATE, frames, peak, sequence_of, with_muted};
use crate::{AudioProcessor, Control, EngineHandle, KeyEvent, LiveKeys, NoteEvent, create_engine};

const MOD_WHEEL: Control = Control { controller: 1, value: 90 };
const CHANNEL_VOLUME_OFF: Control = Control { controller: 7, value: 0 };
const PEDAL_DOWN: Control = Control { controller: 64, value: 127 };
const PEDAL_UP: Control = Control { controller: 64, value: 0 };

fn heard_as(control: Control) -> NoteEvent {
    NoteEvent::Control { controller: control.controller, value: control.value }
}

struct Playing {
    handle: EngineHandle,
    processor: AudioProcessor,
    keys: LiveKeys,
}

impl Playing {
    fn through_what_hears(p: &Project, track: TrackId) -> (Playing, WhatItHeard) {
        let (handle, processor, heard, keys) = stopped_and_played_through_what_hears(p, track);
        (Playing { handle, processor, keys }, heard)
    }

    fn built_in(p: &Project) -> Playing {
        let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
        let keys = handle.take_live_keys().expect("the live keys");
        handle.load(sequence_of(p));
        processor.apply_pending_commands();
        Playing { handle, processor, keys }
    }

    fn key(&mut self, track: TrackId, event: KeyEvent) -> &mut Self {
        self.keys.key(track, event);
        self.processor.apply_pending_commands();
        self
    }

    fn down(&mut self, track: TrackId, pitch: u8) -> &mut Self {
        self.key(track, KeyEvent::Down { pitch, velocity: LOUD })
    }

    fn control(&mut self, track: TrackId, control: Control) -> &mut Self {
        self.keys.control(track, control);
        self.processor.apply_pending_commands();
        self
    }

    fn all_up(&mut self) -> &mut Self {
        self.keys.all_keys_up();
        self.processor.apply_pending_commands();
        self
    }
}

#[test]
fn a_live_controller_reaches_the_instrument_of_its_track_between_the_keys_around_it() {
    let (p, track) = project_playing(Vec::new(), TWO_BARS);
    let (mut playing, heard) = Playing::through_what_hears(&p, track);

    playing.down(track, C4).control(track, MOD_WHEEL).key(track, KeyEvent::Up { pitch: C4 });

    assert_eq!(heard.events(), vec![NoteEvent::On { pitch: C4, velocity: LOUD }, heard_as(MOD_WHEEL), NoteEvent::Off { pitch: C4 }]);
}

#[test]
fn a_live_controller_for_one_instruments_track_never_reaches_another_instrument() {
    let (mut p, track) = project_playing(Vec::new(), TWO_BARS);
    let other = p.add_track_playing("Other", Sound::Synth);
    let (mut playing, heard) = Playing::through_what_hears(&p, track);
    let (other_instrument, other_heard) = crate::a_track_played_through_an_instrument::overhearing();
    playing.handle.play_through(other, other_instrument);
    playing.processor.apply_pending_commands();

    playing.control(track, MOD_WHEEL);

    assert_eq!(heard.events(), vec![heard_as(MOD_WHEEL)]);
    assert_eq!(other_heard.events(), vec![]);
}

#[test]
fn a_muted_instrument_track_hears_a_live_controller_and_stays_silent() {
    let (p, track) = project_playing(Vec::new(), TWO_BARS);
    let (mut playing, heard) = Playing::through_what_hears(&with_muted(p, track), track);

    playing.down(track, C4).control(track, MOD_WHEEL);
    let after = frames(&mut playing.processor, HALF_A_SECOND);

    assert_eq!(heard.events(), vec![NoteEvent::On { pitch: C4, velocity: LOUD }, heard_as(MOD_WHEEL)]);
    assert_eq!(peak(strip(&after)), 0.0);
    assert_eq!(peak(after.iter().map(|frame| frame.out)), 0.0);
}

fn built_in_sound_with(sound: Sound, pitch: u8, controls: &[Control]) -> Vec<(f32, f32)> {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, TWO_BARS);
    let track = p.add_track_playing("Built in", sound);
    let mut playing = Playing::built_in(&p);
    playing.down(track, pitch);
    controls.iter().for_each(|control| {
        playing.control(track, *control);
    });
    frames(&mut playing.processor, HALF_A_SECOND).iter().map(|frame| (frame.out.left, frame.out.right)).collect()
}

#[test]
fn the_built_in_sounds_and_drum_kit_ignore_live_controllers() {
    let controls = [MOD_WHEEL, CHANNEL_VOLUME_OFF, PEDAL_DOWN];
    for (sound, pitch) in [(Sound::Synth, C4), (Sound::Bass, E4), (Sound::DrumKit, Pad::Kick.pitch())] {
        let plain = built_in_sound_with(sound, pitch, &[]);
        assert!(plain.iter().any(|&(left, _)| left != 0.0), "{sound:?} is heard");
        assert_eq!(built_in_sound_with(sound, pitch, &controls), plain, "{sound:?}");
    }
}

#[test]
fn all_keys_up_lifts_a_pedal_held_down_on_an_instrument() {
    let (p, track) = project_playing(Vec::new(), TWO_BARS);
    let (mut playing, heard) = Playing::through_what_hears(&p, track);

    playing.control(track, PEDAL_DOWN).all_up();

    assert_eq!(heard.events(), vec![heard_as(PEDAL_DOWN), heard_as(PEDAL_UP)]);
}

#[test]
fn all_keys_up_with_the_pedal_already_up_sends_no_pedal() {
    let (p, track) = project_playing(Vec::new(), TWO_BARS);
    let (mut playing, heard) = Playing::through_what_hears(&p, track);

    playing.control(track, PEDAL_DOWN).control(track, PEDAL_UP).all_up();

    assert_eq!(heard.events(), vec![heard_as(PEDAL_DOWN), heard_as(PEDAL_UP)]);
}

#[test]
fn an_instrument_handed_back_with_the_pedal_down_has_the_pedal_lifted() {
    let (p, track) = project_playing(Vec::new(), TWO_BARS);
    let (mut playing, heard) = Playing::through_what_hears(&p, track);
    playing.control(track, PEDAL_DOWN);

    playing.handle.play_built_in(track);
    playing.processor.apply_pending_commands();
    frames(&mut playing.processor, A_FEW_FRAMES);

    assert_eq!(heard.events(), vec![heard_as(PEDAL_DOWN), heard_as(PEDAL_UP)]);
}

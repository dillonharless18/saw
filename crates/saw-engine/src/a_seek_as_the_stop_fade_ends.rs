use saw_core::{Clip, Note, Pad, Project, Sound, TimeSignature};

use crate::stereo::Stereo;
use crate::{AudioProcessor, EngineHandle, Sequence, create_engine};

const SAMPLE_RATE: u32 = 16_000;
const FIFTY_MS: usize = SAMPLE_RATE as usize / 20;
const TWENTY_MS: usize = SAMPLE_RATE as usize / 50;
const A_SECOND: usize = SAMPLE_RATE as usize;
const TWO_BARS: u64 = 7_680;
const LOUD: u8 = 127;
const A4: u8 = 69;

fn a_synth_note_and_an_open_hat_at_home() -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    let synth_clip = p.add_clip(Clip::midi(TWO_BARS, vec![Note::new(A4, 0, 240, LOUD)]));
    let synth = p.add_track_playing("Synth", Sound::Synth);
    p.place_clip(synth, synth_clip, 0);
    let hat_clip = p.add_clip(Clip::midi(TWO_BARS, vec![Note::new(Pad::OpenHat.pitch(), 0, 240, LOUD)]));
    let drums = p.add_track_playing("Drums", Sound::DrumKit);
    p.place_clip(drums, hat_clip, 0);
    p
}

fn loaded(project: &Project) -> (EngineHandle, AudioProcessor) {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    processor.apply_pending_commands();
    (handle, processor)
}

fn heard(processor: &mut AudioProcessor, frames: usize) -> Vec<Stereo> {
    (0..frames).map(|_| processor.next_frame()).collect()
}

fn played(handle: &mut EngineHandle, processor: &mut AudioProcessor) {
    handle.play();
    processor.apply_pending_commands();
}

fn fresh_play_of(project: &Project, frames: usize) -> Vec<Stereo> {
    let (mut handle, mut processor) = loaded(project);
    played(&mut handle, &mut processor);
    heard(&mut processor, frames)
}

fn stopped_until_one_fade_step_is_left(handle: &mut EngineHandle, processor: &mut AudioProcessor) {
    handle.stop();
    processor.apply_pending_commands();
    while !processor.fade.is_within_a_step_of_silence() {
        processor.next_frame();
    }
    assert!(!processor.fade.is_silent(), "the fade must not have reached silence yet");
}

#[test]
fn a_seek_home_as_the_stop_fade_ends_then_play_sounds_exactly_as_a_fresh_play_from_home() {
    let project = a_synth_note_and_an_open_hat_at_home();
    let (mut handle, mut processor) = loaded(&project);
    played(&mut handle, &mut processor);
    heard(&mut processor, FIFTY_MS);
    stopped_until_one_fade_step_is_left(&mut handle, &mut processor);

    handle.seek(0);
    processor.apply_pending_commands();
    heard(&mut processor, A_SECOND);
    played(&mut handle, &mut processor);

    assert_eq!(heard(&mut processor, TWENTY_MS), fresh_play_of(&project, TWENTY_MS));
}

use saw_core::{Clip, Command, Note, Project, Sound, StripKey, TimeSignature, TrackId};

use crate::effect::HeardLater;
use crate::effect_chain::Strip;
use crate::{AudioProcessor, BusId, EngineHandle, Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const BAR: u64 = 3_840;
const LATENCY: usize = 300;
const SOFT: u8 = 60;
const A3: u8 = 57;
const A_BLOCK: usize = 512;
const LONGER_THAN_THE_GLIDE: usize = 40;

fn a_track_sending_into_a_latent_bus() -> (Project, TrackId, saw_core::BusId) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let clip = project.add_clip(Clip::midi(BAR, vec![Note::new(A3, 0, BAR, SOFT)]));
    let track = project.add_track_playing("Track", Sound::Synth);
    project.place_clip(track, clip, 0);
    project.apply(Command::AddBus { name: "Latent".into() }).unwrap();
    let bus = project.buses()[0].id;
    project.apply(Command::AddSend { strip: StripKey::Track(track), place: 0, bus, amount: 100 }).unwrap();
    (project, track, bus)
}

fn playing(project: &Project, bus: saw_core::BusId) -> (EngineHandle, AudioProcessor) {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    handle.put_switched_effects_on_bus(BusId(bus.0), vec![Box::new(HeardLater::by(LATENCY))], &[]);
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    handle.play();
    (handle, processor)
}

fn a_block(processor: &mut AudioProcessor) {
    processor.process(&mut [0.0; A_BLOCK * 2], 2);
}

fn lead_of(processor: &AudioProcessor, track: TrackId) -> Option<u64> {
    processor.chains.iter().find(|chain| chain.strip() == Strip::Track(track.0)).map(|chain| chain.lead())
}

#[test]
fn a_tracks_stand_in_chain_keeps_its_lead_while_its_removed_send_fades_and_leaves_once_the_send_is_let_go() {
    let (mut project, track, bus) = a_track_sending_into_a_latent_bus();
    let (mut handle, mut processor) = playing(&project, bus);
    a_block(&mut processor);
    assert_eq!(lead_of(&processor, track), Some(LATENCY as u64));

    project.apply(Command::RemoveSend { strip: StripKey::Track(track), bus }).unwrap();
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    a_block(&mut processor);
    assert_eq!(lead_of(&processor, track), Some(LATENCY as u64));

    (0..LONGER_THAN_THE_GLIDE).for_each(|_| a_block(&mut processor));
    assert_eq!(lead_of(&processor, track), None);
}

const BLOCKS_FOR_THE_STOP_TO_FADE: usize = 4;

#[test]
fn a_tracks_stand_in_chain_leaves_when_play_starts_again_after_a_stop_during_its_removed_sends_fade() {
    let (mut project, track, bus) = a_track_sending_into_a_latent_bus();
    let (mut handle, mut processor) = playing(&project, bus);
    a_block(&mut processor);
    project.apply(Command::RemoveSend { strip: StripKey::Track(track), bus }).unwrap();
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    a_block(&mut processor);
    handle.stop();
    (0..BLOCKS_FOR_THE_STOP_TO_FADE).for_each(|_| a_block(&mut processor));
    assert_eq!(lead_of(&processor, track), Some(LATENCY as u64));

    handle.play();
    a_block(&mut processor);

    assert_eq!(lead_of(&processor, track), None);
}

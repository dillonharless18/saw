use saw_core::{Command, MAX_BUSES, MAX_TRACKS, Output, Project, Sound, StripKey, TimeSignature};

use crate::effect::HeardLater;
use crate::effect_chain::Strip;
use crate::{AudioProcessor, BusId, EngineHandle, Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const EACH_BUS_LATENCY: usize = 60;
const TAKEN_IN_FRAMES: usize = 1;
const MOST_CALLS_TO_TAKE_IT_ALL_IN: usize = 64;

fn every_track_into_a_chain_of_every_bus() -> (Project, Vec<saw_core::BusId>) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let tracks: Vec<_> = (0..MAX_TRACKS).map(|_| project.add_track_playing("Track", Sound::Synth)).collect();
    for place in 0..MAX_BUSES {
        project.apply(Command::AddBus { name: format!("Bus {place}") }).unwrap();
    }
    let buses: Vec<saw_core::BusId> = project.buses().iter().map(|bus| bus.id).collect();
    for pair in buses.windows(2) {
        project.apply(Command::AddSend { strip: StripKey::Bus(pair[0]), place: 0, bus: pair[1], amount: 50 }).unwrap();
    }
    for (place, &track) in tracks.iter().enumerate() {
        if place % 2 == 0 {
            project.apply(Command::RouteTrack { track, output: Output::Bus(buses[0]) }).unwrap();
        } else {
            project.apply(Command::AddSend { strip: StripKey::Track(track), place: 0, bus: buses[0], amount: 50 }).unwrap();
        }
    }
    (project, buses)
}

fn every_bus_given_a_latent_plugin(handle: &mut EngineHandle, buses: &[saw_core::BusId]) {
    for bus in buses {
        handle.put_switched_effects_on_bus(BusId(bus.0), vec![Box::new(HeardLater::by(EACH_BUS_LATENCY))], &[]);
    }
}

fn taken_in_while_handed_over(handle: &mut EngineHandle, processor: &mut AudioProcessor) -> usize {
    let mut calls = 0;
    while calls < MOST_CALLS_TO_TAKE_IT_ALL_IN {
        handle.hand_over_what_waits();
        processor.process(&mut [0.0; TAKEN_IN_FRAMES * 2], 2);
        calls += 1;
        if handle.has_handed_everything_over() {
            break;
        }
    }
    calls
}

#[test]
fn a_thousand_tracks_reaching_every_bus_given_a_latent_plugin_in_one_go_each_get_a_chain_on_the_audio_thread_and_the_buses_room_for_the_longest_reach() {
    let (project, buses) = every_track_into_a_chain_of_every_bus();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));

    every_bus_given_a_latent_plugin(&mut handle, &buses);
    let waiting_at_most = 2 * MAX_TRACKS + 2 * MAX_BUSES + 1;
    assert!(handle.how_many_wait() <= waiting_at_most, "{} commands wait, more than {waiting_at_most}: rooms grown along the way are not superseded", handle.how_many_wait());
    assert!(handle.waiting.iter().skip_while(|waiting| waiting.is_a_room()).all(|waiting| !waiting.is_a_room()), "a bus chain waits ahead of the room it needs");
    let calls = taken_in_while_handed_over(&mut handle, &mut processor);

    assert!(handle.has_handed_everything_over(), "still handing over after {calls} calls");
    assert_eq!(processor.chains.len(), MAX_TRACKS + MAX_BUSES);
    assert!(processor.kept_out_of_each_bus.iter().all(|room| room.room() == MAX_BUSES * EACH_BUS_LATENCY));
    let track_chains = processor.chains.iter().filter(|chain| matches!(chain.strip(), Strip::Track(_)));
    assert!(track_chains.clone().count() == MAX_TRACKS && track_chains.clone().all(|chain| chain.room_to_line_up() == MAX_BUSES * EACH_BUS_LATENCY));
}

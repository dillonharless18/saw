use saw_core::{Automated, ClickSound, Clip, Command, ControlId, CurveEdit, EffectSlotId, Note, Pad, PluginRef, Project, Sound, SoundSettings, StripKey, TimeSignature, TrackId};
use saw_engine::{AudioProcessor, AudioRegion, Bus, BusId, Effect, Filter, FilterDial, FilterMode, FilterSetting, HeardLater, KeyEvent, LiveKeys, MasterLevel, Metronome, Moment, OutputTimestamp, Placed, Reverb, SampleBuffer, ScaledAndRaised, Sequence, SinePerNote, Stereo, Wobble, WobbleRate, WobbleShape, create_engine, voice_ring};

use crate::counting;

use counting::allocations_and_frees_while;

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BLOCK_FRAMES: usize = 512;
const BLOCKS: usize = 20;
const TWO_BARS: u64 = 7_680;
const BEAT: u64 = 960;
const LOUD: u8 = 110;
const A4: u8 = 69;
const C5: u8 = 72;
const A1: u8 = 33;
const E2: u8 = 40;
const A_SECOND_IN: u64 = SAMPLE_RATE as u64;
const SLOWER_BPM: f64 = 90.0;
const TWO_BARS_OF_FRAMES: usize = 4 * SAMPLE_RATE as usize;
const PASSES_PAST_THE_SLOWER_CYCLE_END: usize = 2 * TWO_BARS_OF_FRAMES / (BLOCK_FRAMES * BLOCKS);

fn synth_bass_and_drums() -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, TWO_BARS);
    let tracks = [
        (Sound::Synth, vec![Note::new(A4, 0, TWO_BARS, LOUD), Note::new(C5, BEAT, BEAT, LOUD)]),
        (Sound::Bass, vec![Note::new(A1, 0, BEAT, LOUD), Note::new(E2, BEAT, BEAT, LOUD)]),
        (Sound::DrumKit, vec![Note::new(Pad::Kick.pitch(), 0, BEAT, LOUD), Note::new(Pad::OpenHat.pitch(), BEAT, BEAT, LOUD)]),
    ];
    for (sound, notes) in tracks {
        let clip = p.add_clip(Clip::midi(TWO_BARS, notes));
        let track = p.add_track_playing("Track", sound);
        p.place_clip(track, clip, 0);
    }
    p
}

fn a_block() -> Vec<f32> {
    vec![0.0; BLOCK_FRAMES * CHANNELS]
}

fn sequence_of(p: &Project) -> Sequence {
    Sequence::from_project(p, SAMPLE_RATE)
}

fn processed(processor: &mut AudioProcessor, buffer: &mut [f32]) -> usize {
    allocations_and_frees_while(|| {
        for _ in 0..BLOCKS {
            processor.process(buffer, CHANNELS);
        }
    })
}

#[test]
fn the_count_sees_an_allocation_and_its_free_on_this_thread() {
    assert_eq!(allocations_and_frees_while(|| drop(std::hint::black_box(vec![0u8; 16]))), 2);
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_through_play_load_seek_delete_and_stop() {
    let mut p = synth_bass_and_drums();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();

    handle.load(sequence_of(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");

    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "load");

    handle.seek(A_SECOND_IN);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "seek");

    let sounding = p.tracks()[0].id;
    p.apply(Command::RemoveTrack { track: sounding }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a sounding track deleted");

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_picking_up_a_change_of_sound_settings_while_playing() {
    let mut p = synth_bass_and_drums();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    handle.load(sequence_of(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");

    for track in [p.tracks()[0].id, p.tracks()[1].id] {
        let settings = p.tracks().iter().find(|t| t.id == track).unwrap().sound_settings().unwrap();
        let darker = SoundSettings { settled_cutoff_hz: settings.settled_cutoff_hz / 2.0, gain: settings.gain / 2.0, ..settings };
        p.apply(Command::SetSoundSettings { track, settings: Some(darker) }).unwrap();
        handle.load(sequence_of(&p));
        assert_eq!(processed(&mut processor, &mut buffer), 0, "settings changed while playing");
    }

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

fn two_effects() -> Vec<Box<dyn Effect>> {
    let halved = ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 };
    vec![Box::new(halved), Box::new(halved)]
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_while_effects_run_through_play_load_seek_a_switch_a_new_chain_taking_one_off_and_stop() {
    let p = synth_bass_and_drums();
    let tracks: Vec<TrackId> = p.tracks().iter().map(|track| track.id).collect();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    handle.play_through(tracks[2], Box::new(SinePerNote::new(SAMPLE_RATE)));
    for track in &tracks {
        handle.put_effects_on(*track, two_effects());
    }
    assert_eq!(processed(&mut processor, &mut buffer), 0, "effects taken in");

    handle.load(sequence_of(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");

    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "load");

    handle.seek(A_SECOND_IN);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "seek");

    handle.switch_effect(tracks[0], 1, false);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "an effect switched off");
    handle.switch_effect(tracks[0], 1, true);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "an effect switched on");

    handle.put_effects_on(tracks[0], two_effects());
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a new chain for a sounding track");

    handle.put_effects_on(tracks[1], Vec::new());
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a sounding track's effects taken off");

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

fn saws_reverb() -> Vec<Box<dyn Effect>> {
    vec![Box::new(Reverb::from_state(SAMPLE_RATE, &[]))]
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_running_saws_reverb_through_play_load_seek_stop_and_its_ring_out() {
    let p = synth_bass_and_drums();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    for track in p.tracks() {
        handle.put_effects_on(track.id, saws_reverb());
    }
    assert_eq!(processed(&mut processor, &mut buffer), 0, "taken in");

    handle.load(sequence_of(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");

    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "load");

    handle.seek(A_SECOND_IN);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "seek");

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
    assert_eq!(processed(&mut processor, &mut buffer), 0, "ringing out after stop");
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_ringing_deleted_tracks_out_through_their_reverb_and_latent_effects_an_undo_and_their_let_go() {
    let p = synth_bass_and_drums();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    let [synth, drums] = [0, 2].map(|place| p.tracks()[place].id);
    handle.put_effects_on(synth, saws_reverb());
    handle.put_effects_on(drums, latent_effects());
    handle.load(sequence_of(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");

    let mut deleted = p.clone();
    deleted.apply(Command::RemoveTrack { track: synth }).unwrap();
    deleted.apply(Command::RemoveTrack { track: drums }).unwrap();
    handle.put_effects_on(synth, Vec::new());
    handle.put_effects_on(drums, Vec::new());
    handle.load(sequence_of(&deleted));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "two sounding tracks deleted, ringing out");

    handle.put_effects_on(drums, latent_effects());
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a delete undone while the tails ring");

    for _ in 0..10 {
        assert_eq!(processed(&mut processor, &mut buffer), 0, "rung out and let go");
    }
}

fn saws_filter() -> (Vec<Box<dyn Effect>>, FilterDial) {
    let filter = Filter::from_state(SAMPLE_RATE, &[]);
    let dial = filter.dial();
    (vec![Box::new(filter)], dial)
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_running_saws_filter_through_play_its_knobs_turned_seek_and_stop() {
    let p = synth_bass_and_drums();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    let dials: Vec<FilterDial> = p
        .tracks()
        .iter()
        .map(|track| {
            let (effects, dial) = saws_filter();
            handle.put_effects_on(track.id, effects);
            dial
        })
        .collect();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "taken in");

    handle.load(sequence_of(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");

    for dial in &dials {
        dial.turn_to(FilterSetting { mode: FilterMode::BandPass, cutoff_hz: 400.0, resonance: 1.0, wobble: Wobble { rate: WobbleRate::EighthTriplet, depth: 0.7, shape: WobbleShape::Square } });
    }
    assert_eq!(processed(&mut processor, &mut buffer), 0, "its knobs turned");

    handle.seek(A_SECOND_IN);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "seek");

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

fn with_saws_filter_and_reverb_curved_on_every_knob(mut p: Project) -> Project {
    let tracks: Vec<TrackId> = p.tracks().iter().map(|track| track.id).collect();
    for track in tracks {
        let strip = StripKey::Track(track);
        for id in ["saw:filter", "saw:reverb"] {
            p.apply(Command::AddEffect { strip, effect: PluginRef { id: id.to_string(), state: Vec::new() } }).unwrap();
        }
        let slots: Vec<EffectSlotId> = p.strip(strip).unwrap().effect_slots.iter().map(|slot| slot.id).collect();
        let knobs = [(slots[0], Filter::MODE), (slots[0], Filter::CUTOFF), (slots[0], Filter::RESONANCE), (slots[0], Filter::WOBBLE_RATE), (slots[0], Filter::WOBBLE_DEPTH), (slots[0], Filter::WOBBLE_SHAPE), (slots[1], Reverb::SIZE), (slots[1], Reverb::MIX)];
        for (effect, control) in knobs {
            let of = Automated::Control { strip, effect, control: ControlId(control) };
            for (tick, value) in [(0, 0.1), (BEAT, 0.9), (TWO_BARS, 0.3)] {
                p.apply(Command::EditCurve { of, edit: CurveEdit::Add { tick, value } }).unwrap();
            }
        }
    }
    p
}

fn saws_filter_and_reverb_placed() -> Vec<Box<dyn Effect>> {
    vec![Placed::boxed(0, "saw:filter", Box::new(Filter::from_state(SAMPLE_RATE, &[]))), Placed::boxed(1, "saw:reverb", Box::new(Reverb::new(SAMPLE_RATE)))]
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_running_saws_filter_and_reverb_on_curves_through_play_load_seek_wrap_and_stop() {
    let mut p = with_saws_filter_and_reverb_curved_on_every_knob(synth_bass_and_drums());
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    for track in p.tracks() {
        handle.put_effects_on(track.id, saws_filter_and_reverb_placed());
    }
    assert_eq!(processed(&mut processor, &mut buffer), 0, "taken in");

    handle.load(sequence_of(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");

    p.apply(Command::SetTempo { bpm: SLOWER_BPM }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a new tempo moves every curve");

    handle.seek(A_SECOND_IN);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "seek");

    for _ in 0..PASSES_PAST_THE_SLOWER_CYCLE_END {
        assert_eq!(processed(&mut processor, &mut buffer), 0, "past the cycle's end");
    }

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_playing_through_an_instrument_through_play_load_tempo_seek_wrap_a_new_instrument_and_stop() {
    let mut p = synth_bass_and_drums();
    let tracks: Vec<TrackId> = p.tracks().iter().map(|track| track.id).collect();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    for track in &tracks {
        handle.play_through(*track, Box::new(SinePerNote::new(SAMPLE_RATE)));
    }
    assert_eq!(processed(&mut processor, &mut buffer), 0, "instruments taken in");

    handle.load(sequence_of(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");

    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "load");

    p.apply(Command::SetTempo { bpm: SLOWER_BPM }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a new tempo");

    handle.seek(A_SECOND_IN);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "seek");

    for pass in 0..PASSES_PAST_THE_SLOWER_CYCLE_END {
        assert_eq!(processed(&mut processor, &mut buffer), 0, "towards the wrap, {pass}");
    }

    handle.play_through(tracks[0], Box::new(SinePerNote::new(SAMPLE_RATE)));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a new instrument for a sounding track");

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

const MANY_INSTRUMENTS: usize = 20;

#[test]
fn the_audio_thread_neither_allocates_nor_frees_taking_in_and_playing_through_more_instruments_than_its_first_room_for_what_they_owe() {
    let mut p = synth_bass_and_drums();
    for _ in 0..MANY_INSTRUMENTS {
        let clip = p.add_clip(Clip::midi(TWO_BARS, vec![Note::new(A4, 0, BEAT, LOUD)]));
        let track = p.add_track_playing("Track", Sound::Synth);
        p.place_clip(track, clip, 0);
    }
    let tracks: Vec<TrackId> = p.tracks().iter().map(|track| track.id).collect();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    for track in &tracks {
        handle.play_through(*track, Box::new(SinePerNote::new(SAMPLE_RATE)));
    }
    assert_eq!(processed(&mut processor, &mut buffer), 0, "instruments and room taken in");

    handle.load(sequence_of(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_measuring_levels_through_effects_and_an_instrument_while_they_are_taken() {
    let p = synth_bass_and_drums();
    let tracks: Vec<TrackId> = p.tracks().iter().map(|track| track.id).collect();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    handle.play_through(tracks[0], Box::new(SinePerNote::new(SAMPLE_RATE)));
    handle.put_effects_on(tracks[1], two_effects());
    handle.load(sequence_of(&p));
    handle.play();

    for block in 0..BLOCKS {
        let counted = allocations_and_frees_while(|| processor.process(&mut buffer, CHANNELS));
        assert_eq!(counted, 0, "block {block}");
        assert!(!handle.take_levels().is_empty(), "block {block} is measured");
        assert_ne!(handle.take_master_level(), MasterLevel::SILENT, "block {block}'s master is measured");
    }
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_routing_tracks_through_buses_with_effects_through_play_a_reroute_a_solo_a_latent_bus_a_removal_and_stop() {
    let p = synth_bass_and_drums();
    let tracks: Vec<TrackId> = p.tracks().iter().map(|track| track.id).collect();
    let (drums, keys) = (BusId(1), BusId(2));
    let routed = |buses: &[Bus], outputs: &[(TrackId, BusId)]| sequence_of(&p).through_buses(buses, outputs);
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    handle.put_switched_effects_on_bus(drums, two_effects(), &[]);
    handle.load(routed(&[Bus::new(drums), Bus::new(keys)], &[(tracks[2], drums), (tracks[0], keys)]));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play through buses");

    handle.load(routed(&[Bus::new(drums), Bus::new(keys)], &[(tracks[2], keys), (tracks[1], drums)]));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a reroute");

    handle.load(routed(&[Bus { soloed: true, ..Bus::new(drums) }, Bus::new(keys)], &[(tracks[1], drums)]));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a bus soloed");

    handle.switch_bus_effect(drums, 0, false);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a bus effect switched off");

    handle.put_switched_effects_on_bus(keys, latent_effects(), &[]);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a latent bus");

    handle.load(routed(&[Bus::new(keys)], &[(tracks[1], keys)]));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a bus removed");

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_feeding_buses_by_sends_through_play_a_new_amount_a_bus_fed_by_a_bus_a_removal_and_stop() {
    let mut p = synth_bass_and_drums();
    let tracks: Vec<TrackId> = p.tracks().iter().map(|track| track.id).collect();
    for name in ["Echo", "Room"] {
        p.apply(Command::AddBus { name: name.into() }).unwrap();
    }
    let (echo, room) = (p.buses()[0].id, p.buses()[1].id);
    let send = |p: &mut Project, strip: StripKey, bus: saw_core::BusId, amount: u8| p.apply(Command::AddSend { strip, place: 0, bus, amount }).unwrap();
    send(&mut p, StripKey::Track(tracks[0]), echo, 40);
    send(&mut p, StripKey::Track(tracks[2]), room, 60);
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    handle.put_switched_effects_on_bus(BusId(echo.0), two_effects(), &[]);
    handle.load(sequence_of(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play with sends");

    p.apply(Command::SetSend { strip: StripKey::Track(tracks[0]), bus: echo, amount: 90 }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a new amount");

    send(&mut p, StripKey::Bus(echo), room, 50);
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a bus fed by a bus");

    p.apply(Command::RemoveBus { bus: room }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a bus removed with its sends");

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_lining_sends_up_with_latent_buses_through_play_a_new_send_a_later_bus_a_track_with_effects_and_stop() {
    let mut p = synth_bass_and_drums();
    let tracks: Vec<TrackId> = p.tracks().iter().map(|track| track.id).collect();
    for name in ["Group", "Echo"] {
        p.apply(Command::AddBus { name: name.into() }).unwrap();
    }
    let (group, echo) = (p.buses()[0].id, p.buses()[1].id);
    p.apply(Command::RouteTrack { track: tracks[0], output: saw_core::Output::Bus(group) }).unwrap();
    p.apply(Command::AddSend { strip: StripKey::Track(tracks[0]), place: 0, bus: echo, amount: 40 }).unwrap();
    let later_by = |frames: usize| -> Vec<Box<dyn Effect>> { vec![Box::new(HeardLater::by(frames))] };
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    handle.put_switched_effects_on_bus(BusId(group.0), later_by(BLOCK_FRAMES + 7), &[]);
    handle.load(sequence_of(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play a track on a latent bus sending to another");

    p.apply(Command::AddSend { strip: StripKey::Track(tracks[1]), place: 0, bus: group, amount: 60 }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a new send into a latent bus");

    handle.put_switched_effects_on_bus(BusId(echo.0), later_by(3 * BLOCK_FRAMES), &[]);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a bus later than the room held");

    handle.put_effects_on(tracks[2], latent_effects());
    p.apply(Command::AddSend { strip: StripKey::Track(tracks[2]), place: 0, bus: echo, amount: 30 }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a latent track sending to a later bus");

    p.apply(Command::RemoveSend { strip: StripKey::Track(tracks[1]), bus: group }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a send into a latent bus removed, faded out and its stand-in chain let go");

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_lining_buses_up_with_the_latent_buses_they_send_to_through_play_a_chain_of_buses_a_later_bus_and_stop() {
    let mut p = synth_bass_and_drums();
    let tracks: Vec<TrackId> = p.tracks().iter().map(|track| track.id).collect();
    for name in ["Group", "Room", "Hall"] {
        p.apply(Command::AddBus { name: name.into() }).unwrap();
    }
    let (group, room, hall) = (p.buses()[0].id, p.buses()[1].id, p.buses()[2].id);
    p.apply(Command::RouteTrack { track: tracks[0], output: saw_core::Output::Bus(group) }).unwrap();
    p.apply(Command::AddSend { strip: StripKey::Bus(group), place: 0, bus: room, amount: 40 }).unwrap();
    let later_by = |frames: usize| -> Vec<Box<dyn Effect>> { vec![Box::new(HeardLater::by(frames))] };
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    handle.put_switched_effects_on_bus(BusId(room.0), later_by(BLOCK_FRAMES + 7), &[]);
    handle.load(sequence_of(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play a bus sending into a latent bus");

    p.apply(Command::AddSend { strip: StripKey::Bus(room), place: 0, bus: hall, amount: 60 }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a chain of three buses");

    handle.put_switched_effects_on_bus(BusId(hall.0), later_by(3 * BLOCK_FRAMES), &[]);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "the last bus later than the room held");

    p.apply(Command::RemoveSend { strip: StripKey::Bus(room), bus: hall }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a bus's send into a latent bus removed and faded out");

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_with_every_bus_latent_in_a_chain_of_sixty_four_each_sending_on_through_play_a_track_moved_a_send_removed_and_stop() {
    let mut p = synth_bass_and_drums();
    let tracks: Vec<TrackId> = p.tracks().iter().map(|track| track.id).collect();
    for place in 0..saw_core::MAX_BUSES {
        p.apply(Command::AddBus { name: format!("Bus {place}") }).unwrap();
    }
    let buses: Vec<saw_core::BusId> = p.buses().iter().map(|bus| bus.id).collect();
    for (from, to) in buses.iter().zip(&buses[1..]) {
        p.apply(Command::AddSend { strip: StripKey::Bus(*from), place: 0, bus: *to, amount: 50 }).unwrap();
    }
    for (from, to) in buses.iter().zip(&buses[3..]).step_by(2) {
        p.apply(Command::AddSend { strip: StripKey::Bus(*from), place: 0, bus: *to, amount: 25 }).unwrap();
    }
    p.apply(Command::RouteTrack { track: tracks[0], output: saw_core::Output::Bus(buses[0]) }).unwrap();
    p.apply(Command::AddSend { strip: StripKey::Track(tracks[1]), place: 0, bus: buses[40], amount: 60 }).unwrap();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    handle.put_effects_on(tracks[2], latent_effects());
    for bus in &buses {
        handle.put_switched_effects_on_bus(BusId(bus.0), vec![Box::new(HeardLater::by(9))], &[]);
    }
    handle.load(sequence_of(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play through sixty-four latent buses");

    p.apply(Command::RouteTrack { track: tracks[0], output: saw_core::Output::Bus(buses[20]) }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a track moved to a bus in the middle of the chain");

    p.apply(Command::RemoveSend { strip: StripKey::Bus(buses[30]), bus: buses[31] }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a send in the middle of the chain removed and faded out");

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

const TRACKS_TAKEN_IN_AT_ONCE: usize = 200;
const OWN_PLUGINS_EVERY: usize = 50;

#[test]
fn the_audio_thread_neither_allocates_nor_frees_with_as_many_tracks_as_a_project_holds_on_a_latent_bus_through_play_a_move_past_the_64th_a_removal_and_stop() {
    let mut p = synth_bass_and_drums();
    p.apply(Command::AddBus { name: "Latent".to_owned() }).unwrap();
    p.apply(Command::AddBus { name: "Plain".to_owned() }).unwrap();
    let (latent, plain) = (p.buses()[0].id, p.buses()[1].id);
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    handle.put_switched_effects_on_bus(BusId(latent.0), vec![Box::new(HeardLater::by(9))], &[]);
    while p.tracks().len() < saw_core::MAX_TRACKS {
        for _ in 0..TRACKS_TAKEN_IN_AT_ONCE.min(saw_core::MAX_TRACKS - p.tracks().len()) {
            let clip = p.add_clip(Clip::midi(TWO_BARS, vec![Note::new(A4, BEAT * (p.tracks().len() % 8) as u64, BEAT, LOUD)]));
            let track = p.add_track_playing("Track", Sound::Synth);
            p.place_clip(track, clip, 0);
            p.apply(Command::RouteTrack { track, output: saw_core::Output::Bus(latent) }).unwrap();
            if p.tracks().len().is_multiple_of(OWN_PLUGINS_EVERY) {
                handle.put_effects_on(track, latent_effects());
            }
        }
        handle.load(sequence_of(&p));
        assert_eq!(processed(&mut processor, &mut buffer), 0, "taking in {} tracks", p.tracks().len());
    }
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play a thousand tracks through a latent bus");

    let last = p.tracks().last().unwrap().id;
    p.apply(Command::RouteTrack { track: last, output: saw_core::Output::Bus(plain) }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "the last track moved to a plain bus");

    p.apply(Command::RemoveTrack { track: p.tracks()[1].id }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a track removed, moving every one after it down a strip");

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

fn latent_effects() -> Vec<Box<dyn Effect>> {
    vec![Box::new(HeardLater::by(BLOCK_FRAMES + 7)), Box::new(ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 })]
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_working_tracks_ahead_of_latent_effects_through_play_load_tempo_seek_wrap_a_new_chain_and_stop() {
    let mut p = synth_bass_and_drums();
    let tracks: Vec<TrackId> = p.tracks().iter().map(|track| track.id).collect();
    let regions = audio_on_every_track(&p);
    let with_audio = |p: &Project| Sequence::from_project_with_audio(p, SAMPLE_RATE, &regions);
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    handle.play_through(tracks[2], Box::new(SinePerNote::new(SAMPLE_RATE)));
    for track in &tracks {
        handle.put_effects_on(*track, latent_effects());
    }
    assert_eq!(processed(&mut processor, &mut buffer), 0, "latent effects taken in");

    handle.load(with_audio(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");

    p.apply(Command::SetTempo { bpm: SLOWER_BPM }).unwrap();
    handle.load(with_audio(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a new tempo");

    handle.seek(A_SECOND_IN);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "seek");

    for pass in 0..PASSES_PAST_THE_SLOWER_CYCLE_END {
        assert_eq!(processed(&mut processor, &mut buffer), 0, "towards the wrap, {pass}");
    }

    handle.put_effects_on(tracks[0], latent_effects());
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a new latent chain for a sounding track");

    handle.put_effects_on(tracks[1], Vec::new());
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a latent chain taken off a sounding track");

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

fn audio_on_every_track(p: &Project) -> Vec<AudioRegion> {
    let buffer = SampleBuffer::new(vec![Stereo::centred(0.25); TWO_BARS_OF_FRAMES]);
    p.tracks()
        .iter()
        .map(|track| AudioRegion {
            track: track.id,
            start_tick: 0,
            end_tick: TWO_BARS,
            buffer: buffer.clone(),
            source_start: 0,
            source_frames: TWO_BARS_OF_FRAMES,
            repeat: false,
            fades: saw_engine::RegionFades::NONE,
        })
        .collect()
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_with_audio_through_play_load_tempo_seek_wrap_removal_and_stop() {
    let mut p = synth_bass_and_drums();
    let regions = audio_on_every_track(&p);
    let with_audio = |p: &Project| Sequence::from_project_with_audio(p, SAMPLE_RATE, &regions);
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();

    handle.load(with_audio(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");

    handle.load(with_audio(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "load");

    p.apply(Command::SetTempo { bpm: SLOWER_BPM }).unwrap();
    handle.load(with_audio(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a new tempo");

    handle.seek(A_SECOND_IN);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "seek");

    for pass in 0..PASSES_PAST_THE_SLOWER_CYCLE_END {
        assert_eq!(processed(&mut processor, &mut buffer), 0, "towards the wrap, {pass}");
    }

    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "the audio taken away");

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

fn curved_over_the_cycle_on_every_setting(mut p: Project) -> Project {
    let tracks: Vec<TrackId> = p.tracks().iter().map(|track| track.id).collect();
    let on_every_track = tracks.iter().flat_map(|&track| [Automated::Volume(track), Automated::Pan(track)]);
    for of in on_every_track.chain([Automated::MasterVolume]) {
        let (low, high) = (*of.range().start(), *of.range().end());
        for (tick, value) in [(0, high), (BEAT, (low + high) / 2.0), (TWO_BARS - BEAT, low)] {
            p.apply(Command::EditCurve { of, edit: CurveEdit::Add { tick, value } }).unwrap();
        }
    }
    p
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_while_curves_play_through_play_load_seek_the_wrap_and_stop() {
    let p = curved_over_the_cycle_on_every_setting(synth_bass_and_drums());
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();

    handle.load(sequence_of(&p));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");

    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "load");

    handle.seek(A_SECOND_IN);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "seek");

    for pass in 0..PASSES_PAST_THE_SLOWER_CYCLE_END {
        assert_eq!(processed(&mut processor, &mut buffer), 0, "through the wrap, {pass}");
    }

    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

fn looped_audio_on_every_track(p: &Project) -> Vec<AudioRegion> {
    let buffer = SampleBuffer::new(vec![Stereo::centred(0.25); TWO_BARS_OF_FRAMES / 2]);
    let each_time_through = |track: TrackId, start_tick: u64, repeat: bool| AudioRegion {
        track,
        start_tick,
        end_tick: start_tick + TWO_BARS / 2,
        buffer: buffer.clone(),
        source_start: 0,
        source_frames: TWO_BARS_OF_FRAMES / 2,
        repeat,
        fades: saw_engine::RegionFades::NONE,
    };
    p.tracks().iter().flat_map(|track| [each_time_through(track.id, 0, false), each_time_through(track.id, TWO_BARS / 2, true)]).collect()
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_carrying_a_looped_audio_clip_on_into_its_repeat_or_letting_go_at_the_wrap() {
    let p = synth_bass_and_drums();
    let regions = looped_audio_on_every_track(&p);
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    handle.load(Sequence::from_project_with_audio(&p, SAMPLE_RATE, &regions));
    handle.play();

    for blocks in 0..2 * PASSES_PAST_THE_SLOWER_CYCLE_END {
        assert_eq!(processed(&mut processor, &mut buffer), 0, "through the seam and the wrap, {blocks}");
    }
}

#[test]
fn what_the_audio_thread_handed_back_is_freed_when_the_handle_is_asked_with_nothing_sent() {
    let p = synth_bass_and_drums();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    handle.load(sequence_of(&p));
    handle.load(sequence_of(&p));
    processed(&mut processor, &mut buffer);

    assert!(allocations_and_frees_while(|| handle.free_what_the_audio_thread_handed_back()) > 0);
    assert_eq!(allocations_and_frees_while(|| handle.free_what_the_audio_thread_handed_back()), 0);
}

#[test]
fn publishing_when_each_block_is_heard_neither_allocates_nor_frees() {
    let p = synth_bass_and_drums();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    handle.load(sequence_of(&p));
    handle.play();
    processed(&mut processor, &mut buffer);

    let heard_at = allocations_and_frees_while(|| {
        for block in 0..BLOCKS as u64 {
            let at = Moment::from_nanos(block * 10_000_000);
            processor.process_heard_at(&mut buffer, CHANNELS, OutputTimestamp { callback: at, playback: at });
        }
    });

    assert_eq!(heard_at, 0);
}

#[test]
fn the_mic_callback_neither_allocates_nor_frees_with_room_in_the_ring_or_none() {
    let (mut capture, captured) = voice_ring(SAMPLE_RATE as usize, SAMPLE_RATE);
    let stereo_block = vec![0.25; BLOCK_FRAMES * CHANNELS];

    let with_room = allocations_and_frees_while(|| capture.take(&stereo_block, CHANNELS, Moment::from_nanos(1)));
    let filling_and_full = allocations_and_frees_while(|| {
        for block in 0..BLOCKS as u64 * 10 {
            capture.take(&stereo_block, CHANNELS, Moment::from_nanos(block));
        }
    });

    assert_eq!((with_room, filling_and_full), (0, 0));
    assert!(captured.dropped() > 0, "the ring filled");
}

const STOPPED_AND_PLAYING: [bool; 2] = [false, true];

fn keys_on_every_track(keys: &mut LiveKeys, tracks: &[TrackId], event: KeyEvent) -> usize {
    allocations_and_frees_while(|| {
        for &track in tracks {
            keys.key(track, event);
        }
    })
}

#[test]
fn live_keys_neither_allocate_nor_free_when_pressed_or_played_stopped_or_playing() {
    let p = synth_bass_and_drums();
    let tracks: Vec<TrackId> = p.tracks().iter().map(|track| track.id).collect();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut keys = handle.take_live_keys().unwrap();
    let mut buffer = a_block();
    handle.load(sequence_of(&p));
    processed(&mut processor, &mut buffer);

    for playing in STOPPED_AND_PLAYING {
        if playing {
            handle.play();
        }
        for pitch in [A1, Pad::Kick.pitch(), A4] {
            assert_eq!(keys_on_every_track(&mut keys, &tracks, KeyEvent::Down { pitch, velocity: LOUD }), 0, "{playing}: pressed");
        }
        assert_eq!(processed(&mut processor, &mut buffer), 0, "{playing}: key-downs");

        assert_eq!(keys_on_every_track(&mut keys, &tracks, KeyEvent::Up { pitch: A4 }), 0, "{playing}: let go");
        assert_eq!(processed(&mut processor, &mut buffer), 0, "{playing}: key-ups");

        assert_eq!(allocations_and_frees_while(|| keys.all_keys_up()), 0, "{playing}: all keys up sent");
        assert_eq!(processed(&mut processor, &mut buffer), 0, "{playing}: all keys up");
    }
}

const PASSES_PAST_THE_CYCLE_END: usize = TWO_BARS_OF_FRAMES / (BLOCK_FRAMES * BLOCKS) + 1;
const NANOS_A_BLOCK: u64 = 1_000_000_000 * BLOCK_FRAMES as u64 / SAMPLE_RATE as u64;
const A_LATENCY_OF_25_MS: u64 = 25_000_000;

fn processed_heard_late(processor: &mut AudioProcessor, buffer: &mut [f32]) -> usize {
    allocations_and_frees_while(|| {
        for block in 0..BLOCKS as u64 {
            let callback = Moment::from_nanos(block * NANOS_A_BLOCK);
            let playback = Moment::from_nanos(block * NANOS_A_BLOCK + A_LATENCY_OF_25_MS);
            processor.process_heard_at(buffer, CHANNELS, OutputTimestamp { callback, playback });
        }
    })
}

#[test]
fn recording_heard_late_neither_allocates_nor_frees_through_record_keys_a_wrap_a_load_and_stop() {
    let mut p = synth_bass_and_drums();
    let recorded_track = p.tracks()[0].id;
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut keys = handle.take_live_keys().unwrap();
    let mut recorded = handle.take_recorded().unwrap();
    let mut buffer = a_block();
    handle.load(sequence_of(&p));
    processed_heard_late(&mut processor, &mut buffer);

    handle.record(recorded_track);
    assert_eq!(processed_heard_late(&mut processor, &mut buffer), 0, "record");

    for pitch in [A4, C5] {
        keys.key(recorded_track, KeyEvent::Down { pitch, velocity: LOUD });
    }
    assert_eq!(processed_heard_late(&mut processor, &mut buffer), 0, "key-downs");
    keys.key(recorded_track, KeyEvent::Up { pitch: A4 });
    assert_eq!(processed_heard_late(&mut processor, &mut buffer), 0, "a key-up");

    for pass in 0..PASSES_PAST_THE_CYCLE_END {
        assert_eq!(processed_heard_late(&mut processor, &mut buffer), 0, "over the wrap, {pass}");
    }

    keys.key(recorded_track, KeyEvent::Down { pitch: A4, velocity: LOUD });
    p.apply(Command::SetTempo { bpm: SLOWER_BPM }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed_heard_late(&mut processor, &mut buffer), 0, "a load at a new tempo");

    keys.all_keys_up();
    assert_eq!(processed_heard_late(&mut processor, &mut buffer), 0, "all keys up");

    keys.key(recorded_track, KeyEvent::Down { pitch: A4, velocity: LOUD });
    handle.stop();
    assert_eq!(processed_heard_late(&mut processor, &mut buffer), 0, "stop");

    assert!(recorded.by_ref().count() > 0, "the take came back");
}

#[test]
fn the_metronome_neither_allocates_nor_frees_switched_on_and_off_through_play_seek_a_wrap_a_new_tempo_and_stop() {
    let mut p = synth_bass_and_drums();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    handle.load(sequence_of(&p));
    processed(&mut processor, &mut buffer);

    handle.metronome(Metronome::On);
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");

    handle.seek(A_SECOND_IN);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "seek");

    for pass in 0..PASSES_PAST_THE_CYCLE_END {
        assert_eq!(processed(&mut processor, &mut buffer), 0, "over the wrap, {pass}");
    }

    p.apply(Command::SetTempo { bpm: SLOWER_BPM }).unwrap();
    handle.load(sequence_of(&p));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a load at a new tempo");

    handle.metronome(Metronome::Off);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "switched off");
    handle.metronome(Metronome::On);
    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

const A_BAR_OF_FRAMES: usize = TWO_BARS_OF_FRAMES / 2;
const PROCESSED_THROUGH_A_BAR: usize = A_BAR_OF_FRAMES / (BLOCK_FRAMES * BLOCKS) + 1;

#[test]
fn the_clicks_sound_and_a_try_neither_allocate_nor_free_through_a_bar_and_ended_by_play_or_stop() {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = a_block();
    handle.load(sequence_of(&synth_bass_and_drums()));
    processed(&mut processor, &mut buffer);

    handle.sound_the_click(ClickSound::new(40, -5, 100).unwrap());
    handle.try_the_click();
    for pass in 0..PROCESSED_THROUGH_A_BAR {
        assert_eq!(processed(&mut processor, &mut buffer), 0, "a try, {pass}");
    }

    handle.try_the_click();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a try again");
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play ends it");
    handle.sound_the_click(ClickSound::AS_BUILT);
    handle.try_the_click();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a sound and a try while playing");
    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

#[test]
fn a_count_in_neither_allocates_nor_frees_through_its_bar_keys_the_take_after_it_and_a_stop_during_one() {
    let p = synth_bass_and_drums();
    let recorded_track = p.tracks()[0].id;
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut keys = handle.take_live_keys().unwrap();
    let mut recorded = handle.take_recorded().unwrap();
    let mut buffer = a_block();
    handle.load(sequence_of(&p));
    processed(&mut processor, &mut buffer);

    handle.record_counting_in(recorded_track);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "record counting in");
    keys.key(recorded_track, KeyEvent::Down { pitch: A4, velocity: LOUD });
    for block in 0..PROCESSED_THROUGH_A_BAR {
        assert_eq!(processed(&mut processor, &mut buffer), 0, "through the count-in into the take, {block}");
    }
    keys.key(recorded_track, KeyEvent::Up { pitch: A4 });
    keys.key(recorded_track, KeyEvent::Down { pitch: C5, velocity: LOUD });
    assert_eq!(processed(&mut processor, &mut buffer), 0, "a key in the take");
    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
    assert!(recorded.by_ref().count() > 0, "the take came back");

    handle.record_counting_in(recorded_track);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "counting in again");
    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop during the count-in");
}

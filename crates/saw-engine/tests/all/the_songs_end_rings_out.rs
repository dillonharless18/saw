use saw_core::{Clip, Command, Cycling, Note, Pad, Project, Sound, TimeSignature};
use saw_engine::{AudioProcessor, EngineHandle, Sequence, Stereo, create_engine, render_to_the_end};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BEAT: u64 = 960;
const BAR: u64 = 4 * BEAT;
const SONG_END: usize = 2 * 2 * SAMPLE_RATE as usize;
const BLOCK: usize = 512;
const PAST_THE_STOP_FADE: usize = SAMPLE_RATE as usize * 3 / 100;
const THE_STOP_FADE: usize = SAMPLE_RATE as usize / 50;
const LONGER_THAN_THE_CRASH_RINGS: usize = 8 * SAMPLE_RATE as usize;
const HEARD: f32 = 1e-3;
const THE_SECOND_BAR: u64 = 2 * SAMPLE_RATE as u64;

fn a_crash_just_before_the_end_of_two_bars() -> Project {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 2 }).unwrap();
    project.apply(Command::SetCycling { cycling: Cycling::Off }).unwrap();
    let clip = project.add_clip(Clip::midi(2 * BAR, vec![Note::new(Pad::Crash.pitch(), 2 * BAR - BEAT / 2, BEAT / 4, 110)]));
    let kit = project.add_track_playing("Kit", Sound::DrumKit);
    project.place_clip(kit, clip, 0);
    project
}

fn playing(project: &Project) -> (EngineHandle, AudioProcessor) {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    handle.play();
    (handle, processor)
}

fn heard_for(processor: &mut AudioProcessor, frames: usize) -> Vec<Stereo> {
    let mut call = vec![0.0; BLOCK * CHANNELS];
    let mut heard = Vec::new();
    while heard.len() < frames {
        processor.process(&mut call, CHANNELS);
        heard.extend(call.chunks(CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }));
    }
    heard
}

fn loudest(frames: &[Stereo]) -> f32 {
    frames.iter().map(|frame| frame.left.abs().max(frame.right.abs())).fold(0.0, f32::max)
}

fn ringing_out_past_the_end() -> (EngineHandle, AudioProcessor) {
    let (handle, mut processor) = playing(&a_crash_just_before_the_end_of_two_bars());
    heard_for(&mut processor, SONG_END + PAST_THE_STOP_FADE);
    (handle, processor)
}

#[test]
fn reaching_the_songs_end_stops_the_transport_at_once_and_holds_the_playhead_there_while_the_song_rings_out() {
    let (handle, mut processor) = playing(&a_crash_just_before_the_end_of_two_bars());

    let heard = heard_for(&mut processor, SONG_END + PAST_THE_STOP_FADE);

    assert!(!handle.is_playing(), "stopped at the end");
    assert_eq!(handle.playhead_frame(), SONG_END as u64, "the playhead waits at the end");
    assert!(loudest(&heard[heard.len() - BLOCK..]) > HEARD, "the crash rings on past the stop's fade");
}

#[test]
fn once_the_ring_out_has_died_away_the_playhead_goes_back_to_where_play_started() {
    let (handle, mut processor) = ringing_out_past_the_end();

    let heard = heard_for(&mut processor, LONGER_THAN_THE_CRASH_RINGS);

    assert_eq!(handle.playhead_frame(), 0, "back home");
    assert_eq!(loudest(&heard[heard.len() - BLOCK..]), 0.0, "silent");
}

#[test]
fn play_pressed_while_the_song_rings_out_plays_again_from_where_play_started_with_the_ring_out_going_on_beneath() {
    let (mut handle, mut processor) = ringing_out_past_the_end();

    handle.play();
    let played_again = heard_for(&mut processor, BLOCK);

    assert!(handle.is_playing());
    assert_eq!(handle.playhead_frame(), BLOCK as u64, "from the song's start");
    assert!(loudest(&played_again) > HEARD, "the crash still rings, where the song's start is silent");
}

#[test]
fn stop_pressed_while_the_song_rings_out_fades_it_out_over_twenty_ms() {
    let (mut handle, mut processor) = ringing_out_past_the_end();

    handle.stop();
    let stopped = heard_for(&mut processor, THE_STOP_FADE + 2 * BLOCK);

    assert!(loudest(&stopped[..BLOCK]) > HEARD, "faded, not cut");
    assert_eq!(loudest(&stopped[THE_STOP_FADE + BLOCK..]), 0.0, "gone once the fade is over");
    assert_eq!(handle.playhead_frame(), 0, "and the playhead goes back home");
}

#[test]
fn a_seek_while_the_song_rings_out_moves_the_playhead_there_and_lets_it_ring_on() {
    let (mut handle, mut processor) = ringing_out_past_the_end();

    handle.seek(THE_SECOND_BAR);
    let after_the_seek = heard_for(&mut processor, BLOCK);

    assert!(!handle.is_playing());
    assert_eq!(handle.playhead_frame(), THE_SECOND_BAR, "the playhead moves to the seek");
    assert!(loudest(&after_the_seek) > HEARD, "the crash rings on");
}

fn made_a_bar_longer_with_a_note_held_across_the_old_end(project: &Project) -> Project {
    let mut longer = project.clone();
    longer.apply(Command::SetLength { bars: 3 }).unwrap();
    let clip = longer.add_clip(Clip::midi(2 * BAR, vec![Note::new(60, 0, 2 * BAR, 110)]));
    let synth = longer.add_track_playing("Synth", Sound::Synth);
    longer.place_clip(synth, clip, BAR);
    longer
}

#[test]
fn an_edit_loaded_while_the_song_rings_out_starts_nothing_under_the_waiting_playhead() {
    let project = a_crash_just_before_the_end_of_two_bars();
    let heard_after = |edited: &Project| {
        let (mut handle, mut processor) = ringing_out_past_the_end();
        handle.load(Sequence::from_project(edited, SAMPLE_RATE));
        heard_for(&mut processor, 8 * BLOCK)
    };

    let edited = heard_after(&made_a_bar_longer_with_a_note_held_across_the_old_end(&project));

    assert!(loudest(&edited) > HEARD, "the crash rings on");
    assert_eq!(edited, heard_after(&project), "and nothing else is heard");
}

#[test]
fn a_synths_and_a_basss_release_past_the_end_are_heard_in_playback_as_in_the_export() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 2 }).unwrap();
    project.apply(Command::SetCycling { cycling: Cycling::Off }).unwrap();
    for (name, sound, pitch) in [("Synth", Sound::Synth, 64), ("Bass", Sound::Bass, 40)] {
        let clip = project.add_clip(Clip::midi(2 * BAR, vec![Note::new(pitch, BAR, BAR, 110)]));
        let track = project.add_track_playing(name, sound);
        project.place_clip(track, clip, 0);
    }
    let exported = render_to_the_end(&project, &[]).frames;

    let (_handle, mut processor) = playing(&project);
    let played = heard_for(&mut processor, exported.len());

    assert!(loudest(&exported[SONG_END + PAST_THE_STOP_FADE..]) > HEARD, "the releases ring past the stop's fade");
    let apart = exported.iter().zip(&played).map(|(one, other)| (one.left - other.left).abs().max((one.right - other.right).abs())).fold(0.0, f32::max);
    assert!(apart <= 1.0 / 8_388_608.0, "within one step of a 24-bit file: {apart}");
}

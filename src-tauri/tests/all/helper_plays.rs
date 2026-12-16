use saw_core::{Note, Project, TrackId};
use saw_engine::{AT_THE_RUNS_START, Instrument, NoteEvent, PlayingThrough, Stereo, render_to_the_end_through};
use saw_lib::plugin_helper::started_in_a_helper;
use saw_plugin_host::{Deadline, Reply, Request};

use crate::common::{A4, BEAT, BLOCK_FRAMES, C5, FAKE_TONE, FRAMES_A_BEAT, LOUD, SAMPLE_RATE, first_sounding, in_a_helper, in_a_helper_with, played_back, project_playing, the_fake_tone_in_this_process, the_fake_helper};

const A_FEW_TICKS: u64 = 7;
const TWO_BEATS_AND_A_BIT: usize = 2 * FRAMES_A_BEAT + 3 * BLOCK_FRAMES;
const A_SINE_STARTS_AT_ZERO: usize = 1;
const TRIES_ON_A_BUSY_MACHINE: usize = 3;

fn a_note_on_the_second_beat_and_one_just_after() -> Vec<Note> {
    vec![Note::new(A4, BEAT, BEAT / 2, LOUD), Note::new(C5, BEAT + A_FEW_TICKS, BEAT, LOUD)]
}

fn played_back_in_this_process(project: &Project, track: TrackId) -> Vec<Stereo> {
    played_back(project, vec![(track, Box::new(the_fake_tone_in_this_process()))], TWO_BEATS_AND_A_BIT)
}

#[test]
fn the_fake_plugin_run_in_the_helper_plays_its_notes_through_the_engine_at_the_frames_it_does_in_this_process() {
    let (project, track) = project_playing(a_note_on_the_second_beat_and_one_just_after());
    let (_helper, instrument) = in_a_helper(FAKE_TONE);

    let through_the_helper = played_back(&project, vec![(track, Box::new(instrument))], TWO_BEATS_AND_A_BIT);
    let in_this_process = played_back_in_this_process(&project, track);

    assert_eq!(through_the_helper, in_this_process);
    let sounding = first_sounding(&through_the_helper).expect("the note is heard");
    assert!((FRAMES_A_BEAT..=FRAMES_A_BEAT + A_SINE_STARTS_AT_ZERO).contains(&sounding), "first heard at {sounding}, the beat is at {FRAMES_A_BEAT}");
}

#[test]
fn played_back_with_the_deadline_used_live_the_helper_keeps_time_as_this_process_does() {
    let (project, track) = project_playing(a_note_on_the_second_beat_and_one_just_after());
    let in_this_process = played_back_in_this_process(&project, track);

    let mut through_the_helper = Vec::new();
    for _ in 0..TRIES_ON_A_BUSY_MACHINE {
        let (_helper, instrument) = in_a_helper_with(FAKE_TONE, Deadline::SharedInEachCallback);
        through_the_helper = played_back(&project, vec![(track, Box::new(instrument))], TWO_BEATS_AND_A_BIT);
        if through_the_helper == in_this_process {
            break;
        }
    }

    assert_eq!(through_the_helper, in_this_process, "a fresh helper missed the live deadline in each of {TRIES_ON_A_BUSY_MACHINE} tries");
}

#[test]
fn an_offline_render_through_the_helper_is_the_render_in_this_process() {
    let (project, track) = project_playing(a_note_on_the_second_beat_and_one_just_after());
    let (_helper, instrument) = in_a_helper(FAKE_TONE);

    let through_the_helper = render_to_the_end_through(&project, &[], PlayingThrough::instruments(vec![(track, Box::new(instrument))]));
    let in_this_process = render_to_the_end_through(&project, &[], PlayingThrough::instruments(vec![(track, Box::new(the_fake_tone_in_this_process()))]));

    assert_eq!(through_the_helper, in_this_process);
    let sounding = first_sounding(&through_the_helper.frames).expect("the note is heard");
    assert!((FRAMES_A_BEAT..=FRAMES_A_BEAT + A_SINE_STARTS_AT_ZERO).contains(&sounding), "first heard at {sounding}");
}

const FRAMES_INTO_THE_RUN: usize = 300;

#[test]
fn a_note_heard_some_frames_into_a_run_sounds_from_that_frame_through_the_helper() {
    let (_helper, mut instrument) = in_a_helper(FAKE_TONE);
    let mut block = [Stereo::SILENCE; BLOCK_FRAMES];
    instrument.hear(FRAMES_INTO_THE_RUN, NoteEvent::On { pitch: A4, velocity: LOUD });

    instrument.process(&mut block);

    let sounding = first_sounding(&block).expect("the note is heard");
    assert!((FRAMES_INTO_THE_RUN..=FRAMES_INTO_THE_RUN + A_SINE_STARTS_AT_ZERO).contains(&sounding), "first heard at {sounding}");
}

#[test]
fn a_reset_silences_what_the_helper_holds() {
    let (_helper, mut instrument) = in_a_helper(FAKE_TONE);
    let mut block = [Stereo::SILENCE; BLOCK_FRAMES];
    instrument.hear(AT_THE_RUNS_START, NoteEvent::On { pitch: A4, velocity: LOUD });
    instrument.process(&mut block);
    assert!(first_sounding(&block).is_some());

    instrument.reset();
    instrument.process(&mut block);
    assert_eq!(first_sounding(&block), None);
}

#[test]
fn a_run_longer_than_the_link_carries_is_asked_for_in_pieces() {
    let (_helper, mut instrument) = in_a_helper(FAKE_TONE);
    let mut reference = the_fake_tone_in_this_process();
    let (mut through_the_helper, mut in_this_process) = ([Stereo::SILENCE; 3 * BLOCK_FRAMES + 5], [Stereo::SILENCE; 3 * BLOCK_FRAMES + 5]);
    instrument.hear(AT_THE_RUNS_START, NoteEvent::On { pitch: A4, velocity: LOUD });
    reference.hear(AT_THE_RUNS_START, NoteEvent::On { pitch: A4, velocity: LOUD });
    instrument.process(&mut through_the_helper);
    reference.process(&mut in_this_process);
    assert_eq!(through_the_helper, in_this_process);
}

#[test]
fn the_helper_answers_for_the_plugin_its_latency_tail_and_state() {
    let (mut helper, instrument) = in_a_helper(FAKE_TONE);
    assert_eq!((instrument.latency_frames(), instrument.tail_frames()), (0, 0));

    let half = 0.5f32.to_le_bytes().to_vec();
    assert_eq!(helper.answer(&Request::SetState { state: half.clone() }).unwrap(), Reply::StateSet);
    assert_eq!(helper.answer(&Request::GetState).unwrap(), Reply::State { state: half });
    assert!(matches!(helper.answer(&Request::SetState { state: vec![1] }).unwrap(), Reply::Refused { .. }));
}

#[test]
fn a_plugin_the_helper_cannot_load_is_refused_in_words() {
    let refused = started_in_a_helper(the_fake_helper(), "fake:choir", SAMPLE_RATE, Deadline::SharedInEachCallback).err().expect("refused");
    assert!(refused.to_string().contains("\"choir\""), "{refused}");
}

#[test]
fn a_controller_heard_through_the_helper_changes_the_sound_from_the_run_it_is_heard_in_as_it_does_in_this_process() {
    let channel_volume_off = NoteEvent::Control { controller: 7, value: 0 };
    let (_helper, mut instrument) = in_a_helper(FAKE_TONE);
    let mut reference = the_fake_tone_in_this_process();
    let mut through_the_helper = Vec::new();
    let mut in_this_process = Vec::new();
    for events in [vec![NoteEvent::On { pitch: A4, velocity: LOUD }], vec![channel_volume_off]] {
        let mut block = [Stereo::SILENCE; BLOCK_FRAMES];
        events.iter().for_each(|event| instrument.hear(AT_THE_RUNS_START, *event));
        instrument.process(&mut block);
        through_the_helper.push(block);
        let mut block = [Stereo::SILENCE; BLOCK_FRAMES];
        events.iter().for_each(|event| reference.hear(AT_THE_RUNS_START, *event));
        reference.process(&mut block);
        in_this_process.push(block);
    }

    assert_eq!(through_the_helper, in_this_process);
    assert!(first_sounding(&through_the_helper[0]).is_some(), "the note is heard");
    assert_eq!(first_sounding(&through_the_helper[1]), None, "silent from the run the controller is heard in");
}

use crate::common;

use common::BAR;
use common::audio_takes::{Takes, a_synth_and_two_takes, claude, open_proposal_id, proposal_open};
use saw_core::{ClipChange, Command, HandStep, MissingAudio, Session};

const BAR_17: u64 = 16 * BAR;

fn chorus_looped_to_bar_16(takes: &Takes) -> Vec<Command> {
    vec![Command::LoopClip { clip: takes.chorus, end_tick: BAR_17 }]
}

#[test]
fn an_audio_clip_looped_by_hand_leaves_an_open_proposal_open_through_undo_and_redo() {
    let mut takes = a_synth_and_two_takes();
    let open = Some(open_proposal_id(&mut takes));
    let looped = chorus_looped_to_bar_16(&takes);

    assert!(!takes.session.would_set_aside(&HandStep::Edit(looped.clone())));
    takes.session.edit(looped).unwrap();
    assert_eq!(proposal_open(&takes), open);
    assert!(!takes.session.would_set_aside(&HandStep::Undo));
    takes.session.undo().unwrap();
    assert!(!takes.session.would_set_aside(&HandStep::Redo));
    takes.session.redo().unwrap();
    assert_eq!(proposal_open(&takes), open);
}

#[test]
fn claudes_loop_and_unloop_of_an_audio_clip_say_it_is_one_and_leave_an_open_proposal_open() {
    let mut takes = a_synth_and_two_takes();
    let open = Some(open_proposal_id(&mut takes));

    let looped = takes.session.change_clip(ClipChange::Loop { track: "Vocals", bar: 9, end_bar: 16 }).unwrap();
    let unlooped = takes.session.change_clip(ClipChange::Unloop { track: "Vocals", bar: 14 }).unwrap();

    assert_eq!(looped.changes, vec!["The audio clip \"Chorus take\" on \"Vocals\" (bars 9 to 12) now loops to bar 16".to_string()]);
    assert_eq!(unlooped.changes, vec!["The audio clip \"Chorus take\" on \"Vocals\" (bars 9 to 12) no longer loops".to_string()]);
    assert_eq!((looped.proposal_set_aside, unlooped.proposal_set_aside), (None, None));
    assert_eq!(proposal_open(&takes), open);
}

#[test]
fn looping_a_clip_of_notes_still_asks_with_a_proposal_open() {
    let mut takes = a_synth_and_two_takes();
    open_proposal_id(&mut takes);

    assert!(takes.session.would_set_aside(&HandStep::Edit(vec![Command::LoopClip { clip: takes.riff, end_tick: 4 * BAR }])));
}

#[test]
fn claudes_loop_of_an_audio_clip_stops_where_the_next_clip_starts_and_the_card_says_so() {
    let mut takes = a_synth_and_two_takes();

    let looped = claude(&mut takes, ClipChange::Loop { track: "Vocals", bar: 1, end_bar: 12 });

    assert_eq!(looped, Ok(vec!["The audio clip \"Verse take\" on \"Vocals\" (bars 1 to 4) now loops to bar 8, where \"Chorus take\" starts".to_string()]));
}

fn chorus_looped(takes: &mut Takes) {
    takes.session.edit(chorus_looped_to_bar_16(takes)).unwrap();
}

#[test]
fn claude_is_told_an_audio_clips_repeats_in_the_overview_the_bars_it_reads_and_the_selection() {
    let mut takes = a_synth_and_two_takes();
    chorus_looped(&mut takes);

    let context = takes.session.chat_context(&[], None);
    let read = takes.session.project().read_region(9, 16).unwrap();
    let selected = takes.session.clip_chat_context(takes.chorus, None);

    let said = "audio clip \"Chorus take\" plays bars 9 to 12, repeated in bars 13 to 16 (you cannot hear or read audio)";
    assert!(context.contains(said), "{context}");
    assert!(read.contains(said), "{read}");
    assert!(selected.contains("Selected: audio clip \"Chorus take\" on \"Vocals\", bars 9 to 12, repeated in bars 13 to 16 (you cannot hear or read audio)\n"), "{selected}");
}

#[test]
fn claude_is_told_the_repeats_of_an_audio_clip_whose_file_is_missing() {
    let mut takes = a_synth_and_two_takes();
    chorus_looped(&mut takes);
    let session = Session::new(takes.session.project().clone()).with_audio_missing(MissingAudio::of(["audio/chorus.wav".to_string()]));

    let context = session.chat_context(&[], None);
    let selected = session.clip_chat_context(takes.chorus, None);

    assert!(context.contains("audio clip \"Chorus take\", bars 9 to 12, repeated in bars 13 to 16: its file is missing, so it is silent"), "{context}");
    assert!(selected.contains("Selected: audio clip \"Chorus take\" on \"Vocals\", bars 9 to 12, repeated in bars 13 to 16: its file is missing, so it is silent\n"), "{selected}");
}

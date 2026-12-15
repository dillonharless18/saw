use crate::common;

use common::{open_proposal_on, refused_changing_nothing};
use saw_core::{Command, CommandError, HandStep, LiveSetting, Project, ReverbSend, Session, Sound, TimeSignature, TrackChange, TrackId};

struct Band {
    session: Session,
    synth: TrackId,
    snare: TrackId,
}

fn a_synth_and_snare() -> Band {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let synth = project.tracks()[0].id;
    let snare = project.add_track_playing("Snare", Sound::DrumKit);
    Band { session: Session::new(project), synth, snare }
}

fn send(track: TrackId, percent: u8) -> Vec<Command> {
    vec![Command::SetTrackSend { track, send: percent }]
}

fn send_of(s: &Session, track: TrackId) -> u8 {
    s.project().tracks().iter().find(|t| t.id == track).unwrap().strip.reverb_send.percent()
}

#[test]
fn a_new_track_and_the_demos_tracks_send_nothing() {
    let band = a_synth_and_snare();
    assert_eq!(send_of(&band.session, band.synth), 0);
    assert_eq!(send_of(&band.session, band.snare), 0);
    assert!(Project::demo().tracks().iter().all(|t| t.strip.reverb_send == ReverbSend::NONE));
}

#[test]
fn a_send_is_a_whole_number_from_0_to_100() {
    assert_eq!(ReverbSend::of(0), Some(ReverbSend::NONE));
    assert_eq!(ReverbSend::of(100).map(ReverbSend::percent), Some(100));
    assert_eq!(ReverbSend::of(101), None);
}

#[test]
fn setting_a_tracks_send_by_hand_is_one_undo_step_that_redo_puts_back() {
    let mut band = a_synth_and_snare();

    let touched = band.session.edit(send(band.snare, 25)).unwrap();

    assert_eq!(touched, vec![], "a send touches no note");
    assert_eq!(send_of(&band.session, band.snare), 25);
    assert_eq!(band.session.done_step_ids().len(), 1);
    band.session.undo().unwrap();
    assert_eq!(send_of(&band.session, band.snare), 0);
    band.session.redo().unwrap();
    assert_eq!(send_of(&band.session, band.snare), 25);
}

#[test]
fn a_send_over_100_is_refused_and_changes_nothing() {
    let mut band = a_synth_and_snare();
    let snare = band.snare;

    assert_eq!(
        refused_changing_nothing(&mut band.session, send(snare, 101)),
        "a reverb send is a whole number from 0 (nothing sent) to 100 (got 101)"
    );
    assert!(band.session.edit(send(snare, 100)).is_ok());
}

#[test]
fn setting_the_send_a_track_already_has_makes_no_step() {
    let mut band = a_synth_and_snare();

    band.session.edit(send(band.snare, 0)).unwrap();

    assert!(band.session.done_step_ids().is_empty());
}

#[test]
fn an_open_proposal_stays_open_when_a_send_is_set_by_hand_or_dragged_and_is_not_asked_about() {
    let mut band = a_synth_and_snare();
    let open = open_proposal_on(&mut band.session, "Synth", 1);

    assert!(!band.session.would_set_aside(&HandStep::Edit(send(band.synth, 25))));
    band.session.edit(send(band.synth, 25)).unwrap();
    assert_eq!(band.session.proposal(), Some(&open));
    band.session.undo().unwrap();
    band.session.redo().unwrap();
    band.session.drag(LiveSetting::TrackSend { track: band.synth, send: 60 }).unwrap();
    band.session.end_drag();

    assert_eq!(band.session.proposal(), Some(&open));
    assert!(band.session.set_aside().is_empty());
}

#[test]
fn a_duplicate_takes_its_originals_send() {
    let mut band = a_synth_and_snare();
    band.session.edit(send(band.snare, 25)).unwrap();

    band.session.edit(vec![Command::DuplicateTrack { track: band.snare, name: "Snare copy".to_string() }]).unwrap();

    let copy = band.session.project().tracks().iter().find(|t| t.name == "Snare copy").unwrap();
    assert_eq!(copy.strip.reverb_send.percent(), 25);
}

#[test]
fn deleting_a_sending_track_and_undoing_brings_its_send_back() {
    let mut band = a_synth_and_snare();
    band.session.edit(send(band.snare, 40)).unwrap();

    band.session.edit(vec![Command::RemoveTrack { track: band.snare }]).unwrap();
    band.session.undo().unwrap();

    assert_eq!(send_of(&band.session, band.snare), 40);
}

#[test]
fn a_drag_of_a_send_slider_is_one_undo_step_back_to_where_it_started() {
    let mut band = a_synth_and_snare();
    let snare = band.snare;

    for percent in [5, 15, 25] {
        band.session.drag(LiveSetting::TrackSend { track: snare, send: percent }).unwrap();
        assert_eq!(send_of(&band.session, snare), percent, "heard at once");
    }
    assert!(band.session.done_step_ids().is_empty(), "not a step while dragging");
    band.session.end_drag();

    assert_eq!(band.session.done_step_ids().len(), 1);
    band.session.undo().unwrap();
    assert_eq!(send_of(&band.session, snare), 0);
}

#[test]
fn a_live_send_over_100_is_refused() {
    let mut band = a_synth_and_snare();

    assert_eq!(
        band.session.drag(LiveSetting::TrackSend { track: band.snare, send: 120 }),
        Err(CommandError::BadSend { send: 120 })
    );
}

#[test]
fn dragging_another_tracks_send_or_its_pan_ends_the_first_drag_so_each_is_its_own_step() {
    let mut band = a_synth_and_snare();

    band.session.drag(LiveSetting::TrackSend { track: band.snare, send: 25 }).unwrap();
    band.session.drag(LiveSetting::TrackSend { track: band.synth, send: 50 }).unwrap();
    band.session.drag(LiveSetting::TrackPan { track: band.synth, pan: -30 }).unwrap();
    band.session.end_drag();

    assert_eq!(band.session.done_step_ids().len(), 3);
    band.session.undo().unwrap();
    band.session.undo().unwrap();
    assert_eq!((send_of(&band.session, band.snare), send_of(&band.session, band.synth)), (25, 0));
}

#[test]
fn claudes_send_is_one_step_with_a_card_and_keeps_its_open_proposal() {
    let mut band = a_synth_and_snare();
    let open = open_proposal_on(&mut band.session, "Synth", 1);

    let made = band.session.change_track(TrackChange::SetSend { track: "Snare", send: 25 }).unwrap();

    assert_eq!(made.changes, vec!["Reverb send on \"Snare\" 0 → 25".to_string()]);
    assert_eq!(made.proposal_set_aside, None);
    assert_eq!(band.session.proposal(), Some(&open));
    assert_eq!(send_of(&band.session, band.snare), 25);
    let again = band.session.change_track(TrackChange::SetSend { track: "Snare", send: 10 }).unwrap();
    assert_eq!(again.changes, vec!["Reverb send on \"Snare\" 25 → 10".to_string()]);
    band.session.undo().unwrap();
    band.session.undo().unwrap();
    assert_eq!(send_of(&band.session, band.snare), 0);
}

#[test]
fn claudes_send_is_refused_in_words_over_100_where_it_already_is_and_on_an_unknown_track() {
    let mut band = a_synth_and_snare();
    let refusal = |s: &mut Session, track, send| s.change_track(TrackChange::SetSend { track, send }).unwrap_err().to_string();

    assert_eq!(
        refusal(&mut band.session, "Snare", 120),
        "nothing was changed: a reverb send is a whole number from 0 (nothing sent) to 100 (got 120)"
    );
    assert_eq!(refusal(&mut band.session, "Snare", 0), "nothing was changed: the track is already as asked");
    assert_eq!(
        refusal(&mut band.session, "Keys", 25),
        "nothing was changed: there is no track named \"Keys\". The tracks are: \"Synth\", \"Snare\"."
    );
}

#[test]
fn claude_is_told_a_tracks_send_only_when_it_is_not_0() {
    let mut band = a_synth_and_snare();
    let overview = |s: &Session| s.project().overview();
    assert!(overview(&band.session).contains("\n\"Synth\" (a synth): "), "{}", overview(&band.session));

    band.session.edit(send(band.synth, 25)).unwrap();
    assert!(overview(&band.session).contains("\n\"Synth\" (a synth; reverb send 25): "), "{}", overview(&band.session));
    band.session.edit(vec![Command::SetTrackPan { track: band.synth, pan: -30 }]).unwrap();
    assert!(overview(&band.session).contains("\n\"Synth\" (a synth; pan L30, reverb send 25): "), "{}", overview(&band.session));
}

use crate::common;

use common::{open_proposal_on, refused_changing_nothing};
use saw_core::{Command, CommandError, HandStep, Hearing, LiveSetting, Pan, Project, Session, Sound, TimeSignature, TrackChange, TrackId};

const L30: i8 = -30;
const R30: i8 = 30;

struct Band {
    session: Session,
    synth: TrackId,
    hats: TrackId,
}

fn a_synth_and_hats() -> Band {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let synth = project.tracks()[0].id;
    let hats = project.add_track_playing("Hats", Sound::DrumKit);
    Band { session: Session::new(project), synth, hats }
}

fn pan(track: TrackId, towards_the_right: i8) -> Vec<Command> {
    vec![Command::SetTrackPan { track, pan: towards_the_right }]
}

fn pan_of(s: &Session, track: TrackId) -> i8 {
    s.project().tracks().iter().find(|t| t.id == track).unwrap().strip.pan.towards_the_right()
}

#[test]
fn a_new_track_and_the_demos_tracks_start_centred() {
    let band = a_synth_and_hats();
    assert_eq!(pan_of(&band.session, band.synth), 0);
    assert_eq!(pan_of(&band.session, band.hats), 0);
    assert!(Project::demo().tracks().iter().all(|t| t.strip.pan == Pan::CENTRE));
}

#[test]
fn a_pan_says_c_at_the_centre_and_l_or_r_with_how_far() {
    assert_eq!(Pan::CENTRE.in_words(), "C");
    assert_eq!(Pan::of(L30).unwrap().in_words(), "L30");
    assert_eq!(Pan::of(R30).unwrap().in_words(), "R30");
    assert_eq!(Pan::of(-100).unwrap().in_words(), "L100");
    assert_eq!(Pan::of(101), None);
    assert_eq!(Pan::of(-101), None);
}

#[test]
fn setting_a_tracks_pan_by_hand_is_one_undo_step_that_redo_puts_back() {
    let mut band = a_synth_and_hats();

    let touched = band.session.edit(pan(band.hats, L30)).unwrap();

    assert_eq!(touched, vec![], "a pan touches no note");
    assert_eq!(pan_of(&band.session, band.hats), L30);
    assert_eq!(band.session.done_step_ids().len(), 1);
    band.session.undo().unwrap();
    assert_eq!(pan_of(&band.session, band.hats), 0);
    band.session.redo().unwrap();
    assert_eq!(pan_of(&band.session, band.hats), L30);
}

#[test]
fn a_pan_outside_minus_100_to_100_is_refused_and_changes_nothing() {
    let mut band = a_synth_and_hats();
    let hats = band.hats;

    let words = "a pan is a whole number from -100 (hard left) to 100 (hard right), 0 at the centre";
    assert_eq!(refused_changing_nothing(&mut band.session, pan(hats, 101)), format!("{words} (got 101)"));
    assert_eq!(refused_changing_nothing(&mut band.session, pan(hats, -101)), format!("{words} (got -101)"));
    assert!(band.session.edit(pan(hats, 100)).is_ok());
    assert!(band.session.edit(pan(hats, -100)).is_ok());
}

#[test]
fn setting_the_pan_a_track_already_has_makes_no_step() {
    let mut band = a_synth_and_hats();

    band.session.edit(pan(band.hats, 0)).unwrap();

    assert!(band.session.done_step_ids().is_empty());
}

#[test]
fn an_open_proposal_stays_open_when_a_track_is_panned_by_hand_or_dragged_and_is_not_asked_about() {
    let mut band = a_synth_and_hats();
    let open = open_proposal_on(&mut band.session, "Synth", 1);

    assert!(!band.session.would_set_aside(&HandStep::Edit(pan(band.synth, L30))));
    band.session.edit(pan(band.synth, L30)).unwrap();
    assert_eq!(band.session.proposal(), Some(&open));
    band.session.undo().unwrap();
    band.session.redo().unwrap();
    band.session.drag(LiveSetting::TrackPan { track: band.synth, pan: R30 }).unwrap();
    band.session.end_drag();

    assert_eq!(band.session.proposal(), Some(&open));
    assert!(band.session.set_aside().is_empty());
}

#[test]
fn auditioning_a_proposal_plays_it_with_the_current_pan() {
    let mut band = a_synth_and_hats();
    open_proposal_on(&mut band.session, "Synth", 1);
    band.session.hear(Hearing::Proposal);

    band.session.edit(pan(band.synth, L30)).unwrap();

    let heard = band.session.audible();
    assert_eq!(band.session.hearing(), Hearing::Proposal);
    assert_eq!(heard.tracks().iter().find(|t| t.id == band.synth).unwrap().strip.pan.towards_the_right(), L30);
}

#[test]
fn a_duplicate_takes_its_originals_pan() {
    let mut band = a_synth_and_hats();
    band.session.edit(pan(band.hats, L30)).unwrap();

    band.session.edit(vec![Command::DuplicateTrack { track: band.hats, name: "Hats copy".to_string() }]).unwrap();

    let copy = band.session.project().tracks().iter().find(|t| t.name == "Hats copy").unwrap();
    assert_eq!(copy.strip.pan.towards_the_right(), L30);
}

#[test]
fn deleting_a_panned_track_and_undoing_brings_its_pan_back() {
    let mut band = a_synth_and_hats();
    band.session.edit(pan(band.hats, R30)).unwrap();

    band.session.edit(vec![Command::RemoveTrack { track: band.hats }]).unwrap();
    band.session.undo().unwrap();

    assert_eq!(pan_of(&band.session, band.hats), R30);
}

#[test]
fn a_drag_of_a_pan_slider_is_one_undo_step_back_to_where_it_started() {
    let mut band = a_synth_and_hats();
    let hats = band.hats;

    for towards_the_right in [-5, -15, L30] {
        band.session.drag(LiveSetting::TrackPan { track: hats, pan: towards_the_right }).unwrap();
        assert_eq!(pan_of(&band.session, hats), towards_the_right, "heard at once");
    }
    assert!(band.session.done_step_ids().is_empty(), "not a step while dragging");
    band.session.end_drag();

    assert_eq!(band.session.done_step_ids().len(), 1);
    band.session.undo().unwrap();
    assert_eq!(pan_of(&band.session, hats), 0);
}

#[test]
fn a_live_pan_past_a_hard_side_is_refused() {
    let mut band = a_synth_and_hats();

    assert_eq!(
        band.session.drag(LiveSetting::TrackPan { track: band.hats, pan: 120 }),
        Err(CommandError::BadPan { pan: 120 })
    );
}

#[test]
fn dragging_another_tracks_pan_ends_the_first_drag_so_each_is_its_own_step() {
    let mut band = a_synth_and_hats();

    band.session.drag(LiveSetting::TrackPan { track: band.hats, pan: L30 }).unwrap();
    band.session.drag(LiveSetting::TrackPan { track: band.synth, pan: R30 }).unwrap();
    band.session.end_drag();

    assert_eq!(band.session.done_step_ids().len(), 2);
    band.session.undo().unwrap();
    assert_eq!((pan_of(&band.session, band.hats), pan_of(&band.session, band.synth)), (L30, 0));
}

#[test]
fn claudes_pan_is_one_step_with_a_card_and_keeps_its_open_proposal() {
    let mut band = a_synth_and_hats();
    let open = open_proposal_on(&mut band.session, "Synth", 1);

    let made = band.session.change_track(TrackChange::SetPan { track: "Hats", pan: L30 }).unwrap();

    assert_eq!(made.changes, vec!["Panned \"Hats\" C → L30".to_string()]);
    assert_eq!(made.proposal_set_aside, None);
    assert_eq!(band.session.proposal(), Some(&open));
    assert_eq!(pan_of(&band.session, band.hats), L30);
    let again = band.session.change_track(TrackChange::SetPan { track: "Hats", pan: R30 }).unwrap();
    assert_eq!(again.changes, vec!["Panned \"Hats\" L30 → R30".to_string()]);
    band.session.undo().unwrap();
    band.session.undo().unwrap();
    assert_eq!(pan_of(&band.session, band.hats), 0);
}

#[test]
fn claudes_pan_is_refused_in_words_past_a_side_where_it_already_is_and_on_an_unknown_track() {
    let mut band = a_synth_and_hats();
    let refusal = |s: &mut Session, track, pan| s.change_track(TrackChange::SetPan { track, pan }).unwrap_err().to_string();

    assert_eq!(
        refusal(&mut band.session, "Hats", 120),
        "nothing was changed: a pan is a whole number from -100 (hard left) to 100 (hard right), 0 at the centre (got 120)"
    );
    assert_eq!(refusal(&mut band.session, "Hats", 0), "nothing was changed: the track is already as asked");
    assert_eq!(
        refusal(&mut band.session, "Keys", L30),
        "nothing was changed: there is no track named \"Keys\". The tracks are: \"Synth\", \"Hats\"."
    );
}

#[test]
fn claude_is_told_a_tracks_pan_only_when_it_is_not_centred() {
    let mut band = a_synth_and_hats();
    assert!(band.session.project().overview().contains("\n\"Synth\" (a synth): "), "{}", band.session.project().overview());

    band.session.edit(pan(band.synth, L30)).unwrap();
    assert!(band.session.project().overview().contains("\n\"Synth\" (a synth; pan L30): "), "{}", band.session.project().overview());
    band.session.edit(pan(band.synth, R30)).unwrap();
    assert!(band.session.project().overview().contains("\n\"Synth\" (a synth; pan R30): "), "{}", band.session.project().overview());
}

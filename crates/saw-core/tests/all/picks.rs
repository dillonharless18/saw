use crate::common;

use common::{C4, E4, QUARTER, project_with};
use saw_core::{Became, Command, CommandError, Hearing, Note, NotesWrite, PickError, Picked, PickedRow, Proposer, Session, Sound, TrackId, TrackKind, WhySetAside};

const G4: u8 = 67;

struct FourTracks {
    s: Session,
    id: u32,
    synth: TrackId,
    bass: TrackId,
    drums: TrackId,
    keys: TrackId,
}

const KICK: &str = "3.1.000 kick 1/16 v110";
const ONE: &str = "one";
const TWO: &str = "two";
const THREE: &str = "three";

fn write(s: &mut Session, track: &str, label: &str, into: Option<u32>, notes: &str) -> u32 {
    s.write_notes(NotesWrite {
        variation: Some(label),
        into,
        ..NotesWrite::new(track, 3, 3, notes)
    })
    .unwrap()
    .id
}

fn bass_line(pitch: &str) -> String {
    format!("3.1.000 {pitch} 1/4 v100")
}

fn three_variations_on_four_tracks() -> FourTracks {
    let (p, synth) = project_with(vec![Note::new(C4, 0, QUARTER, 100)]);
    let mut s = Session::new(p);
    for (name, sound) in [("Bass", Sound::Bass), ("Drums", Sound::DrumKit), ("Keys", Sound::ElectricPiano)] {
        s.edit(vec![Command::AddTrack { name: name.to_string(), kind: TrackKind::Instrument(sound) }]).unwrap();
    }
    let [_, bass, drums, keys] = [0, 1, 2, 3].map(|place| s.project().tracks()[place].id);
    let id = write(&mut s, "Synth", ONE, None, "3.1.000 E4 1/4 v100");
    for (label, pitch) in [(ONE, "C2"), (TWO, "D2"), (THREE, "E2")] {
        write(&mut s, "Bass", label, Some(id), &bass_line(pitch));
        write(&mut s, "Drums", label, Some(id), KICK);
    }
    write(&mut s, "Synth", TWO, Some(id), "3.1.000 G4 1/4 v100");
    write(&mut s, "Keys", THREE, Some(id), "3.1.000 C5 1/2 v90");
    FourTracks { s, id, synth, bass, drums, keys }
}

fn picked_from(s: &Session) -> Vec<(TrackId, usize)> {
    let open = s.proposal().unwrap();
    open.tracks().into_iter().map(|track| (track, open.picks.of(track))).collect()
}

fn pitches_on(s: &Session, track: TrackId) -> Vec<u8> {
    let notes = s.project().timeline_notes();
    notes.iter().filter(|n| n.track == track).map(|n| n.pitch).collect()
}

fn heard_on(s: &Session, track: TrackId) -> Vec<u8> {
    let heard = s.audible();
    heard.timeline_notes().iter().filter(|n| n.track == track).map(|n| n.pitch).collect()
}

const C2: u8 = 36;
const D2: u8 = 38;
const E2: u8 = 40;

#[test]
fn every_track_takes_the_first_variation_until_one_is_picked() {
    let FourTracks { s, synth, bass, drums, keys, .. } = three_variations_on_four_tracks();

    assert_eq!(picked_from(&s), [(synth, 0), (bass, 0), (drums, 0), (keys, 0)]);
    assert_eq!(s.proposal().unwrap().picked_for_every_track(), Some(0));
}

#[test]
fn picking_a_variation_for_a_track_changes_only_that_track_s_part() {
    let FourTracks { mut s, id, synth, bass, drums, keys } = three_variations_on_four_tracks();
    let before: Vec<_> = s.proposal().unwrap().picked_ignoring_locks().into_iter().cloned().collect();

    assert!(s.pick_variation(id, Some(bass), 1));

    let after: Vec<_> = s.proposal().unwrap().picked_ignoring_locks().into_iter().cloned().collect();
    let differ: Vec<TrackId> = before.iter().zip(&after).filter(|(was, now)| was != now).map(|(was, _)| was.track).collect();
    assert_eq!(differ, [bass]);
    assert_eq!(picked_from(&s), [(synth, 0), (bass, 1), (drums, 0), (keys, 0)]);
    assert_eq!(s.proposal().unwrap().picked_for_every_track(), None);
}

#[test]
fn the_user_hears_each_track_s_picked_part_together_and_picking_switches_to_the_proposal() {
    let FourTracks { mut s, id, synth, bass, keys, .. } = three_variations_on_four_tracks();
    s.hear(Hearing::Original);

    s.pick_variation(id, Some(synth), 1);
    s.pick_variation(id, Some(bass), 2);
    s.pick_variation(id, Some(keys), 2);

    assert_eq!(s.hearing(), Hearing::Proposal);
    assert_eq!((heard_on(&s, synth), heard_on(&s, bass), heard_on(&s, keys)), (vec![G4], vec![E2], vec![72]));
}

#[test]
fn accepting_applies_each_track_s_picked_part_as_one_undo_step() {
    let FourTracks { mut s, id, synth, bass, drums, keys } = three_variations_on_four_tracks();
    s.pick_variation(id, Some(synth), 0);
    s.pick_variation(id, Some(bass), 1);
    s.pick_variation(id, Some(keys), 2);
    let steps_before = s.done_step_ids().len();

    s.accept(id).unwrap().expect("accepted");

    assert_eq!((pitches_on(&s, synth), pitches_on(&s, bass), pitches_on(&s, keys)), (vec![E4], vec![D2], vec![72]));
    assert_eq!(pitches_on(&s, drums).len(), 1);
    assert_eq!(s.done_step_ids().len(), steps_before + 1, "one step");
    s.undo().unwrap();
    assert_eq!((pitches_on(&s, synth), pitches_on(&s, bass), pitches_on(&s, keys)), (vec![C4], vec![], vec![]), "one undo takes it all back");
}

#[test]
fn a_track_picked_from_a_variation_that_does_not_change_it_is_left_as_it_is() {
    let FourTracks { mut s, id, synth, keys, .. } = three_variations_on_four_tracks();

    s.pick_variation(id, Some(keys), 0);
    s.pick_variation(id, Some(synth), 2);
    s.accept(id).unwrap().expect("accepted");

    assert_eq!((pitches_on(&s, synth), pitches_on(&s, keys)), (vec![C4], vec![]));
}

#[test]
fn each_track_some_variation_changes_has_a_row_with_its_pick_and_its_picked_part() {
    let FourTracks { mut s, id, synth, bass, drums, keys } = three_variations_on_four_tracks();
    s.pick_variation(id, Some(bass), 2);

    let open = s.proposal().unwrap();
    let notes_changed = |row: &PickedRow| row.part.map_or(0, |part| part.changed.notes);
    let rows: Vec<(TrackId, &str, usize, usize)> = open.rows(&s.project().locks()).iter().map(|row| (row.track, row.name, row.picked, notes_changed(row))).collect();

    assert_eq!(rows, [(synth, "Synth", 0, 2), (bass, "Bass", 2, 1), (drums, "Drums", 0, 1), (keys, "Keys", 0, 0)]);
}

#[test]
fn a_pick_for_every_track_replaces_the_picks_made_track_by_track() {
    let FourTracks { mut s, id, synth, bass, drums, keys } = three_variations_on_four_tracks();
    s.pick_variation(id, Some(bass), 2);

    assert!(s.pick_variation(id, None, 1));

    assert_eq!(picked_from(&s), [(synth, 1), (bass, 1), (drums, 1), (keys, 1)]);
    assert_eq!(s.proposal().unwrap().picked_for_every_track(), Some(1));
}

#[test]
fn a_pick_is_refused_for_another_proposal_a_variation_it_has_not_or_a_track_it_does_not_change() {
    let FourTracks { mut s, id, bass, .. } = three_variations_on_four_tracks();
    let unchanged = TrackId(99);

    assert!(!s.pick_variation(id + 1, Some(bass), 1));
    assert!(!s.pick_variation(id, Some(bass), 3));
    assert!(!s.pick_variation(id, Some(unchanged), 1));
    assert_eq!(s.proposal().unwrap().picked_for_every_track(), Some(0));
}

#[test]
fn a_track_added_to_the_proposal_later_takes_what_every_track_takes() {
    let (p, _) = project_with(vec![]);
    let mut s = Session::new(p);
    s.edit(vec![Command::AddTrack { name: "Bass".to_string(), kind: TrackKind::Instrument(Sound::Bass) }]).unwrap();
    let bass = s.project().tracks()[1].id;
    let id = write(&mut s, "Synth", ONE, None, "3.1.000 E4 1/4 v100");
    write(&mut s, "Synth", TWO, Some(id), "3.1.000 G4 1/4 v100");
    s.pick_variation(id, None, 1);

    write(&mut s, "Bass", TWO, Some(id), &bass_line("C2"));

    assert_eq!(s.proposal().unwrap().picks.of(bass), 1);
    assert_eq!(heard_on(&s, bass), [C2]);
}

#[test]
fn set_aside_keeps_every_track_s_pick_and_bring_back_restores_them() {
    let FourTracks { mut s, id, synth, bass, drums, keys } = three_variations_on_four_tracks();
    s.pick_variation(id, Some(synth), 1);
    s.pick_variation(id, Some(bass), 2);
    let picks = s.proposal().unwrap().picks.clone();

    s.reject();
    assert_eq!(s.set_aside()[0].proposal.picks, picks);
    s.bring_back(id).unwrap();

    assert_eq!(picked_from(&s), [(synth, 1), (bass, 2), (drums, 0), (keys, 0)]);
    assert_eq!((heard_on(&s, synth), heard_on(&s, bass)), (vec![G4], vec![E2]));
}

#[test]
fn a_pick_on_a_track_ends_the_could_not_be_applied_until_what_was_tried_is_picked_again() {
    let FourTracks { mut s, id, bass, .. } = three_variations_on_four_tracks();
    let reason = "refused for the test";
    s.refuse_accept(id, reason);

    assert!(s.pick_variation(id, Some(bass), 1));
    assert_eq!(s.not_applied(), None);
    assert!(s.pick_variation(id, Some(bass), 0));
    assert_eq!(s.not_applied(), Some(reason));
}

#[test]
fn claude_picks_a_variation_by_its_label_for_one_track_by_name_or_for_every_track() {
    let FourTracks { mut s, synth, bass, drums, keys, .. } = three_variations_on_four_tracks();

    assert_eq!(s.pick_variation_named("Bass", TWO), Ok(Picked { label: TWO.to_string(), track: Some("Bass".to_string()), marks_bars: false }));
    assert_eq!(picked_from(&s), [(synth, 0), (bass, 1), (drums, 0), (keys, 0)]);
    assert_eq!(s.pick_variation_named("", THREE), Ok(Picked { label: THREE.to_string(), track: None, marks_bars: false }));
    assert_eq!(s.proposal().unwrap().picked_for_every_track(), Some(2));
}

#[test]
fn claude_is_told_what_was_picked_and_that_the_music_has_not_changed() {
    let one = Picked { label: TWO.to_string(), track: Some("Bass".to_string()), marks_bars: false };
    let every = Picked { label: TWO.to_string(), track: None, marks_bars: false };

    assert_eq!(
        one.to_string(),
        "Picked variation \"two\" for the track \"Bass\". The user hears it and decides whether to accept; the music has not changed."
    );
    assert!(every.to_string().starts_with("Picked variation \"two\" for every track."));
}

#[test]
fn a_variation_named_like_bars_is_told_as_a_variation_picked() {
    let variation = Picked { label: "only bars 1 to 2".to_string(), track: None, marks_bars: false };
    let bars = Picked { label: "only bars 1 to 2".to_string(), track: None, marks_bars: true };

    assert!(variation.to_string().starts_with("Picked variation \"only bars 1 to 2\""));
    assert!(bars.to_string().starts_with("Marked bars 1 to 2:"));
}

#[test]
fn claude_s_pick_is_refused_saying_what_there_is_to_pick_from() {
    let FourTracks { mut s, .. } = three_variations_on_four_tracks();

    let unknown = s.pick_variation_named("Bass", "four").unwrap_err();
    assert_eq!(unknown, PickError::UnknownVariation { label: "four".to_string(), labels: vec![ONE.to_string(), TWO.to_string(), THREE.to_string()] });
    assert_eq!(unknown.to_string(), "nothing was picked: the open proposal has no variation \"four\". Its variations: \"one\", \"two\", \"three\".");
    let refused = s.pick_variation_named("Lead", ONE).unwrap_err();
    assert_eq!(refused, PickError::NotOnTheProposal { name: "Lead".to_string(), tracks: ["Synth", "Bass", "Drums", "Keys"].map(String::from).to_vec() });
    assert_eq!(
        refused.to_string(),
        "nothing was picked: the open proposal does not change a track named \"Lead\". It changes \"Synth\", \"Bass\", \"Drums\", \"Keys\". \
         Name one of those, or give \"\" to pick for every track."
    );
    s.reject();
    let nothing_open = s.pick_variation_named("Bass", ONE).unwrap_err();
    assert_eq!(nothing_open, PickError::NothingOpen);
    assert_eq!(
        nothing_open.to_string(),
        "nothing was picked: no proposal is open. There is nothing to pick from until you propose variations with write_notes."
    );
}

#[test]
fn claude_cannot_pick_in_a_single_change_with_no_variations() {
    let (p, _) = project_with(vec![]);
    let mut s = Session::new(p);
    s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 E4 1/4 v100")).unwrap();

    let refused = s.pick_variation_named("Synth", "").unwrap_err();
    assert_eq!(refused, PickError::NoVariations);
    assert_eq!(
        refused.to_string(),
        "nothing was picked: the open proposal is a single change with no variations to pick from. To offer a choice, propose \
         variations, each with its own label."
    );
}

#[test]
fn a_track_no_variation_really_changes_has_no_row_and_cannot_be_picked_for() {
    let (p, synth) = project_with(vec![Note::new(C4, 0, QUARTER, 100)]);
    let mut s = Session::new(p);
    s.edit(vec![Command::AddTrack { name: "Bass".to_string(), kind: TrackKind::Instrument(Sound::Bass) }]).unwrap();
    let id = write(&mut s, "Synth", ONE, None, "3.1.000 C4 1/4 v100");
    write(&mut s, "Bass", ONE, Some(id), &bass_line("C2"));
    write(&mut s, "Bass", TWO, Some(id), &bass_line("D2"));

    assert!(!s.pick_variation(id, Some(synth), 1));
    assert_eq!(s.pick_variation_named("Synth", TWO), Err(PickError::NotOnTheProposal { name: "Synth".to_string(), tracks: vec!["Bass".to_string()] }));
    assert_eq!(s.proposal().unwrap().rows(&s.project().locks()).iter().map(|row| row.name).collect::<Vec<_>>(), ["Bass"]);
}

#[test]
fn accepting_with_every_track_picked_from_a_variation_that_leaves_it_alone_is_refused_and_keeps_the_proposal_open() {
    let (p, _) = project_with(vec![]);
    let mut s = Session::new(p);
    s.edit(vec![Command::AddTrack { name: "Bass".to_string(), kind: TrackKind::Instrument(Sound::Bass) }]).unwrap();
    let bass = s.project().tracks()[1].id;
    let synth = s.project().tracks()[0].id;
    let id = write(&mut s, "Synth", ONE, None, "3.1.000 E4 1/4 v100");
    write(&mut s, "Bass", TWO, Some(id), &bass_line("C2"));
    s.pick_variation(id, Some(synth), 1);
    s.pick_variation(id, Some(bass), 0);
    let steps = s.done_step_ids();

    let refused = s.accept(id).unwrap_err();

    assert_eq!(refused, CommandError::NothingPicked);
    assert_eq!(s.not_applied(), Some(refused.to_string().as_str()));
    assert_eq!(s.proposal().map(|open| open.id), Some(id), "still open");
    assert_eq!(s.done_step_ids(), steps, "no step");
    assert!(s.set_aside().is_empty());
    s.pick_variation(id, Some(bass), 1);
    assert!(s.accept(id).unwrap().is_some());
}

#[test]
fn claude_s_context_says_which_variation_each_track_takes_once_they_differ() {
    let FourTracks { mut s, id, bass, .. } = three_variations_on_four_tracks();
    s.pick_variation(id, Some(bass), 2);

    let context = s.chat_context(&[], None);

    assert!(
        context.contains(
            "It offers variations \"one\", \"two\", \"three\"; the user has picked \"one\" for \"Synth\", \"three\" for \"Bass\", \"one\" for \"Drums\" and \"one\" for \"Keys\"."
        ),
        "{context}"
    );
}

fn as_heard(project: &saw_core::Project) -> Vec<(TrackId, u8, u64, u64, u8)> {
    let mut notes: Vec<_> = project.timeline_notes().iter().map(|n| (n.track, n.pitch, n.start_tick, n.duration_ticks, n.velocity)).collect();
    notes.sort_by_key(|&(track, pitch, start, duration, velocity)| (track.0, start, pitch, duration, velocity));
    notes
}

fn every_choice(tracks: usize, choices: usize) -> Vec<Vec<usize>> {
    (0..choices.pow(tracks as u32)).map(|n| (0..tracks).map(|place| n / choices.pow(place as u32) % choices).collect()).collect()
}

#[test]
fn what_is_heard_is_what_accepting_does_for_every_pick_and_every_track_left_out() {
    let tracks = [0, 1, 2, 3];
    for variations in every_choice(tracks.len(), 3) {
        for left_out in every_choice(tracks.len(), 2) {
            let FourTracks { mut s, id, synth, bass, drums, keys } = three_variations_on_four_tracks();
            let all = [synth, bass, drums, keys];
            for (&track, &variation) in all.iter().zip(&variations) {
                s.pick_variation(id, Some(track), variation);
            }
            for (&track, &out) in all.iter().zip(&left_out) {
                assert!(s.leave_out(id, track, out == 1));
            }
            let original = as_heard(s.project());
            s.hear(Hearing::Proposal);
            let heard = as_heard(&s.audible());

            match s.accept(id) {
                Ok(Some(_)) => assert_eq!(as_heard(s.project()), heard, "picks {variations:?}, left out {left_out:?}"),
                Err(CommandError::EveryTrackLeftOut) => {
                    assert_eq!(left_out, [1, 1, 1, 1]);
                    assert_eq!(heard, original, "with every track left out, the proposal sounds like the original");
                }
                Err(CommandError::NothingPicked) => assert_eq!(heard, original, "picks {variations:?}, left out {left_out:?}"),
                other => panic!("picks {variations:?}, left out {left_out:?}: {other:?}"),
            }
        }
    }
}

#[test]
fn a_track_left_out_is_heard_and_kept_as_it_is_and_the_rest_is_one_undo_step() {
    let FourTracks { mut s, id, synth, bass, drums, keys } = three_variations_on_four_tracks();
    s.pick_variation(id, Some(keys), 2);
    s.hear(Hearing::Original);

    assert!(s.leave_out(id, bass, true));

    assert_eq!(s.hearing(), Hearing::Proposal, "leaving a track out switches to hearing the proposal");
    assert_eq!((heard_on(&s, synth), heard_on(&s, bass), heard_on(&s, keys)), (vec![E4], vec![], vec![72]));
    let steps_before = s.done_step_ids().len();
    s.accept(id).unwrap().expect("accepted");
    assert_eq!((pitches_on(&s, synth), pitches_on(&s, bass), pitches_on(&s, keys)), (vec![E4], vec![], vec![72]));
    assert_eq!(pitches_on(&s, drums).len(), 1);
    assert_eq!(s.done_step_ids().len(), steps_before + 1, "one step");
}

#[test]
fn each_row_says_whether_its_track_is_left_out() {
    let FourTracks { mut s, id, bass, .. } = three_variations_on_four_tracks();

    s.leave_out(id, bass, true);

    let rows: Vec<(&str, bool)> = s.proposal().unwrap().rows(&s.project().locks()).iter().map(|row| (row.name, row.left_out)).collect();
    assert_eq!(rows, [("Synth", false), ("Bass", true), ("Drums", false), ("Keys", false)]);
    assert!(s.leave_out(id, bass, false));
    assert!(s.proposal().unwrap().rows(&s.project().locks()).iter().all(|row| !row.left_out));
}

#[test]
fn accepting_with_every_track_left_out_is_refused_and_keeps_the_proposal_open() {
    let FourTracks { mut s, id, synth, bass, drums, keys } = three_variations_on_four_tracks();
    for track in [synth, bass, drums, keys] {
        s.leave_out(id, track, true);
    }
    let steps = s.done_step_ids();

    assert!(s.proposal().unwrap().takes_nothing(&s.project().locks()));
    let refused = s.accept(id).unwrap_err();

    assert_eq!(refused, CommandError::EveryTrackLeftOut);
    assert_eq!(refused.to_string(), "every track is left out, so accepting would change nothing; take a track back in");
    assert_eq!(s.proposal().map(|open| open.id), Some(id), "still open");
    assert_eq!(s.done_step_ids(), steps, "no step");
    s.leave_out(id, keys, false);
    assert!(!s.proposal().unwrap().takes_nothing(&s.project().locks()));
}

#[test]
fn a_proposal_on_one_track_has_nothing_to_leave_out() {
    let (p, synth) = project_with(vec![]);
    let mut s = Session::new(p);
    let id = write(&mut s, "Synth", ONE, None, "3.1.000 E4 1/4 v100");

    assert!(!s.proposal().unwrap().can_leave_out());
    assert!(!s.leave_out(id, synth, true));
    assert_eq!(s.pick_variation_named("Synth", "left out"), Err(PickError::OneTrackOnly));
}

#[test]
fn leaving_out_is_refused_for_another_proposal_or_a_track_it_does_not_change() {
    let FourTracks { mut s, id, bass, .. } = three_variations_on_four_tracks();

    assert!(!s.leave_out(id + 1, bass, true));
    assert!(!s.leave_out(id, TrackId(99), true));
    assert!(s.proposal().unwrap().rows(&s.project().locks()).iter().all(|row| !row.left_out));
}

#[test]
fn a_track_left_out_stays_out_when_more_is_written_on_it_in_the_same_proposal() {
    let FourTracks { mut s, id, bass, .. } = three_variations_on_four_tracks();
    s.leave_out(id, bass, true);

    write(&mut s, "Bass", ONE, Some(id), "3.3.000 G2 1/4 v100");

    assert!(s.proposal().unwrap().picks.leaves_out(bass));
    assert_eq!(heard_on(&s, bass), Vec::<u8>::new());
}

#[test]
fn picking_a_variation_for_a_left_out_track_takes_it_back_in() {
    let FourTracks { mut s, id, bass, drums, .. } = three_variations_on_four_tracks();
    s.leave_out(id, bass, true);
    s.leave_out(id, drums, true);

    s.pick_variation(id, Some(bass), 2);
    assert_eq!(s.proposal().unwrap().picks.left_out(), [drums]);
    s.pick_variation(id, None, 1);
    assert!(s.proposal().unwrap().picks.left_out().is_empty());
}

#[test]
fn what_was_left_out_is_set_aside_under_the_same_number_and_can_be_brought_back() {
    let FourTracks { mut s, id, synth, bass, keys, .. } = three_variations_on_four_tracks();
    s.pick_variation(id, Some(bass), 2);
    s.pick_variation(id, Some(keys), 2);
    s.leave_out(id, bass, true);
    s.leave_out(id, keys, true);

    s.accept(id).unwrap().expect("accepted");

    let kept = &s.set_aside()[0];
    assert_eq!((kept.proposal.id, kept.why), (id, WhySetAside::LeftOut));
    assert_eq!(kept.proposal.tracks(), [bass, keys]);
    assert!(kept.proposal.picks.left_out().is_empty(), "what comes back is taken in");
    assert_eq!(s.last_proposal_of(&Proposer::Assistant).map(|last| &last.became), Some(&Became::Accepted { taken: names(&["Synth", "Drums"]), left_out: names(&["Bass", "Keys"]) }));
    s.bring_back(id).unwrap();
    assert_eq!((heard_on(&s, synth), heard_on(&s, bass), heard_on(&s, keys)), (vec![E4], vec![E2], vec![72]));
    assert_eq!(s.proposal().unwrap().tracks(), [bass, keys]);
}

#[test]
fn accepting_with_no_track_left_out_sets_nothing_aside() {
    let FourTracks { mut s, id, .. } = three_variations_on_four_tracks();

    s.accept(id).unwrap().expect("accepted");

    assert!(s.set_aside().is_empty());
    assert_eq!(s.last_proposal_of(&Proposer::Assistant).map(|last| &last.became), Some(&Became::Accepted { taken: names(&["Synth", "Bass", "Drums"]), left_out: vec![] }));
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn claude_leaves_a_track_out_and_takes_it_back_in_by_name() {
    let FourTracks { mut s, id, bass, .. } = three_variations_on_four_tracks();
    s.pick_variation(id, Some(bass), 2);

    let left = s.pick_variation_named("Bass", "left out").unwrap();
    assert!(s.proposal().unwrap().picks.leaves_out(bass));
    assert_eq!(left.to_string(), "Left the track \"Bass\" out: accepting keeps it as it is. The user hears it and decides whether to accept; the music has not changed.");
    let back = s.pick_variation_named("Bass", "taken in").unwrap();
    assert_eq!((s.proposal().unwrap().picks.leaves_out(bass), s.proposal().unwrap().picks.of(bass)), (false, 2));
    assert_eq!(back.to_string(), "Took the track \"Bass\" back in, with the variation it had. The user hears it and decides whether to accept; the music has not changed.");
}

#[test]
fn claude_leaves_a_track_out_of_a_single_change_too_but_must_name_the_track() {
    let (p, _) = project_with(vec![]);
    let mut s = Session::new(p);
    s.edit(vec![Command::AddTrack { name: "Bass".to_string(), kind: TrackKind::Instrument(Sound::Bass) }]).unwrap();
    s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 E4 1/4 v100")).unwrap();
    let id = s.proposal().unwrap().id;
    s.write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Bass", 3, 3, &bass_line("C2")) }).unwrap();

    let refused = s.pick_variation_named("", "left out").unwrap_err();
    assert_eq!(refused, PickError::NameATrack { tracks: names(&["Synth", "Bass"]) });
    assert_eq!(refused.to_string(), "nothing was left out: name the track to leave out or take back in. The open proposal changes \"Synth\", \"Bass\".");
    assert!(s.pick_variation_named("Bass", "left out").is_ok());
    assert_eq!(heard_on(&s, s.project().tracks()[1].id), Vec::<u8>::new());
}

#[test]
fn a_variation_labelled_left_out_is_picked_as_a_variation() {
    let (p, _) = project_with(vec![]);
    let mut s = Session::new(p);
    s.edit(vec![Command::AddTrack { name: "Bass".to_string(), kind: TrackKind::Instrument(Sound::Bass) }]).unwrap();
    let bass = s.project().tracks()[1].id;
    let id = write(&mut s, "Synth", ONE, None, "3.1.000 E4 1/4 v100");
    write(&mut s, "Bass", "left out", Some(id), &bass_line("C2"));

    s.pick_variation_named("Bass", "left out").unwrap();

    assert_eq!((s.proposal().unwrap().picks.of(bass), s.proposal().unwrap().picks.leaves_out(bass)), (1, false));
}

#[test]
fn claude_s_context_says_which_tracks_are_left_out_and_how_to_leave_one_out() {
    let FourTracks { mut s, id, synth, bass, keys, .. } = three_variations_on_four_tracks();
    let before = s.chat_context(&[], None);
    s.pick_variation(id, Some(synth), 1);
    s.leave_out(id, bass, true);
    s.leave_out(id, keys, true);

    let context = s.chat_context(&[], None);

    assert!(before.contains(LEAVE_OUT_HOW), "{before}");
    assert!(context.contains(" It changes the tracks \"Synth\" and \"Drums\"."), "{context}");
    assert!(context.contains(" The user has left out \"Bass\" and \"Keys\": accepting keeps them as they are."), "{context}");
    assert!(
        context.contains("the user has picked \"two\" for \"Synth\" and \"one\" for \"Drums\"."),
        "picks are said for the tracks taken: {context}"
    );
}

const LEAVE_OUT_HOW: &str = " To leave a track out of it, or take one back in, call pick_variation with the track and the variation \"left out\" or \"taken in\".";

#[test]
fn claude_s_context_has_no_leaving_out_for_a_proposal_on_one_track() {
    let (p, _) = project_with(vec![]);
    let mut s = Session::new(p);
    write(&mut s, "Synth", ONE, None, "3.1.000 E4 1/4 v100");

    assert!(!s.chat_context(&[], None).contains("left out"));
}

#[test]
fn claude_s_context_says_what_an_accept_took_and_left_out_until_claude_proposes_again() {
    let FourTracks { mut s, id, bass, .. } = three_variations_on_four_tracks();
    s.leave_out(id, bass, true);
    s.accept(id).unwrap();

    let context = s.chat_context(&[], None);

    assert!(
        context.contains(&format!(
            "The user accepted your proposal {id} on the tracks \"Synth\" and \"Drums\" and left out \"Bass\", which stays as it was. What was left out is set aside as proposal {id}; set_aside_proposals can bring it back.\n"
        )),
        "{context}"
    );
    write(&mut s, "Synth", "", None, "3.2.000 E4 1/4 v100");
    assert!(!s.chat_context(&[], None).contains("left out \"Bass\""));
}

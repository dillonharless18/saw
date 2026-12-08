use crate::common;

use common::{C4, E4, QUARTER, project_with};
use saw_core::{Command, CommandError, Hearing, Note, NotesWrite, PickError, Picked, PickedRow, Session, Sound, TrackId, TrackKind};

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
    let before: Vec<_> = s.proposal().unwrap().picked().into_iter().cloned().collect();

    assert!(s.pick_variation(id, Some(bass), 1));

    let after: Vec<_> = s.proposal().unwrap().picked().into_iter().cloned().collect();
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
    let rows: Vec<(TrackId, &str, usize, usize)> = open.rows().iter().map(|row| (row.track, row.name, row.picked, notes_changed(row))).collect();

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

    assert_eq!(s.pick_variation_named("Bass", TWO), Ok(Picked { label: TWO.to_string(), track: Some("Bass".to_string()) }));
    assert_eq!(picked_from(&s), [(synth, 0), (bass, 1), (drums, 0), (keys, 0)]);
    assert_eq!(s.pick_variation_named("", THREE), Ok(Picked { label: THREE.to_string(), track: None }));
    assert_eq!(s.proposal().unwrap().picked_for_every_track(), Some(2));
}

#[test]
fn claude_is_told_what_was_picked_and_that_the_music_has_not_changed() {
    let one = Picked { label: TWO.to_string(), track: Some("Bass".to_string()) };
    let every = Picked { label: TWO.to_string(), track: None };

    assert_eq!(
        one.to_string(),
        "Picked variation \"two\" for the track \"Bass\". The user hears it and decides whether to accept; the music has not changed."
    );
    assert!(every.to_string().starts_with("Picked variation \"two\" for every track."));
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
    assert_eq!(s.proposal().unwrap().rows().iter().map(|row| row.name).collect::<Vec<_>>(), ["Bass"]);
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

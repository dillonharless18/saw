use crate::common;

use common::{add_a_quarter_by_hand, four_four_bars_long};
use saw_core::{BarsCopy, Command, CommandError, HandStep, Hearing, Part, Proposal, NotesTransform, NotesWrite, Session, Sound, TrackId, TrackKind, Transform, TransformTarget, WhySetAside};

const BARS: u32 = 8;
const ONE: &str = "one";
const TWO: &str = "two";

type Heard = Vec<(u32, u8, u64, u64, u8, String)>;

fn notes_of(project: &saw_core::Project) -> Heard {
    let mut notes: Heard = project.timeline_notes().iter().map(|n| (n.track.0, n.pitch, n.start_tick, n.duration_ticks, n.velocity, n.lyric.to_string())).collect();
    notes.sort();
    notes
}

fn every_bar(pitches: [&str; 2]) -> String {
    (1..=BARS).map(|bar| format!("{bar}.1.000 {} 1/4 v100\n{bar}.3.240 {} 1/2. v90", pitches[0], pitches[1])).collect::<Vec<_>>().join("\n")
}

fn song() -> (Session, [TrackId; 4]) {
    let mut s = Session::new(four_four_bars_long(BARS));
    for (name, sound) in [("Synth", Sound::ElectricPiano), ("Bass", Sound::Bass), ("Keys", Sound::ElectricPiano), ("Pad", Sound::ElectricPiano)] {
        s.edit(vec![Command::AddTrack { name: name.to_string(), kind: TrackKind::Instrument(sound) }]).unwrap();
    }
    for (track, pitches) in [("Synth", ["C4", "E4"]), ("Bass", ["C2", "G2"]), ("Pad", ["G3", "B3"])] {
        let id = s.write_notes(NotesWrite::new(track, 1, BARS, &every_bar(pitches))).unwrap().id;
        s.accept(id).unwrap().unwrap();
    }
    let tracks = [0, 1, 2, 3].map(|place| s.project().tracks()[place].id);
    (s, tracks)
}

fn write(s: &mut Session, track: &str, bars: (u32, u32), notes: &str, variation: Option<&str>, into: Option<u32>) -> u32 {
    s.write_notes(NotesWrite { variation, into, ..NotesWrite::new(track, bars.0, bars.1, notes) }).unwrap().id
}

fn moved(s: &mut Session, track: &str, bars: (u32, u32), ticks: i64, into: Option<u32>) -> u32 {
    let target = TransformTarget::Bars { track, start_bar: bars.0, end_bar: bars.1, pitches: "" };
    s.transform_notes_with(NotesTransform { target, transforms: &[Transform::Move { ticks }], summary: "", into }).unwrap().id
}

fn writes_and_copies_in_variations() -> (Session, u32) {
    let (mut s, [_, bass, _, pad]) = song();
    let id = write(&mut s, "Synth", (2, 5), "2.2.000 A4 1/2 v80\n3.4.000 B4 1/1 v80\n5.1.000 D5 1/8 v80", Some(ONE), None);
    write(&mut s, "Synth", (3, 6), "3.1.000 F4 1/4 v70\n6.4.480 G4 1/2 v70", Some(TWO), Some(id));
    let copy = |label| BarsCopy { track: Some("Bass"), to_track: None, from_start_bar: 1, from_end_bar: 2, to_start_bar: 5, to_beat: 0, times: 2, variation: Some(label), into: Some(id), summary: "", on_top: false };
    s.copy_bars(copy(ONE)).unwrap();
    write(&mut s, "Bass", (1, 8), "1.1.000 D2 1/1 v100\n4.3.000 E2 1/2 v100\n8.4.000 F2 1/4 v100", Some(TWO), Some(id));
    write(&mut s, "Keys", (1, 8), "1.1.000 C5 1/2 v60\n4.4.000 D5 1/1 v60\n7.2.000 E5 1/4 v60", Some(ONE), Some(id));
    write(&mut s, "Keys", (4, 4), "4.1.000 G5 1/4 v60", Some(TWO), Some(id));
    write(&mut s, "Pad", (2, 7), "2.1.000 A3 1/1 v50", Some(ONE), Some(id));
    assert!(s.pick_variation(id, Some(bass), 1));
    assert!(s.leave_out(id, pad, true));
    (s, id)
}

fn transforms_and_writes() -> (Session, u32) {
    let (mut s, [.., pad]) = song();
    let id = moved(&mut s, "Synth", (1, 4), 2_880, None);
    moved(&mut s, "Bass", (3, 8), -1_000, Some(id));
    write(&mut s, "Keys", (2, 6), "2.4.000 C5 1/2 v60\n4.1.000 D5 1/4 v60\n6.4.240 E5 1/4 v60", None, Some(id));
    moved(&mut s, "Keys", (2, 6), 1_200, Some(id));
    moved(&mut s, "Pad", (5, 8), -3_000, Some(id));
    assert!(s.leave_out(id, pad, true));
    (s, id)
}

fn whole(fixture: fn() -> (Session, u32)) -> (Heard, usize) {
    let (mut s, id) = fixture();
    s.accept(id).unwrap().unwrap();
    (notes_of(s.project()), s.set_aside().len())
}

fn pieces_of(bars: u32, at_most: usize) -> Vec<Vec<(u32, u32)>> {
    let mut all = Vec::new();
    for cuts in 0..(1u32 << (bars - 1)) {
        let mut pieces = Vec::new();
        let mut first = 1;
        for bar in 1..bars {
            if cuts & (1 << (bar - 1)) != 0 {
                pieces.push((first, bar));
                first = bar + 1;
            }
        }
        pieces.push((first, bars));
        if pieces.len() <= at_most {
            all.push(pieces);
        }
    }
    all
}

fn orders<T: Copy>(items: &[T]) -> Vec<Vec<T>> {
    if items.len() <= 1 {
        return vec![items.to_vec()];
    }
    (0..items.len())
        .flat_map(|first| {
            let others: Vec<T> = items.iter().enumerate().filter(|&(at, _)| at != first).map(|(_, item)| *item).collect();
            orders(&others).into_iter().map(move |rest| [vec![items[first]], rest].concat())
        })
        .collect()
}

fn heard_with_every_bar(s: &mut Session, id: u32) -> Heard {
    assert!(s.take_only_bars(id, None));
    notes_of(&s.audible())
}

fn accepted_in(fixture: fn() -> (Session, u32), wanted: &Heard, order: &[(u32, u32)], last_whole: bool) -> (Heard, usize) {
    let (mut s, id) = fixture();
    for (at, &bars) in order.iter().enumerate() {
        assert_eq!(&heard_with_every_bar(&mut s, id), wanted, "{order:?}: the rest heard whole is the whole accept, before piece {at}");
        let last = at + 1 == order.len();
        if !(last && last_whole) {
            assert!(s.take_only_bars(id, Some(bars)));
        }
        let heard = notes_of(&s.audible());
        match s.accept(id) {
            Ok(accepted) => assert!(accepted.is_some(), "{order:?}: piece {bars:?} accepted"),
            Err(CommandError::NothingInTheBars) => {
                assert!(s.take_only_bars(id, None));
                continue;
            }
            Err(refused) => panic!("{order:?}: piece {bars:?} refused: {refused}"),
        }
        assert_eq!(notes_of(s.project()), heard, "{order:?}: piece {bars:?} is what was heard");
        if s.proposal().is_none() {
            break;
        }
    }
    assert!(s.proposal().is_none(), "{order:?}: every bar taken closes the proposal");
    (notes_of(s.project()), s.set_aside().len())
}

fn every_way_of_taking_the_bars_in_pieces_is_the_whole_accept(fixture: fn() -> (Session, u32)) {
    let wanted = whole(fixture);
    assert_eq!(wanted.1, 1, "the track left out is set aside");
    let mut tried = 0;
    for pieces in pieces_of(BARS, 4) {
        for order in orders(&pieces) {
            for last_whole in [false, true] {
                assert_eq!(accepted_in(fixture, &wanted.0, &order, last_whole), wanted, "{order:?}, last whole: {last_whole}");
                tried += 1;
            }
        }
    }
    assert!(tried > 1_000);
}

#[test]
fn writes_and_copies_taken_in_pieces_in_any_order_are_the_whole_accept() {
    every_way_of_taking_the_bars_in_pieces_is_the_whole_accept(writes_and_copies_in_variations);
}

#[test]
fn transforms_taken_in_pieces_in_any_order_are_the_whole_accept() {
    every_way_of_taking_the_bars_in_pieces_is_the_whole_accept(transforms_and_writes);
}

#[test]
fn a_rest_set_aside_and_brought_back_is_still_the_rest() {
    for fixture in [writes_and_copies_in_variations as fn() -> (Session, u32), transforms_and_writes] {
        let (wanted, _) = whole(fixture);
        for bar in 1..=BARS {
            let (mut s, id) = fixture();
            assert!(s.take_only_bars(id, Some((bar, bar))));
            if s.accept(id).is_err() {
                continue;
            }
            s.reject();
            let rest = s.set_aside().iter().find(|kept| kept.why == WhySetAside::Rejected).unwrap().proposal.id;
            let brought = s.bring_back(rest).unwrap().id;
            s.accept(brought).unwrap().unwrap();
            assert_eq!(notes_of(s.project()), wanted, "bar {bar} first");
        }
    }
}

#[test]
fn marking_bars_hears_only_them_changed() {
    let (mut s, id) = transforms_and_writes();
    let before = notes_of(s.project());
    let whole_heard = notes_of(&s.audible());

    assert!(s.take_only_bars(id, Some((7, 8))));
    let heard = notes_of(&s.audible());

    assert_ne!(heard, before);
    assert_ne!(heard, whole_heard);
    assert_eq!(s.hearing(), Hearing::Proposal);
    assert_eq!(s.proposal().unwrap().picks.bars(), Some((6 * 3_840, 8 * 3_840)));
}

#[test]
fn bars_past_the_end_or_backwards_are_not_marked() {
    let (mut s, id) = transforms_and_writes();

    assert!(!s.take_only_bars(id, Some((7, 9))));
    assert!(!s.take_only_bars(id, Some((3, 2))));
    assert!(!s.take_only_bars(id, Some((0, 2))));
    assert!(!s.take_only_bars(id + 1, Some((1, 2))));
    assert_eq!(s.proposal().unwrap().picks.bars(), None);
}

#[test]
fn bars_the_proposal_does_not_change_are_refused_and_the_proposal_stays() {
    let (mut s, _) = song();
    let id = write(&mut s, "Keys", (2, 2), "2.1.000 C5 1/4 v60", None, None);
    let steps = s.done_step_ids().len();

    assert!(s.take_only_bars(id, Some((5, 6))));

    assert_eq!(s.accept(id), Err(CommandError::NothingInTheBars));
    assert_eq!((s.proposal().map(|open| open.id), s.done_step_ids().len()), (Some(id), steps));
}

#[test]
fn each_piece_is_one_undo_step_and_undoing_one_leaves_the_others() {
    let (mut s, id) = transforms_and_writes();
    let steps = s.done_step_ids().len();
    s.take_only_bars(id, Some((1, 2)));
    s.accept(id).unwrap().unwrap();
    let after_first = notes_of(s.project());
    s.take_only_bars(id, Some((5, 6)));
    s.accept(id).unwrap().unwrap();
    assert_eq!(s.done_step_ids().len(), steps + 2);
    assert_eq!(s.bars_accepted(), [(0, 2 * 3_840), (4 * 3_840, 6 * 3_840)]);

    s.undo().unwrap();

    assert_eq!(notes_of(s.project()), after_first);
    let open = s.proposal().expect("an undo of a piece puts the proposal back");
    assert_eq!((open.id, open.picks.bars()), (id, Some((4 * 3_840, 6 * 3_840))));
    assert_eq!(s.bars_accepted(), [(0, 2 * 3_840)]);
}

#[test]
fn a_piece_keeps_the_rest_open_under_the_same_number_with_no_bars_marked() {
    let (mut s, id) = writes_and_copies_in_variations();
    let set_aside = s.set_aside().len();

    s.take_only_bars(id, Some((1, 4)));
    s.accept(id).unwrap().unwrap();

    let open = s.proposal().unwrap();
    assert_eq!((open.id, open.picks.bars(), s.hearing()), (id, None, Hearing::Proposal));
    assert_eq!(s.set_aside().len(), set_aside, "the track left out stays in the open rest");
    assert_eq!(s.bars_accepted(), [(0, 4 * 3_840)]);
}

#[test]
fn claude_marks_bars_with_pick_variation_and_is_told_what_is_marked_and_taken() {
    let (mut s, id) = transforms_and_writes();
    assert!(s.chat_context(&[], None).contains("call pick_variation with no track and the variation \"only bars 5 to 8\""));

    let marked = s.pick_variation_named("", "only bars 1 to 2").unwrap();

    assert_eq!(marked.to_string(), "Marked bars 1 to 2: the user hears only those bars changed, and accepting takes only them. The user hears it and decides whether to accept; the music has not changed.");
    assert_eq!(s.proposal().unwrap().picks.bars(), Some((0, 2 * 3_840)));
    assert!(s.chat_context(&[], None).contains(" The user hears only bars 1 to 2 of it changed: accepting takes only those."));
    s.accept(id).unwrap().unwrap();
    s.pick_variation_named("", "only bar 5").unwrap();
    s.accept(id).unwrap().unwrap();
    let context = s.chat_context(&[], None);
    assert!(context.contains(" The user has already accepted bars 1 to 2 and bar 5 of it: those are in the music now, and the rest stays open."), "{context}");
    s.pick_variation_named("", "only bars 7 to 8").unwrap();
    assert_eq!(s.pick_variation_named("", "every bar").unwrap().to_string(), "Marked every bar again: accepting takes the whole proposal. The user hears it and decides whether to accept; the music has not changed.");
    assert_eq!(s.proposal().unwrap().picks.bars(), None);
    assert_eq!(s.pick_variation_named("", "only bars 7 to 9"), Err(saw_core::PickError::BarsOutside { length_bars: BARS }));
}

#[derive(Debug, PartialEq)]
struct Moment {
    project: Heard,
    heard: Heard,
    open: Option<Proposal>,
    accept_writes: Vec<Part>,
    accepted: Vec<(u64, u64)>,
    hearing: Hearing,
    set_aside: Vec<(u32, WhySetAside)>,
}

fn moment(s: &Session) -> Moment {
    Moment {
        project: notes_of(s.project()),
        heard: notes_of(&s.audible()),
        open: s.proposal().cloned(),
        accept_writes: s.parts_taken(),
        accepted: s.bars_accepted(),
        hearing: s.hearing(),
        set_aside: s.set_aside().iter().map(|kept| (kept.proposal.id, kept.why)).collect(),
    }
}

struct Taken {
    before: Vec<Moment>,
    after: Vec<Moment>,
}

fn taken_in_pieces(s: &mut Session, id: u32, order: &[(u32, u32)]) -> Taken {
    let mut taken = Taken { before: Vec::new(), after: Vec::new() };
    for &bars in order {
        assert!(s.take_only_bars(id, Some(bars)));
        let before = moment(s);
        match s.accept(id) {
            Ok(accepted) => assert!(accepted.is_some()),
            Err(CommandError::NothingInTheBars) => {
                assert!(s.take_only_bars(id, None));
                continue;
            }
            Err(refused) => panic!("{order:?}: piece {bars:?} refused: {refused}"),
        }
        taken.before.push(before);
        taken.after.push(moment(s));
        if s.proposal().is_none() {
            break;
        }
    }
    taken
}

const UNDO: bool = true;
const REDO: bool = false;
const BACK_AND_FORTH: [bool; 12] = [UNDO, UNDO, REDO, UNDO, UNDO, REDO, REDO, REDO, UNDO, REDO, UNDO, UNDO];

fn walked(s: &mut Session, taken: &Taken, steps: &[bool], mut done: usize, order: &[(u32, u32)]) -> usize {
    for (at, &undo) in steps.iter().enumerate() {
        if undo && done > 0 {
            s.undo().unwrap().unwrap();
            done -= 1;
            assert_eq!(moment(s), taken.before[done], "{order:?}: step {at}, undo back to before piece {done}");
        } else if !undo && done < taken.after.len() {
            s.redo().unwrap().unwrap();
            assert_eq!(moment(s), taken.after[done], "{order:?}: step {at}, redo of piece {done}");
            done += 1;
        }
    }
    done
}

fn undo_and_redo_step_through_the_pieces(fixture: fn() -> (Session, u32)) {
    let (wanted, _) = whole(fixture);
    let mut tried = 0;
    for pieces in pieces_of(BARS, 3) {
        for order in orders(&pieces) {
            let (mut s, id) = fixture();
            let taken = taken_in_pieces(&mut s, id, &order);
            let pieces = taken.after.len();
            let undone_all = vec![UNDO; pieces];
            let redone_all = vec![REDO; pieces];
            let done = walked(&mut s, &taken, &undone_all, pieces, &order);
            let done = walked(&mut s, &taken, &redone_all, done, &order);
            let done = walked(&mut s, &taken, &BACK_AND_FORTH, done, &order);
            walked(&mut s, &taken, &undone_all, done, &order);
            assert!(s.take_only_bars(id, None));
            s.accept(id).unwrap().unwrap();
            assert_eq!(notes_of(s.project()), wanted, "{order:?}: every piece undone, the whole accept");
            tried += 1;
        }
    }
    assert!(tried > 100);
}

#[test]
fn undo_after_pieces_of_writes_and_copies_puts_the_proposal_back_as_it_was_and_redo_takes_them_again() {
    undo_and_redo_step_through_the_pieces(writes_and_copies_in_variations);
}

#[test]
fn undo_after_pieces_of_transforms_puts_the_proposal_back_as_it_was_and_redo_takes_them_again() {
    undo_and_redo_step_through_the_pieces(transforms_and_writes);
}

#[test]
fn an_edit_after_a_piece_is_undone_first_and_then_the_piece_puts_the_proposal_back() {
    let (mut s, id) = writes_and_copies_in_variations();
    let synth = s.project().tracks()[0].id;
    s.take_only_bars(id, Some((1, 4)));
    let before = moment(&s);
    s.accept(id).unwrap().unwrap();
    let after = moment(&s);
    add_a_quarter_by_hand(&mut s, synth, 72, 7 * 3_840);
    assert_eq!(s.set_aside()[0].why, WhySetAside::HandEdit);

    s.undo().unwrap().unwrap();
    assert!(s.proposal().is_none(), "the edit's undo is an undo as always");
    s.undo().unwrap().unwrap();
    assert_eq!(moment(&s), before);

    s.redo().unwrap().unwrap();
    assert_eq!(moment(&s), after);
}

#[test]
fn a_change_that_keeps_the_rest_open_is_undone_first_and_keeps_it() {
    let (mut s, id) = transforms_and_writes();
    s.take_only_bars(id, Some((3, 4)));
    let before = moment(&s);
    s.accept(id).unwrap().unwrap();
    s.edit(vec![Command::SetTempo { bpm: 97.0 }]).unwrap();

    s.undo().unwrap().unwrap();
    assert_eq!(s.proposal().map(|open| open.id), Some(id));
    s.undo().unwrap().unwrap();

    assert_eq!(moment(&s), before);
}

#[test]
fn the_last_piece_undone_opens_the_proposal_again_with_its_track_left_out_in_it() {
    let (mut s, id) = writes_and_copies_in_variations();
    s.take_only_bars(id, Some((1, 4)));
    s.accept(id).unwrap().unwrap();
    s.take_only_bars(id, Some((5, 8)));
    let before = moment(&s);
    s.accept(id).unwrap().unwrap();
    assert!(s.proposal().is_none());
    assert_eq!(s.set_aside()[0].why, WhySetAside::LeftOut);

    s.undo().unwrap().unwrap();

    assert_eq!(moment(&s), before);
    assert!(s.set_aside().iter().all(|kept| kept.proposal.id != id));
}

#[test]
fn undo_of_a_whole_accept_sets_nothing_back_open() {
    let (mut s, id) = writes_and_copies_in_variations();
    s.accept(id).unwrap().unwrap();

    s.undo().unwrap().unwrap();

    assert!(s.proposal().is_none());
}

#[test]
fn a_rest_claude_joined_since_is_set_aside_by_the_undo_as_before() {
    let (mut s, id) = writes_and_copies_in_variations();
    s.take_only_bars(id, Some((1, 2)));
    s.accept(id).unwrap().unwrap();
    write(&mut s, "Keys", (8, 8), "8.1.000 A5 1/4 v60", Some(ONE), Some(id));

    s.undo().unwrap().unwrap();

    assert!(s.proposal().is_none());
    assert_eq!((s.set_aside()[0].proposal.id, s.set_aside()[0].why), (id, WhySetAside::Undo));
}

#[test]
fn a_newer_proposal_makes_the_piece_undo_an_undo_as_before() {
    let (mut s, id) = writes_and_copies_in_variations();
    s.take_only_bars(id, Some((1, 2)));
    s.accept(id).unwrap().unwrap();
    let newer = write(&mut s, "Keys", (8, 8), "8.1.000 A5 1/4 v60", None, None);
    s.reject();

    s.undo().unwrap().unwrap();

    assert!(s.proposal().is_none());
    assert!(s.set_aside().iter().any(|kept| kept.proposal.id == newer));
}

#[test]
fn undo_and_redo_of_a_piece_would_set_nothing_aside() {
    let (mut s, id) = transforms_and_writes();
    s.take_only_bars(id, Some((1, 2)));
    s.accept(id).unwrap().unwrap();
    let step = *s.done_step_ids().last().unwrap();

    assert!(!s.would_set_aside(&HandStep::Undo));
    assert!(!s.would_set_aside(&HandStep::UndoStep(step)));
    s.undo().unwrap().unwrap();
    assert!(!s.would_set_aside(&HandStep::Redo));
}

#[test]
fn claude_is_told_the_proposal_as_it_is_after_the_undo() {
    let (mut s, id) = transforms_and_writes();
    s.pick_variation_named("", "only bars 1 to 2").unwrap();
    s.accept(id).unwrap().unwrap();
    s.pick_variation_named("", "only bar 5").unwrap();
    s.accept(id).unwrap().unwrap();

    s.undo().unwrap().unwrap();

    let context = s.chat_context(&[], None);
    assert!(context.contains(" The user has already accepted bars 1 to 2 of it: those are in the music now, and the rest stays open. The user hears only bar 5 of it changed: accepting takes only those."), "{context}");
}

#[test]
fn a_rest_claude_joined_and_the_user_rejected_stays_set_aside_after_the_undo() {
    let (mut s, id) = writes_and_copies_in_variations();
    s.take_only_bars(id, Some((1, 2)));
    s.accept(id).unwrap().unwrap();
    write(&mut s, "Keys", (8, 8), "8.1.000 A5 1/4 v60", Some(ONE), Some(id));
    let joined = s.proposal().unwrap().variations.clone();
    s.reject();

    s.undo().unwrap().unwrap();

    assert!(s.proposal().is_none());
    assert!(s.set_aside().iter().any(|kept| kept.proposal.id == id && kept.proposal.variations == joined));
}

#[test]
fn a_joined_rest_set_aside_by_one_piece_undo_stays_set_aside_by_the_next() {
    let (mut s, id) = writes_and_copies_in_variations();
    s.take_only_bars(id, Some((1, 2)));
    s.accept(id).unwrap().unwrap();
    s.take_only_bars(id, Some((3, 4)));
    s.accept(id).unwrap().unwrap();
    write(&mut s, "Keys", (8, 8), "8.1.000 A5 1/4 v60", Some(ONE), Some(id));
    let joined = s.proposal().unwrap().variations.clone();

    s.undo().unwrap().unwrap();
    s.undo().unwrap().unwrap();

    assert!(s.proposal().is_none());
    assert!(s.set_aside().iter().any(|kept| kept.proposal.id == id && kept.proposal.variations == joined));
}

#[test]
fn a_proposal_rejected_after_its_piece_is_undone_and_brought_back_after_the_redo_is_still_the_whole() {
    for fixture in [writes_and_copies_in_variations as fn() -> (Session, u32), transforms_and_writes] {
        let (wanted, _) = whole(fixture);
        for bar in 1..=BARS {
            let (mut s, id) = fixture();
            assert!(s.take_only_bars(id, Some((bar, bar))));
            if s.accept(id).is_err() || s.proposal().is_none() {
                continue;
            }
            s.undo().unwrap().unwrap();
            s.reject();
            s.redo().unwrap().unwrap();
            let brought = s.bring_back(id).unwrap().id;
            s.accept(brought).unwrap().unwrap();
            assert_eq!(notes_of(s.project()), wanted, "bar {bar}");
        }
    }
}

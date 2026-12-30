use crate::common;

use common::{BAR, C4, QUARTER, open_proposal_on, refused_changing_nothing};
use saw_core::{
    AudioSource, Automated, BARS_COUNTED_AFRESH, Clip, ClipPlacement, Command, CommandError, CurveEdit, CycleAsked, HeardNote, MAX_BARS, Note, OFFERED_TIME_SIGNATURES, Position, Project,
    ProjectSettings, Session, TimeSignature, TrackId, TrackKind,
};

const THREE_FOUR_BAR: u64 = 3 * QUARTER;
const EIGHTH: u64 = QUARTER / 2;

fn offered() -> Vec<TimeSignature> {
    OFFERED_TIME_SIGNATURES
        .iter()
        .map(|written| {
            let (numerator, denominator) = written.split_once('/').expect("written as n/d");
            TimeSignature::try_new(numerator.parse().unwrap(), denominator.parse().unwrap()).expect("a signature SAW can count")
        })
        .collect()
}

fn set(time_signature: TimeSignature) -> Command {
    Command::SetTimeSignature { time_signature }
}

fn eight_bars_of_four_four_with_a_note_on_each_beat() -> (Session, TrackId) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let track = project.add_track("Keys");
    project.apply(Command::SetLength { bars: 8 }).unwrap();
    let notes = (0..32).map(|beat| Note::new(C4, beat * QUARTER, QUARTER / 2, 100)).collect();
    let clip = project.add_clip(Clip::midi(8 * BAR, notes).named("Keys"));
    project.place_clip(track, clip, 0);
    (Session::new(project), track)
}

fn heard(project: &Project) -> Vec<HeardNote> {
    project.heard_notes()
}

#[test]
fn the_signatures_offered_are_those_of_a_new_project_and_each_is_one_saw_can_count() {
    assert_eq!(offered().iter().map(|ts| (ts.numerator, ts.denominator)).collect::<Vec<_>>(), [(4, 4), (3, 4), (2, 4), (5, 4), (6, 8), (12, 8)]);
}

#[test]
fn eight_bars_of_4_4_in_3_4_are_eleven_bars_and_every_note_and_the_cycle_stay_where_they_sound() {
    let (mut s, _) = eight_bars_of_four_four_with_a_note_on_each_beat();
    let before = s.project().clone();

    s.edit(vec![set(TimeSignature::new(3, 4))]).unwrap();

    let p = s.project();
    assert_eq!(p.time_signature(), TimeSignature::new(3, 4));
    assert_eq!(p.length_bars(), 11);
    assert_eq!(p.length_ticks(), 11 * THREE_FOUR_BAR);
    assert_eq!(p.loop_range(), (0, 8 * BAR));
    assert_eq!(heard(p), heard(&before));
    assert_eq!(p.position_at(8 * BAR), Position::new(11, 3, 0));
    assert_eq!(p.position_at(4 * BAR), Position::new(6, 2, 0));
}

#[test]
fn there_and_back_keeps_every_note_and_the_cycle_and_the_song_ends_on_the_next_bar_line() {
    let (mut s, _) = eight_bars_of_four_four_with_a_note_on_each_beat();
    let before = s.project().clone();

    s.edit(vec![set(TimeSignature::new(3, 4))]).unwrap();
    s.edit(vec![set(TimeSignature::new(4, 4))]).unwrap();

    let p = s.project();
    assert_eq!((p.time_signature(), p.length_bars()), (TimeSignature::new(4, 4), 9));
    assert_eq!(p.loop_range(), before.loop_range());
    assert_eq!(heard(p), heard(&before));
}

#[test]
fn a_change_is_one_step_to_undo_and_undo_gives_back_the_song_exactly() {
    let (mut s, _) = eight_bars_of_four_four_with_a_note_on_each_beat();
    let before = s.project().clone();
    s.edit(vec![set(TimeSignature::new(6, 8))]).unwrap();

    s.undo().unwrap();

    assert_eq!(*s.project(), before);
    s.redo().unwrap();
    assert_eq!((s.project().time_signature(), s.project().length_bars()), (TimeSignature::new(6, 8), 11));
}

#[test]
fn a_length_the_new_bars_divide_is_kept_exactly() {
    let mut p = Project::empty(TimeSignature::new(4, 4));
    p.apply(Command::SetLength { bars: 6 }).unwrap();

    p.apply(set(TimeSignature::new(3, 4))).unwrap();

    assert_eq!(p.length_bars(), 8);
    assert_eq!(p.loop_range(), (0, p.length_ticks()));
}

#[test]
fn the_same_signature_again_is_no_step() {
    let (mut s, _) = eight_bars_of_four_four_with_a_note_on_each_beat();
    s.edit(vec![set(TimeSignature::new(4, 4))]).unwrap();
    assert_eq!(s.undo().unwrap(), None);
}

#[test]
fn a_signature_saw_cannot_count_is_refused() {
    let (mut s, _) = eight_bars_of_four_four_with_a_note_on_each_beat();
    let refusal = refused_changing_nothing(&mut s, vec![set(TimeSignature::new(4, 3))]);
    assert!(refusal.contains("4/3 is not a time signature"), "{refusal}");
}

#[test]
fn a_cycle_shorter_than_a_beat_of_the_new_signature_is_refused_until_it_is_lengthened() {
    let mut p = Project::empty_with_track_named("Keys", TimeSignature::new(6, 8));
    p.apply(Command::SetLoop { start_tick: 0, end_tick: EIGHTH }).unwrap();
    let mut s = Session::new(p);

    let refusal = refused_changing_nothing(&mut s, vec![set(TimeSignature::new(3, 4))]);

    assert_eq!(refusal, CommandError::CycleShorterThanABeatOf { time_signature: TimeSignature::new(3, 4) }.to_string());
    assert!(refusal.contains("lengthen the cycle first"));
}

#[test]
fn a_looping_clip_shorter_than_a_beat_of_the_new_signature_is_refused() {
    let mut p = Project::empty_with_track_named("Keys", TimeSignature::new(6, 8));
    let track = p.tracks()[0].id;
    let clip = p.add_clip(Clip::midi(EIGHTH, vec![Note::new(C4, 0, EIGHTH, 100)]).named("Tick"));
    p.place(track, ClipPlacement::at(clip, 0).looping_over(2 * BAR));
    let mut s = Session::new(p);

    let refusal = refused_changing_nothing(&mut s, vec![set(TimeSignature::new(3, 4))]);

    assert!(refusal.contains("shorter than a beat"), "{refusal}");
}

#[test]
fn a_song_that_would_pass_the_most_bars_in_the_new_signature_is_refused() {
    let mut p = Project::empty(TimeSignature::new(12, 8));
    p.apply(Command::SetLength { bars: MAX_BARS }).unwrap();
    let mut s = Session::new(p);

    let refusal = refused_changing_nothing(&mut s, vec![set(TimeSignature::new(2, 4))]);

    assert_eq!(refusal, CommandError::TooManyBarsIn { time_signature: TimeSignature::new(2, 4), bars: 2_997 }.to_string());
}

#[test]
fn an_open_proposal_stays_open_with_its_notes_where_they_sounded() {
    let (mut s, _) = eight_bars_of_four_four_with_a_note_on_each_beat();
    let open = open_proposal_on(&mut s, "Keys", 3);

    s.edit(vec![set(TimeSignature::new(3, 4))]).unwrap();

    assert_eq!(s.proposal(), Some(&open));
    assert!(s.set_aside().is_empty());
}

#[test]
fn a_set_aside_proposal_is_kept_as_it_was() {
    let (mut s, _) = eight_bars_of_four_four_with_a_note_on_each_beat();
    open_proposal_on(&mut s, "Keys", 3);
    assert!(s.reject());
    let kept = s.set_aside()[0].proposal.clone();

    s.edit(vec![set(TimeSignature::new(5, 4))]).unwrap();

    assert_eq!(s.set_aside()[0].proposal, kept);
}

#[test]
fn claude_sets_the_signature_at_once_as_one_step_with_a_card_that_says_the_bars_are_counted_afresh() {
    let (mut s, _) = eight_bars_of_four_four_with_a_note_on_each_beat();

    let change = s.set_project(ProjectSettings { time_signature: Some(TimeSignature::new(3, 4)), ..ProjectSettings::default() }).unwrap();

    assert_eq!(
        change.changes,
        ["Time signature 4/4 → 3/4", "Length 8 → 11 bars", "Cycle bars 1 to 8 → 1.1.000 up to 11.3.000", BARS_COUNTED_AFRESH]
    );
    s.undo().unwrap();
    assert_eq!(s.project().time_signature(), TimeSignature::new(4, 4));
}

#[test]
fn the_length_and_cycle_claude_gives_with_a_signature_are_counted_in_the_new_signature() {
    let (mut s, _) = eight_bars_of_four_four_with_a_note_on_each_beat();

    s.set_project(ProjectSettings { time_signature: Some(TimeSignature::new(3, 4)), cycle: Some(CycleAsked::bars(2, 11)), ..ProjectSettings::default() }).unwrap();

    assert_eq!(s.project().loop_range(), (THREE_FOUR_BAR, 11 * THREE_FOUR_BAR));

    s.set_project(ProjectSettings { time_signature: Some(TimeSignature::new(6, 8)), length_bars: Some(12), ..ProjectSettings::default() }).unwrap();
    assert_eq!(s.project().length_ticks(), 12 * 6 * EIGHTH);
}

#[test]
fn a_cycle_too_short_for_the_new_beat_is_refused_even_when_the_same_call_gives_a_longer_one() {
    let mut p = Project::empty_with_track_named("Keys", TimeSignature::new(6, 8));
    p.apply(Command::SetLoop { start_tick: 0, end_tick: EIGHTH }).unwrap();
    let mut s = Session::new(p);
    let before = s.project().clone();

    let refusal = s.set_project(ProjectSettings { time_signature: Some(TimeSignature::new(3, 4)), cycle: Some(CycleAsked::bars(1, 2)), ..ProjectSettings::default() });

    assert!(refusal.unwrap_err().to_string().contains("lengthen the cycle first"));
    assert_eq!(s.project(), &before);
}

#[test]
fn a_changed_signature_saves_and_opens_as_it_is() {
    let (mut s, _) = eight_bars_of_four_four_with_a_note_on_each_beat();
    s.edit(vec![set(TimeSignature::new(12, 8))]).unwrap();

    let opened = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(opened, *s.project());
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, below: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % below.max(1)
    }

    fn meter(&mut self) -> TimeSignature {
        let offered = offered();
        offered[self.roll(offered.len() as u64) as usize]
    }
}

fn a_song(dice: &mut Dice) -> Project {
    let mut p = Project::empty_with_track_named("Keys", dice.meter());
    p.apply(Command::SetLength { bars: 1 + dice.roll(16) as u32 }).unwrap();
    let end = p.length_ticks();
    let keys = p.tracks()[0].id;
    for _ in 0..dice.roll(4) {
        let length = 1 + dice.roll(2 * BAR);
        let notes = (0..dice.roll(6)).map(|_| Note::new(40 + dice.roll(40) as u8, dice.roll(length), 1 + dice.roll(BAR), 1 + dice.roll(127) as u8)).collect();
        let clip = p.add_clip(Clip::midi(length, notes));
        let placed = ClipPlacement::at(clip, dice.roll(end + BAR));
        let placed = if dice.roll(3) == 0 { placed.looping_over(length + dice.roll(3 * BAR)) } else { placed };
        p.place(keys, placed);
    }
    if dice.roll(2) == 0 {
        let voice = p.add_track_of_kind("Voice", TrackKind::Audio);
        let clip = p.add_clip(Clip::audio(1 + dice.roll(2 * BAR), AudioSource::new("take.wav", dice.roll(1_000), 48_000, 48_000)));
        p.place_clip(voice, clip, dice.roll(end));
    }
    for _ in 0..dice.roll(4) {
        let _ = p.apply(Command::EditCurve { of: Automated::Volume(keys), edit: CurveEdit::Add { tick: dice.roll(end), value: dice.roll(100) as f32 / 100.0 } });
    }
    let start = dice.roll(end);
    p.set_loop(start, start + 1 + dice.roll(end - start));
    p
}

fn reach_of(p: &Project) -> u64 {
    p.tracks().iter().flat_map(|track| &track.placements).map(|placed| placed.start_tick + placed.loop_ticks.max(p.clip(placed.clip).map_or(0, |c| c.length_ticks))).max().unwrap_or(0)
}

fn heard_before(p: &Project, end: u64) -> Vec<HeardNote> {
    p.heard_notes().into_iter().filter(|heard| heard.note.start_tick < end).collect()
}

fn as_it_was_but_for_the_bars(changed: &Project, original: &Project) -> Project {
    let mut put_back = changed.clone();
    put_back
        .apply(Command::RestoreTimeSignature { time_signature: original.time_signature(), bars: original.length_bars() })
        .expect("the song's own signature and length take it back");
    put_back
}

fn sounds_the_same(changed: &Project, original: &Project) {
    assert_eq!(as_it_was_but_for_the_bars(changed, original), *original, "only the signature and the length changed");
    assert!(changed.length_ticks() >= original.length_ticks(), "nothing is cut");
    assert_eq!(heard_before(changed, original.length_ticks()), original.heard_notes(), "every note heard is heard where it was");
    if reach_of(original) <= original.length_ticks() {
        assert_eq!(changed.heard_notes(), original.heard_notes(), "with nothing past the end, nothing more is heard");
    }
}

#[test]
fn over_many_songs_and_runs_of_signatures_everything_sounds_where_it_did_there_and_back() {
    let mut dice = Dice(0x5A57_0002);
    for _ in 0..500 {
        let original = a_song(&mut dice);
        let mut song = original.clone();
        for _ in 0..1 + dice.roll(4) {
            let before = song.clone();
            match song.apply(set(dice.meter())) {
                Ok(_) => {
                    sounds_the_same(&song, &before);
                    let new_bar = song.time_signature().ticks_per_bar();
                    assert!(song.length_ticks() < before.length_ticks() + new_bar, "the song grows by less than one new bar");
                }
                Err(_) => assert_eq!(song, before, "a refusal changes nothing"),
            }
        }
        if song.apply(set(original.time_signature())).is_ok() {
            sounds_the_same(&song, &original);
        }
    }
}

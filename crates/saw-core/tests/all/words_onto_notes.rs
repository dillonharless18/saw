use saw_core::{Step, Syllable, TimedNote, matched, sung_words, syllables_of};

const TWINKLE: &str = "twinkle twinkle little star\nhow I wonder what you are\nup above the world so high\nlike a diamond in the sky";

const SUNG_TAKE: &str = include_str!("../fixtures/heard-notes-test-sung.txt");

fn heard_notes() -> Vec<TimedNote> {
    SUNG_TAKE
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let row: Vec<f64> = line.split_whitespace().filter_map(|field| field.parse().ok()).collect();
            TimedNote { onset_ms: row[0], length_ms: row[1] }
        })
        .collect()
}

fn texts(syllables: &[Syllable]) -> Vec<&str> {
    syllables.iter().map(|s| s.text.as_str()).collect()
}

fn first_note_of_each(steps: &[Step], syllable_count: usize) -> Vec<usize> {
    let mut first = vec![usize::MAX; syllable_count];
    for step in steps {
        match *step {
            Step::Span { syllable, first_note, .. } => first[syllable] = first_note,
            Step::Share { first_syllable, note, syllables } => first[first_syllable..first_syllable + syllables].fill(note),
        }
    }
    first
}

fn sung_right(firsts: &[usize]) -> usize {
    let truth: Vec<usize> = (0..7).chain([7, 9, 10, 10, 11, 12, 13]).chain(14..21).chain(21..28).collect();
    let how = 7;
    let scoop = 8;
    firsts.iter().zip(&truth).filter(|&(&got, &want)| got == want || (want == how && got == scoop)).count()
}

fn notes_evenly(count: usize, length_ms: f64, gap_ms: f64) -> Vec<TimedNote> {
    (0..count).map(|n| TimedNote { onset_ms: n as f64 * (length_ms + gap_ms), length_ms }).collect()
}

#[test]
fn the_song_splits_into_its_sung_syllables() {
    let syllables = syllables_of(TWINKLE);
    assert_eq!(
        texts(&syllables),
        "twin kle twin kle lit tle star how I won der what you are up a bove the world so high like a dia mond in the sky".split(' ').collect::<Vec<_>>()
    );
    let line_ends: Vec<&str> = syllables.iter().filter(|s| s.line_end).map(|s| s.text.as_str()).collect();
    assert_eq!(line_ends, ["star", "are", "high", "sky"]);
    assert!(syllables[0].word_start && !syllables[1].word_start);
}

#[test]
fn punctuation_around_words_is_left_out_and_apostrophes_kept() {
    assert_eq!(texts(&syllables_of("Twinkle, twinkle! (don't)")), ["Twin", "kle", "twin", "kle", "don't"]);
    assert!(syllables_of(" \n - \n").is_empty());
}

#[test]
fn words_alone_put_26_of_the_28_sung_syllables_on_the_right_note() {
    let syllables = syllables_of(TWINKLE);
    let firsts = first_note_of_each(&matched(&heard_notes(), &syllables), syllables.len());
    assert_eq!(sung_right(&firsts), 26);
}

#[test]
fn words_without_line_breaks_still_put_26_on_the_right_note() {
    let syllables = syllables_of(&TWINKLE.replace('\n', " "));
    let firsts = first_note_of_each(&matched(&heard_notes(), &syllables), syllables.len());
    assert_eq!(sung_right(&firsts), 26);
}

#[test]
fn the_fading_notes_of_sky_hold_its_vowel() {
    let syllables = syllables_of(TWINKLE);
    let notes = heard_notes();
    let sung = sung_words(&matched(&notes, &syllables), &syllables, notes.len());
    assert_eq!(&sung[27..], ["sky", "-", "-"]);
    assert_eq!(sung.len(), 30);
}

#[test]
fn syllables_sharing_a_note_are_all_on_it() {
    let notes = [TimedNote { onset_ms: 0.0, length_ms: 2_000.0 }];
    let syllables = syllables_of("wonder");
    assert_eq!(sung_words(&matched(&notes, &syllables), &syllables, 1), ["wonder"]);
    let syllables = syllables_of("in the");
    assert_eq!(sung_words(&matched(&notes, &syllables), &syllables, 1), ["in the"]);
}

#[test]
fn words_past_the_last_note_are_left_over() {
    let notes = notes_evenly(4, 500.0, 0.0);
    let syllables = syllables_of("one two three four five six seven eight nine ten");
    assert_eq!(sung_words(&matched(&notes, &syllables), &syllables, 4), ["one", "two", "three", "four"]);
}

#[test]
fn notes_past_the_last_word_are_left_without_one() {
    let notes = notes_evenly(12, 200.0, 0.0);
    let syllables = syllables_of("la");
    let sung = sung_words(&matched(&notes, &syllables), &syllables, notes.len());
    assert_eq!(sung[0], "la");
    assert_eq!(sung.last().map(String::as_str), Some(""));
}

#[test]
fn no_notes_or_no_words_match_nothing() {
    assert!(matched(&[], &syllables_of("la la")).is_empty());
    assert_eq!(sung_words(&matched(&notes_evenly(2, 500.0, 0.0), &[]), &[], 2), ["", ""]);
}

mod as_a_proposal {
    use crate::common::{self, BAR, C4, E4, G4, QUARTER, project_with, refs_of};
    use saw_core::{Command, Lyric, Note, Project, Session, TransformError, TransformTarget, WordsError, WordsLeft};

    const BARS_3_TO_3: TransformTarget<'static> = TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 3, pitches: "" };

    fn three_notes_in_bar_3() -> Session {
        let (project, _) = project_with(vec![
            Note::new(C4, 0, QUARTER, 100).sung(Lyric::new("old").unwrap()),
            Note::new(E4, QUARTER, QUARTER, 100),
            Note::new(G4, 2 * QUARTER, QUARTER, 100),
        ]);
        Session::new(project)
    }

    fn words(p: &Project) -> Vec<String> {
        p.timeline_notes().iter().map(|n| n.lyric.to_string()).collect()
    }

    #[test]
    fn words_put_on_notes_are_proposed_and_change_nothing_until_accepted() {
        let mut s = three_notes_in_bar_3();

        let (proposal, left) = s.put_words_on_notes(BARS_3_TO_3, "twinkle star", "The words on the melody.").unwrap();

        let part = &proposal.picked_ignoring_locks()[0];
        assert_eq!((part.changed.notes, common::kinds(part)), (3, vec![("words", 3)]));
        assert_eq!(left, WordsLeft::default());
        assert_eq!(words(s.project()), ["old", "", ""]);
    }

    #[test]
    fn accepting_sets_the_words_and_one_undo_takes_them_back() {
        let mut s = three_notes_in_bar_3();
        let id = s.put_words_on_notes(BARS_3_TO_3, "twinkle star", "").unwrap().0.id;

        s.accept(id).unwrap();
        assert_eq!(words(s.project()), ["twin", "kle", "star"]);

        s.undo().unwrap();
        assert_eq!(words(s.project()), ["old", "", ""]);
    }

    #[test]
    fn rejecting_leaves_the_words_as_they_were() {
        let mut s = three_notes_in_bar_3();
        s.put_words_on_notes(BARS_3_TO_3, "twinkle star", "").unwrap();

        assert!(s.reject());

        assert_eq!(words(s.project()), ["old", "", ""]);
    }

    #[test]
    fn the_selected_notes_take_the_words_and_the_others_are_untouched() {
        let mut s = three_notes_in_bar_3();
        let [_, e, g] = refs_of(s.project());
        let id = s.put_words_on_notes(TransformTarget::Notes(&[e, g]), "lit tle", "").unwrap().0.id;

        s.accept(id).unwrap();

        assert_eq!(words(s.project()), ["old", "lit", "tle"]);
    }

    #[test]
    fn the_top_note_of_a_chord_takes_the_syllable() {
        let (project, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(G4, 0, QUARTER, 100), Note::new(E4, QUARTER, QUARTER, 100)]);
        let mut s = Session::new(project);
        let id = s.put_words_on_notes(BARS_3_TO_3, "high sky", "").unwrap().0.id;

        s.accept(id).unwrap();

        let sung: Vec<(u8, String)> = s.project().timeline_notes().iter().map(|n| (n.pitch, n.lyric.to_string())).collect();
        assert!(sung.contains(&(G4, "high".to_string())) && sung.contains(&(C4, String::new())) && sung.contains(&(E4, "sky".to_string())), "{sung:?}");
    }

    #[test]
    fn words_beyond_the_notes_are_counted_as_left_over() {
        let mut s = three_notes_in_bar_3();

        let left = s.put_words_on_notes(BARS_3_TO_3, "one two three\nfour five", "").unwrap().1;

        assert_eq!(left, WordsLeft { syllables: 2, notes: 0 });
    }

    #[test]
    fn no_words_or_the_same_words_again_are_refused() {
        let mut s = three_notes_in_bar_3();
        assert_eq!(s.put_words_on_notes(BARS_3_TO_3, " ,. ", "").unwrap_err(), WordsError::NoWords);

        let id = s.put_words_on_notes(BARS_3_TO_3, "twinkle star", "").unwrap().0.id;
        s.accept(id).unwrap();

        assert_eq!(s.put_words_on_notes(BARS_3_TO_3, "twinkle star", "").unwrap_err(), WordsError::Notes(TransformError::NothingToChange));
    }

    #[test]
    fn a_looped_melody_takes_the_words_once_on_the_notes_its_repeats_play() {
        let mut s = three_notes_in_bar_3();
        let [c, _, _] = refs_of(s.project());
        s.edit(vec![Command::SetLength { bars: 8 }, Command::LoopClip { clip: c.clip, end_tick: 8 * BAR }]).unwrap();
        let every_bar = TransformTarget::Bars { track: "Synth", start_bar: 1, end_bar: 8, pitches: "" };

        let id = s.put_words_on_notes(every_bar, "twinkle star", "").unwrap().0.id;
        s.accept(id).unwrap();

        let first_pass: Vec<String> = s.project().timeline_notes().iter().take(3).map(|n| n.lyric.to_string()).collect();
        assert_eq!(first_pass, ["twin", "kle", "star"]);
    }

    #[test]
    fn notes_past_the_last_word_keep_the_lyric_they_had() {
        let (project, _) = project_with(vec![
            Note::new(C4, 0, QUARTER, 100),
            Note::new(E4, 2 * QUARTER, QUARTER, 100),
            Note::new(G4, 4 * QUARTER, QUARTER, 100).sung(Lyric::new("kept").unwrap()),
        ]);
        let mut s = Session::new(project);
        let bars_3_and_4 = TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 4, pitches: "" };

        let (proposal, left) = s.put_words_on_notes(bars_3_and_4, "la", "").unwrap();
        let id = proposal.id;
        assert_eq!(left, WordsLeft { syllables: 0, notes: 2 });
        s.accept(id).unwrap();

        assert_eq!(words(s.project()), ["la", "", "kept"]);
    }
}

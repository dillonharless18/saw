use crate::common;

use common::{BAR, C4, QUARTER, intro_fill_and_chorus_holding, open_proposal_on, quarter_note, refused_changing_nothing, saved_json};
use saw_core::{Command, MAX_SECTION_NAME_CHARS, Project, Section, SectionId, SectionKind, Session, TimeSignature};
use serde_json::Value;

fn add(name: &str, first_bar: u64, last_bar: u64) -> Command {
    Command::AddSection { name: name.to_string(), start_tick: (first_bar - 1) * BAR, end_tick: last_bar * BAR }
}

fn names_and_bars(project: &Project) -> Vec<(String, u64, u64)> {
    project.sections().in_song_order().iter().map(|section| (section.name.clone(), section.start_tick / BAR + 1, section.end_tick / BAR)).collect()
}

fn id_of(project: &Project, name: &str) -> SectionId {
    project.sections().in_song_order().iter().find(|section| section.name == name).expect("the section is there").id
}

fn song() -> Session {
    intro_fill_and_chorus_holding(vec![quarter_note(C4, 0)], vec![quarter_note(C4, 0)], vec![quarter_note(C4, QUARTER)]).session
}

fn song_with_verse_and_chorus() -> Session {
    let mut s = song();
    s.edit(vec![add("Chorus 1", 9, 16)]).unwrap();
    s.edit(vec![add("Verse 1", 1, 8)]).unwrap();
    s
}

fn all_but_the_id_counter(project: &Project) -> Value {
    let mut file = saved_json(project);
    file.as_object_mut().unwrap().remove("next_id");
    file
}

fn without_sections(project: &Project) -> Value {
    let mut file = saved_json(project);
    let fields = file.as_object_mut().unwrap();
    fields.remove("sections");
    fields.remove("next_id");
    file
}

#[test]
fn a_new_song_has_no_sections() {
    assert!(song().project().sections().is_empty());
}

#[test]
fn sections_are_listed_in_song_order_whatever_order_they_were_added_in() {
    let s = song_with_verse_and_chorus();

    assert_eq!(names_and_bars(s.project()), [("Verse 1".to_string(), 1, 8), ("Chorus 1".to_string(), 9, 16)]);
}

#[test]
fn a_gap_between_two_sections_is_allowed_and_so_are_two_with_one_name() {
    let mut s = song();
    s.edit(vec![add("Chorus", 1, 4)]).unwrap();
    s.edit(vec![add("Chorus", 7, 10)]).unwrap();

    assert_eq!(names_and_bars(s.project()), [("Chorus".to_string(), 1, 4), ("Chorus".to_string(), 7, 10)]);
    let ids: Vec<SectionId> = s.project().sections().in_song_order().iter().map(|section| section.id).collect();
    assert_ne!(ids[0], ids[1], "two sections with one name are told apart by their ids");
}

#[test]
fn adding_over_a_section_is_refused_naming_it_and_its_bars_and_changes_nothing() {
    let mut s = song_with_verse_and_chorus();

    let refusal = refused_changing_nothing(&mut s, vec![add("Bridge", 15, 18)]);

    assert!(refusal.contains("\"Chorus 1\" is at bars 9 to 16"), "{refusal}");
    assert!(refusal.contains("never overlap"), "{refusal}");
}

#[test]
fn a_range_change_stops_at_its_neighbour_and_may_touch_it() {
    let mut s = song_with_verse_and_chorus();
    let verse = id_of(s.project(), "Verse 1");

    let refusal = refused_changing_nothing(&mut s, vec![Command::SetSectionRange { section: verse, start_tick: 0, end_tick: 9 * BAR }]);
    assert!(refusal.contains("\"Chorus 1\""), "{refusal}");

    s.edit(vec![Command::SetSectionRange { section: verse, start_tick: 0, end_tick: 4 * BAR }]).unwrap();
    s.edit(vec![Command::SetSectionRange { section: verse, start_tick: 2 * BAR, end_tick: 8 * BAR }]).unwrap();
    assert_eq!(names_and_bars(s.project())[0], ("Verse 1".to_string(), 3, 8));
}

#[test]
fn a_section_moved_past_its_neighbour_takes_its_place_in_song_order() {
    let mut s = song_with_verse_and_chorus();
    let verse = id_of(s.project(), "Verse 1");

    s.edit(vec![Command::SetSectionRange { section: verse, start_tick: 16 * BAR, end_tick: 20 * BAR }]).unwrap();

    assert_eq!(names_and_bars(s.project()), [("Chorus 1".to_string(), 9, 16), ("Verse 1".to_string(), 17, 20)]);
}

#[test]
fn a_section_with_no_length_or_past_the_limit_is_refused() {
    let mut s = song();

    let empty = refused_changing_nothing(&mut s, vec![Command::AddSection { name: "Intro".into(), start_tick: BAR, end_tick: BAR }]);
    let backwards = refused_changing_nothing(&mut s, vec![Command::AddSection { name: "Intro".into(), start_tick: 2 * BAR, end_tick: BAR }]);
    let too_late = refused_changing_nothing(&mut s, vec![Command::AddSection { name: "Intro".into(), start_tick: 0, end_tick: u64::MAX }]);

    assert_eq!(empty, "a section must end after it starts");
    assert_eq!(backwards, empty);
    assert!(too_late.contains("within 999 bars"), "{too_late}");
}

#[test]
fn a_name_is_trimmed_and_an_empty_long_or_two_line_name_is_refused() {
    let mut s = song();
    s.edit(vec![add("  Intro  ", 1, 2)]).unwrap();
    assert_eq!(names_and_bars(s.project())[0].0, "Intro");

    let empty = refused_changing_nothing(&mut s, vec![add("   ", 3, 4)]);
    let long = refused_changing_nothing(&mut s, vec![add(&"a".repeat(MAX_SECTION_NAME_CHARS + 1), 3, 4)]);
    let two_lines = refused_changing_nothing(&mut s, vec![add("Verse\n2", 3, 4)]);

    assert_eq!(empty, "a section needs a name");
    assert!(long.contains("at most 64 characters on one line"), "{long}");
    assert!(two_lines.contains("at most 64 characters on one line"), "{two_lines}");
    s.edit(vec![add(&"a".repeat(MAX_SECTION_NAME_CHARS), 3, 4)]).unwrap();
}

#[test]
fn renaming_or_resizing_a_section_that_is_not_there_is_refused() {
    let mut s = song();

    let refusal = refused_changing_nothing(&mut s, vec![Command::RenameSection { section: SectionId(999), name: "Outro".into() }]);

    assert_eq!(refusal, "there is no section 999");
    refused_changing_nothing(&mut s, vec![Command::RemoveSection { section: SectionId(999) }]);
}

#[test]
fn each_section_edit_is_one_undo_and_redo_puts_it_back() {
    let mut s = song();
    let mut seen = vec![all_but_the_id_counter(s.project())];
    s.edit(vec![add("Verse", 1, 8)]).unwrap();
    seen.push(all_but_the_id_counter(s.project()));
    let verse = id_of(s.project(), "Verse");
    for command in [
        Command::RenameSection { section: verse, name: "Verse 1".into() },
        Command::SetSectionRange { section: verse, start_tick: 0, end_tick: 4 * BAR },
        Command::RemoveSection { section: verse },
    ] {
        s.edit(vec![command]).unwrap();
        seen.push(all_but_the_id_counter(s.project()));
    }

    for was in seen.iter().rev().skip(1) {
        s.undo().unwrap().expect("a step to undo");
        assert_eq!(&all_but_the_id_counter(s.project()), was);
    }
    for then in seen.iter().skip(1) {
        s.redo().unwrap().expect("a step to redo");
        assert_eq!(&all_but_the_id_counter(s.project()), then);
    }
}

#[test]
fn renaming_to_the_same_name_or_setting_the_same_range_makes_no_undo_step() {
    let mut s = song_with_verse_and_chorus();
    let verse = id_of(s.project(), "Verse 1");
    let steps = s.done_step_ids();

    s.edit(vec![Command::RenameSection { section: verse, name: " Verse 1 ".into() }]).unwrap();
    s.edit(vec![Command::SetSectionRange { section: verse, start_tick: 0, end_tick: 8 * BAR }]).unwrap();

    assert_eq!(s.done_step_ids(), steps);
}

#[test]
fn no_section_edit_touches_a_note_or_a_clip() {
    let mut s = song();
    let music = without_sections(s.project());
    let heard = s.project().heard_notes();
    s.edit(vec![add("Verse", 1, 8)]).unwrap();
    let verse = id_of(s.project(), "Verse");
    s.edit(vec![Command::RenameSection { section: verse, name: "Chorus".into() }]).unwrap();
    s.edit(vec![Command::SetSectionRange { section: verse, start_tick: BAR, end_tick: 3 * BAR }]).unwrap();
    s.edit(vec![Command::RemoveSection { section: verse }]).unwrap();

    assert_eq!(without_sections(s.project()), music);
    assert_eq!(s.project().heard_notes(), heard);
}

#[test]
fn an_open_proposal_stays_open_through_every_section_edit() {
    let mut s = song();
    let proposal = open_proposal_on(&mut s, "Keys", 3);
    s.edit(vec![add("Verse", 1, 8)]).unwrap();
    let verse = id_of(s.project(), "Verse");

    for command in [
        Command::RenameSection { section: verse, name: "Verse 1".into() },
        Command::SetSectionRange { section: verse, start_tick: 0, end_tick: 4 * BAR },
        Command::RemoveSection { section: verse },
    ] {
        s.edit(vec![command]).unwrap();
        assert_eq!(s.proposal(), Some(&proposal));
    }
    s.undo().unwrap();
    assert_eq!(s.proposal(), Some(&proposal), "undoing a section edit keeps it open too");
}

#[test]
fn a_shorter_song_keeps_its_sections_where_they_were_and_a_longer_one_shows_them_again() {
    let mut s = song_with_verse_and_chorus();
    let before = names_and_bars(s.project());

    s.edit(vec![Command::SetLength { bars: 10 }]).unwrap();
    assert_eq!(names_and_bars(s.project()), before, "kept, the part past the end hidden as notes there are");

    s.edit(vec![Command::SetLength { bars: 16 }]).unwrap();
    assert_eq!(names_and_bars(s.project()), before);
}

#[test]
fn a_time_signature_change_leaves_each_section_over_the_ticks_it_covered() {
    let mut s = song_with_verse_and_chorus();
    let before: Vec<Section> = s.project().sections().in_song_order().to_vec();

    s.edit(vec![Command::SetTimeSignature { time_signature: TimeSignature::new(3, 4) }]).unwrap();

    assert_eq!(s.project().sections().in_song_order(), before.as_slice());
    let chorus_start = before[1].start_tick;
    assert_ne!(chorus_start % s.project().time_signature().ticks_per_bar(), 0, "the chorus now starts inside a bar of 3/4");
}

#[test]
fn a_sections_kind_comes_from_its_name_without_its_number_case_spaces_or_hyphens() {
    let kinds = [
        ("Intro", SectionKind::Intro),
        ("Verse 1", SectionKind::Verse),
        ("verse 12", SectionKind::Verse),
        ("Pre-chorus", SectionKind::PreChorus),
        ("Pre chorus 2", SectionKind::PreChorus),
        ("PRECHORUS", SectionKind::PreChorus),
        ("Chorus 3", SectionKind::Chorus),
        ("Chorus3", SectionKind::Chorus),
        ("Bridge", SectionKind::Bridge),
        ("Break", SectionKind::Break),
        ("Tag", SectionKind::Tag),
        ("Outro", SectionKind::Outro),
        ("Big chorus", SectionKind::Other),
        ("Solo", SectionKind::Other),
        ("Chorus A", SectionKind::Other),
    ];

    for (name, kind) in kinds {
        assert_eq!(SectionKind::of(name), kind, "{name}");
    }
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, below: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % below.max(1)
    }

    fn ticks(&mut self) -> (u64, u64) {
        let start = self.roll(20) * QUARTER * 2;
        (start, start + self.roll(10) * QUARTER * 2)
    }

    fn section_of(&mut self, project: &Project) -> SectionId {
        let sections = project.sections().in_song_order();
        if sections.is_empty() || self.roll(8) == 0 {
            return SectionId(1 + self.roll(40) as u32);
        }
        sections[self.roll(sections.len() as u64) as usize].id
    }

    fn edit(&mut self, project: &Project) -> Command {
        const NAMES: [&str; 4] = ["Verse", "Chorus", " ", "Bridge 2"];
        let name = NAMES[self.roll(NAMES.len() as u64) as usize].to_string();
        let (start_tick, end_tick) = self.ticks();
        match self.roll(4) {
            0 => Command::AddSection { name, start_tick, end_tick },
            1 => Command::RenameSection { section: self.section_of(project), name },
            2 => Command::SetSectionRange { section: self.section_of(project), start_tick, end_tick },
            _ => Command::RemoveSection { section: self.section_of(project) },
        }
    }
}

fn in_order_and_apart(project: &Project) -> bool {
    let sections = project.sections().in_song_order();
    sections.iter().all(|section| section.start_tick < section.end_tick) && sections.windows(2).all(|pair| pair[0].end_tick <= pair[1].start_tick)
}

#[test]
fn no_run_of_edits_undos_and_redos_leaves_two_sections_overlapping_or_out_of_order() {
    let mut dice = Dice(0x5EC7_1045);
    let mut refused = 0;
    for _ in 0..300 {
        let mut s = song();
        for _ in 0..30 {
            let before = s.project().clone();
            match dice.roll(6) {
                0 => {
                    s.undo().unwrap();
                }
                1 => {
                    s.redo().unwrap();
                }
                _ => {
                    let command = dice.edit(s.project());
                    if s.edit(vec![command]).is_err() {
                        refused += 1;
                        assert_eq!(s.project(), &before, "a refusal changes nothing");
                    }
                }
            }
            assert!(in_order_and_apart(s.project()), "{:?}", s.project().sections());
            let reopened = Project::from_file_text(&s.project().to_file_text()).expect("a song saved after any run of edits opens");
            assert_eq!(reopened.sections(), s.project().sections());
        }
    }
    assert!(refused > 100, "the runs tried overlaps, bad names and missing sections: {refused} refused");
}

use std::ops::Range;

use serde::Serialize;

use crate::commands::{Applied, BarSpan, CommandError};
use crate::{Command, MAX_BARS, MAX_TICKS, Project};

pub const MAX_SECTIONS: usize = MAX_BARS as usize;
pub const MAX_SECTION_NAME_CHARS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SectionId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub id: SectionId,
    pub name: String,
    pub start_tick: u64,
    pub end_tick: u64,
}

impl Section {
    pub fn ticks(&self) -> Range<u64> {
        self.start_tick..self.end_tick
    }

    pub fn kind(&self) -> SectionKind {
        SectionKind::of(&self.name)
    }

    fn overlaps(&self, ticks: &Range<u64>) -> bool {
        self.start_tick < ticks.end && ticks.start < self.end_tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SectionKind {
    Intro,
    Verse,
    PreChorus,
    Chorus,
    Bridge,
    Break,
    Tag,
    Outro,
    Other,
}

const KIND_WORDS: [(&str, SectionKind); 8] = [
    ("intro", SectionKind::Intro),
    ("verse", SectionKind::Verse),
    ("prechorus", SectionKind::PreChorus),
    ("chorus", SectionKind::Chorus),
    ("bridge", SectionKind::Bridge),
    ("break", SectionKind::Break),
    ("tag", SectionKind::Tag),
    ("outro", SectionKind::Outro),
];

impl SectionKind {
    pub fn of(name: &str) -> SectionKind {
        let lowered = name.to_lowercase();
        let unnumbered = lowered.trim_end_matches(|c: char| c.is_ascii_digit() || c.is_whitespace());
        let word: String = unnumbered.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
        KIND_WORDS.iter().find(|(kind_word, _)| *kind_word == word).map_or(SectionKind::Other, |(_, kind)| *kind)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SectionRefusal {
    Unknown(SectionId),
    BadName(String),
    NoLength,
    PastTheLimit,
    TooMany,
    Overlaps(Section),
    OutOfOrder,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sections(Vec<Section>);

impl Sections {
    pub fn in_song_order(&self) -> &[Section] {
        &self.0
    }

    pub fn get(&self, id: SectionId) -> Option<&Section> {
        self.0.iter().find(|section| section.id == id)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn read(listed: Vec<Section>) -> Result<Sections, SectionRefusal> {
        let in_order = listed.windows(2).all(|pair| pair[0].start_tick <= pair[1].start_tick);
        let sections = listed.into_iter().try_fold(Sections::default(), |sections, section| sections.placed(section))?;
        if in_order { Ok(sections) } else { Err(SectionRefusal::OutOfOrder) }
    }

    pub fn placed(&self, section: Section) -> Result<Sections, SectionRefusal> {
        check_name(&section.name)?;
        check_ticks(&section.ticks())?;
        if self.0.len() >= MAX_SECTIONS {
            return Err(SectionRefusal::TooMany);
        }
        if let Some(in_the_way) = self.0.iter().find(|other| other.overlaps(&section.ticks())) {
            return Err(SectionRefusal::Overlaps(in_the_way.clone()));
        }
        let mut sections = self.0.clone();
        let place = sections.partition_point(|other| other.start_tick < section.start_tick);
        sections.insert(place, section);
        Ok(Sections(sections))
    }

    pub fn without(&self, id: SectionId) -> Result<(Sections, Section), SectionRefusal> {
        let place = self.0.iter().position(|section| section.id == id).ok_or(SectionRefusal::Unknown(id))?;
        let mut sections = self.0.clone();
        let removed = sections.remove(place);
        Ok((Sections(sections), removed))
    }

    pub fn renamed(&self, id: SectionId, name: &str) -> Result<(Sections, String), SectionRefusal> {
        let (others, section) = self.without(id)?;
        let was = section.name.clone();
        Ok((others.placed(Section { name: as_named(name), ..section })?, was))
    }

    pub fn with_range(&self, id: SectionId, ticks: Range<u64>) -> Result<(Sections, Range<u64>), SectionRefusal> {
        let (others, section) = self.without(id)?;
        let was = section.ticks();
        Ok((others.placed(Section { start_tick: ticks.start, end_tick: ticks.end, ..section })?, was))
    }
}

pub(crate) fn as_named(name: &str) -> String {
    name.trim().to_string()
}

fn check_name(name: &str) -> Result<(), SectionRefusal> {
    let usable = !name.is_empty() && name.trim() == name && name.chars().count() <= MAX_SECTION_NAME_CHARS && !name.chars().any(char::is_control);
    if usable { Ok(()) } else { Err(SectionRefusal::BadName(name.to_string())) }
}

fn check_ticks(ticks: &Range<u64>) -> Result<(), SectionRefusal> {
    if ticks.start >= ticks.end {
        return Err(SectionRefusal::NoLength);
    }
    if ticks.end > MAX_TICKS {
        return Err(SectionRefusal::PastTheLimit);
    }
    Ok(())
}

impl Project {
    pub fn sections(&self) -> &Sections {
        &self.sections
    }

    pub(crate) fn add_section(&mut self, name: &str, ticks: Range<u64>) -> Result<Applied, CommandError> {
        if self.ids_left() == 0 {
            return Err(CommandError::NoIdsLeft);
        }
        let section = Section { id: SectionId(self.fresh_id()), name: as_named(name), start_tick: ticks.start, end_tick: ticks.end };
        self.restore_section(section)
    }

    pub(crate) fn restore_section(&mut self, section: Section) -> Result<Applied, CommandError> {
        let id = section.id;
        self.sections = self.sections.placed(section).map_err(|refusal| self.section_refusal(refusal))?;
        Ok((Vec::new(), Command::RemoveSection { section: id }))
    }

    pub(crate) fn remove_section(&mut self, id: SectionId) -> Result<Applied, CommandError> {
        let (sections, removed) = self.sections.without(id).map_err(|refusal| self.section_refusal(refusal))?;
        self.sections = sections;
        Ok((Vec::new(), Command::RestoreSection { section: removed }))
    }

    pub(crate) fn rename_section(&mut self, id: SectionId, name: &str) -> Result<Applied, CommandError> {
        let (sections, was) = self.sections.renamed(id, name).map_err(|refusal| self.section_refusal(refusal))?;
        self.sections = sections;
        Ok((Vec::new(), Command::RenameSection { section: id, name: was }))
    }

    pub(crate) fn set_section_range(&mut self, id: SectionId, ticks: Range<u64>) -> Result<Applied, CommandError> {
        let (sections, was) = self.sections.with_range(id, ticks).map_err(|refusal| self.section_refusal(refusal))?;
        self.sections = sections;
        Ok((Vec::new(), Command::SetSectionRange { section: id, start_tick: was.start, end_tick: was.end }))
    }

    pub(crate) fn section_named_already(&self, id: SectionId, name: &str) -> bool {
        self.sections.get(id).is_some_and(|section| section.name == as_named(name))
    }

    pub(crate) fn section_over_already(&self, id: SectionId, ticks: Range<u64>) -> bool {
        self.sections.get(id).is_some_and(|section| section.ticks() == ticks)
    }

    fn section_refusal(&self, refusal: SectionRefusal) -> CommandError {
        match refusal {
            SectionRefusal::Overlaps(in_the_way) => {
                CommandError::SectionInTheWay { name: in_the_way.name.clone(), bars: BarSpan::of(in_the_way.ticks(), self.time_signature.ticks_per_bar()) }
            }
            other => CommandError::Section(other),
        }
    }
}

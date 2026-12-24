use std::collections::HashSet;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::lenient_read::ReadOrNot;
use crate::mix::set_reporting_change;
use crate::word_stresses::{LONGEST_STRESSED_WORD, MOST_KEPT_WORD_STRESSES, MOST_STRESSED_SYLLABLES, is_language, is_stressable, language_checked};
use crate::{ClipId, NoteId, NoteRef, Project, TrackId};

pub const MOST_PLACE_STRESSES: usize = MOST_KEPT_WORD_STRESSES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub track: TrackId,
    pub note: NoteRef,
}

impl Place {
    fn order(&self) -> (u32, NoteRef) {
        (self.track.0, self.note)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceMark {
    pub place: Place,
    pub language: String,
    pub word: String,
    pub stresses: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlaceStresses(Vec<PlaceMark>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceStress {
    place: Place,
    language: String,
    word: String,
    stresses: Option<String>,
}

impl PlaceStress {
    pub fn new(place: Place, language: &str, word: &str, stresses: &str) -> Result<PlaceStress, String> {
        let language = language_checked(language)?;
        let clears = stresses.is_empty();
        if !(clears || is_stressable(word, stresses)) {
            return Err(format!(
                "\"{word}\" stressed \"{stresses}\" cannot be marked at one place: a word is one word of up to {LONGEST_STRESSED_WORD} letters, its stresses up to {MOST_STRESSED_SYLLABLES} digits of 1, 2 or 0"
            ));
        }
        Ok(PlaceStress { place, language, word: word.to_string(), stresses: (!clears).then(|| stresses.to_string()) })
    }

    pub fn place(&self) -> Place {
        self.place
    }
}

impl PlaceStresses {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn holds(&self, place: Place) -> bool {
        self.0.iter().any(|mark| mark.place == place)
    }

    fn marked(&self, marked: PlaceStress) -> PlaceStresses {
        let kept = self.0.iter().filter(|mark| mark.place != marked.place).cloned();
        let added = marked.stresses.map(|stresses| PlaceMark { place: marked.place, language: marked.language, word: marked.word, stresses });
        PlaceStresses::in_order(kept.chain(added).collect())
    }

    fn in_order(mut marks: Vec<PlaceMark>) -> PlaceStresses {
        marks.sort_by_key(|mark| mark.place.order());
        marks.dedup_by_key(|mark| mark.place.order());
        PlaceStresses(marks)
    }

    fn sung_in(&self, project: &Project) -> PlaceStresses {
        if self.0.is_empty() {
            return PlaceStresses::default();
        }
        let sung = project.places_sung();
        PlaceStresses(self.0.iter().filter(|mark| sung.contains(&mark.place.order())).cloned().collect())
    }
}

#[derive(Serialize, Deserialize)]
struct PlaceMarkFile {
    track: u32,
    clip: u32,
    note: u32,
    language: String,
    word: String,
    stresses: String,
}

impl From<&PlaceMark> for PlaceMarkFile {
    fn from(mark: &PlaceMark) -> PlaceMarkFile {
        PlaceMarkFile {
            track: mark.place.track.0,
            clip: mark.place.note.clip.0,
            note: mark.place.note.note.0,
            language: mark.language.clone(),
            word: mark.word.clone(),
            stresses: mark.stresses.clone(),
        }
    }
}

impl PlaceMarkFile {
    fn into_mark(self) -> Option<PlaceMark> {
        (is_language(&self.language) && is_stressable(&self.word, &self.stresses)).then(|| PlaceMark {
            place: Place { track: TrackId(self.track), note: NoteRef { clip: ClipId(self.clip), note: NoteId(self.note) } },
            language: self.language,
            word: self.word,
            stresses: self.stresses,
        })
    }
}

impl Serialize for PlaceStresses {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_seq(self.0.iter().map(PlaceMarkFile::from))
    }
}

impl<'de> Deserialize<'de> for PlaceStresses {
    fn deserialize<D: Deserializer<'de>>(kept: D) -> Result<PlaceStresses, D::Error> {
        let read: Vec<ReadOrNot<PlaceMarkFile>> = Deserialize::deserialize(kept)?;
        let marks = read.into_iter().filter_map(ReadOrNot::read).filter_map(PlaceMarkFile::into_mark).take(MOST_PLACE_STRESSES).collect();
        Ok(PlaceStresses::in_order(marks))
    }
}

impl Project {
    pub fn sings_at(&self, place: Place) -> bool {
        let placed = self.tracks().iter().any(|track| track.id == place.track && track.placements.iter().any(|placement| placement.clip == place.note.clip));
        placed && self.clip(place.note.clip).is_some_and(|clip| clip.notes().iter().any(|(id, _)| *id == place.note.note))
    }

    fn places_sung(&self) -> HashSet<(u32, NoteRef)> {
        let notes_of = |clip: ClipId| self.clip(clip).map(|clip| clip.notes()).unwrap_or_default();
        self.tracks()
            .iter()
            .flat_map(|track| track.placements.iter().flat_map(move |placement| notes_of(placement.clip).iter().map(move |(note, _)| (track.id.0, NoteRef { clip: placement.clip, note: *note }))))
            .collect()
    }

    pub fn place_stresses(&self) -> Vec<PlaceMark> {
        self.place_stresses.sung_in(self).0
    }

    pub(crate) fn place_stresses_sung(&self) -> PlaceStresses {
        self.place_stresses.sung_in(self)
    }

    pub fn has_room_for_place_stress(&self, marked: &PlaceStress) -> bool {
        self.place_stresses.holds(marked.place) || marked.stresses.is_none() || self.place_stresses.sung_in(self).0.len() < MOST_PLACE_STRESSES
    }

    pub fn set_place_stress(&mut self, marked: PlaceStress) -> bool {
        let marks = self.place_stresses.marked(marked);
        set_reporting_change(&mut self.place_stresses, marks)
    }
}

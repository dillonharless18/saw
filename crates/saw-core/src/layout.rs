use std::fmt;
use std::ops::RangeInclusive;

use serde::{Deserialize, Deserializer, Serialize};

use crate::Project;
use crate::lenient_read::{ReadOrNot, read_or_default};
use crate::mix::set_reporting_change;
use crate::quoted_name;
use crate::toolbar::{ToolbarItem, known_items_only};

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrackHeads {
    #[serde(default = "shown")]
    pub pan: bool,
    #[serde(default = "shown")]
    pub send: bool,
    #[serde(default = "shown")]
    pub notes_behind: bool,
}

const fn shown() -> bool {
    true
}

impl TrackHeads {
    pub const ALL_SHOWN: TrackHeads = TrackHeads { pan: true, send: true, notes_behind: true };
}

impl Default for TrackHeads {
    fn default() -> Self {
        TrackHeads::ALL_SHOWN
    }
}

fn read_or_shown<'de, D: Deserializer<'de>>(kept: D) -> Result<bool, D::Error> {
    Ok(ReadOrNot::<bool>::deserialize(kept)?.read().unwrap_or(true))
}

pub(crate) fn heads_or_all_shown<'de, D: Deserializer<'de>>(kept: D) -> Result<TrackHeads, D::Error> {
    read_or_default(kept)
}

pub const TRACK_LIST_WIDTHS: RangeInclusive<u16> = 200..=480;
pub const CHAT_WIDTHS: RangeInclusive<u16> = 280..=600;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase", from = "PaneWidthsKept")]
pub struct PaneWidths {
    pub track_list: u16,
    pub chat: u16,
}

impl PaneWidths {
    pub const DEFAULT: PaneWidths = PaneWidths { track_list: 280, chat: 340 };

    pub fn within_limits(self) -> PaneWidths {
        PaneWidths { track_list: within(self.track_list, &TRACK_LIST_WIDTHS), chat: within(self.chat, &CHAT_WIDTHS) }
    }
}

impl Default for PaneWidths {
    fn default() -> Self {
        PaneWidths::DEFAULT
    }
}

fn within(width: u16, limits: &RangeInclusive<u16>) -> u16 {
    width.clamp(*limits.start(), *limits.end())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PaneWidthsKept {
    #[serde(default, deserialize_with = "read_or_default")]
    track_list: Option<u16>,
    #[serde(default, deserialize_with = "read_or_default")]
    chat: Option<u16>,
}

impl From<PaneWidthsKept> for PaneWidths {
    fn from(PaneWidthsKept { track_list, chat }: PaneWidthsKept) -> Self {
        PaneWidths::read_as(track_list, chat)
    }
}

impl PaneWidths {
    pub(crate) fn read_as(track_list: Option<u16>, chat: Option<u16>) -> PaneWidths {
        let PaneWidths { track_list: track_list_by_default, chat: chat_by_default } = PaneWidths::DEFAULT;
        PaneWidths { track_list: track_list.unwrap_or(track_list_by_default), chat: chat.unwrap_or(chat_by_default) }.within_limits()
    }
}

pub const SONG_MAP_HEIGHTS: RangeInclusive<u16> = 56..=360;
pub const SONG_MAP_HEIGHT_AS_BUILT: u16 = 132;

pub(crate) const fn song_map_height_as_built() -> u16 {
    SONG_MAP_HEIGHT_AS_BUILT
}

pub fn song_map_height_within_limits(height: u16) -> u16 {
    within(height, &SONG_MAP_HEIGHTS)
}

pub(crate) fn song_map_height_or_as_built<'de, D: Deserializer<'de>>(kept: D) -> Result<u16, D::Error> {
    Ok(song_map_height_within_limits(ReadOrNot::<u16>::deserialize(kept)?.read().unwrap_or(SONG_MAP_HEIGHT_AS_BUILT)))
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    #[serde(default, deserialize_with = "known_items_only")]
    pub toolbar_hidden: Vec<ToolbarItem>,
    #[serde(default, deserialize_with = "heads_or_all_shown")]
    pub track_heads: TrackHeads,
    #[serde(default = "shown", deserialize_with = "read_or_shown")]
    pub others_shown: bool,
    #[serde(default, deserialize_with = "read_or_default")]
    pub clips_shown: bool,
    #[serde(default, deserialize_with = "read_or_default")]
    pub sound_menus: bool,
    #[serde(default, deserialize_with = "read_or_default")]
    pub pane_widths: PaneWidths,
    #[serde(default = "song_map_height_as_built", deserialize_with = "song_map_height_or_as_built")]
    pub song_map_height: u16,
}

impl Layout {
    pub const DEFAULT: Layout = Layout { toolbar_hidden: Vec::new(), track_heads: TrackHeads::ALL_SHOWN, others_shown: true, clips_shown: false, sound_menus: false, pane_widths: PaneWidths::DEFAULT, song_map_height: SONG_MAP_HEIGHT_AS_BUILT };
}

impl Default for Layout {
    fn default() -> Self {
        Layout::DEFAULT
    }
}

impl Project {
    pub fn track_heads(&self) -> TrackHeads {
        self.track_heads
    }

    pub fn set_track_heads(&mut self, heads: TrackHeads) -> bool {
        set_reporting_change(&mut self.track_heads, heads)
    }

    pub fn pane_widths(&self) -> PaneWidths {
        self.pane_widths
    }

    pub fn set_pane_widths(&mut self, widths: PaneWidths) -> bool {
        set_reporting_change(&mut self.pane_widths, widths.within_limits())
    }

    pub fn song_map_height(&self) -> u16 {
        self.song_map_height
    }

    pub fn set_song_map_height(&mut self, height: u16) -> bool {
        set_reporting_change(&mut self.song_map_height, song_map_height_within_limits(height))
    }

    pub fn layout(&self) -> Layout {
        Layout {
            toolbar_hidden: self.toolbar_hidden.clone(),
            track_heads: self.track_heads,
            others_shown: self.others_shown,
            clips_shown: self.clips_shown,
            sound_menus: self.sound_menus,
            pane_widths: self.pane_widths,
            song_map_height: self.song_map_height,
        }
    }

    pub fn set_layout(&mut self, layout: Layout) -> bool {
        let Layout { toolbar_hidden, track_heads, others_shown, clips_shown, sound_menus, pane_widths, song_map_height } = layout;
        let changes = [
            self.set_toolbar_hidden(toolbar_hidden),
            self.set_track_heads(track_heads),
            self.set_others_shown(others_shown),
            self.set_clips_shown(clips_shown),
            self.set_sound_menus(sound_menus),
            self.set_pane_widths(pane_widths),
            self.set_song_map_height(song_map_height),
        ];
        changes.contains(&true)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Arrangement {
    #[default]
    Write,
    Mix,
}

impl Arrangement {
    pub const READY_MADE: [Arrangement; 2] = [Arrangement::Write, Arrangement::Mix];

    pub fn name(self) -> &'static str {
        match self {
            Arrangement::Write => "Write",
            Arrangement::Mix => "Mix",
        }
    }
}

pub fn ready_made(name: &str) -> Option<Arrangement> {
    Arrangement::READY_MADE.into_iter().find(|arrangement| arrangement.name().to_lowercase() == name.trim().to_lowercase())
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SavedLayout {
    pub name: String,
    #[serde(default, deserialize_with = "read_or_default")]
    pub layout: Layout,
    #[serde(default, deserialize_with = "read_or_default")]
    pub arrangement: Arrangement,
}

pub fn saved_layouts_readable<'de, D: Deserializer<'de>>(kept: D) -> Result<Vec<SavedLayout>, D::Error> {
    let entries = Vec::<serde_json::Value>::deserialize(serde_json::Value::deserialize(kept)?).unwrap_or_default();
    let readable = entries.into_iter().filter_map(|entry| SavedLayout::deserialize(entry).ok());
    let entries: Vec<SavedLayout> = readable.collect();
    let names: Vec<String> = entries.iter().map(|entry| entry.name.clone()).collect();
    Ok(entries.into_iter().fold(Vec::new(), |list, entry| {
        let name = name_clear_of_saws_own(&entry.name, &list, &names);
        with_entry_added(&list, SavedLayout { name, ..entry }).unwrap_or(list)
    }))
}

fn name_clear_of_saws_own(name: &str, list: &[SavedLayout], read: &[String]) -> String {
    if ready_made(name).is_none() {
        return name.to_string();
    }
    let taken = |candidate: &str| list.iter().any(|each| same_name(each, candidate)) || read.iter().any(|each| each.trim().to_lowercase() == candidate.to_lowercase());
    let trimmed = name.trim();
    std::iter::once(format!("{trimmed} (saved)")).chain((2..).map(|n| format!("{trimmed} (saved {n})"))).find(|candidate| !taken(candidate)).unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutRefused {
    NoName,
    ReadyMade { asked: String },
    NameTaken { taken: String },
    NoSuchLayout { asked: String, saved: Vec<String> },
}

impl fmt::Display for LayoutRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LayoutRefused::NoName => write!(f, "a layout needs a name"),
            LayoutRefused::ReadyMade { asked } => write!(f, "{} is one of SAW\u{2019}s own layouts, {READY_MADE_WORDS}: choose another name", quoted_name(asked)),
            LayoutRefused::NameTaken { taken } => {
                write!(f, "a layout is already named {}: choose another name, or use View \u{25b8} Layouts \u{25b8} Update Layout to change it", quoted_name(taken))
            }
            LayoutRefused::NoSuchLayout { asked, saved } if saved.is_empty() => write!(f, "no layout is named {}: SAW\u{2019}s own are {READY_MADE_WORDS}, and no layout has been saved yet", quoted_name(asked)),
            LayoutRefused::NoSuchLayout { asked, saved } => {
                let names: Vec<String> = saved.iter().map(|name| quoted_name(name)).collect();
                write!(f, "no layout is named {}. SAW\u{2019}s own are {READY_MADE_WORDS}; the saved layouts are: {}", quoted_name(asked), names.join(", "))
            }
        }
    }
}

impl std::error::Error for LayoutRefused {}

const READY_MADE_WORDS: &str = "\"Write\" and \"Mix\"";

fn same_name(saved: &SavedLayout, name: &str) -> bool {
    saved.name.to_lowercase() == name.trim().to_lowercase()
}

pub fn layout_names(saved: &[SavedLayout]) -> Vec<String> {
    saved.iter().map(|each| each.name.clone()).collect()
}

fn no_such(saved: &[SavedLayout], asked: &str) -> LayoutRefused {
    LayoutRefused::NoSuchLayout { asked: asked.to_string(), saved: layout_names(saved) }
}

pub fn layout_named<'a>(saved: &'a [SavedLayout], name: &str) -> Result<&'a SavedLayout, LayoutRefused> {
    saved.iter().find(|each| same_name(each, name)).ok_or_else(|| no_such(saved, name))
}

fn with_entry_added(saved: &[SavedLayout], entry: SavedLayout) -> Result<Vec<SavedLayout>, LayoutRefused> {
    let name = entry.name.trim().to_string();
    if name.is_empty() {
        return Err(LayoutRefused::NoName);
    }
    if let Some(taken) = saved.iter().find(|each| same_name(each, &name)) {
        return Err(LayoutRefused::NameTaken { taken: taken.name.clone() });
    }
    Ok(saved.iter().cloned().chain([SavedLayout { name, ..entry }]).collect())
}

pub fn with_layout_saved_as(saved: &[SavedLayout], name: &str, layout: Layout, arrangement: Arrangement) -> Result<Vec<SavedLayout>, LayoutRefused> {
    if ready_made(name).is_some() {
        return Err(LayoutRefused::ReadyMade { asked: name.trim().to_string() });
    }
    with_entry_added(saved, SavedLayout { name: name.to_string(), layout, arrangement })
}

pub fn with_layout_updated(saved: &[SavedLayout], name: &str, layout: Layout, arrangement: Arrangement) -> Result<Vec<SavedLayout>, LayoutRefused> {
    layout_named(saved, name)?;
    Ok(saved.iter().map(|each| if same_name(each, name) { SavedLayout { layout: layout.clone(), arrangement, ..each.clone() } } else { each.clone() }).collect())
}

pub fn without_layout(saved: &[SavedLayout], name: &str) -> Result<Vec<SavedLayout>, LayoutRefused> {
    layout_named(saved, name)?;
    Ok(saved.iter().filter(|each| !same_name(each, name)).cloned().collect())
}

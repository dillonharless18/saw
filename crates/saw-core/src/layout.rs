use std::fmt;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};

use crate::Project;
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

pub fn read_or_default<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(kept: D) -> Result<T, D::Error> {
    Ok(T::deserialize(serde_json::Value::deserialize(kept)?).unwrap_or_default())
}

fn read_or_shown<'de, D: Deserializer<'de>>(kept: D) -> Result<bool, D::Error> {
    Ok(bool::deserialize(serde_json::Value::deserialize(kept)?).unwrap_or(true))
}

pub(crate) fn heads_or_all_shown<'de, D: Deserializer<'de>>(kept: D) -> Result<TrackHeads, D::Error> {
    read_or_default(kept)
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
}

impl Layout {
    pub const DEFAULT: Layout = Layout { toolbar_hidden: Vec::new(), track_heads: TrackHeads::ALL_SHOWN, others_shown: true, clips_shown: false, sound_menus: false };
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

    pub fn layout(&self) -> Layout {
        Layout {
            toolbar_hidden: self.toolbar_hidden.clone(),
            track_heads: self.track_heads,
            others_shown: self.others_shown,
            clips_shown: self.clips_shown,
            sound_menus: self.sound_menus,
        }
    }

    pub fn set_layout(&mut self, layout: Layout) -> bool {
        let Layout { toolbar_hidden, track_heads, others_shown, clips_shown, sound_menus } = layout;
        let changes = [
            self.set_toolbar_hidden(toolbar_hidden),
            self.set_track_heads(track_heads),
            self.set_others_shown(others_shown),
            self.set_clips_shown(clips_shown),
            self.set_sound_menus(sound_menus),
        ];
        changes.contains(&true)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SavedLayout {
    pub name: String,
    #[serde(default, deserialize_with = "read_or_default")]
    pub layout: Layout,
}

pub fn saved_layouts_readable<'de, D: Deserializer<'de>>(kept: D) -> Result<Vec<SavedLayout>, D::Error> {
    let entries = Vec::<serde_json::Value>::deserialize(serde_json::Value::deserialize(kept)?).unwrap_or_default();
    let readable = entries.into_iter().filter_map(|entry| SavedLayout::deserialize(entry).ok());
    Ok(readable.fold(Vec::new(), |list, entry| with_layout_saved_as(&list, &entry.name, entry.layout.clone()).unwrap_or(list)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutRefused {
    NoName,
    NameTaken { taken: String },
    NoSuchLayout { asked: String, saved: Vec<String> },
}

impl fmt::Display for LayoutRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LayoutRefused::NoName => write!(f, "a layout needs a name"),
            LayoutRefused::NameTaken { taken } => {
                write!(f, "a layout is already named {}: choose another name, or use View \u{25b8} Layouts \u{25b8} Update Layout to change it", quoted_name(taken))
            }
            LayoutRefused::NoSuchLayout { asked, saved } if saved.is_empty() => write!(f, "no layout is named {}: no layout has been saved yet", quoted_name(asked)),
            LayoutRefused::NoSuchLayout { asked, saved } => {
                let names: Vec<String> = saved.iter().map(|name| quoted_name(name)).collect();
                write!(f, "no layout is named {}. The saved layouts are: {}", quoted_name(asked), names.join(", "))
            }
        }
    }
}

impl std::error::Error for LayoutRefused {}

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

pub fn with_layout_saved_as(saved: &[SavedLayout], name: &str, layout: Layout) -> Result<Vec<SavedLayout>, LayoutRefused> {
    let name = name.trim();
    if name.is_empty() {
        return Err(LayoutRefused::NoName);
    }
    if let Some(taken) = saved.iter().find(|each| same_name(each, name)) {
        return Err(LayoutRefused::NameTaken { taken: taken.name.clone() });
    }
    Ok(saved.iter().cloned().chain([SavedLayout { name: name.to_string(), layout }]).collect())
}

pub fn with_layout_updated(saved: &[SavedLayout], name: &str, layout: Layout) -> Result<Vec<SavedLayout>, LayoutRefused> {
    layout_named(saved, name)?;
    Ok(saved.iter().map(|each| if same_name(each, name) { SavedLayout { layout: layout.clone(), ..each.clone() } } else { each.clone() }).collect())
}

pub fn without_layout(saved: &[SavedLayout], name: &str) -> Result<Vec<SavedLayout>, LayoutRefused> {
    layout_named(saved, name)?;
    Ok(saved.iter().filter(|each| !same_name(each, name)).cloned().collect())
}

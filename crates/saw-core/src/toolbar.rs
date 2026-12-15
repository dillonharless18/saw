use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::Project;
use crate::lenient_read::ReadOrNot;
use crate::mix::set_reporting_change;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarItem {
    Cycle,
    Metronome,
    CountIn,
    RecordInput,
    KeySnap,
    RecordSnap,
    Pencil,
    Fit,
    Grid,
    Key,
    Meter,
    Bars,
    Tempo,
    Selection,
    MidiKeyboard,
}

impl ToolbarItem {
    pub const ALL: [ToolbarItem; 15] = [
        ToolbarItem::Cycle,
        ToolbarItem::Metronome,
        ToolbarItem::CountIn,
        ToolbarItem::RecordInput,
        ToolbarItem::KeySnap,
        ToolbarItem::RecordSnap,
        ToolbarItem::Pencil,
        ToolbarItem::Fit,
        ToolbarItem::Grid,
        ToolbarItem::Key,
        ToolbarItem::Meter,
        ToolbarItem::Bars,
        ToolbarItem::Tempo,
        ToolbarItem::Selection,
        ToolbarItem::MidiKeyboard,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ToolbarItem::Cycle => "cycle",
            ToolbarItem::Metronome => "metronome",
            ToolbarItem::CountIn => "count_in",
            ToolbarItem::RecordInput => "record_input",
            ToolbarItem::KeySnap => "key_snap",
            ToolbarItem::RecordSnap => "record_snap",
            ToolbarItem::Pencil => "pencil",
            ToolbarItem::Fit => "fit",
            ToolbarItem::Grid => "grid",
            ToolbarItem::Key => "key",
            ToolbarItem::Meter => "meter",
            ToolbarItem::Bars => "bars",
            ToolbarItem::Tempo => "tempo",
            ToolbarItem::Selection => "selection",
            ToolbarItem::MidiKeyboard => "midi_keyboard",
        }
    }

    pub fn named(name: &str) -> Option<ToolbarItem> {
        ToolbarItem::ALL.into_iter().find(|item| item.name() == name)
    }
}

impl Serialize for ToolbarItem {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for ToolbarItem {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let name = String::deserialize(from)?;
        ToolbarItem::named(&name).ok_or_else(|| D::Error::custom(format!("no toolbar control is named {name:?}")))
    }
}

pub(crate) fn in_toolbar_order(hidden: Vec<ToolbarItem>) -> Vec<ToolbarItem> {
    ToolbarItem::ALL.into_iter().filter(|item| hidden.contains(item)).collect()
}

pub fn toolbar_items_known_in(kept: &serde_json::Value) -> Vec<ToolbarItem> {
    let names = kept.as_array().map(Vec::as_slice).unwrap_or_default();
    in_toolbar_order(names.iter().filter_map(|name| name.as_str().and_then(ToolbarItem::named)).collect())
}

pub fn known_items_only<'de, D: Deserializer<'de>>(kept: D) -> Result<Vec<ToolbarItem>, D::Error> {
    let names = ReadOrNot::<Vec<ReadOrNot<String>>>::deserialize(kept)?.read().unwrap_or_default();
    Ok(in_toolbar_order(names.into_iter().filter_map(ReadOrNot::read).filter_map(|name| ToolbarItem::named(&name)).collect()))
}

impl Project {
    pub fn toolbar_hidden(&self) -> &[ToolbarItem] {
        &self.toolbar_hidden
    }

    pub fn set_toolbar_hidden(&mut self, hidden: Vec<ToolbarItem>) -> bool {
        set_reporting_change(&mut self.toolbar_hidden, in_toolbar_order(hidden))
    }
}

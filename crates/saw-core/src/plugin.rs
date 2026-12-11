use std::fmt;

use crate::notation::quoted_name;
use crate::storage;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRef {
    pub id: String,
    pub state: Vec<u8>,
}

impl PluginRef {
    pub(crate) fn has_no_id(&self) -> bool {
        storage::is_blank(&self.id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginFound {
    pub id: String,
    pub name: String,
    pub maker: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginsFound {
    pub scanning: bool,
    pub instruments: Vec<PluginFound>,
    pub effects: Vec<PluginFound>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginNotPlayable {
    NotFound { id: String },
    StillLooking { id: String },
    AnEffect { name: String },
}

impl fmt::Display for PluginNotPlayable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PluginNotPlayable::NotFound { id } => write!(
                f,
                "SAW has found no instrument plugin with the id {}. Give the id of one of the instrument plugins <project_context> lists.",
                quoted_name(id)
            ),
            PluginNotPlayable::StillLooking { id } => write!(
                f,
                "SAW is still looking for plugins and has not found {} yet. Say so to the user, and try again once it is listed in <project_context>.",
                quoted_name(id)
            ),
            PluginNotPlayable::AnEffect { name } => {
                write!(f, "{} is an effect plugin, not an instrument, so it cannot play a track's notes.", quoted_name(name))
            }
        }
    }
}

const FOUND_HEADING: &str = "Instrument plugins SAW has found, each by name and maker, with the id change_track's set_plugin takes: ";
const STILL_LOOKING_FOR_MORE: &str = " SAW is still looking for more.";
const NONE_FOUND: &str = "SAW has found no instrument plugins.\n";
const NONE_FOUND_YET: &str = "SAW is still looking for plugins and has found no instrument plugin yet.\n";

fn found_in_words(plugin: &PluginFound) -> String {
    format!("{} by {} (id {})", quoted_name(&plugin.name), quoted_name(&plugin.maker), quoted_name(&plugin.id))
}

impl PluginsFound {
    pub fn instrument_asked(&self, id: &str) -> Result<&PluginFound, PluginNotPlayable> {
        if let Some(found) = self.instruments.iter().find(|plugin| plugin.id == id) {
            return Ok(found);
        }
        if let Some(effect) = self.effects.iter().find(|plugin| plugin.id == id) {
            return Err(PluginNotPlayable::AnEffect { name: effect.name.clone() });
        }
        let id = id.to_string();
        Err(if self.scanning { PluginNotPlayable::StillLooking { id } } else { PluginNotPlayable::NotFound { id } })
    }

    pub fn name_of<'a>(&'a self, id: &'a str) -> &'a str {
        self.instruments.iter().find(|plugin| plugin.id == id).map_or(id, |plugin| plugin.name.as_str())
    }

    pub fn in_words(&self) -> String {
        if self.instruments.is_empty() {
            return if self.scanning { NONE_FOUND_YET } else { NONE_FOUND }.to_string();
        }
        let listed: Vec<String> = self.instruments.iter().map(found_in_words).collect();
        let more = if self.scanning { STILL_LOOKING_FOR_MORE } else { "" };
        format!("{FOUND_HEADING}{}.{more}\n", listed.join("; "))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginFormat {
    AudioUnit,
}

impl PluginFormat {
    const fn prefix(self) -> &'static str {
        match self {
            PluginFormat::AudioUnit => "au",
        }
    }
}

const FORMATS: [PluginFormat; 1] = [PluginFormat::AudioUnit];
const FORMAT_SEPARATOR: char = ':';
const AN_EXAMPLE_ID: &str = "au:aumu:dls :appl";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FourCharCode([u8; 4]);

impl FourCharCode {
    pub fn new(text: &str) -> Option<FourCharCode> {
        let bytes: [u8; 4] = text.as_bytes().try_into().ok()?;
        bytes.iter().copied().all(is_a_code_character).then_some(FourCharCode(bytes))
    }
}

fn is_a_code_character(byte: u8) -> bool {
    byte == b' ' || (byte.is_ascii_graphic() && char::from(byte) != FORMAT_SEPARATOR)
}

impl fmt::Display for FourCharCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{}", char::from(*byte)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioUnitId {
    pub kind: FourCharCode,
    pub subtype: FourCharCode,
    pub manufacturer: FourCharCode,
}

impl AudioUnitId {
    fn parse(rest: &str) -> Result<AudioUnitId, PluginIdRefused> {
        let parts: Vec<&str> = rest.split(FORMAT_SEPARATOR).collect();
        let [kind, subtype, manufacturer] = parts[..] else {
            return Err(PluginIdRefused::WrongNumberOfParts { found: parts.len() });
        };
        Ok(AudioUnitId { kind: code_of(kind)?, subtype: code_of(subtype)?, manufacturer: code_of(manufacturer)? })
    }
}

fn code_of(part: &str) -> Result<FourCharCode, PluginIdRefused> {
    FourCharCode::new(part).ok_or_else(|| PluginIdRefused::NotAFourCharCode { part: part.to_string() })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginId {
    AudioUnit(AudioUnitId),
}

impl PluginId {
    pub fn parse(text: &str) -> Result<PluginId, PluginIdRefused> {
        let (prefix, rest) = text.split_once(FORMAT_SEPARATOR).ok_or(PluginIdRefused::NoFormat)?;
        match FORMATS.into_iter().find(|format| format.prefix() == prefix) {
            Some(PluginFormat::AudioUnit) => AudioUnitId::parse(rest).map(PluginId::AudioUnit),
            None => Err(PluginIdRefused::UnknownFormat { prefix: prefix.to_string() }),
        }
    }

    pub fn format(&self) -> PluginFormat {
        match self {
            PluginId::AudioUnit(_) => PluginFormat::AudioUnit,
        }
    }
}

impl fmt::Display for PluginId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let prefix = self.format().prefix();
        match self {
            PluginId::AudioUnit(AudioUnitId { kind, subtype, manufacturer }) => write!(f, "{prefix}:{kind}:{subtype}:{manufacturer}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginIdRefused {
    NoFormat,
    UnknownFormat { prefix: String },
    WrongNumberOfParts { found: usize },
    NotAFourCharCode { part: String },
}

impl fmt::Display for PluginIdRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let audio_units = PluginFormat::AudioUnit.prefix();
        match self {
            PluginIdRefused::NoFormat => write!(f, "a plugin id starts with its format and a colon, as in \"{AN_EXAMPLE_ID}\""),
            PluginIdRefused::UnknownFormat { prefix } => {
                write!(f, "\"{prefix}\" is not a plugin format SAW can host; for now it hosts Audio Units, whose ids start \"{audio_units}:\"")
            }
            PluginIdRefused::WrongNumberOfParts { found } => write!(
                f,
                "an Audio Unit id has three four-character codes after \"{audio_units}:\", its type, subtype and maker, as in \"{AN_EXAMPLE_ID}\"; this one has {found}"
            ),
            PluginIdRefused::NotAFourCharCode { part } => write!(f, "{part:?} is not four printable characters"),
        }
    }
}

impl std::error::Error for PluginIdRefused {}

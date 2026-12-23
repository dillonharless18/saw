use std::fmt;

use crate::EffectKind;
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
    pub kind: Option<EffectKind>,
    pub starts_with: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginLabel {
    pub id: String,
    pub shown: String,
}

impl PluginLabel {
    pub fn of(id: &str, name: &str, maker: &str) -> PluginLabel {
        PluginLabel { id: id.to_string(), shown: format!("{name} ({maker})") }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginsFound {
    pub scanning: bool,
    pub instruments: Vec<PluginFound>,
    pub effects: Vec<PluginFound>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginRole {
    Instrument,
    Effect,
}

impl PluginRole {
    const fn word(self) -> &'static str {
        match self {
            PluginRole::Instrument => "instrument",
            PluginRole::Effect => "effect",
        }
    }

    const fn described_by(self) -> &'static str {
        match self {
            PluginRole::Instrument => "name and maker",
            PluginRole::Effect => "name, maker and kind",
        }
    }

    const fn operation(self) -> &'static str {
        match self {
            PluginRole::Instrument => "set_plugin",
            PluginRole::Effect => "add_effect",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginNotPlayable {
    NotFound { id: String, role: PluginRole },
    StillLooking { id: String },
    OtherRole { name: String, is: PluginRole },
}

impl fmt::Display for PluginNotPlayable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PluginNotPlayable::NotFound { id, role } => write!(
                f,
                "SAW has found no {role} plugin with the id {}. Give the id of one of the {role} plugins <project_context> lists.",
                quoted_name(id),
                role = role.word()
            ),
            PluginNotPlayable::StillLooking { id } => write!(
                f,
                "SAW is still looking for plugins and has not found {} yet. Say so to the user, and try again once it is listed in <project_context>.",
                quoted_name(id)
            ),
            PluginNotPlayable::OtherRole { name, is: PluginRole::Effect } => {
                write!(f, "{} is an effect plugin, not an instrument, so it cannot play a track's notes.", quoted_name(name))
            }
            PluginNotPlayable::OtherRole { name, is: PluginRole::Instrument } => write!(
                f,
                "{} is an instrument plugin, not an effect, so it cannot be one of a track's effects. Use set_plugin to have a track play it.",
                quoted_name(name)
            ),
        }
    }
}

const STILL_LOOKING_FOR_MORE: &str = " SAW is still looking for more.";

fn kind_in_words(kind: Option<EffectKind>) -> String {
    kind.map(|kind| format!(", kind {}", kind.word())).unwrap_or_default()
}

fn found_in_words(plugin: &PluginFound) -> String {
    format!("{} by {}{} (id {})", quoted_name(&plugin.name), quoted_name(&plugin.maker), kind_in_words(plugin.kind), quoted_name(&plugin.id))
}

impl PluginsFound {
    fn of_role(&self, role: PluginRole) -> &[PluginFound] {
        match role {
            PluginRole::Instrument => &self.instruments,
            PluginRole::Effect => &self.effects,
        }
    }

    fn asked(&self, id: &str, role: PluginRole) -> Option<&PluginFound> {
        self.of_role(role).iter().find(|plugin| plugin.id == id)
    }

    fn not_found(&self, id: &str, role: PluginRole) -> PluginNotPlayable {
        let id = id.to_string();
        if self.scanning { PluginNotPlayable::StillLooking { id } } else { PluginNotPlayable::NotFound { id, role } }
    }

    pub fn instrument_asked(&self, id: &str) -> Result<&PluginFound, PluginNotPlayable> {
        self.asked_as(id, PluginRole::Instrument, PluginRole::Effect)
    }

    pub fn effect_asked(&self, id: &str) -> Result<&PluginFound, PluginNotPlayable> {
        self.asked_as(id, PluginRole::Effect, PluginRole::Instrument)
    }

    fn asked_as(&self, id: &str, role: PluginRole, other: PluginRole) -> Result<&PluginFound, PluginNotPlayable> {
        if let Some(found) = self.asked(id, role) {
            return Ok(found);
        }
        if let Some(found) = self.asked(id, other) {
            return Err(PluginNotPlayable::OtherRole { name: found.name.clone(), is: other });
        }
        Err(self.not_found(id, role))
    }

    pub fn name_of<'a>(&'a self, id: &'a str) -> &'a str {
        self.asked(id, PluginRole::Instrument).or_else(|| self.asked(id, PluginRole::Effect)).map_or(id, |plugin| plugin.name.as_str())
    }

    pub fn in_words(&self) -> String {
        self.role_in_words(PluginRole::Instrument) + &self.role_in_words(PluginRole::Effect)
    }

    fn role_in_words(&self, role: PluginRole) -> String {
        let word = role.word();
        let found = self.of_role(role);
        if found.is_empty() {
            return if self.scanning {
                format!("SAW is still looking for plugins and has found no {word} plugin yet.\n")
            } else {
                format!("SAW has found no {word} plugins.\n")
            };
        }
        let listed: Vec<String> = found.iter().map(found_in_words).collect();
        let more = if self.scanning { STILL_LOOKING_FOR_MORE } else { "" };
        let heading = capitalised(word);
        format!(
            "{heading} plugins SAW has found, each by {}, with the id change_track's {} takes: {}.{more}\n",
            role.described_by(),
            role.operation(),
            listed.join("; ")
        )
    }
}

fn capitalised(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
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

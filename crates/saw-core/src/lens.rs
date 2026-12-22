use serde::{Deserialize, Serialize};

use crate::Project;
use crate::mix::set_reporting_change;

pub const LONGEST_LENS_ID: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct LensId(String);

impl LensId {
    pub fn new(id: &str) -> Result<LensId, String> {
        if is_lens_word(id) {
            Ok(LensId(id.to_string()))
        } else {
            Err(format!("\"{id}\" is not a lens: a lens is named by up to {LONGEST_LENS_ID} lowercase letters and dashes"))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_lens_word(id: &str) -> bool {
    id.len() <= LONGEST_LENS_ID
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id.chars().all(|c| c.is_ascii_lowercase() || c == '-')
}

impl TryFrom<String> for LensId {
    type Error = String;

    fn try_from(id: String) -> Result<LensId, String> {
        LensId::new(&id)
    }
}

impl From<LensId> for String {
    fn from(lens: LensId) -> String {
        lens.0
    }
}

pub const MOST_BLEND_PARTS: usize = 7;
pub const LONGEST_BLEND_NAME: usize = 300;
const LONGEST_KIND: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LensBlend {
    name: String,
    parts: Vec<String>,
}

impl LensBlend {
    pub fn new(name: &str, parts: Vec<String>) -> Result<LensBlend, String> {
        if name.trim().is_empty() || name.chars().count() > LONGEST_BLEND_NAME {
            return Err(format!("a blend's name is up to {LONGEST_BLEND_NAME} characters, not blank"));
        }
        if parts.is_empty() || parts.len() > MOST_BLEND_PARTS {
            return Err(format!("a blend has 1 to {MOST_BLEND_PARTS} parts, not {}", parts.len()));
        }
        let kinds = parts.iter().map(|part| kind_of(part)).collect::<Result<Vec<_>, _>>()?;
        if let Some(repeated) = kinds.iter().enumerate().find_map(|(at, kind)| kinds[..at].contains(kind).then_some(kind)) {
            return Err(format!("a blend has one part of each kind, but two are {repeated}"));
        }
        Ok(LensBlend { name: name.to_string(), parts })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn parts(&self) -> &[String] {
        &self.parts
    }
}

fn kind_of(part: &str) -> Result<&str, String> {
    match part.split_once('.') {
        Some((lens, kind)) if is_lens_word(lens) && is_kind_word(kind) => Ok(kind),
        _ => Err(format!("\"{part}\" is not a lens's part: a part is named <lens>.<kind>, such as jazz.harmony")),
    }
}

fn is_kind_word(kind: &str) -> bool {
    !kind.is_empty() && kind.len() <= LONGEST_KIND && kind.chars().all(|c| c.is_ascii_lowercase())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "LensAsWritten", into = "LensAsWritten")]
pub enum ProjectLens {
    Builtin(LensId),
    Blend(LensBlend),
}

impl From<LensId> for ProjectLens {
    fn from(lens: LensId) -> ProjectLens {
        ProjectLens::Builtin(lens)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum LensAsWritten {
    Builtin(String),
    Blend { name: String, parts: Vec<String> },
}

impl TryFrom<LensAsWritten> for ProjectLens {
    type Error = String;

    fn try_from(written: LensAsWritten) -> Result<ProjectLens, String> {
        match written {
            LensAsWritten::Builtin(id) => LensId::new(&id).map(ProjectLens::Builtin),
            LensAsWritten::Blend { name, parts } => LensBlend::new(&name, parts).map(ProjectLens::Blend),
        }
    }
}

impl From<ProjectLens> for LensAsWritten {
    fn from(lens: ProjectLens) -> LensAsWritten {
        match lens {
            ProjectLens::Builtin(id) => LensAsWritten::Builtin(id.into()),
            ProjectLens::Blend(LensBlend { name, parts }) => LensAsWritten::Blend { name, parts },
        }
    }
}

impl Project {
    pub fn lens(&self) -> Option<&ProjectLens> {
        self.lens.as_ref()
    }

    pub fn set_lens(&mut self, lens: Option<ProjectLens>) -> bool {
        set_reporting_change(&mut self.lens, lens)
    }
}

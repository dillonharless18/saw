use saw_core::quoted_name;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Opened {
    pub number: u64,
    pub name: Option<String>,
}

impl Opened {
    pub fn named(number: u64, name: &str) -> Opened {
        Opened { number, name: Some(name.to_string()) }
    }

    pub fn unsaved(number: u64) -> Opened {
        Opened { number, name: None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asks {
    ToRead,
    ToChange,
}

pub fn another_project_opened(last: Option<u64>, now: &Opened) -> Option<String> {
    last.filter(|last| *last != now.number).map(|_| opened_in_words(now))
}

fn opened_in_words(now: &Opened) -> String {
    let which = now.name.as_deref().map_or("a new project, not saved yet".to_string(), |name| format!("the project {}", quoted_name(name)));
    format!(
        "The user opened another project in SAW: {which}. Everything you read or proposed before was in the project open \
then; what follows is about this one.\n"
    )
}

pub const CHANGE_HELD: &str = "Nothing was changed or proposed, so nothing meant for the project open before lands in \
this one. Read this project (project_overview), then ask again if the change still fits it.";

pub fn heading(notice: Option<String>, asks: Asks) -> Result<String, String> {
    match (notice, asks) {
        (None, _) => Ok(String::new()),
        (Some(notice), Asks::ToRead) => Ok(notice),
        (Some(notice), Asks::ToChange) => Err(notice + CHANGE_HELD),
    }
}

pub fn headed(heading: &str, answered: Result<String, String>) -> Result<String, String> {
    answered.map(|read| format!("{heading}{read}")).map_err(|refused| format!("{heading}{refused}"))
}

#[cfg(test)]
mod tests;

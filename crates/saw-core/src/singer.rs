use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Singer {
    pub singer: String,
    export_words: String,
    plugin_name_has: String,
    pub steps: String,
    pub if_the_words_go_wrong: String,
}

#[derive(Deserialize)]
struct Singers {
    plain: String,
    singers: Vec<Singer>,
}

static SINGERS: LazyLock<Singers> = LazyLock::new(|| serde_json::from_str(include_str!("singers.json")).expect("the singers are plain data"));

pub fn singer_playing(plugin_name: &str) -> Option<&'static Singer> {
    let name = plugin_name.to_lowercase();
    SINGERS.singers.iter().find(|singer| name.contains(&singer.plugin_name_has))
}

pub fn export_words(singer: Option<&'static Singer>) -> &'static str {
    singer.map_or(&SINGERS.plain, |singer| &singer.export_words)
}

pub fn exported_words(file_name: &str, singer: Option<&Singer>) -> String {
    match singer {
        Some(singer) => format!("Exported “{file_name}” for {}. Next, {} {}", singer.singer, singer.steps, singer.if_the_words_go_wrong),
        None => format!("Exported “{file_name}”: the track's notes and words, at the song's tempo and time signature."),
    }
}

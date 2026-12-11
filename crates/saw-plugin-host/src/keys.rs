pub const SPACE_KEY_CODE: u16 = 49;
const SPACE: &str = "Space";
const UNIDENTIFIED: &str = "Unidentified";
const TEXT_EDITING_LETTERS: [&str; 5] = ["c", "v", "x", "a", "z"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyDown {
    pub key: String,
    pub key_code: u16,
    pub command: bool,
    pub shift: bool,
    pub option: bool,
    pub control: bool,
    pub repeat: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pressed {
    pub key: String,
    pub code: String,
    pub meta: bool,
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
    pub repeat: bool,
    pub typing: bool,
}

fn is_space(down: &KeyDown) -> bool {
    down.key_code == SPACE_KEY_CODE
}

fn plays(down: &KeyDown, typing: bool) -> bool {
    is_space(down) && !typing && !down.command && !down.option && !down.control
}

fn edits_text(down: &KeyDown) -> bool {
    TEXT_EDITING_LETTERS.contains(&down.key.to_lowercase().as_str())
}

const APPLES_FUNCTION_KEYS: std::ops::RangeInclusive<char> = '\u{f700}'..='\u{f8ff}';

fn named_as_the_page_names_it(key: &str) -> bool {
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(only), None) => !only.is_control() && !APPLES_FUNCTION_KEYS.contains(&only),
        _ => false,
    }
}

fn a_saw_shortcut(down: &KeyDown, typing: bool) -> bool {
    down.command && named_as_the_page_names_it(&down.key) && !(typing && edits_text(down))
}

fn code_of(down: &KeyDown) -> &'static str {
    if is_space(down) { SPACE } else { UNIDENTIFIED }
}

pub fn sent_to_saw(down: &KeyDown, typing: bool) -> Option<Pressed> {
    (plays(down, typing) || a_saw_shortcut(down, typing)).then(|| Pressed {
        key: down.key.clone(),
        code: code_of(down).to_string(),
        meta: down.command,
        shift: down.shift,
        alt: down.option,
        ctrl: down.control,
        repeat: down.repeat,
        typing,
    })
}

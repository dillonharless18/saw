use crate::plugin::PluginRef;

const SYNTRONIKS_KEY: &str = "InstrumentPath";
const SYNTRONIKS_SOUND_FILE: &str = ".st3i";
const ENDS_A_PATH: [char; 4] = ['"', '=', '<', '>'];
const ENDS_A_PATH_PART: [char; 2] = ['/', '\\'];
const FARTHEST_FROM_ITS_KEY: usize = 2048;
const LETTERS_THAT_MAKE_A_WORD: usize = 3;
const LONGEST_NAME: usize = 200;
const XML_ESCAPES: [(&str, &str); 7] = [("&apos;", "'"), ("&#39;", "'"), ("&#x27;", "'"), ("&quot;", "\""), ("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")];

type SoundReader = fn(&[u8]) -> Option<String>;

const READERS: [SoundReader; 1] = [syntroniks_sound];

pub fn plugin_sound_name(state: &[u8]) -> Option<String> {
    READERS.iter().find_map(|read| read(state))
}

impl PluginRef {
    pub fn sound_name(&self) -> Option<String> {
        plugin_sound_name(&self.state)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Encoding {
    Utf8,
    Utf16BigEndian,
    Utf16LittleEndian,
}

const ENCODINGS: [Encoding; 3] = [Encoding::Utf8, Encoding::Utf16BigEndian, Encoding::Utf16LittleEndian];

impl Encoding {
    fn encoded(self, text: &str) -> Vec<u8> {
        match self {
            Encoding::Utf8 => text.as_bytes().to_vec(),
            Encoding::Utf16BigEndian => text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
            Encoding::Utf16LittleEndian => text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        }
    }

    const fn unit_size(self) -> usize {
        match self {
            Encoding::Utf8 => 1,
            Encoding::Utf16BigEndian | Encoding::Utf16LittleEndian => 2,
        }
    }

    fn character_before(self, bytes: &[u8], end: usize) -> Option<char> {
        let start = end.checked_sub(self.unit_size())?;
        let unit = bytes.get(start..end)?;
        let code = match self {
            Encoding::Utf8 if unit[0].is_ascii() => u32::from(unit[0]),
            Encoding::Utf8 => return Some(char::REPLACEMENT_CHARACTER),
            Encoding::Utf16BigEndian => u32::from(u16::from_be_bytes([unit[0], unit[1]])),
            Encoding::Utf16LittleEndian => u32::from(u16::from_le_bytes([unit[0], unit[1]])),
        };
        Some(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER))
    }

    fn decoded(self, bytes: &[u8]) -> Option<String> {
        match self {
            Encoding::Utf8 => std::str::from_utf8(bytes).ok().map(ToString::to_string),
            Encoding::Utf16BigEndian => String::from_utf16(&bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_be_bytes(*pair)).collect::<Vec<u16>>()).ok(),
            Encoding::Utf16LittleEndian => String::from_utf16(&bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect::<Vec<u16>>()).ok(),
        }
    }

    fn files_beside(self) -> &'static [Encoding] {
        match self {
            Encoding::Utf8 => &[Encoding::Utf8, Encoding::Utf16BigEndian],
            Encoding::Utf16BigEndian => &[Encoding::Utf16BigEndian],
            Encoding::Utf16LittleEndian => &[Encoding::Utf16LittleEndian],
        }
    }
}

struct Found {
    at: usize,
    end: usize,
    encoding: Encoding,
}

fn key_at(bytes: &[u8], at: usize, keys: &[(Encoding, Vec<u8>)]) -> Option<Found> {
    let from = bytes.get(at..)?;
    keys.iter().find(|(_, key)| from.starts_with(key)).map(|(encoding, key)| Found { at, end: at + key.len(), encoding: *encoding })
}

fn first_key(bytes: &[u8]) -> Option<Found> {
    let keys: Vec<(Encoding, Vec<u8>)> = ENCODINGS.into_iter().map(|encoding| (encoding, encoding.encoded(SYNTRONIKS_KEY))).collect();
    let first_letter = SYNTRONIKS_KEY.as_bytes()[0];
    bytes
        .iter()
        .enumerate()
        .filter(|(_, byte)| **byte == first_letter)
        .find_map(|(at, _)| key_at(bytes, at, &keys).or_else(|| key_at(bytes, at.checked_sub(1)?, &keys)))
}

fn file_after(bytes: &[u8], key: &Found) -> Option<Found> {
    let near = bytes.get(key.end..bytes.len().min(key.end + FARTHEST_FROM_ITS_KEY))?;
    key.encoding
        .files_beside()
        .iter()
        .filter_map(|encoding| {
            let file = encoding.encoded(SYNTRONIKS_SOUND_FILE);
            let at = near.windows(file.len()).enumerate().find(|(at, window)| *window == file.as_slice() && keeps_step(key, *encoding, key.end + at))?.0;
            Some(Found { at: key.end + at, end: key.end + at + file.len(), encoding: *encoding })
        })
        .min_by_key(|file| file.at)
}

fn keeps_step(key: &Found, encoding: Encoding, at: usize) -> bool {
    encoding != key.encoding || encoding == Encoding::Utf8 || (at - key.at).is_multiple_of(2)
}

fn start_walking_back(bytes: &[u8], end: usize, encoding: Encoding, stops: impl Fn(char) -> bool) -> usize {
    let mut at = end;
    while let Some(character) = encoding.character_before(bytes, at).filter(|character| !stops(*character)) {
        if character == char::REPLACEMENT_CHARACTER && encoding != Encoding::Utf8 {
            break;
        }
        at -= encoding.unit_size();
    }
    at
}

fn ends_a_path(character: char) -> bool {
    character.is_control() || ENDS_A_PATH.contains(&character)
}

fn holds_a_word(between: &[u8]) -> bool {
    let mut letters = 0;
    for byte in between.iter().filter(|byte| **byte != 0) {
        letters = if byte.is_ascii_alphanumeric() { letters + 1 } else { 0 };
        if letters >= LETTERS_THAT_MAKE_A_WORD {
            return true;
        }
    }
    false
}

fn unescaped(name: &str) -> String {
    XML_ESCAPES.iter().fold(name.to_string(), |name, (escape, character)| name.replace(escape, character))
}

fn syntroniks_sound(state: &[u8]) -> Option<String> {
    let key = first_key(state)?;
    let file = file_after(state, &key)?;
    let path_at = start_walking_back(state, file.at, file.encoding, ends_a_path);
    let name_at = start_walking_back(state, file.at, file.encoding, |character| ends_a_path(character) || ENDS_A_PATH_PART.contains(&character));
    let between = state.get(key.end..path_at)?;
    if holds_a_word(between) {
        return None;
    }
    let name = unescaped(&file.encoding.decoded(state.get(name_at..file.at)?)?);
    (!name.trim().is_empty() && name.chars().count() <= LONGEST_NAME).then_some(name)
}

use crate::plugin::PluginRef;

const SYNTRONIKS_KEY: &str = "InstrumentPath";
const SYNTRONIKS_SOUND_FILE: &str = ".st3i";
const ENDS_A_PATH_PART: [char; 6] = ['/', '\\', '"', '=', '<', '>'];
const XML_ESCAPES: [(&str, &str); 5] = [("&apos;", "'"), ("&quot;", "\""), ("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")];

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

#[derive(Clone, Copy)]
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

    fn part_ending_at(self, bytes: &[u8], end: usize) -> Option<String> {
        match self {
            Encoding::Utf8 => utf8_part_ending_at(bytes, end),
            Encoding::Utf16BigEndian => utf16_part_ending_at(bytes, end, u16::from_be_bytes),
            Encoding::Utf16LittleEndian => utf16_part_ending_at(bytes, end, u16::from_le_bytes),
        }
    }
}

fn found_from(bytes: &[u8], from: usize, wanted: &[u8]) -> Option<usize> {
    bytes.get(from..)?.windows(wanted.len()).position(|window| window == wanted).map(|at| from + at)
}

fn first_of(bytes: &[u8], from: usize, text: &str) -> Option<(usize, Encoding)> {
    ENCODINGS.into_iter().filter_map(|encoding| Some((found_from(bytes, from, &encoding.encoded(text))?, encoding))).min_by_key(|(at, _)| *at)
}

fn ends_a_part(character: char) -> bool {
    character.is_control() || ENDS_A_PATH_PART.contains(&character)
}

fn utf8_part_ending_at(bytes: &[u8], end: usize) -> Option<String> {
    let before = bytes.get(..end)?;
    let start = before.iter().rposition(|byte| byte.is_ascii() && ends_a_part(char::from(*byte))).map_or(0, |at| at + 1);
    std::str::from_utf8(&before[start..]).ok().map(ToString::to_string)
}

fn utf16_part_ending_at(bytes: &[u8], end: usize, unit_of: fn([u8; 2]) -> u16) -> Option<String> {
    let mut units = Vec::new();
    let mut at = end;
    while let Some(pair) = at.checked_sub(2).and_then(|start| bytes.get(start..at)) {
        let unit = unit_of([pair[0], pair[1]]);
        if char::from_u32(u32::from(unit)).is_some_and(ends_a_part) {
            break;
        }
        units.push(unit);
        at -= 2;
    }
    units.reverse();
    String::from_utf16(&units).ok()
}

fn unescaped(name: &str) -> String {
    XML_ESCAPES.iter().fold(name.to_string(), |name, (escape, character)| name.replace(escape, character))
}

fn syntroniks_sound(state: &[u8]) -> Option<String> {
    let (key_at, _) = first_of(state, 0, SYNTRONIKS_KEY)?;
    let (file_at, encoding) = first_of(state, key_at, SYNTRONIKS_SOUND_FILE)?;
    let name = unescaped(&encoding.part_ending_at(state, file_at)?);
    (!name.trim().is_empty()).then_some(name)
}

pub const REAL_TAKES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/real-takes");
const FULL_SCALE: f32 = 32_768.0;

fn chunk(bytes: &[u8], id: &[u8; 4]) -> Option<(usize, usize)> {
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        if &bytes[at..at + 4] == id {
            return Some((at + 8, size));
        }
        at += 8 + size + size % 2;
    }
    None
}

pub fn mono_16_bit(path: &str) -> (Vec<f32>, u32) {
    let bytes = std::fs::read(path).unwrap();
    assert_eq!((&bytes[0..4], &bytes[8..12]), (&b"RIFF"[..], &b"WAVE"[..]));
    let (format, _) = chunk(&bytes, b"fmt ").unwrap();
    let field = |offset: usize, width: usize| {
        bytes[format + offset..format + offset + width].iter().rev().fold(0, |n, b| n << 8 | u32::from(*b))
    };
    assert_eq!((field(2, 2), field(14, 2)), (1, 16), "one channel of 16-bit samples");
    let (data, size) = chunk(&bytes, b"data").unwrap();
    let samples = bytes[data..data + size]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| f32::from(i16::from_le_bytes(*pair)) / FULL_SCALE)
        .collect();
    (samples, field(4, 4))
}

pub fn real_take(name: &str) -> Option<String> {
    let path = format!("{REAL_TAKES}/{name}");
    if std::path::Path::new(&path).exists() {
        return Some(path);
    }
    eprintln!("skipped: {path} is not on this Mac; real takes are kept out of the repo, in a gitignored folder");
    None
}

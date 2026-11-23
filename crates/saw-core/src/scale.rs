//! Keys and scales. Everything that knows which notes a scale holds reads
//! `SCALES`; to add a scale, add a row.

use std::fmt;

/// A scale: the notes of a key, as steps above its root.
#[derive(Debug, PartialEq, Eq)]
pub struct Scale {
    /// What it is called in files and commands. Never changed once used.
    pub id: &'static str,
    /// What it is called to people.
    pub name: &'static str,
    /// Its notes in semitones above the root: from 0, rising, below 12.
    pub steps: &'static [u8],
}

/// Every scale a project can be in.
pub const SCALES: &[Scale] = &[
    Scale { id: "major", name: "Major", steps: &[0, 2, 4, 5, 7, 9, 11] },
    Scale { id: "minor", name: "Minor", steps: &[0, 2, 3, 5, 7, 8, 10] },
    Scale { id: "dorian", name: "Dorian", steps: &[0, 2, 3, 5, 7, 9, 10] },
    Scale { id: "phrygian", name: "Phrygian", steps: &[0, 1, 3, 5, 7, 8, 10] },
    Scale { id: "lydian", name: "Lydian", steps: &[0, 2, 4, 6, 7, 9, 11] },
    Scale { id: "mixolydian", name: "Mixolydian", steps: &[0, 2, 4, 5, 7, 9, 10] },
    Scale { id: "locrian", name: "Locrian", steps: &[0, 1, 3, 5, 6, 8, 10] },
    Scale { id: "major-pentatonic", name: "Major pentatonic", steps: &[0, 2, 4, 7, 9] },
    Scale { id: "minor-pentatonic", name: "Minor pentatonic", steps: &[0, 3, 5, 7, 10] },
];

/// Notes to the octave: a root is one of these, counted from C as 0.
const NOTES: u8 = 12;

/// Why there is no such key, in words that say what there is instead (an
/// AI, or a person mending a file, can act on them).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoSuchKey {
    root: u8,
    scale_id: String,
}

impl fmt::Display for NoSuchKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Whichever half is wrong, said in its own terms; the root first, since without one there is no key at all.
        if self.root >= NOTES {
            return write!(f, "there is no note number {}: a key's root is 0 (C) to {} (B)", self.root, NOTES - 1);
        }
        let scales: Vec<&str> = SCALES.iter().map(|scale| scale.id).collect();
        write!(f, "there is no scale \"{}\": the scales are {}", self.scale_id, scales.join(", "))
    }
}

impl std::error::Error for NoSuchKey {}

/// A key: a root note and a scale built on it. Only made from a root and a
/// scale that exist, so one in hand is always valid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    root: u8,
    scale: &'static Scale,
}

impl Key {
    /// The key on `root` (0 is C, 11 is B) in the scale with this id, if there are such.
    pub fn new(root: u8, scale_id: &str) -> Option<Key> {
        let scale = SCALES.iter().find(|scale| scale.id == scale_id)?;
        (root < NOTES).then_some(Key { root, scale })
    }

    /// As `new`, saying why not when there is no such key.
    pub fn named(root: u8, scale_id: &str) -> Result<Key, NoSuchKey> {
        Key::new(root, scale_id).ok_or_else(|| NoSuchKey {
            root,
            scale_id: scale_id.to_string(),
        })
    }

    /// Its root: 0 is C, 11 is B.
    pub fn root(&self) -> u8 {
        self.root
    }

    pub fn scale(&self) -> &'static Scale {
        self.scale
    }

    /// The notes in the key whatever their octave, as 0 (C) to 11 (B), lowest first.
    pub fn pitch_classes(&self) -> Vec<u8> {
        let mut classes: Vec<u8> = self.scale.steps.iter().map(|step| (self.root + step) % NOTES).collect();
        classes.sort_unstable();
        classes
    }

    /// Whether `pitch` (a MIDI note number) is in the key.
    pub fn contains(&self, pitch: u8) -> bool {
        self.scale.steps.iter().any(|step| (self.root + step) % NOTES == pitch % NOTES)
    }
}

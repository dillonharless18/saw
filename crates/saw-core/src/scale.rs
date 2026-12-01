use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub struct Scale {
    pub id: &'static str,
    pub name: &'static str,
    pub steps: &'static [u8],
}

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

pub(crate) const NOTES_IN_AN_OCTAVE: u8 = 12;

fn is_a_root(note: u8) -> bool {
    note < NOTES_IN_AN_OCTAVE
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoSuchKey {
    root: u8,
    scale_id: String,
}

impl fmt::Display for NoSuchKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !is_a_root(self.root) {
            return write!(f, "there is no note number {}: a key's root is 0 (C) to {} (B)", self.root, NOTES_IN_AN_OCTAVE - 1);
        }
        let scales: Vec<&str> = SCALES.iter().map(|scale| scale.id).collect();
        write!(f, "there is no scale \"{}\": the scales are {}", self.scale_id, scales.join(", "))
    }
}

impl std::error::Error for NoSuchKey {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    root: u8,
    scale: &'static Scale,
}

impl Key {
    pub fn new(root: u8, scale_id: &str) -> Option<Key> {
        let scale = SCALES.iter().find(|scale| scale.id == scale_id)?;
        is_a_root(root).then_some(Key { root, scale })
    }

    pub fn named(root: u8, scale_id: &str) -> Result<Key, NoSuchKey> {
        Key::new(root, scale_id).ok_or_else(|| NoSuchKey {
            root,
            scale_id: scale_id.to_string(),
        })
    }

    pub fn root(&self) -> u8 {
        self.root
    }

    pub fn scale(&self) -> &'static Scale {
        self.scale
    }

    pub fn pitch_classes(&self) -> Vec<u8> {
        let mut classes: Vec<u8> = self.classes_in_scale_order().collect();
        classes.sort_unstable();
        classes
    }

    pub fn contains(&self, pitch: u8) -> bool {
        self.classes_in_scale_order().any(|class| class == pitch % NOTES_IN_AN_OCTAVE)
    }

    fn classes_in_scale_order(&self) -> impl Iterator<Item = u8> + '_ {
        self.scale.steps.iter().map(|step| (self.root + step) % NOTES_IN_AN_OCTAVE)
    }
}

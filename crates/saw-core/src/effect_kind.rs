#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EffectKind {
    Eq,
    Dynamics,
    Delay,
    Reverb,
    Modulation,
    Distortion,
    Filter,
    Pitch,
    Other,
}

const VST3_SUB_CATEGORY_SEPARATOR: char = '|';

const DECLARED_WORDS: [(&str, EffectKind); 11] = [
    ("eq", EffectKind::Eq),
    ("equalizer", EffectKind::Eq),
    ("dynamics", EffectKind::Dynamics),
    ("dynamics processor", EffectKind::Dynamics),
    ("delay", EffectKind::Delay),
    ("reverb", EffectKind::Reverb),
    ("modulation", EffectKind::Modulation),
    ("distortion", EffectKind::Distortion),
    ("filter", EffectKind::Filter),
    ("pitch", EffectKind::Pitch),
    ("pitch shift", EffectKind::Pitch),
];

fn kind_named(part: &str) -> Option<EffectKind> {
    let part = part.trim();
    DECLARED_WORDS.iter().find(|(word, _)| word.eq_ignore_ascii_case(part)).map(|(_, kind)| *kind)
}

impl EffectKind {
    pub const ALL: [EffectKind; 9] = [
        EffectKind::Eq,
        EffectKind::Dynamics,
        EffectKind::Delay,
        EffectKind::Reverb,
        EffectKind::Modulation,
        EffectKind::Distortion,
        EffectKind::Filter,
        EffectKind::Pitch,
        EffectKind::Other,
    ];

    pub fn declared_by(declared: &[String]) -> EffectKind {
        let named: Vec<EffectKind> = declared.iter().flat_map(|text| text.split(VST3_SUB_CATEGORY_SEPARATOR)).filter_map(kind_named).collect();
        EffectKind::ALL.into_iter().find(|kind| named.contains(kind)).unwrap_or(EffectKind::Other)
    }

    pub const fn word(self) -> &'static str {
        match self {
            EffectKind::Eq => "EQ",
            EffectKind::Dynamics => "Dynamics",
            EffectKind::Delay => "Delay",
            EffectKind::Reverb => "Reverb",
            EffectKind::Modulation => "Modulation",
            EffectKind::Distortion => "Distortion",
            EffectKind::Filter => "Filter",
            EffectKind::Pitch => "Pitch",
            EffectKind::Other => "Other",
        }
    }
}

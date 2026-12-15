use std::collections::HashSet;

use crate::Pad;

const LOWEST_BRIGHTNESS_HZ: f32 = 20.0;
const SHORTEST_DECAY_SECONDS: f32 = 0.002;
const SHARE_WEIGHT: f32 = 4.0;
const SAME_SOUND_WITHIN: f32 = 1.6;

const CHEST_BOOM: HitSound = HitSound { brightness: 60.0, low_share: 1.0, high_share: 0.0, noisiness: 0.0, decay: 0.18 };
const LIP_KICK: HitSound = HitSound { brightness: 337.0, low_share: 0.21, high_share: 0.0, noisiness: 0.0, decay: 0.018 };

const STARTING_SOUNDS: [(Pad, HitSound); 5] = [
    (Pad::Kick, CHEST_BOOM),
    (Pad::Kick, LIP_KICK),
    (Pad::Snare, HitSound { brightness: 3_322.0, low_share: 0.08, high_share: 0.21, noisiness: 0.28, decay: 0.096 }),
    (Pad::ClosedHat, HitSound { brightness: 9_797.0, low_share: 0.0, high_share: 0.85, noisiness: 0.41, decay: 0.066 }),
    (Pad::OpenHat, HitSound { brightness: 9_854.0, low_share: 0.0, high_share: 0.87, noisiness: 0.40, decay: 0.50 }),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitSound {
    pub brightness: f32,
    pub low_share: f32,
    pub high_share: f32,
    pub noisiness: f32,
    pub decay: f32,
}

impl HitSound {
    pub fn distance(&self, other: &HitSound) -> f32 {
        let a = self.as_point();
        let b = other.as_point();
        a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt()
    }

    pub fn is_finite(&self) -> bool {
        [self.brightness, self.low_share, self.high_share, self.noisiness, self.decay].iter().all(|n| n.is_finite())
    }

    pub fn middle_of(sounds: &[HitSound]) -> Option<HitSound> {
        let count = sounds.len() as f32;
        let sum = sounds.iter().map(HitSound::as_point).reduce(|a, b| std::array::from_fn(|n| a[n] + b[n]))?;
        Some(HitSound::at_point(sum.map(|total| total / count)))
    }

    fn as_point(&self) -> [f32; 5] {
        [
            self.brightness.max(LOWEST_BRIGHTNESS_HZ).log2(),
            SHARE_WEIGHT * self.low_share,
            SHARE_WEIGHT * self.high_share,
            SHARE_WEIGHT * self.noisiness,
            self.decay.max(SHORTEST_DECAY_SECONDS).log2(),
        ]
    }

    fn at_point([brightness, low_share, high_share, noisiness, decay]: [f32; 5]) -> HitSound {
        HitSound {
            brightness: brightness.exp2(),
            low_share: low_share / SHARE_WEIGHT,
            high_share: high_share / SHARE_WEIGHT,
            noisiness: noisiness / SHARE_WEIGHT,
            decay: decay.exp2(),
        }
    }
}

pub fn starting_guess(sound: &HitSound) -> Pad {
    nearest_starting_sound(sound).0
}

fn nearest_starting_sound(hit: &HitSound) -> (Pad, f32) {
    let [(first_pad, first), rest @ ..] = STARTING_SOUNDS;
    let seed = (first_pad, first.distance(hit));
    rest.iter().map(|&(pad, middle)| (pad, middle.distance(hit))).fold(seed, |a, b| if b.1 < a.1 { b } else { a })
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeardSound {
    pub hits: Vec<usize>,
    pub middle: HitSound,
    pub pad: Pad,
}

pub fn sounds_heard(phrase: &[HitSound]) -> Vec<HeardSound> {
    let mut groups: Vec<Vec<usize>> = (0..phrase.len()).map(|n| vec![n]).collect();
    while let Some((a, b)) = nearest_groups_within(&groups, phrase, SAME_SOUND_WITHIN) {
        let merged = groups.remove(b);
        groups[a].extend(merged);
        groups[a].sort_unstable();
    }
    groups.sort_by_key(|hits| hits[0]);
    groups
        .into_iter()
        .filter_map(|hits| {
            let middle = middle_of_hits(&hits, phrase)?;
            Some(HeardSound { pad: starting_guess(&middle), middle, hits })
        })
        .collect()
}

fn middle_of_hits(hits: &[usize], phrase: &[HitSound]) -> Option<HitSound> {
    HitSound::middle_of(&hits.iter().map(|&n| phrase[n]).collect::<Vec<_>>())
}

fn nearest_groups_within(groups: &[Vec<usize>], phrase: &[HitSound], within: f32) -> Option<(usize, usize)> {
    let middles: Vec<Option<HitSound>> = groups.iter().map(|hits| middle_of_hits(hits, phrase)).collect();
    (0..groups.len())
        .flat_map(|a| (a + 1..groups.len()).map(move |b| (a, b)))
        .filter_map(|(a, b)| Some(((a, b), middles[a]?.distance(&middles[b]?))))
        .filter(|&(_, apart)| apart <= within)
        .min_by(|(_, x), (_, y)| x.total_cmp(y))
        .map(|(pair, _)| pair)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TaughtSoundId(pub u64);

#[derive(Debug, Clone, PartialEq)]
pub struct TaughtSound {
    pub id: TaughtSoundId,
    pub pad: Pad,
    pub examples: Vec<HitSound>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TaughtSounds {
    sounds: Vec<TaughtSound>,
    next_id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matched {
    pub pad: Pad,
    pub clear: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchedTake {
    pub hits: Vec<Matched>,
    pub unclear: usize,
}

impl TaughtSounds {
    pub fn rebuilt(sounds: Vec<TaughtSound>, next_id: u64) -> Option<TaughtSounds> {
        let ids: HashSet<TaughtSoundId> = sounds.iter().map(|sound| sound.id).collect();
        let sound_fits = |sound: &TaughtSound| !sound.examples.is_empty() && sound.examples.iter().all(HitSound::is_finite) && sound.id.0 < next_id;
        (ids.len() == sounds.len() && sounds.iter().all(sound_fits)).then_some(TaughtSounds { sounds, next_id })
    }

    pub fn sounds(&self) -> &[TaughtSound] {
        &self.sounds
    }

    pub fn next_id(&self) -> u64 {
        self.next_id
    }

    pub fn taught(&self, pad: Pad, examples: Vec<HitSound>) -> Option<(TaughtSounds, TaughtSoundId)> {
        if examples.is_empty() {
            return None;
        }
        let id = TaughtSoundId(self.next_id);
        let sounds = [self.sounds.clone(), vec![TaughtSound { id, pad, examples }]].concat();
        Some((TaughtSounds { sounds, next_id: self.next_id + 1 }, id))
    }

    pub fn sharpened(&self, id: TaughtSoundId, more: Vec<HitSound>) -> Option<TaughtSounds> {
        self.changed(id, |sound| TaughtSound { examples: [sound.examples.clone(), more.clone()].concat(), ..sound })
    }

    pub fn described_again(&self, id: TaughtSoundId, examples: Vec<HitSound>) -> Option<TaughtSounds> {
        if examples.is_empty() {
            return None;
        }
        self.changed(id, |sound| TaughtSound { examples: examples.clone(), ..sound })
    }

    pub fn put_on(&self, id: TaughtSoundId, pad: Pad) -> Option<TaughtSounds> {
        self.changed(id, |sound| TaughtSound { pad, ..sound })
    }

    pub fn without(&self, id: TaughtSoundId) -> Option<TaughtSounds> {
        self.holds(id).then(|| TaughtSounds {
            sounds: self.sounds.iter().filter(|sound| sound.id != id).cloned().collect(),
            next_id: self.next_id,
        })
    }

    pub fn matched(&self, hit: &HitSound) -> Matched {
        let taught: Vec<(Pad, HitSound)> =
            self.sounds.iter().filter_map(|sound| Some((sound.pad, HitSound::middle_of(&sound.examples)?))).collect();
        let (pad, apart) = nearest(taught.into_iter(), hit).unwrap_or_else(|| nearest_starting_sound(hit));
        Matched { pad, clear: apart <= SAME_SOUND_WITHIN }
    }

    fn holds(&self, id: TaughtSoundId) -> bool {
        self.sounds.iter().any(|sound| sound.id == id)
    }

    fn changed(&self, id: TaughtSoundId, change: impl Fn(TaughtSound) -> TaughtSound) -> Option<TaughtSounds> {
        self.holds(id).then(|| TaughtSounds {
            sounds: self
                .sounds
                .iter()
                .cloned()
                .map(|sound| if sound.id == id { change(sound) } else { sound })
                .collect(),
            next_id: self.next_id,
        })
    }
}

pub fn matched_take(take: &[HitSound], taught: &TaughtSounds) -> MatchedTake {
    let hits: Vec<Matched> = take.iter().map(|hit| taught.matched(hit)).collect();
    let unclear = hits.iter().filter(|hit| !hit.clear).count();
    MatchedTake { hits, unclear }
}

fn nearest(middles: impl Iterator<Item = (Pad, HitSound)>, hit: &HitSound) -> Option<(Pad, f32)> {
    middles.map(|(pad, middle)| (pad, middle.distance(hit))).min_by(|(_, a), (_, b)| a.total_cmp(b))
}

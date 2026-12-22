use serde::{Deserialize, Serialize};

use crate::mix::set_reporting_change;
use crate::{Grid, Key, LensId, MAX_TEMPO, MIN_TEMPO, Project, ProjectLens};

pub const MOST_EXAMPLES: usize = 8;
pub const TONE_MEASURED_WITH: u32 = 1;
pub const OCTAVE_BANDS: usize = 10;
const TEMPO_AGREES_WITHIN: f64 = 0.04;
const SWING_AGREES_WITHIN_POINTS: f64 = 8.0;
const STRAIGHT_SWING_PERCENT: f64 = 50.0;
const MOST_SWING_PERCENT: f64 = 75.0;
const HIT_IN_HALF_THE_EXAMPLES: f64 = 0.5;
const STEPS_IN_A_BAR_AT_MOST: usize = 64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", try_from = "ToneKept")]
pub struct Tone {
    examples: Vec<ToneExample>,
    swing: Option<ToneSwing>,
    swing_on: bool,
    measured_with: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ToneKept {
    examples: Vec<ToneExample>,
    swing: Option<ToneSwing>,
    #[serde(default = "kept_swing_starts_on")]
    swing_on: bool,
    measured_with: u32,
}

fn kept_swing_starts_on() -> bool {
    true
}

impl TryFrom<ToneKept> for Tone {
    type Error = String;

    fn try_from(kept: ToneKept) -> Result<Tone, String> {
        Tone::new(kept.examples, kept.swing).map(|tone| Tone { swing_on: kept.swing_on, measured_with: kept.measured_with, ..tone })
    }
}

impl Tone {
    pub fn new(examples: Vec<ToneExample>, swing: Option<ToneSwing>) -> Result<Tone, String> {
        if examples.is_empty() || examples.len() > MOST_EXAMPLES {
            return Err(format!("a tone is measured from 1 to {MOST_EXAMPLES} examples, not {}", examples.len()));
        }
        ToneExample::check(&examples)?;
        if let Some(swing) = swing {
            swing.check()?;
        }
        Ok(Tone { examples, swing, swing_on: kept_swing_starts_on(), measured_with: TONE_MEASURED_WITH })
    }

    pub fn examples(&self) -> &[ToneExample] {
        &self.examples
    }

    pub fn swing(&self) -> Option<ToneSwing> {
        self.swing
    }

    pub fn swing_on(&self) -> bool {
        self.swing_on
    }

    pub fn with_swing_on(&self, swing_on: bool) -> Option<Tone> {
        self.swing.map(|_| Tone { swing_on, ..self.clone() })
    }

    pub fn measured_with(&self) -> u32 {
        self.measured_with
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToneExample {
    pub seconds: f64,
    pub tempo_bpm: Option<f64>,
    pub key: Option<ToneKey>,
    pub swing: Option<ToneSwing>,
    pub drums: DrumsAtEachTempo,
    pub integrated_lufs: Option<f64>,
    pub crest_db: Option<f64>,
    pub centroid_hz: Option<f64>,
    pub bands_db: Vec<Option<f64>>,
}

impl ToneExample {
    pub fn check(examples: &[ToneExample]) -> Result<(), String> {
        match examples.iter().enumerate().find_map(|(at, example)| example.unsound().map(|why| (at + 1, why))) {
            Some((number, why)) => Err(format!("example {number} {why}")),
            None => Ok(()),
        }
    }

    fn unsound(&self) -> Option<String> {
        let numbers = [Some(self.seconds), self.tempo_bpm, self.integrated_lufs, self.crest_db, self.centroid_hz];
        if numbers.iter().flatten().chain(self.bands_db.iter().flatten()).any(|n| !n.is_finite()) {
            return Some("holds a number that is not a number".to_string());
        }
        if self.tempo_bpm.is_some_and(|bpm| bpm <= 0.0) {
            return Some("has a tempo of no beats".to_string());
        }
        if self.bands_db.len() != OCTAVE_BANDS {
            return Some(format!("has {} octave bands, not {OCTAVE_BANDS}", self.bands_db.len()));
        }
        self.key.and_then(|key| key.unsound()).or_else(|| self.swing.and_then(|swing| swing.check().err())).or_else(|| self.drums.unsound())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToneKey {
    pub root: u8,
    pub minor: bool,
    pub strength: f64,
    pub relative_strength: f64,
}

impl ToneKey {
    pub fn key(&self) -> Key {
        key_of(self.root, self.minor)
    }

    fn unsound(&self) -> Option<String> {
        if self.root > 11 {
            return Some(format!("has a key on root {}, past the twelve", self.root));
        }
        (!self.strength.is_finite() || !self.relative_strength.is_finite()).then(|| "has a key strength that is not a number".to_string())
    }
}

fn key_of(root: u8, minor: bool) -> Key {
    Key::new(root, if minor { "minor" } else { "major" }).expect("major and minor are scales and the root is one of twelve")
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToneSwing {
    pub step: Grid,
    pub percent: f64,
}

impl ToneSwing {
    fn check(&self) -> Result<(), String> {
        if !matches!(self.step, Grid::Eighth | Grid::Sixteenth) {
            return Err("has swing on a step other than 8ths or 16ths".to_string());
        }
        if !(STRAIGHT_SWING_PERCENT..=MOST_SWING_PERCENT).contains(&self.percent) {
            return Err(format!("has swing of {} %, outside {STRAIGHT_SWING_PERCENT}–{MOST_SWING_PERCENT}", self.percent));
        }
        Ok(())
    }

    pub fn clamped(step: Grid, percent: f64) -> ToneSwing {
        ToneSwing { step, percent: percent.clamp(STRAIGHT_SWING_PERCENT, MOST_SWING_PERCENT) }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DrumsAtEachTempo {
    pub as_read: Option<DrumShares>,
    pub half: Option<DrumShares>,
    pub double: Option<DrumShares>,
}

impl DrumsAtEachTempo {
    fn at(&self, fold: Fold) -> Option<&DrumShares> {
        match fold {
            Fold::AsRead => self.as_read.as_ref(),
            Fold::Half => self.half.as_ref(),
            Fold::Double => self.double.as_ref(),
        }
    }

    fn unsound(&self) -> Option<String> {
        [&self.as_read, &self.half, &self.double].into_iter().flatten().find_map(DrumShares::unsound)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DrumShares {
    pub low: Vec<f64>,
    pub mid: Vec<f64>,
    pub high: Vec<f64>,
}

impl DrumShares {
    fn steps(&self) -> usize {
        self.low.len()
    }

    fn unsound(&self) -> Option<String> {
        let steps = self.steps();
        if steps == 0 || steps > STEPS_IN_A_BAR_AT_MOST || self.mid.len() != steps || self.high.len() != steps {
            return Some("has drum habits whose bands differ in steps".to_string());
        }
        self.bands().iter().flat_map(|band| band.iter()).any(|share| !(0.0..=1.0).contains(share)).then(|| "has a drum share outside 0–1".to_string())
    }

    fn bands(&self) -> [&Vec<f64>; 3] {
        [&self.low, &self.mid, &self.high]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Fold {
    AsRead,
    Half,
    Double,
}

impl Fold {
    const ALL: [Fold; 3] = [Fold::AsRead, Fold::Half, Fold::Double];

    fn factor(self) -> f64 {
        match self {
            Fold::AsRead => 1.0,
            Fold::Half => 0.5,
            Fold::Double => 2.0,
        }
    }

    fn of_factor(factor: f64) -> Option<Fold> {
        Fold::ALL.into_iter().find(|fold| (fold.factor() - factor).abs() < 1e-9)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToneReading {
    pub examples: usize,
    pub tempo: Vec<TempoChoice>,
    pub tempo_selected: Option<usize>,
    pub key: Vec<KeyGroup>,
    pub key_selected: Option<usize>,
    pub swing: Vec<SwingGroup>,
    pub swing_selected: Option<usize>,
    pub integrated_lufs: Option<Spread>,
    pub crest_db: Option<Spread>,
    pub centroid_hz: Option<Spread>,
    pub bands_db: Vec<Option<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TempoChoice {
    pub bpm: f64,
    pub group: usize,
    pub fold: Fold,
    pub examples: Vec<usize>,
    pub drums: Option<DrumsReading>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrumsReading {
    pub examples: Vec<usize>,
    pub low: Vec<StepShare>,
    pub mid: Vec<StepShare>,
    pub high: Vec<StepShare>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepShare {
    pub share: f64,
    pub faint: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyGroup {
    pub root: u8,
    pub minor: bool,
    pub examples: Vec<usize>,
    pub strength: f64,
    pub relative_root: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwingGroup {
    pub step: Grid,
    pub percent: f64,
    pub low: f64,
    pub high: f64,
    pub examples: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spread {
    pub median: f64,
    pub low: f64,
    pub high: f64,
}

impl ToneReading {
    pub fn of(examples: &[ToneExample]) -> ToneReading {
        let groups = tempo_groups(examples);
        let tempo = tempo_choices(examples, &groups);
        let tempo_selected = larger_group_selected(&groups.iter().map(|group| group.members.len()).collect::<Vec<_>>())
            .and_then(|group| tempo.iter().position(|choice| choice.group == group && choice.fold == Fold::AsRead));
        let key = key_groups(examples);
        let swing = swing_groups(examples, &groups);
        ToneReading {
            examples: examples.len(),
            tempo_selected,
            key_selected: larger_group_selected(&key.iter().map(|group| group.examples.len()).collect::<Vec<_>>()),
            swing_selected: larger_group_selected(&swing.iter().map(|group| group.examples.len()).collect::<Vec<_>>()),
            tempo,
            key,
            swing,
            integrated_lufs: spread(examples.iter().filter_map(|example| example.integrated_lufs)),
            crest_db: spread(examples.iter().filter_map(|example| example.crest_db)),
            centroid_hz: spread(examples.iter().filter_map(|example| example.centroid_hz)),
            bands_db: (0..OCTAVE_BANDS).map(|band| spread(examples.iter().filter_map(|example| example.bands_db.get(band).copied().flatten())).map(|s| s.median)).collect(),
        }
    }
}

fn larger_group_selected(sizes: &[usize]) -> Option<usize> {
    match sizes {
        [] => None,
        [_] => Some(0),
        [first, second, ..] => (first > second).then_some(0),
    }
}

#[derive(Debug, Clone, PartialEq)]
struct TempoGroup {
    bpm: f64,
    members: Vec<(usize, f64)>,
}

fn tempo_groups(examples: &[ToneExample]) -> Vec<TempoGroup> {
    let mut read: Vec<(usize, f64)> = examples.iter().enumerate().filter_map(|(at, example)| example.tempo_bpm.map(|bpm| (at, bpm))).collect();
    read.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    let mut groups: Vec<Vec<(usize, f64)>> = Vec::new();
    for (at, bpm) in read {
        match groups.iter_mut().find(|members| Fold::ALL.iter().any(|fold| agrees(bpm * fold.factor(), home_of(members)))) {
            Some(members) => members.push((at, bpm)),
            None => groups.push(vec![(at, bpm)]),
        }
    }
    let mut groups: Vec<TempoGroup> = groups.into_iter().map(|members| folded_group(&members)).collect();
    groups.sort_by(|a, b| b.members.len().cmp(&a.members.len()).then(a.bpm.total_cmp(&b.bpm)));
    groups
}

fn agrees(bpm: f64, home: f64) -> bool {
    (bpm / home - 1.0).abs() <= TEMPO_AGREES_WITHIN
}

fn home_of(members: &[(usize, f64)]) -> f64 {
    let read_alike = |bpm: f64| members.iter().filter(|(_, other)| agrees(*other, bpm)).count();
    members.iter().map(|(_, bpm)| *bpm).max_by(|a, b| read_alike(*a).cmp(&read_alike(*b)).then(b.total_cmp(a))).expect("a group has a member")
}

fn folded_group(members: &[(usize, f64)]) -> TempoGroup {
    let home = home_of(members);
    let folded: Vec<(usize, f64)> = members.iter().map(|(at, bpm)| (*at, nearest_fold(*bpm, home).factor())).collect();
    let bpm = median(&members.iter().zip(&folded).map(|((_, bpm), (_, factor))| bpm * factor).collect::<Vec<_>>());
    TempoGroup { bpm, members: folded }
}

fn nearest_fold(bpm: f64, home: f64) -> Fold {
    Fold::ALL.into_iter().min_by(|a, b| (bpm * a.factor() / home).ln().abs().total_cmp(&(bpm * b.factor() / home).ln().abs())).expect("three folds")
}

fn tempo_choices(examples: &[ToneExample], groups: &[TempoGroup]) -> Vec<TempoChoice> {
    groups
        .iter()
        .enumerate()
        .flat_map(|(group, found)| {
            Fold::ALL.into_iter().filter_map(move |fold| {
                let bpm = found.bpm * fold.factor();
                (MIN_TEMPO..=MAX_TEMPO).contains(&bpm).then(|| TempoChoice {
                    bpm,
                    group,
                    fold,
                    examples: in_order(found.members.iter().map(|(at, _)| *at)),
                    drums: drums_at(examples, &found.members, fold),
                })
            })
        })
        .collect()
}

fn factor_of<'a>(members: impl IntoIterator<Item = &'a (usize, f64)>, at: usize) -> f64 {
    members.into_iter().find(|(member, _)| *member == at).map_or(1.0, |(_, factor)| *factor)
}

fn drums_at(examples: &[ToneExample], members: &[(usize, f64)], fold: Fold) -> Option<DrumsReading> {
    let shares = shares_at(examples, members, fold);
    let steps = most_common(shares.iter().map(|(_, each)| each.steps()))?;
    let alike: Vec<(usize, &DrumShares)> = shares.into_iter().filter(|(_, each)| each.steps() == steps).collect();
    Some(DrumsReading {
        examples: alike.iter().map(|(at, _)| *at).collect(),
        low: band_reading(&alike, steps, |s| &s.low),
        mid: band_reading(&alike, steps, |s| &s.mid),
        high: band_reading(&alike, steps, |s| &s.high),
    })
}

fn shares_at<'a>(examples: &'a [ToneExample], members: &[(usize, f64)], fold: Fold) -> Vec<(usize, &'a DrumShares)> {
    (0..examples.len())
        .map(|at| (at, factor_of(members, at)))
        .filter_map(|(at, factor)| Fold::of_factor(factor * fold.factor()).and_then(|each| examples[at].drums.at(each)).map(|shares| (at, shares)))
        .collect()
}

fn band_reading(alike: &[(usize, &DrumShares)], steps: usize, pick: fn(&DrumShares) -> &Vec<f64>) -> Vec<StepShare> {
    (0..steps).map(|step| step_share(&alike.iter().map(|(_, shares)| pick(shares)[step]).collect::<Vec<f64>>())).collect()
}

fn step_share(across_examples: &[f64]) -> StepShare {
    let hit_in = across_examples.iter().filter(|share| **share > 0.0).count() as f64;
    StepShare { share: mean(across_examples), faint: hit_in < HIT_IN_HALF_THE_EXAMPLES * across_examples.len() as f64 }
}

fn most_common(values: impl Iterator<Item = usize>) -> Option<usize> {
    let values: Vec<usize> = values.collect();
    values.iter().copied().max_by_key(|value| (values.iter().filter(|other| *other == value).count(), std::cmp::Reverse(*value)))
}

fn key_groups(examples: &[ToneExample]) -> Vec<KeyGroup> {
    let mut groups: Vec<KeyGroup> = Vec::new();
    for (at, read) in examples.iter().enumerate().filter_map(|(at, example)| example.key.map(|key| (at, key))) {
        match groups.iter_mut().find(|group| group.root == read.root && group.minor == read.minor) {
            Some(group) => {
                group.examples.push(at);
                group.strength += read.strength;
            }
            None => groups.push(KeyGroup { root: read.root, minor: read.minor, examples: vec![at], strength: read.strength, relative_root: relative_root(read.root, read.minor) }),
        }
    }
    groups.sort_by(|a, b| b.examples.len().cmp(&a.examples.len()).then(b.strength.total_cmp(&a.strength)));
    groups
}

const MINOR_ROOT_ABOVE_ITS_RELATIVE_MAJOR: u8 = 9;

fn relative_root(root: u8, minor: bool) -> u8 {
    let root = root % 12;
    if minor { (root + 12 - MINOR_ROOT_ABOVE_ITS_RELATIVE_MAJOR) % 12 } else { (root + MINOR_ROOT_ABOVE_ITS_RELATIVE_MAJOR) % 12 }
}

impl KeyGroup {
    pub fn key(&self) -> Key {
        key_of(self.root, self.minor)
    }

    pub fn relative(&self) -> Key {
        key_of(self.relative_root, !self.minor)
    }
}

struct SwingRead {
    at: usize,
    step: Grid,
    percent: f64,
}

fn swing_groups(examples: &[ToneExample], tempo: &[TempoGroup]) -> Vec<SwingGroup> {
    let mut groups: Vec<SwingGroup> = runs_alike(swings_at_their_tempo(examples, tempo)).iter().map(|run| swing_group_of(run)).collect();
    groups.sort_by_key(|group| std::cmp::Reverse(group.examples.len()));
    groups
}

fn swings_at_their_tempo(examples: &[ToneExample], tempo: &[TempoGroup]) -> Vec<SwingRead> {
    let mut read: Vec<SwingRead> = examples
        .iter()
        .enumerate()
        .filter_map(|(at, example)| {
            let swing = example.swing?;
            let step = step_at_tempo(swing.step, factor_of(tempo.iter().flat_map(|group| &group.members), at))?;
            Some(SwingRead { at, step, percent: swing.percent })
        })
        .collect();
    read.sort_by(|a, b| (a.step as u8).cmp(&(b.step as u8)).then(a.percent.total_cmp(&b.percent)));
    read
}

fn runs_alike(read: Vec<SwingRead>) -> Vec<Vec<SwingRead>> {
    let mut runs: Vec<Vec<SwingRead>> = Vec::new();
    for each in read {
        match runs.last_mut().filter(|run| run[0].step == each.step && each.percent - run[0].percent <= SWING_AGREES_WITHIN_POINTS) {
            Some(run) => run.push(each),
            None => runs.push(vec![each]),
        }
    }
    runs
}

fn swing_group_of(run: &[SwingRead]) -> SwingGroup {
    let percents: Vec<f64> = run.iter().map(|read| read.percent).collect();
    SwingGroup {
        step: run[0].step,
        percent: median(&percents),
        low: percents[0],
        high: percents[percents.len() - 1],
        examples: in_order(run.iter().map(|read| read.at)),
    }
}

fn step_at_tempo(step: Grid, factor: f64) -> Option<Grid> {
    match (Fold::of_factor(factor)?, step) {
        (Fold::AsRead, step) => Some(step),
        (Fold::Half, Grid::Eighth) => Some(Grid::Sixteenth),
        (Fold::Double, Grid::Sixteenth) => Some(Grid::Eighth),
        _ => None,
    }
}

fn in_order(examples: impl Iterator<Item = usize>) -> Vec<usize> {
    let mut examples: Vec<usize> = examples.collect();
    examples.sort_unstable();
    examples
}

fn spread(values: impl Iterator<Item = f64>) -> Option<Spread> {
    let mut values: Vec<f64> = values.collect();
    values.sort_by(f64::total_cmp);
    Some(Spread { median: median(&values), low: *values.first()?, high: *values.last()? })
}

fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    match sorted.len() {
        0 => f64::NAN,
        n if n % 2 == 1 => sorted[n / 2],
        n => (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0,
    }
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToneAccepted {
    pub tempo_bpm: Option<f64>,
    pub key: Option<Key>,
    pub lens: LensAccepted,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LensAccepted {
    Unchanged,
    Set(Option<LensId>),
}

impl Project {
    pub fn tone(&self) -> Option<&Tone> {
        self.tone.as_ref()
    }

    pub(crate) fn replace_tone(&mut self, tone: Option<Tone>) -> Option<Tone> {
        std::mem::replace(&mut self.tone, tone)
    }

    pub(crate) fn replace_lens(&mut self, lens: Option<ProjectLens>) -> Option<ProjectLens> {
        let was = self.lens.clone();
        set_reporting_change(&mut self.lens, lens);
        was
    }
}

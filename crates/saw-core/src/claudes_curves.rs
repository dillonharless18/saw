use std::fmt;
use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::notation::{capitalised, quoted_name};
use crate::{Automated, AutomationPoint, Curve, CurveEdit, MASTER_RANGE, MAX_BARS, Pan, REST_VOLUME, ReverbSend, TrackId};

const PERCENT: RangeInclusive<i64> = 0..=100;
pub const LAST_BAR_OF_A_CURVE: u32 = MAX_BARS + 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurveSetting {
    Volume,
    Pan,
    Send,
    MasterVolume,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PointAsked {
    pub bar: u32,
    pub value: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveAskRefusal {
    OutOfRange { setting: CurveSetting, bar: u32, value: i64 },
    OutOfOrder { bar: u32, after: u32 },
    PastReach { bar: u32 },
    MasterHasNoTrack,
}

impl fmt::Display for CurveAskRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CurveAskRefusal::OutOfRange { setting, bar, value } => {
                let range = setting.whole_range();
                write!(f, "a {} curve's values are whole numbers from {} to {} (got {value} at bar {bar})", setting.name(), range.start(), range.end())
            }
            CurveAskRefusal::OutOfOrder { bar, after } => {
                write!(f, "a curve's points go in rising order of bar, one per bar (bar {bar} comes after bar {after})")
            }
            CurveAskRefusal::PastReach { bar } => write!(f, "a curve's points are at bars 1 to {LAST_BAR_OF_A_CURVE} (got bar {bar})"),
            CurveAskRefusal::MasterHasNoTrack => f.write_str("the master volume's curve belongs to no track: give track as \"\""),
        }
    }
}

impl std::error::Error for CurveAskRefusal {}

impl CurveSetting {
    fn whole_range(self) -> RangeInclusive<i64> {
        match self {
            CurveSetting::Volume => PERCENT,
            CurveSetting::Pan => i64::from(*Pan::RANGE.start())..=i64::from(*Pan::RANGE.end()),
            CurveSetting::Send => i64::from(*ReverbSend::RANGE.start())..=i64::from(*ReverbSend::RANGE.end()),
            CurveSetting::MasterVolume => i64::from(*MASTER_RANGE.start())..=i64::from(*MASTER_RANGE.end()),
        }
    }

    fn name(self) -> &'static str {
        match self {
            CurveSetting::Volume => "volume",
            CurveSetting::Pan => "pan",
            CurveSetting::Send => "reverb send",
            CurveSetting::MasterVolume => "master volume",
        }
    }

    pub(crate) fn of_a_track(self) -> bool {
        self != CurveSetting::MasterVolume
    }

    pub(crate) fn automated(self, track: TrackId) -> Automated {
        match self {
            CurveSetting::Volume => Automated::Volume(track),
            CurveSetting::Pan => Automated::Pan(track),
            CurveSetting::Send => Automated::ReverbSend(track),
            CurveSetting::MasterVolume => Automated::MasterVolume,
        }
    }

    fn value_of(self, whole: i64) -> f32 {
        match self {
            CurveSetting::Volume => whole as f32 / 100.0 * REST_VOLUME,
            _ => whole as f32,
        }
    }

    fn whole_of(self, value: f32) -> i64 {
        match self {
            CurveSetting::Volume => (value / REST_VOLUME * 100.0).round() as i64,
            _ => value.round() as i64,
        }
    }

    fn in_words(self, whole: i64) -> String {
        match self {
            CurveSetting::Volume | CurveSetting::MasterVolume => format!("{whole}%"),
            CurveSetting::Pan => i8::try_from(whole).ok().and_then(Pan::of).map_or_else(|| whole.to_string(), Pan::in_words),
            CurveSetting::Send => whole.to_string(),
        }
    }

    fn curve_of(self, track: &str) -> String {
        match self {
            CurveSetting::MasterVolume => "master volume curve".to_string(),
            _ => format!("{} curve on {}", self.name(), quoted_name(track)),
        }
    }
}

pub fn curve_edit_asked(setting: CurveSetting, points: &[PointAsked], ticks_per_bar: u64) -> Result<CurveEdit, CurveAskRefusal> {
    if points.is_empty() {
        return Ok(CurveEdit::Clear);
    }
    check_bars(points)?;
    let range = setting.whole_range();
    let points = points.iter().map(|point| {
        if !range.contains(&point.value) {
            return Err(CurveAskRefusal::OutOfRange { setting, bar: point.bar, value: point.value });
        }
        Ok(AutomationPoint::straight(u64::from(point.bar - 1) * ticks_per_bar, setting.value_of(point.value)))
    });
    Ok(CurveEdit::Write { points: points.collect::<Result<_, _>>()? })
}

fn check_bars(points: &[PointAsked]) -> Result<(), CurveAskRefusal> {
    if let Some(past) = points.iter().find(|point| !(1..=LAST_BAR_OF_A_CURVE).contains(&point.bar)) {
        return Err(CurveAskRefusal::PastReach { bar: past.bar });
    }
    match points.windows(2).find(|pair| pair[1].bar <= pair[0].bar) {
        Some(pair) => Err(CurveAskRefusal::OutOfOrder { bar: pair[1].bar, after: pair[0].bar }),
        None => Ok(()),
    }
}

pub fn curve_card(setting: CurveSetting, track: &str, points: &[PointAsked], replaced: usize) -> String {
    if points.is_empty() {
        return format!("Cleared the {}", setting.curve_of(track));
    }
    let said: Vec<String> = points.iter().map(|point| format!("{} at bar {}", setting.in_words(point.value), point.bar)).collect();
    format!("{}: {}{}", capitalised(&setting.curve_of(track)), said.join(" → "), replaced_in_words(replaced))
}

fn replaced_in_words(replaced: usize) -> String {
    match replaced {
        0 => String::new(),
        1 => " (in place of the 1 point it had in those bars)".to_string(),
        many => format!(" (in place of the {many} points it had in those bars)"),
    }
}

pub fn points_a_write_replaces(curve: &Curve, edit: &CurveEdit) -> usize {
    let CurveEdit::Write { points } = edit else {
        return 0;
    };
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return 0;
    };
    curve.points().iter().filter(|point| (first.tick..=last.tick).contains(&point.tick)).count()
}

const MOST_POINTS_SAID: usize = 8;

pub(crate) fn curve_in_words(setting: CurveSetting, curve: &Curve, position: impl Fn(u64) -> String) -> Option<String> {
    let said = |point: &AutomationPoint| format!("{} at {}", setting.in_words(setting.whole_of(point.value)), position(point.tick));
    let points = curve.points();
    let (first, last) = (points.first()?, points.last()?);
    let name = setting.name();
    if points.len() > MOST_POINTS_SAID {
        return Some(format!("{name} curve of {} points, {} to {}", points.len(), said(first), said(last)));
    }
    Some(format!("{name} curve {}", points.iter().map(said).collect::<Vec<_>>().join(" → ")))
}

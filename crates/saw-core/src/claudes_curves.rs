use std::fmt;
use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::notation::{capitalised, join_with_and, quoted_name};
use crate::plugin_controls::{ControlsSetRefused, KnobAsked, value_asked};
use crate::sends::SendAmount;
use crate::{Automated, AutomationPoint, BEND_RANGE, Curve, CurveEdit, MASTER_RANGE, MAX_BARS, Pan, PluginControl, Position, Project, REST_VOLUME, STRAIGHT, Which};

const PERCENT: RangeInclusive<i64> = 0..=100;
const BEND_PERCENT: RangeInclusive<i64> = -100..=100;
pub const LAST_BAR_OF_A_CURVE: u32 = MAX_BARS + 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurveSetting {
    Volume,
    Pan,
    MasterVolume,
    Send,
    Control,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WholeSetting {
    Volume,
    Pan,
    MasterVolume,
    Send,
}

impl CurveSetting {
    pub fn whole(self) -> Option<WholeSetting> {
        match self {
            CurveSetting::Volume => Some(WholeSetting::Volume),
            CurveSetting::Pan => Some(WholeSetting::Pan),
            CurveSetting::MasterVolume => Some(WholeSetting::MasterVolume),
            CurveSetting::Send => Some(WholeSetting::Send),
            CurveSetting::Control => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ValueAsked {
    Whole(i64),
    Said(String),
}

impl From<i64> for ValueAsked {
    fn from(whole: i64) -> ValueAsked {
        ValueAsked::Whole(whole)
    }
}

impl From<&str> for ValueAsked {
    fn from(said: &str) -> ValueAsked {
        ValueAsked::Said(said.to_string())
    }
}

impl fmt::Display for ValueAsked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValueAsked::Whole(whole) => write!(f, "{whole}"),
            ValueAsked::Said(said) => f.write_str(said.trim()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PointAsked {
    pub at: String,
    pub value: ValueAsked,
    pub bend: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CurveAskRefusal {
    NotAMoment { at: String, beats: u8, ticks_per_beat: u64 },
    OutOfRange { setting: WholeSetting, at: Position, said: String },
    KnobValue { at: Position, refused: String },
    NotAnEffect,
    EffectNotRead(String),
    NotFollowed { effect: String },
    NoSuchKnob { effect: String, said: String, knobs: Vec<String> },
    BendOutOfRange { at: Position, bend: i64 },
    NoRampToBend { said: String },
    OutOfOrder { at: Position, after: Position },
    PastReach { at: Position },
    ThreeAtOnce { at: Position },
    NoSuchPoint { curve: String, said: String, at: Position, there: Vec<String> },
    PointsToChange { got: usize },
    MasterHasNoTrack,
}

impl fmt::Display for CurveAskRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CurveAskRefusal::NotAMoment { at, beats, ticks_per_beat } => write!(
                f,
                "a point's at is a moment written bar.beat.tick, such as 3.2.000 (3.2 and 3 are read too), bars from 1, beats 1 to {beats} \
                 and ticks 0 to {} (got \"{at}\")",
                ticks_per_beat - 1
            ),
            CurveAskRefusal::OutOfRange { setting, at, said } => {
                let range = setting.whole_range();
                write!(f, "a {} curve's values are whole numbers from {} to {} (got {said} at {at})", setting.name(), range.start(), range.end())
            }
            CurveAskRefusal::KnobValue { at, refused } => write!(f, "at {at}, {refused}"),
            CurveAskRefusal::NotAnEffect => f.write_str(
                "a control curve moves a knob of an effect: give amount the effect's place among the strip's effects, from 1, and name the knob as plugin_controls lists it",
            ),
            CurveAskRefusal::EffectNotRead(refused) => f.write_str(refused),
            CurveAskRefusal::NotFollowed { effect } => write!(
                f,
                "SAW follows curves only on its own effects' knobs so far, so {effect} takes none: set its knobs with set_plugin_controls"
            ),
            CurveAskRefusal::NoSuchKnob { effect, said, knobs } if knobs.is_empty() => {
                write!(f, "{effect} has no knob {} and none with a name that says what it does", quoted_name(said))
            }
            CurveAskRefusal::NoSuchKnob { effect, said, knobs } => {
                write!(f, "{effect} has no knob {}: give name one of {}", quoted_name(said), join_with_and(knobs))
            }
            CurveAskRefusal::BendOutOfRange { at, bend } => write!(
                f,
                "a ramp's bend is a whole number from {} to {}, 0 straight (got {bend} at {at})",
                BEND_PERCENT.start(),
                BEND_PERCENT.end()
            ),
            CurveAskRefusal::NoRampToBend { said } => write!(
                f,
                "a bend shapes the ramp from a point to the next, and no ramp leaves {said} (it is the curve's last point, or the first of a jump)"
            ),
            CurveAskRefusal::OutOfOrder { at, after } => write!(f, "a curve's points go in the order they are heard ({at} comes after {after})"),
            CurveAskRefusal::PastReach { at } => write!(f, "a curve's points are from 1.1.000 to {LAST_BAR_OF_A_CURVE}.1.000 (got {at})"),
            CurveAskRefusal::ThreeAtOnce { at } => write!(f, "at most two points share a moment, for a jump (got three at {at})"),
            CurveAskRefusal::NoSuchPoint { curve, said, at, there } => {
                let there = if there.is_empty() { "none".to_string() } else { join_with_and(there) };
                write!(f, "the {curve} has no point of {said} at {at} (it has {there} there)")
            }
            CurveAskRefusal::PointsToChange { got } => write!(
                f,
                "change_point takes the point as it is, then, to move it, what it becomes; alone, it is deleted (got {got} points)"
            ),
            CurveAskRefusal::MasterHasNoTrack => f.write_str("the master volume's curve belongs to no track: give track as \"\""),
        }
    }
}

impl std::error::Error for CurveAskRefusal {}

impl WholeSetting {
    fn whole_range(self) -> RangeInclusive<i64> {
        match self {
            WholeSetting::Volume => PERCENT,
            WholeSetting::Pan => i64::from(*Pan::RANGE.start())..=i64::from(*Pan::RANGE.end()),
            WholeSetting::MasterVolume => i64::from(*MASTER_RANGE.start())..=i64::from(*MASTER_RANGE.end()),
            WholeSetting::Send => i64::from(*SendAmount::RANGE.start())..=i64::from(*SendAmount::RANGE.end()),
        }
    }

    fn name(self) -> &'static str {
        match self {
            WholeSetting::Volume => "volume",
            WholeSetting::Pan => "pan",
            WholeSetting::MasterVolume => "master volume",
            WholeSetting::Send => "send",
        }
    }

    fn value_of(self, whole: i64) -> f32 {
        match self {
            WholeSetting::Volume => whole as f32 / 100.0 * REST_VOLUME,
            _ => whole as f32,
        }
    }

    fn whole_of(self, value: f32) -> i64 {
        match self {
            WholeSetting::Volume => (value / REST_VOLUME * 100.0).round() as i64,
            _ => value.round() as i64,
        }
    }

    fn in_words(self, whole: i64) -> String {
        match self {
            WholeSetting::Volume | WholeSetting::MasterVolume | WholeSetting::Send => format!("{whole}%"),
            WholeSetting::Pan => i8::try_from(whole).ok().and_then(Pan::of).map_or_else(|| whole.to_string(), Pan::in_words),
        }
    }

    pub(crate) fn curve_of(self, track: &str, to: &str) -> String {
        match self {
            WholeSetting::MasterVolume => "master volume curve".to_string(),
            WholeSetting::Send => format!("{} on {}", send_curve_name(to), quoted_name(track)),
            _ => format!("{} curve on {}", self.name(), quoted_name(track)),
        }
    }
}

pub(crate) fn send_curve_name(to: &str) -> String {
    format!("send to {} curve", quoted_name(to))
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum CurveUnits<'a> {
    Setting(WholeSetting),
    Knob(&'a KnobAsked),
}

impl CurveUnits<'_> {
    fn stored(self, value: &ValueAsked, at: Position) -> Result<f32, CurveAskRefusal> {
        self.asked(value, at).map(|asked| asked.stored)
    }

    fn asked(self, value: &ValueAsked, at: Position) -> Result<ValueTaken, CurveAskRefusal> {
        match self {
            CurveUnits::Setting(setting) => {
                let out_of_range = || CurveAskRefusal::OutOfRange { setting, at, said: value.to_string() };
                let whole = match value {
                    ValueAsked::Whole(whole) => *whole,
                    ValueAsked::Said(said) => said.trim().parse().map_err(|_| out_of_range())?,
                };
                if !setting.whole_range().contains(&whole) {
                    return Err(out_of_range());
                }
                Ok(ValueTaken { stored: setting.value_of(whole), said: setting.in_words(whole) })
            }
            CurveUnits::Knob(knob) => {
                let units = value_asked(&knob.control, &knob.name, &value.to_string()).map_err(|refused| CurveAskRefusal::KnobValue { at, refused: knob_refusal(&refused) })?;
                Ok(ValueTaken { stored: knob.control.scale().position_of(units), said: knob.control.shown(units) })
            }
        }
    }

    fn in_words(self, value: f32) -> String {
        match self {
            CurveUnits::Setting(setting) => setting.in_words(setting.whole_of(value)),
            CurveUnits::Knob(knob) => knob.control.in_words(value),
        }
    }
}

struct ValueTaken {
    stored: f32,
    said: String,
}

fn knob_refusal(refused: &ControlsSetRefused) -> String {
    match refused {
        ControlsSetRefused::NotANamedValue { .. } => format!("{refused} A name goes in value as a string."),
        _ => refused.to_string(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardedCurveEdit {
    pub edit: CurveEdit,
    pub line: String,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CurveAsked<'a> {
    pub of: Automated,
    pub units: CurveUnits<'a>,
    pub curve_name: &'a str,
    pub curve: &'a Curve,
    pub project: &'a Project,
}

#[derive(Debug, Clone, Copy)]
struct Placed {
    tick: u64,
    value: f32,
    bend: i64,
}

impl Placed {
    fn point(self) -> AutomationPoint {
        AutomationPoint { tick: self.tick, value: self.value, bend: bend_of(self.bend) }
    }
}

fn bend_of(percent: i64) -> f32 {
    percent as f32 / 100.0 * BEND_RANGE.end()
}

fn percent_of(bend: f32) -> i64 {
    (bend / BEND_RANGE.end() * 100.0).round() as i64
}

fn which_way_bent(percent: i64) -> String {
    format!("{} {}%", if percent > 0 { "up" } else { "down" }, percent.abs())
}

impl CurveAsked<'_> {
    pub fn written(&self, points: &[PointAsked]) -> Result<CardedCurveEdit, CurveAskRefusal> {
        if points.is_empty() {
            return Ok(CardedCurveEdit { edit: CurveEdit::Clear, line: format!("Cleared the {}", self.curve_name) });
        }
        let placed = points.iter().map(|point| self.placed(point)).collect::<Result<Vec<_>, _>>()?;
        self.check_order(&placed)?;
        let written: Vec<AutomationPoint> = placed.iter().map(|point| point.point()).collect();
        let said: Vec<String> = placed.iter().map(|point| self.said_bent(*point)).collect();
        let replaced = self.replaced_in_words(placed[0].tick..=placed[placed.len() - 1].tick);
        let edit = CurveEdit::Write { points: written.clone() };
        self.check_bends_kept(&edit, &written)?;
        Ok(CardedCurveEdit { edit, line: self.card(&format!("{}{replaced}", said.join(" → "))) })
    }

    pub fn point_changed(&self, points: &[PointAsked]) -> Result<CardedCurveEdit, CurveAskRefusal> {
        let (from, to) = match points {
            [from] => (from, None),
            [from, to] => (from, Some(to)),
            _ => return Err(CurveAskRefusal::PointsToChange { got: points.len() }),
        };
        let tick = self.moment_of(&from.at)?;
        let asked = self.units.asked(&from.value, self.project.position_at(tick))?;
        let which = self.which_is(tick, &asked.said)?;
        let from = Placed { tick, value: asked.stored, bend: from.bend };
        let was = format!("{} at {}", asked.said, self.project.position_at(tick));
        let Some(to) = to else {
            return Ok(CardedCurveEdit { edit: CurveEdit::Delete { tick: from.tick, which }, line: self.card(&format!("deleted {was}")) });
        };
        let to = self.placed(to)?;
        if to.tick != from.tick && self.curve.points().iter().filter(|point| point.tick == to.tick).count() >= 2 {
            return Err(CurveAskRefusal::ThreeAtOnce { at: self.project.position_at(to.tick) });
        }
        let with = to.point();
        let edit = CurveEdit::MoveWithBend { from_tick: from.tick, from_which: which, with };
        self.check_bends_kept(&edit, &[with])?;
        let what = if (to.tick, to.value) == (from.tick, from.value) {
            match to.bend {
                0 => format!("straightened the ramp from {was}"),
                bend => format!("bent the ramp from {was} {}", which_way_bent(bend)),
            }
        } else {
            let straightened = to.bend == 0 && self.bend_of(from.tick, which) != STRAIGHT;
            format!("moved {was} to {}{}", self.said_bent(to), if straightened { ", its ramp straightened" } else { "" })
        };
        Ok(CardedCurveEdit { edit, line: self.card(&what) })
    }

    fn bend_of(&self, tick: u64, which: Which) -> f32 {
        let place = match which {
            Which::First => 0,
            Which::Second => 1,
        };
        self.curve.points().iter().filter(|point| point.tick == tick).nth(place).map_or(STRAIGHT, |point| point.bend)
    }

    fn check_bends_kept(&self, edit: &CurveEdit, asked: &[AutomationPoint]) -> Result<(), CurveAskRefusal> {
        let Ok(made) = self.curve.edited(edit.clone(), self.of) else {
            return Ok(());
        };
        let lost = asked.iter().filter(|point| point.bend != STRAIGHT).find(|point| !made.points().contains(point));
        match lost {
            Some(point) => Err(CurveAskRefusal::NoRampToBend { said: self.said(point.value, point.tick) }),
            None => Ok(()),
        }
    }

    fn placed(&self, point: &PointAsked) -> Result<Placed, CurveAskRefusal> {
        let tick = self.moment_of(&point.at)?;
        let at = self.project.position_at(tick);
        if self.project.tick_at(Position::new(LAST_BAR_OF_A_CURVE, 1, 0)).map_or(true, |reach| tick > reach) {
            return Err(CurveAskRefusal::PastReach { at });
        }
        let value = self.units.stored(&point.value, at)?;
        if !BEND_PERCENT.contains(&point.bend) {
            return Err(CurveAskRefusal::BendOutOfRange { at, bend: point.bend });
        }
        Ok(Placed { tick, value, bend: point.bend })
    }

    fn moment_of(&self, at: &str) -> Result<u64, CurveAskRefusal> {
        let ts = self.project.time_signature();
        let refused = || CurveAskRefusal::NotAMoment { at: at.to_string(), beats: ts.numerator, ticks_per_beat: ts.ticks_per_beat() };
        let numbers: Vec<Option<u64>> = at.split('.').map(|number| number.parse().ok()).collect();
        let (bar, beat, tick) = match numbers[..] {
            [Some(bar)] => (bar, 1, 0),
            [Some(bar), Some(beat)] => (bar, beat, 0),
            [Some(bar), Some(beat), Some(tick)] => (bar, beat, tick),
            _ => return Err(refused()),
        };
        let bar = u32::try_from(bar).ok().filter(|bar| *bar >= 1).ok_or_else(refused)?;
        if !(1..=u64::from(ts.numerator)).contains(&beat) || tick >= ts.ticks_per_beat() {
            return Err(refused());
        }
        self.project.tick_at(Position::new(bar, beat as u32, tick)).map_err(|_| refused())
    }

    fn check_order(&self, placed: &[Placed]) -> Result<(), CurveAskRefusal> {
        let at = |tick| self.project.position_at(tick);
        if let Some(pair) = placed.windows(2).find(|pair| pair[1].tick < pair[0].tick) {
            return Err(CurveAskRefusal::OutOfOrder { at: at(pair[1].tick), after: at(pair[0].tick) });
        }
        match placed.windows(3).find(|three| three[0].tick == three[2].tick) {
            Some(three) => Err(CurveAskRefusal::ThreeAtOnce { at: at(three[0].tick) }),
            None => Ok(()),
        }
    }

    fn which_is(&self, tick: u64, said: &str) -> Result<Which, CurveAskRefusal> {
        let there: Vec<&AutomationPoint> = self.curve.points().iter().filter(|point| point.tick == tick).collect();
        match there.iter().position(|point| self.in_words(point.value) == said) {
            Some(0) => Ok(Which::First),
            Some(_) => Ok(Which::Second),
            None => Err(CurveAskRefusal::NoSuchPoint {
                curve: self.curve_name.to_string(),
                said: said.to_string(),
                at: self.project.position_at(tick),
                there: there.iter().map(|point| self.in_words(point.value)).collect(),
            }),
        }
    }

    fn replaced_in_words(&self, written: RangeInclusive<u64>) -> String {
        let replaced: Vec<&AutomationPoint> = self.curve.points().iter().filter(|point| written.contains(&point.tick)).collect();
        match replaced[..] {
            [] => String::new(),
            [first, .., last] if replaced.len() > MOST_POINTS_SAID => format!(
                ", in place of the {} points it had from {} to {}",
                replaced.len(),
                self.project.position_at(first.tick),
                self.project.position_at(last.tick)
            ),
            _ => {
                let said: Vec<String> = replaced.iter().map(|point| self.said(point.value, point.tick)).collect();
                format!(", in place of {}", join_with_and(&said))
            }
        }
    }

    fn in_words(&self, value: f32) -> String {
        self.units.in_words(value)
    }

    fn said(&self, value: f32, tick: u64) -> String {
        format!("{} at {}", self.in_words(value), self.project.position_at(tick))
    }

    fn said_bent(&self, point: Placed) -> String {
        format!("{}{}", self.said(point.value, point.tick), ramp_words(point.bend))
    }

    fn card(&self, what: &str) -> String {
        format!("{}: {what}", capitalised(self.curve_name))
    }
}

const MOST_POINTS_SAID: usize = 8;

pub(crate) fn curve_in_words(setting: WholeSetting, curve: &Curve, position: impl Fn(u64) -> String) -> Option<String> {
    named_curve_in_words(setting, &format!("{} curve", setting.name()), curve, position)
}

pub(crate) fn named_curve_in_words(setting: WholeSetting, name: &str, curve: &Curve, position: impl Fn(u64) -> String) -> Option<String> {
    points_in_words(name, curve, |value| setting.in_words(setting.whole_of(value)), position)
}

pub(crate) fn knob_curve_in_words(control: &PluginControl, name: &str, curve: &Curve, position: impl Fn(u64) -> String) -> Option<String> {
    points_in_words(name, curve, |value| control.in_words(value), position)
}

fn points_in_words(name: &str, curve: &Curve, value_words: impl Fn(f32) -> String, position: impl Fn(u64) -> String) -> Option<String> {
    let said = |point: &AutomationPoint| format!("{} at {}{}", value_words(point.value), position(point.tick), ramp_words(percent_of(point.bend)));
    let points = curve.points();
    let (first, last) = (points.first()?, points.last()?);
    if points.len() > MOST_POINTS_SAID {
        return Some(format!("{name} of {} points, {} to {}", points.len(), said(first), said(last)));
    }
    Some(format!("{name} {}", points.iter().map(said).collect::<Vec<_>>().join(" → ")))
}

fn ramp_words(percent: i64) -> String {
    match percent {
        0 => String::new(),
        bent => format!(" (ramp bent {})", which_way_bent(bent)),
    }
}

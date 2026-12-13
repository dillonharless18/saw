use std::ops::{Range, RangeInclusive};

use crate::commands::Applied;
use crate::{Command, CommandError, VOLUME_RANGE, MASTER_RANGE, MAX_TICKS, Pan, Project, ReverbSend, Track, TrackId};

pub const MAX_AUTOMATION_POINTS: usize = 10_000;

pub const MAX_AUTOMATION_TICK: u64 = MAX_TICKS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Automated {
    Volume(TrackId),
    Pan(TrackId),
    ReverbSend(TrackId),
    MasterVolume,
}

impl Automated {
    pub fn range(self) -> RangeInclusive<f32> {
        match self {
            Automated::Volume(_) => VOLUME_RANGE,
            Automated::Pan(_) => as_values(Pan::RANGE),
            Automated::ReverbSend(_) => as_values(ReverbSend::RANGE),
            Automated::MasterVolume => as_values(MASTER_RANGE),
        }
    }

    pub fn track(self) -> Option<TrackId> {
        match self {
            Automated::Volume(track) | Automated::Pan(track) | Automated::ReverbSend(track) => Some(track),
            Automated::MasterVolume => None,
        }
    }
}

fn as_values<T: Copy + Into<f32>>(range: RangeInclusive<T>) -> RangeInclusive<f32> {
    (*range.start()).into()..=(*range.end()).into()
}

#[derive(Debug, Clone, PartialEq)]
pub enum CurveEdit {
    Add { tick: u64, value: f32 },
    Move { from_tick: u64, tick: u64, value: f32 },
    Delete { tick: u64 },
    Clear,
    Write { points: Vec<AutomationPoint> },
    Restore { points: Vec<AutomationPoint> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Curve {
    points: Vec<AutomationPoint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CurveRefusal {
    NotANumber,
    OutOfRange { tick: u64, of: Automated },
    PastReach { tick: u64 },
    PointExists { tick: u64 },
    NoPointAt { tick: u64 },
    OutOfOrder { tick: u64 },
    TooManyPoints,
}

impl std::fmt::Display for CurveRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CurveRefusal::NotANumber => f.write_str("a point's value must be a number"),
            CurveRefusal::OutOfRange { tick, of } => {
                let range = of.range();
                write!(f, "the point at tick {tick} is not from {} to {}", range.start(), range.end())
            }
            CurveRefusal::PastReach { tick } => {
                write!(f, "tick {tick} is past the last tick a point can be at, {MAX_AUTOMATION_TICK}")
            }
            CurveRefusal::PointExists { tick } => write!(f, "there is already a point at tick {tick}"),
            CurveRefusal::NoPointAt { tick } => write!(f, "there is no point at tick {tick}"),
            CurveRefusal::OutOfOrder { tick } => write!(f, "the point at tick {tick} is not after the one before it"),
            CurveRefusal::TooManyPoints => write!(f, "a curve holds at most {MAX_AUTOMATION_POINTS} points"),
        }
    }
}

impl std::error::Error for CurveRefusal {}

impl Curve {
    pub const EMPTY: Curve = Curve { points: Vec::new() };

    pub fn checked(points: Vec<AutomationPoint>, of: Automated) -> Result<Curve, CurveRefusal> {
        if points.len() > MAX_AUTOMATION_POINTS {
            return Err(CurveRefusal::TooManyPoints);
        }
        for point in &points {
            check_point(*point, of)?;
        }
        if let Some(pair) = points.windows(2).find(|pair| pair[1].tick <= pair[0].tick) {
            return Err(CurveRefusal::OutOfOrder { tick: pair[1].tick });
        }
        Ok(Curve { points })
    }

    pub fn points(&self) -> &[AutomationPoint] {
        &self.points
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn value_at(&self, tick: u64) -> Option<f32> {
        let after = self.points.partition_point(|point| point.tick <= tick);
        let at_or_before = after.checked_sub(1).map(|place| self.points[place]);
        match (at_or_before, self.points.get(after)) {
            (None, None) => None,
            (None, Some(first)) => Some(first.value),
            (Some(last), None) => Some(last.value),
            (Some(from), Some(to)) => Some(ramped(from, *to, tick)),
        }
    }

    pub fn edited(&self, edit: CurveEdit, of: Automated) -> Result<Curve, CurveRefusal> {
        match edit {
            CurveEdit::Add { tick, value } => self.with_point_added(AutomationPoint { tick, value }, of),
            CurveEdit::Move { from_tick, tick, value } => self.without_point(from_tick)?.with_point_added(AutomationPoint { tick, value }, of),
            CurveEdit::Delete { tick } => self.without_point(tick),
            CurveEdit::Clear => Ok(Curve::EMPTY),
            CurveEdit::Write { points } => self.written_over(Curve::checked(points, of)?, of),
            CurveEdit::Restore { points } => Curve::checked(points, of),
        }
    }

    fn written_over(&self, written: Curve, of: Automated) -> Result<Curve, CurveRefusal> {
        let (Some(first), Some(last)) = (written.points.first(), written.points.last()) else {
            return Ok(self.clone());
        };
        let before = self.points.iter().take_while(|point| point.tick < first.tick);
        let after = self.points.iter().skip_while(|point| point.tick <= last.tick);
        Curve::checked(before.chain(&written.points).chain(after).copied().collect(), of)
    }

    fn with_point_added(&self, point: AutomationPoint, of: Automated) -> Result<Curve, CurveRefusal> {
        let point = held_to(point, of)?;
        let place = self.place_for(point.tick)?;
        if self.points.len() >= MAX_AUTOMATION_POINTS {
            return Err(CurveRefusal::TooManyPoints);
        }
        let mut points = self.points.clone();
        points.insert(place, point);
        Ok(Curve { points })
    }

    fn without_point(&self, tick: u64) -> Result<Curve, CurveRefusal> {
        let place = self.place_of(tick).ok_or(CurveRefusal::NoPointAt { tick })?;
        let mut points = self.points.clone();
        points.remove(place);
        Ok(Curve { points })
    }

    fn at_tick(&self, tick: u64) -> Range<usize> {
        self.points.partition_point(|point| point.tick < tick)..self.points.partition_point(|point| point.tick <= tick)
    }

    fn place_of(&self, tick: u64) -> Option<usize> {
        let at = self.at_tick(tick);
        (!at.is_empty()).then_some(at.start)
    }

    fn place_for(&self, tick: u64) -> Result<usize, CurveRefusal> {
        let at = self.at_tick(tick);
        if at.is_empty() { Ok(at.start) } else { Err(CurveRefusal::PointExists { tick }) }
    }
}

fn ramped(from: AutomationPoint, to: AutomationPoint, tick: u64) -> f32 {
    let along = (tick - from.tick) as f64 / (to.tick - from.tick) as f64;
    (f64::from(from.value) + (f64::from(to.value) - f64::from(from.value)) * along) as f32
}

fn check_tick(tick: u64) -> Result<(), CurveRefusal> {
    if tick > MAX_AUTOMATION_TICK {
        return Err(CurveRefusal::PastReach { tick });
    }
    Ok(())
}

fn check_placeable(point: AutomationPoint) -> Result<(), CurveRefusal> {
    check_tick(point.tick)?;
    if point.value.is_nan() {
        return Err(CurveRefusal::NotANumber);
    }
    Ok(())
}

fn check_point(point: AutomationPoint, of: Automated) -> Result<(), CurveRefusal> {
    check_placeable(point)?;
    if !of.range().contains(&point.value) {
        return Err(CurveRefusal::OutOfRange { tick: point.tick, of });
    }
    Ok(())
}

fn held_to(point: AutomationPoint, of: Automated) -> Result<AutomationPoint, CurveRefusal> {
    check_placeable(point)?;
    let range = of.range();
    Ok(AutomationPoint { value: point.value.clamp(*range.start(), *range.end()), ..point })
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TrackAutomation {
    pub volume: Curve,
    pub pan: Curve,
    pub reverb_send: Curve,
}

impl Track {
    fn curve_for(&self, of: Automated) -> Option<&Curve> {
        match of {
            Automated::Volume(_) => Some(&self.automation.volume),
            Automated::Pan(_) => Some(&self.automation.pan),
            Automated::ReverbSend(_) => Some(&self.automation.reverb_send),
            Automated::MasterVolume => None,
        }
    }

    fn curve_for_mut(&mut self, of: Automated) -> Option<&mut Curve> {
        match of {
            Automated::Volume(_) => Some(&mut self.automation.volume),
            Automated::Pan(_) => Some(&mut self.automation.pan),
            Automated::ReverbSend(_) => Some(&mut self.automation.reverb_send),
            Automated::MasterVolume => None,
        }
    }
}

impl Project {
    pub fn curve(&self, of: Automated) -> Option<&Curve> {
        match of.track() {
            None => Some(&self.master_volume_curve),
            Some(track) => self.track_with(track)?.curve_for(of),
        }
    }

    fn curve_mut(&mut self, of: Automated) -> Result<&mut Curve, CommandError> {
        match of.track() {
            None => Ok(&mut self.master_volume_curve),
            Some(track) => self
                .tracks
                .iter_mut()
                .find(|t| t.id == track)
                .and_then(|t| t.curve_for_mut(of))
                .ok_or(CommandError::UnknownTrack(track)),
        }
    }

    pub(crate) fn edit_curve(&mut self, of: Automated, edit: CurveEdit) -> Result<Applied, CommandError> {
        let slot = self.curve_mut(of)?;
        let edited = slot.edited(edit, of).map_err(CommandError::Automation)?;
        let was = std::mem::replace(slot, edited);
        Ok((Vec::new(), Command::EditCurve { of, edit: CurveEdit::Restore { points: was.points } }))
    }

    pub(crate) fn curve_edit_changes_nothing(&self, of: Automated, edit: &CurveEdit) -> bool {
        self.curve(of).is_some_and(|curve| curve.edited(edit.clone(), of).is_ok_and(|edited| edited == *curve))
    }
}

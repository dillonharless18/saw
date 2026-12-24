use std::ops::{Range, RangeInclusive};

use crate::commands::Applied;
use crate::{BusId, Command, CommandError, EffectSlot, EffectSlotId, VOLUME_RANGE, MASTER_RANGE, MAX_TICKS, Pan, Project, SendAmount, StripKey, Track, TrackId};

pub const MAX_AUTOMATION_POINTS: usize = 10_000;

pub const MAX_AUTOMATION_TICK: u64 = MAX_TICKS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Automated {
    Volume(TrackId),
    Pan(TrackId),
    MasterVolume,
    Send { from: StripKey, to: BusId },
    Control { strip: StripKey, effect: EffectSlotId, control: ControlId },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ControlId(pub u32);

pub const KNOB_RANGE: RangeInclusive<f32> = 0.0..=1.0;

#[derive(Debug, Clone, PartialEq)]
pub struct KnobCurve {
    pub control: ControlId,
    pub curve: Curve,
}

impl Automated {
    pub fn range(self) -> RangeInclusive<f32> {
        match self {
            Automated::Volume(_) => VOLUME_RANGE,
            Automated::Pan(_) => as_values(Pan::RANGE),
            Automated::MasterVolume => as_values(MASTER_RANGE),
            Automated::Send { .. } => as_values(SendAmount::RANGE),
            Automated::Control { .. } => KNOB_RANGE,
        }
    }

    pub fn track(self) -> Option<TrackId> {
        match self {
            Automated::Volume(track) | Automated::Pan(track) => Some(track),
            Automated::MasterVolume => None,
            Automated::Send { from, .. } => from.track(),
            Automated::Control { strip, .. } => strip.track(),
        }
    }
}

fn as_values<T: Copy + Into<f32>>(range: RangeInclusive<T>) -> RangeInclusive<f32> {
    (*range.start()).into()..=(*range.end()).into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    First,
    Second,
}

impl Which {
    fn place_in(self, at: Range<usize>) -> Option<usize> {
        let place = match self {
            Which::First => at.start,
            Which::Second => at.start + 1,
        };
        (place < at.end).then_some(place)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CurveEdit {
    Add { tick: u64, value: f32 },
    Move { from_tick: u64, from_which: Which, tick: u64, value: f32 },
    MoveOnto { from_tick: u64, from_which: Which, onto_tick: u64, onto_which: Which, value: f32 },
    Delete { tick: u64, which: Which },
    MoveSeveral { points: Vec<(u64, Which)>, by_ticks: i64, by_value: f32 },
    DeleteSeveral { points: Vec<(u64, Which)> },
    Bend { tick: u64, which: Which, bend: f32 },
    MoveWithBend { from_tick: u64, from_which: Which, with: AutomationPoint },
    Clear,
    Write { points: Vec<AutomationPoint> },
    Restore { points: Vec<AutomationPoint> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value: f32,
    pub bend: f32,
}

pub const STRAIGHT: f32 = 0.0;

pub const BEND_RANGE: RangeInclusive<f32> = -1.0..=1.0;

const STEEPEST_POWER_OF_TWO: f64 = 3.0;

pub fn is_straight(bend: &f32) -> bool {
    *bend == STRAIGHT
}

impl AutomationPoint {
    pub const fn straight(tick: u64, value: f32) -> AutomationPoint {
        AutomationPoint { tick, value, bend: STRAIGHT }
    }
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
    BeforeTheStart,
    ThreeAtOnce { tick: u64 },
    NoPointAt { tick: u64, which: Which },
    NoRampAfter { tick: u64 },
    BendNotANumber,
    BendOutOfRange { tick: u64 },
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
            CurveRefusal::BeforeTheStart => f.write_str("a point can't move before the start of the song"),
            CurveRefusal::ThreeAtOnce { tick } => write!(f, "tick {tick} already holds two points, the most one moment can hold"),
            CurveRefusal::NoPointAt { tick, which: Which::First } => write!(f, "there is no point at tick {tick}"),
            CurveRefusal::NoPointAt { tick, which: Which::Second } => write!(f, "there is no second point at tick {tick}"),
            CurveRefusal::NoRampAfter { tick } => write!(f, "no ramp leaves the point at tick {tick}"),
            CurveRefusal::BendNotANumber => f.write_str("a ramp's bend must be a number"),
            CurveRefusal::BendOutOfRange { tick } => {
                write!(f, "the ramp leaving tick {tick} bends past {} to {}", BEND_RANGE.start(), BEND_RANGE.end())
            }
            CurveRefusal::OutOfOrder { tick } => write!(f, "the point at tick {tick} is before the one before it"),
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
        if let Some(pair) = points.windows(2).find(|pair| pair[1].tick < pair[0].tick) {
            return Err(CurveRefusal::OutOfOrder { tick: pair[1].tick });
        }
        if let Some(three) = points.windows(3).find(|three| three[0].tick == three[2].tick) {
            return Err(CurveRefusal::ThreeAtOnce { tick: three[0].tick });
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
        self.edited_as_asked(edit, of).map(Curve::straight_where_no_ramp_leaves)
    }

    fn straight_where_no_ramp_leaves(mut self) -> Curve {
        let last = self.points.len().saturating_sub(1);
        for place in 0..self.points.len() {
            let ramp_leaves = place < last && self.points[place + 1].tick > self.points[place].tick;
            if !ramp_leaves {
                self.points[place].bend = STRAIGHT;
            }
        }
        self
    }

    fn edited_as_asked(&self, edit: CurveEdit, of: Automated) -> Result<Curve, CurveRefusal> {
        match edit {
            CurveEdit::Add { tick, value } => self.with_point_added(AutomationPoint::straight(tick, value), Arriving::Last, of),
            CurveEdit::Move { from_tick, from_which, tick, value } => {
                let bend = self.point_at(from_tick, from_which)?.bend;
                self.moved(from_tick, from_which, AutomationPoint { tick, value, bend }, of)
            }
            CurveEdit::MoveWithBend { from_tick, from_which, with } => self.moved(from_tick, from_which, with, of),
            CurveEdit::MoveOnto { from_tick, from_which, onto_tick, onto_which, value } => {
                let arriving = Arriving::when_moved(from_tick, from_which, onto_tick);
                let bend = self.point_at(from_tick, from_which)?.bend;
                self.without_points(&[(from_tick, from_which), (onto_tick, onto_which)])?
                    .with_point_added(AutomationPoint { tick: onto_tick, value, bend }, arriving, of)
            }
            CurveEdit::Delete { tick, which } => self.without_point(tick, which),
            CurveEdit::MoveSeveral { points, by_ticks, by_value } => self.with_points_moved(&points, by_ticks, by_value, of),
            CurveEdit::DeleteSeveral { points } => self.without_points(&points),
            CurveEdit::Bend { tick, which, bend } => self.with_bend(tick, which, bend),
            CurveEdit::Clear => Ok(Curve::EMPTY),
            CurveEdit::Write { points } => self.written_over(Curve::checked(points, of)?, of),
            CurveEdit::Restore { points } => Curve::checked(points, of),
        }
    }

    fn moved(&self, from_tick: u64, from_which: Which, to: AutomationPoint, of: Automated) -> Result<Curve, CurveRefusal> {
        let arriving = Arriving::when_moved(from_tick, from_which, to.tick);
        self.without_point(from_tick, from_which)?.with_point_added(to, arriving, of)
    }

    fn written_over(&self, written: Curve, of: Automated) -> Result<Curve, CurveRefusal> {
        let (Some(first), Some(last)) = (written.points.first(), written.points.last()) else {
            return Ok(self.clone());
        };
        let before = self.points.iter().take_while(|point| point.tick < first.tick);
        let after = self.points.iter().skip_while(|point| point.tick <= last.tick);
        Curve::checked(before.chain(&written.points).chain(after).copied().collect(), of)
    }

    fn with_points_moved(&self, named: &[(u64, Which)], by_ticks: i64, by_value: f32, of: Automated) -> Result<Curve, CurveRefusal> {
        let mut moving = vec![false; self.points.len()];
        for place in self.places_of(named)? {
            moving[place] = true;
        }
        let arriving = Arrival::when_moved_by(by_ticks);
        let mut points = self
            .points
            .iter()
            .zip(moving)
            .map(|(&point, moves)| if moves { Ok((moved_by(point, by_ticks, by_value, of)?, arriving)) } else { Ok((point, Arrival::Staying)) })
            .collect::<Result<Vec<_>, CurveRefusal>>()?;
        points.sort_by_key(|&(point, arrival)| (point.tick, arrival));
        Curve::checked(points.into_iter().map(|(point, _)| point).collect(), of)
    }

    fn with_bend(&self, tick: u64, which: Which, bend: f32) -> Result<Curve, CurveRefusal> {
        if bend.is_nan() {
            return Err(CurveRefusal::BendNotANumber);
        }
        let place = self.place_of(tick, which)?;
        if !self.points.get(place + 1).is_some_and(|next| next.tick > tick) {
            return Err(CurveRefusal::NoRampAfter { tick });
        }
        let mut points = self.points.clone();
        points[place].bend = bend.clamp(*BEND_RANGE.start(), *BEND_RANGE.end());
        Ok(Curve { points })
    }

    fn point_at(&self, tick: u64, which: Which) -> Result<AutomationPoint, CurveRefusal> {
        Ok(self.points[self.place_of(tick, which)?])
    }

    fn with_point_added(&self, point: AutomationPoint, arriving: Arriving, of: Automated) -> Result<Curve, CurveRefusal> {
        let point = held_to(point, of)?;
        let place = self.place_for(point.tick, arriving)?;
        if self.points.len() >= MAX_AUTOMATION_POINTS {
            return Err(CurveRefusal::TooManyPoints);
        }
        let mut points = self.points.clone();
        points.insert(place, point);
        Ok(Curve { points })
    }

    fn without_point(&self, tick: u64, which: Which) -> Result<Curve, CurveRefusal> {
        self.without_points(&[(tick, which)])
    }

    fn without_points(&self, named: &[(u64, Which)]) -> Result<Curve, CurveRefusal> {
        let places = self.places_of(named)?;
        let mut points = self.points.clone();
        for place in places.into_iter().rev() {
            points.remove(place);
        }
        Ok(Curve { points })
    }

    fn places_of(&self, named: &[(u64, Which)]) -> Result<Vec<usize>, CurveRefusal> {
        let mut places = named.iter().map(|&(tick, which)| self.place_of(tick, which)).collect::<Result<Vec<_>, _>>()?;
        places.sort_unstable();
        places.dedup();
        Ok(places)
    }

    fn place_of(&self, tick: u64, which: Which) -> Result<usize, CurveRefusal> {
        which.place_in(self.at_tick(tick)).ok_or(CurveRefusal::NoPointAt { tick, which })
    }

    fn at_tick(&self, tick: u64) -> Range<usize> {
        self.points.partition_point(|point| point.tick < tick)..self.points.partition_point(|point| point.tick <= tick)
    }

    fn place_for(&self, tick: u64, arriving: Arriving) -> Result<usize, CurveRefusal> {
        let at = self.at_tick(tick);
        match (at.len(), arriving) {
            (0, _) => Ok(at.start),
            (1, Arriving::First) => Ok(at.start),
            (1, Arriving::Last) => Ok(at.end),
            _ => Err(CurveRefusal::ThreeAtOnce { tick }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arriving {
    First,
    Last,
}

impl Arriving {
    fn when_moved(from_tick: u64, from_which: Which, tick: u64) -> Arriving {
        match (from_tick.cmp(&tick), from_which) {
            (std::cmp::Ordering::Less, _) | (std::cmp::Ordering::Equal, Which::First) => Arriving::First,
            _ => Arriving::Last,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Arrival {
    FromTheLeft,
    Staying,
    FromTheRight,
}

impl Arrival {
    fn when_moved_by(by_ticks: i64) -> Arrival {
        match by_ticks.cmp(&0) {
            std::cmp::Ordering::Greater => Arrival::FromTheLeft,
            std::cmp::Ordering::Equal => Arrival::Staying,
            std::cmp::Ordering::Less => Arrival::FromTheRight,
        }
    }
}

fn moved_by(point: AutomationPoint, by_ticks: i64, by_value: f32, of: Automated) -> Result<AutomationPoint, CurveRefusal> {
    let tick = point.tick.checked_add_signed(by_ticks).ok_or(CurveRefusal::BeforeTheStart)?;
    held_to(AutomationPoint { tick, value: point.value + by_value, ..point }, of)
}

fn ramped(from: AutomationPoint, to: AutomationPoint, tick: u64) -> f32 {
    ramp_value(from.value, to.value, from.bend, (tick - from.tick) as f64 / (to.tick - from.tick) as f64)
}

pub fn ramp_value(from: f32, to: f32, bend: f32, along: f64) -> f32 {
    let (from, to) = (f64::from(from), f64::from(to));
    (from + (to - from) * bent(along, bend, to > from)) as f32
}

fn bent(along: f64, bend: f32, rising: bool) -> f64 {
    if bend == STRAIGHT {
        return along;
    }
    let power = (STEEPEST_POWER_OF_TWO * f64::from(bend.abs())).exp2();
    let fast_start = (bend > STRAIGHT) == rising;
    if fast_start { 1.0 - (1.0 - along).powf(power) } else { along.powf(power) }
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
    if point.bend.is_nan() {
        return Err(CurveRefusal::BendNotANumber);
    }
    if !BEND_RANGE.contains(&point.bend) {
        return Err(CurveRefusal::BendOutOfRange { tick: point.tick });
    }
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
}

impl Track {
    fn curve_for(&self, of: Automated) -> Option<&Curve> {
        match of {
            Automated::Volume(_) => Some(&self.automation.volume),
            Automated::Pan(_) => Some(&self.automation.pan),
            Automated::MasterVolume | Automated::Send { .. } | Automated::Control { .. } => None,
        }
    }

    fn curve_for_mut(&mut self, of: Automated) -> Option<&mut Curve> {
        match of {
            Automated::Volume(_) => Some(&mut self.automation.volume),
            Automated::Pan(_) => Some(&mut self.automation.pan),
            Automated::MasterVolume | Automated::Send { .. } | Automated::Control { .. } => None,
        }
    }
}

impl Project {
    pub fn curve(&self, of: Automated) -> Option<&Curve> {
        match of {
            Automated::MasterVolume => Some(&self.master_volume_curve),
            Automated::Volume(track) | Automated::Pan(track) => self.track_with(track)?.curve_for(of),
            Automated::Send { from, to } => self.strip(from)?.send_to(to).map(|send| &send.curve),
            Automated::Control { strip, effect, control } => Some(self.strip(strip)?.effect_slot(effect)?.curve_of(control)),
        }
    }

    fn held_curve(&mut self, of: Automated) -> Result<HeldCurve<'_>, CommandError> {
        match of {
            Automated::MasterVolume => Ok(HeldCurve::Setting(&mut self.master_volume_curve)),
            Automated::Volume(track) | Automated::Pan(track) => self
                .tracks
                .iter_mut()
                .find(|t| t.id == track)
                .and_then(|t| t.curve_for_mut(of))
                .map(HeldCurve::Setting)
                .ok_or(CommandError::UnknownTrack(track)),
            Automated::Send { from, to } => self.send_mut(from, to).map(|send| HeldCurve::Setting(&mut send.curve)),
            Automated::Control { strip, effect, control } => self.effect_slot_mut(strip, effect).map(|slot| HeldCurve::Knob(slot, control)),
        }
    }

    pub(crate) fn edit_curve(&mut self, of: Automated, edit: CurveEdit) -> Result<Applied, CommandError> {
        let mut held = self.held_curve(of)?;
        let edited = held.current().edited(edit, of).map_err(CommandError::Automation)?;
        held.check_room_for(&edited)?;
        let was = held.put(edited);
        Ok((Vec::new(), Command::EditCurve { of, edit: CurveEdit::Restore { points: was.points } }))
    }

    pub(crate) fn curve_edit_changes_nothing(&self, of: Automated, edit: &CurveEdit) -> bool {
        self.curve(of).is_some_and(|curve| curve.edited(edit.clone(), of).is_ok_and(|edited| edited == *curve))
    }

    fn effect_slot_mut(&mut self, strip: StripKey, effect: EffectSlotId) -> Result<&mut EffectSlot, CommandError> {
        let (_, on) = self.strip_mut(strip)?;
        on.effect_slots.iter_mut().find(|slot| slot.id == effect).ok_or(CommandError::NoEffectSlot { strip, slot: effect })
    }

    pub fn curves_of_effect(&self, strip: StripKey, place: usize) -> Vec<Automated> {
        let Some(slot) = self.strip(strip).and_then(|on| on.effect_slots.get(place)) else { return Vec::new() };
        slot.curves.iter().map(|knob| Automated::Control { strip, effect: slot.id, control: knob.control }).collect()
    }
}

enum HeldCurve<'p> {
    Setting(&'p mut Curve),
    Knob(&'p mut EffectSlot, ControlId),
}

impl HeldCurve<'_> {
    fn current(&self) -> &Curve {
        match self {
            HeldCurve::Setting(curve) => curve,
            HeldCurve::Knob(slot, control) => slot.curve_of(*control),
        }
    }

    fn check_room_for(&self, curve: &Curve) -> Result<(), CommandError> {
        match self {
            HeldCurve::Setting(_) => Ok(()),
            HeldCurve::Knob(slot, control) => slot.check_room_for_curve(*control, curve),
        }
    }

    fn put(&mut self, curve: Curve) -> Curve {
        match self {
            HeldCurve::Setting(held) => std::mem::replace(held, curve),
            HeldCurve::Knob(slot, control) => slot.replace_curve(*control, curve),
        }
    }
}

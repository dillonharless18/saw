use std::collections::HashSet;
use std::fmt;
use std::ops::RangeInclusive;

use crate::commands::Applied;
use crate::notation::quoted_name;
use crate::{BusId, Command, CommandError, Curve, Project, Strip, StripKey};

pub const LOUDEST_SEND: u8 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendAmount {
    percent: u8,
}

impl SendAmount {
    pub const RANGE: RangeInclusive<u8> = 0..=LOUDEST_SEND;

    pub fn of(percent: u8) -> Option<SendAmount> {
        Self::RANGE.contains(&percent).then_some(SendAmount { percent })
    }

    pub const fn percent(self) -> u8 {
        self.percent
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Send {
    pub bus: BusId,
    pub amount: SendAmount,
    pub curve: Curve,
}

impl Send {
    pub fn new(bus: BusId, amount: SendAmount) -> Send {
        Send { bus, amount, curve: Curve::default() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakenSend {
    pub strip: StripKey,
    pub place: usize,
    pub send: Send,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendRefusal {
    FromTheMaster,
    NoStrip(StripKey),
    NoBus(BusId),
    ToItself { bus: String },
    AlreadySends { from: String, to: String },
    MakesALoop { from: String, to: String, way_round: Vec<String> },
}

impl fmt::Display for SendRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SendRefusal::FromTheMaster => f.write_str("the master sends to no bus"),
            SendRefusal::NoStrip(strip) => write!(f, "there is no {strip}"),
            SendRefusal::NoBus(bus) => write!(f, "there is no bus {}", bus.0),
            SendRefusal::ToItself { bus } => write!(f, "the bus {} cannot send to itself", quoted_name(bus)),
            SendRefusal::AlreadySends { from, to } => write!(f, "{} already sends to {}", quoted_name(from), quoted_name(to)),
            SendRefusal::MakesALoop { from, to, way_round } => {
                let way: Vec<String> = way_round.iter().map(|name| quoted_name(name)).collect();
                write!(
                    f,
                    "a send from {} to {} would make a loop: {} already reaches {} through {}",
                    quoted_name(from),
                    quoted_name(to),
                    quoted_name(to),
                    quoted_name(from),
                    way.join(" → ")
                )
            }
        }
    }
}

impl Project {
    pub fn send_refusal(&self, from: StripKey, to: BusId) -> Option<SendRefusal> {
        if from == StripKey::Master {
            return Some(SendRefusal::FromTheMaster);
        }
        let Some((from_name, strip)) = self.strip_named(from) else { return Some(SendRefusal::NoStrip(from)) };
        let Some(to_bus) = self.bus_with(to) else { return Some(SendRefusal::NoBus(to)) };
        if from == StripKey::Bus(to) {
            return Some(SendRefusal::ToItself { bus: to_bus.name.clone() });
        }
        if strip.sends.iter().any(|send| send.bus == to) {
            return Some(SendRefusal::AlreadySends { from: from_name.to_string(), to: to_bus.name.clone() });
        }
        let StripKey::Bus(from_bus) = from else { return None };
        let way = self.way_by_sends(to, from_bus)?;
        Some(SendRefusal::MakesALoop { from: from_name.to_string(), to: to_bus.name.clone(), way_round: self.bus_names(&way) })
    }

    pub fn buses_it_may_send_to(&self, from: StripKey) -> Vec<BusId> {
        self.buses.iter().map(|bus| bus.id).filter(|bus| self.send_refusal(from, *bus).is_none()).collect()
    }

    pub(crate) fn buses_reached_by_sends_from(&self, start: impl IntoIterator<Item = BusId>) -> HashSet<BusId> {
        let mut reached = HashSet::new();
        let mut waiting: Vec<BusId> = start.into_iter().collect();
        while let Some(bus) = waiting.pop() {
            if reached.insert(bus) {
                waiting.extend(self.bus_with(bus).into_iter().flat_map(|b| b.strip.buses_sent_to()));
            }
        }
        reached
    }

    fn way_by_sends(&self, from: BusId, to: BusId) -> Option<Vec<BusId>> {
        let mut seen = HashSet::new();
        self.way_by_sends_avoiding(from, to, &mut seen)
    }

    fn way_by_sends_avoiding(&self, from: BusId, to: BusId, seen: &mut HashSet<BusId>) -> Option<Vec<BusId>> {
        if from == to {
            return Some(vec![to]);
        }
        if !seen.insert(from) {
            return None;
        }
        let sends = self.bus_with(from).map(|bus| bus.strip.sends.as_slice()).unwrap_or_default();
        sends.iter().find_map(|send| {
            let mut way = self.way_by_sends_avoiding(send.bus, to, seen)?;
            way.insert(0, from);
            Some(way)
        })
    }

    fn bus_names(&self, buses: &[BusId]) -> Vec<String> {
        buses.iter().filter_map(|bus| self.bus_with(*bus)).map(|bus| bus.name.clone()).collect()
    }

    pub(crate) fn add_send(&mut self, strip: StripKey, place: usize, bus: BusId, amount: u8) -> Result<Applied, CommandError> {
        if let Some(refusal) = self.send_refusal(strip, bus) {
            return Err(CommandError::SendRefused(refusal));
        }
        let amount = send_amount(amount)?;
        let (name, on) = self.strip_mut(strip)?;
        if place > on.sends.len() {
            return Err(CommandError::NoSendPlace { name: name.to_string(), place });
        }
        on.sends.insert(place, Send::new(bus, amount));
        Ok((Vec::new(), Command::RemoveSend { strip, bus }))
    }

    pub(crate) fn remove_send(&mut self, strip: StripKey, bus: BusId) -> Result<Applied, CommandError> {
        let place = self.send_place(strip, bus)?;
        let send = self.strip_mut(strip)?.1.sends.remove(place);
        Ok((Vec::new(), Command::RestoreSend { strip, place, send }))
    }

    pub(crate) fn restore_send(&mut self, strip: StripKey, place: usize, send: Send) -> Result<Applied, CommandError> {
        if let Some(refusal) = self.send_refusal(strip, send.bus) {
            return Err(CommandError::SendRefused(refusal));
        }
        let bus = send.bus;
        let (name, on) = self.strip_mut(strip)?;
        if place > on.sends.len() {
            return Err(CommandError::NoSendPlace { name: name.to_string(), place });
        }
        on.sends.insert(place, send);
        Ok((Vec::new(), Command::RemoveSend { strip, bus }))
    }

    pub(crate) fn send_mut(&mut self, strip: StripKey, bus: BusId) -> Result<&mut Send, CommandError> {
        let place = self.send_place(strip, bus)?;
        Ok(&mut self.strip_mut(strip)?.1.sends[place])
    }

    pub(crate) fn set_send(&mut self, strip: StripKey, bus: BusId, amount: u8) -> Result<Applied, CommandError> {
        let amount = send_amount(amount)?;
        let place = self.send_place(strip, bus)?;
        let was = std::mem::replace(&mut self.strip_mut(strip)?.1.sends[place].amount, amount);
        Ok((Vec::new(), Command::SetSend { strip, bus, amount: was.percent() }))
    }

    pub(crate) fn send_changes_nothing(&self, strip: StripKey, bus: BusId, amount: u8) -> bool {
        self.strip(strip).and_then(|on| on.send_to(bus)).is_some_and(|send| send.amount.percent() == amount)
    }

    pub(crate) fn sends_to_the_bus_taken(&mut self, bus: BusId) -> Vec<TakenSend> {
        let strips: Vec<StripKey> = self.tracks.iter().map(|t| StripKey::Track(t.id)).chain(self.buses.iter().map(|b| StripKey::Bus(b.id))).collect();
        strips
            .into_iter()
            .filter_map(|key| {
                let (_, strip) = self.strip_mut(key).ok()?;
                let place = strip.send_place(bus)?;
                Some(TakenSend { strip: key, place, send: strip.sends.remove(place) })
            })
            .collect()
    }

    pub(crate) fn check_sends_can_go_back(&self, sends: &[TakenSend]) -> Result<(), CommandError> {
        for taken in sends {
            let (name, strip) = self.strip_or_refusal(taken.strip)?;
            if taken.place > strip.sends.len() {
                return Err(CommandError::NoSendPlace { name: name.to_string(), place: taken.place });
            }
        }
        Ok(())
    }

    pub(crate) fn put_sends_back(&mut self, sends: Vec<TakenSend>) -> Result<(), CommandError> {
        for taken in sends {
            self.strip_mut(taken.strip)?.1.sends.insert(taken.place, taken.send);
        }
        Ok(())
    }

    pub(crate) fn all_sends_taken(&mut self) -> Vec<(StripKey, Vec<Send>)> {
        let tracks = self.tracks.iter_mut().map(|t| (StripKey::Track(t.id), std::mem::take(&mut t.strip.sends)));
        let buses = self.buses.iter_mut().map(|b| (StripKey::Bus(b.id), std::mem::take(&mut b.strip.sends)));
        tracks.chain(buses).collect()
    }

    pub(crate) fn sends_put_on_one_by_one(&mut self, all: Vec<(StripKey, Vec<Send>)>) -> Result<(), SendRefusal> {
        for (key, sends) in all {
            for send in sends {
                if let Some(refusal) = self.send_refusal(key, send.bus) {
                    return Err(refusal);
                }
                self.strip_mut(key).map_err(|_| SendRefusal::NoStrip(key))?.1.sends.push(send);
            }
        }
        Ok(())
    }

    fn send_place(&self, strip: StripKey, bus: BusId) -> Result<usize, CommandError> {
        let (name, on) = self.strip_or_refusal(strip)?;
        on.send_place(bus).ok_or_else(|| CommandError::NoSendTo {
            name: name.to_string(),
            bus: self.bus_with(bus).map_or_else(|| format!("bus {}", bus.0), |b| b.name.clone()),
        })
    }

    fn strip_or_refusal(&self, strip: StripKey) -> Result<(&str, &Strip), CommandError> {
        self.strip_named(strip).ok_or(CommandError::SendRefused(SendRefusal::NoStrip(strip)))
    }
}

impl Strip {
    pub fn buses_sent_to(&self) -> impl Iterator<Item = BusId> + '_ {
        self.sends.iter().map(|send| send.bus)
    }

    fn send_place(&self, bus: BusId) -> Option<usize> {
        self.buses_sent_to().position(|to| to == bus)
    }

    pub fn send_to(&self, bus: BusId) -> Option<&Send> {
        self.sends.iter().find(|send| send.bus == bus)
    }
}

fn send_amount(amount: u8) -> Result<SendAmount, CommandError> {
    SendAmount::of(amount).ok_or(CommandError::BadSendAmount { amount })
}

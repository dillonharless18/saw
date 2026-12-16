use crate::commands::Applied;
use crate::notation::quoted_name;
use crate::sends::TakenSend;
use crate::{Command, CommandError, Pan, Project, ReverbSend, Strip, StripKey, StripSetting, Track, TrackId, track_name};

pub const MAX_BUSES: usize = 64;

const BUS_WORD: &str = "Bus";

pub(crate) const MASTER_WORD: &str = "Master";

pub(crate) fn names_the_master(name: &str) -> bool {
    name.trim().eq_ignore_ascii_case(MASTER_WORD)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BusId(pub u32);

#[derive(Debug, Clone, PartialEq)]
pub struct Bus {
    pub id: BusId,
    pub name: String,
    pub strip: Strip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Output {
    #[default]
    Master,
    Bus(BusId),
}

impl Output {
    pub fn bus(self) -> Option<BusId> {
        match self {
            Output::Master => None,
            Output::Bus(bus) => Some(bus),
        }
    }
}

pub(crate) fn bad_bus_name_words(name: &str) -> String {
    if name.is_empty() {
        return "a bus needs a name".to_string();
    }
    if names_the_master(name) {
        return format!("the master strip is already called {}", quoted_name(MASTER_WORD));
    }
    format!("there is already a bus called {}", quoted_name(name))
}

impl Project {
    pub fn buses(&self) -> &[Bus] {
        &self.buses
    }

    pub fn bus_with(&self, id: BusId) -> Option<&Bus> {
        self.buses.iter().find(|bus| bus.id == id)
    }

    pub fn bus_called(&self, name: &str) -> Option<&Bus> {
        self.buses.iter().find(|bus| bus.name == name.trim())
    }

    pub fn first_free_bus_name(&self) -> String {
        let taken = |name: &str| self.buses.iter().any(|bus| bus.name == name);
        (1u32..).map(|n| format!("{BUS_WORD} {n}")).find(|name| !taken(name)).expect("there are more numbers than buses")
    }

    pub fn buses_kept_heard_by_a_solo(&self) -> Vec<BusId> {
        self.buses.iter().filter(|bus| !self.soloed_strips_keeping_heard(bus.id).is_empty()).map(|bus| bus.id).collect()
    }

    pub fn soloed_strips_keeping_heard(&self, bus: BusId) -> Vec<StripKey> {
        if self.bus_with(bus).is_none_or(|b| b.strip.soloed) {
            return Vec::new();
        }
        let reaches = |start: Vec<BusId>| self.buses_reached_by_sends_from(start).contains(&bus);
        let tracks = self.tracks.iter().filter(|t| t.strip.soloed && reaches(t.output.bus().into_iter().chain(t.strip.buses_sent_to()).collect())).map(|t| StripKey::Track(t.id));
        let buses = self.buses.iter().filter(|b| b.strip.soloed && reaches(b.strip.buses_sent_to().collect())).map(|b| StripKey::Bus(b.id));
        tracks.chain(buses).collect()
    }

    pub fn commands_making_a_bus_for(&self, tracks: &[TrackId]) -> Vec<Command> {
        let made = Output::Bus(BusId(self.next_id));
        let routed = tracks.iter().map(|&track| Command::RouteTrack { track, output: made });
        std::iter::once(Command::AddBus { name: self.first_free_bus_name() }).chain(routed).collect()
    }

    pub fn set_bus_setting(&mut self, bus: BusId, setting: StripSetting) -> Result<bool, CommandError> {
        let index = self.bus_index(bus)?;
        self.buses[index].strip.set(setting)
    }

    pub fn bus_of(&self, output: Output) -> Option<&Bus> {
        output.bus().and_then(|bus| self.bus_with(bus))
    }

    pub fn tracks_going_to(&self, bus: BusId) -> impl Iterator<Item = &Track> {
        self.tracks.iter().filter(move |t| t.output == Output::Bus(bus))
    }

    pub(crate) fn bus_soloed(&self, output: Output) -> bool {
        self.bus_of(output).is_some_and(|bus| bus.strip.soloed)
    }

    pub(crate) fn output_still_there(&self, output: Output) -> Output {
        match output.bus() {
            Some(bus) if self.bus_with(bus).is_none() => Output::Master,
            _ => output,
        }
    }

    fn bus_index(&self, bus: BusId) -> Result<usize, CommandError> {
        self.buses.iter().position(|b| b.id == bus).ok_or(CommandError::UnknownBus(bus))
    }

    fn usable_bus_name(&self, name: &str, renaming: Option<BusId>) -> Result<String, CommandError> {
        let wanted = track_name(name.trim());
        let taken = self.buses.iter().any(|bus| Some(bus.id) != renaming && bus.name == wanted);
        if wanted.is_empty() || taken {
            return Err(CommandError::BadBusName { name: wanted });
        }
        Ok(wanted)
    }

    fn new_bus_name(&self, name: &str, renaming: Option<BusId>) -> Result<String, CommandError> {
        let wanted = self.usable_bus_name(name, renaming)?;
        let unchanged = renaming.and_then(|bus| self.bus_with(bus)).is_some_and(|bus| bus.name == wanted);
        if names_the_master(&wanted) && !unchanged {
            return Err(CommandError::BadBusName { name: wanted });
        }
        Ok(wanted)
    }

    pub(crate) fn add_bus(&mut self, name: String) -> Result<Applied, CommandError> {
        if self.buses.len() >= MAX_BUSES {
            return Err(CommandError::TooManyBuses { max: MAX_BUSES });
        }
        let name = self.new_bus_name(&name, None)?;
        self.check_ids_left(1)?;
        let id = BusId(self.fresh_id());
        self.buses.push(Bus { id, name, strip: Strip::AT_REST });
        Ok((Vec::new(), Command::RemoveBus { bus: id }))
    }

    pub(crate) fn rename_bus(&mut self, bus: BusId, name: String) -> Result<Applied, CommandError> {
        let wanted = self.new_bus_name(&name, Some(bus))?;
        self.put_bus_name(bus, wanted)
    }

    pub(crate) fn restore_bus_name(&mut self, bus: BusId, name: String) -> Result<Applied, CommandError> {
        let wanted = self.usable_bus_name(&name, Some(bus))?;
        self.put_bus_name(bus, wanted)
    }

    fn put_bus_name(&mut self, bus: BusId, name: String) -> Result<Applied, CommandError> {
        let index = self.bus_index(bus)?;
        let was = std::mem::replace(&mut self.buses[index].name, name);
        Ok((Vec::new(), Command::RestoreBusName { bus, name: was }))
    }

    pub(crate) fn remove_bus(&mut self, bus: BusId) -> Result<Applied, CommandError> {
        let index = self.bus_index(bus)?;
        let removed = self.buses.remove(index);
        let routed = self.send_its_tracks_to_the_master(bus);
        let sends = self.sends_to_the_bus_taken(bus);
        Ok((Vec::new(), Command::RestoreBus { index, bus: removed, routed, sends }))
    }

    fn send_its_tracks_to_the_master(&mut self, bus: BusId) -> Vec<TrackId> {
        self.tracks
            .iter_mut()
            .filter(|t| t.output == Output::Bus(bus))
            .map(|t| {
                t.output = Output::Master;
                t.id
            })
            .collect()
    }

    pub(crate) fn restore_bus(&mut self, index: usize, bus: Bus, routed: Vec<TrackId>, sends: Vec<TakenSend>) -> Result<Applied, CommandError> {
        if index > self.buses.len() {
            return Err(CommandError::NoBusPlace { place: index, buses: self.buses.len() });
        }
        if self.buses.iter().any(|b| b.id == bus.id || b.name == bus.name) {
            return Err(CommandError::BusExists(bus.id));
        }
        if let Some(missing) = routed.iter().find(|track| self.track_with(**track).is_none()) {
            return Err(CommandError::UnknownTrack(*missing));
        }
        if let Some(missing) = bus.strip.sends.iter().find(|send| self.bus_with(send.bus).is_none()) {
            return Err(CommandError::UnknownBus(missing.bus));
        }
        self.check_sends_can_go_back(&sends)?;
        let id = bus.id;
        self.buses.insert(index, bus);
        self.put_sends_back(sends)?;
        for track in self.tracks.iter_mut().filter(|t| routed.contains(&t.id)) {
            track.output = Output::Bus(id);
        }
        Ok((Vec::new(), Command::RemoveBus { bus: id }))
    }

    pub(crate) fn route_track(&mut self, track: TrackId, output: Output) -> Result<Applied, CommandError> {
        let index = self.tracks.iter().position(|t| t.id == track).ok_or(CommandError::UnknownTrack(track))?;
        if let Some(bus) = output.bus() {
            self.bus_index(bus)?;
        }
        let was = std::mem::replace(&mut self.tracks[index].output, output);
        Ok((Vec::new(), Command::RouteTrack { track, output: was }))
    }

    pub(crate) fn set_bus_pan(&mut self, bus: BusId, pan: i8) -> Result<Applied, CommandError> {
        let index = self.bus_index(bus)?;
        let pan = Pan::of(pan).ok_or(CommandError::BadPan { pan })?;
        let was = std::mem::replace(&mut self.buses[index].strip.pan, pan);
        Ok((Vec::new(), Command::SetBusPan { bus, pan: was.towards_the_right() }))
    }

    pub(crate) fn set_bus_send(&mut self, bus: BusId, send: u8) -> Result<Applied, CommandError> {
        let index = self.bus_index(bus)?;
        let send = ReverbSend::of(send).ok_or(CommandError::BadSend { send })?;
        let was = std::mem::replace(&mut self.buses[index].strip.reverb_send, send);
        Ok((Vec::new(), Command::SetBusSend { bus, send: was.percent() }))
    }

    pub(crate) fn bus_command_changes_nothing(&self, command: &Command) -> bool {
        match command {
            Command::RenameBus { bus, name } | Command::RestoreBusName { bus, name } => self.bus_with(*bus).is_some_and(|b| b.name == track_name(name.trim())),
            Command::RouteTrack { track, output } => self.track_with(*track).is_some_and(|t| t.output == *output),
            Command::SetBusPan { bus, pan } => self.bus_with(*bus).is_some_and(|b| b.strip.pan.towards_the_right() == *pan),
            Command::SetBusSend { bus, send } => self.bus_with(*bus).is_some_and(|b| b.strip.reverb_send.percent() == *send),
            _ => false,
        }
    }
}

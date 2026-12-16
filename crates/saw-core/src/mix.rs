use std::ops::RangeInclusive;

use crate::{CommandError, Curve, Output, Project, Strip, StripSetting, Track, TrackId};

pub const REST_VOLUME: f32 = 1.0;
pub const MASTER_AT_REST: u8 = 100;

pub const VOLUME_RANGE: RangeInclusive<f32> = 0.0..=REST_VOLUME;
pub const MASTER_RANGE: RangeInclusive<u8> = 0..=MASTER_AT_REST;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrackSetting {
    Muted(bool),
    Soloed(bool),
    Volume(f32),
    ShownOnOthers(bool),
    ShowsOthers(bool),
    Folded(bool),
}

impl Track {
    pub(crate) fn volume_percent(&self) -> u8 {
        self.strip.volume_percent()
    }

    pub(crate) fn setting_like(&self, setting: TrackSetting) -> TrackSetting {
        match setting {
            TrackSetting::Muted(_) => TrackSetting::Muted(self.strip.muted),
            TrackSetting::Soloed(_) => TrackSetting::Soloed(self.strip.soloed),
            TrackSetting::Volume(_) => TrackSetting::Volume(self.strip.volume),
            TrackSetting::ShownOnOthers(_) => TrackSetting::ShownOnOthers(self.shown_on_others),
            TrackSetting::ShowsOthers(_) => TrackSetting::ShowsOthers(self.shows_others),
            TrackSetting::Folded(_) => TrackSetting::Folded(self.folded),
        }
    }

    fn heard_alone(&self) -> Track {
        Track { output: Output::Master, ..self.unsilenced() }
    }

    fn unsilenced(&self) -> Track {
        Track { strip: Strip { muted: false, soloed: false, ..self.strip.clone() }, ..self.clone() }
    }
}

impl Project {
    pub fn others_shown(&self) -> bool {
        self.others_shown
    }

    pub fn set_others_shown(&mut self, shown: bool) -> bool {
        set_reporting_change(&mut self.others_shown, shown)
    }

    pub fn clips_shown(&self) -> bool {
        self.clips_shown
    }

    pub fn set_clips_shown(&mut self, shown: bool) -> bool {
        set_reporting_change(&mut self.clips_shown, shown)
    }

    pub fn sound_menus(&self) -> bool {
        self.sound_menus
    }

    pub fn set_sound_menus(&mut self, shown: bool) -> bool {
        set_reporting_change(&mut self.sound_menus, shown)
    }

    pub fn set_track_setting(&mut self, track: TrackId, setting: TrackSetting) -> Result<bool, CommandError> {
        let track = self
            .tracks
            .iter_mut()
            .find(|t| t.id == track)
            .ok_or(CommandError::UnknownTrack(track))?;
        Ok(match setting {
            TrackSetting::Muted(muted) => track.strip.set(StripSetting::Muted(muted))?,
            TrackSetting::Soloed(soloed) => track.strip.set(StripSetting::Soloed(soloed))?,
            TrackSetting::Volume(volume) => track.strip.set(StripSetting::Volume(volume))?,
            TrackSetting::ShownOnOthers(shown) => set_reporting_change(&mut track.shown_on_others, shown),
            TrackSetting::ShowsOthers(shows) => set_reporting_change(&mut track.shows_others, shows),
            TrackSetting::Folded(folded) => set_reporting_change(&mut track.folded, folded),
        })
    }

    pub fn master_volume(&self) -> u8 {
        self.master_volume
    }

    pub fn master_level(&self) -> f32 {
        level_of_the_master(f32::from(self.master_volume))
    }

    pub(crate) fn replace_master_volume(&mut self, percent: u8) -> Result<u8, CommandError> {
        if !MASTER_RANGE.contains(&percent) {
            return Err(CommandError::BadMasterVolume);
        }
        Ok(std::mem::replace(&mut self.master_volume, percent))
    }

    pub fn any_soloed(&self) -> bool {
        self.tracks.iter().any(|t| t.strip.soloed) || self.buses.iter().any(|bus| bus.strip.soloed)
    }

    pub fn silent_tracks(&self) -> Vec<TrackId> {
        let any_soloed = self.any_soloed();
        self.tracks.iter().filter(|t| self.is_silent(t, any_soloed)).map(|t| t.id).collect()
    }

    fn is_silent(&self, track: &Track, any_soloed: bool) -> bool {
        is_silent(track, any_soloed, self.bus_soloed(track.output))
    }

    pub fn without_tracks(&self, left_out: &[TrackId]) -> Project {
        let tracks = self.tracks.iter().filter(|t| !left_out.contains(&t.id)).cloned().collect();
        Project { tracks, ..self.clone() }
    }

    pub fn with_no_track_muted_or_soloed(&self) -> Project {
        Project { tracks: self.tracks.iter().map(Track::unsilenced).collect(), ..self.clone() }
    }

    pub fn track_levels(&self) -> Vec<(TrackId, f32)> {
        let any_soloed = self.any_soloed();
        self.tracks
            .iter()
            .map(|t| {
                let level = if self.is_silent(t, any_soloed) { 0.0 } else { level_of_the_fader(t.strip.volume) };
                (t.id, level)
            })
            .collect()
    }

    pub fn volume_curve_heard(&self, track: TrackId) -> Option<&Curve> {
        let any_soloed = self.any_soloed();
        let track = self.track_with(track).filter(|t| !self.is_silent(t, any_soloed))?;
        Some(&track.automation.volume).filter(|curve| !curve.is_empty())
    }

    pub fn track_alone(&self, track: TrackId) -> Project {
        self.tracks_heard_alone(&[track])
    }

    pub fn tracks_heard_alone(&self, heard: &[TrackId]) -> Project {
        let tracks = self.tracks.iter().filter(|t| heard.contains(&t.id)).map(Track::heard_alone).collect();
        Project { tracks, buses: Vec::new(), ..self.clone() }
    }
}

pub(crate) fn set_reporting_change<T: PartialEq>(slot: &mut T, value: T) -> bool {
    let changed = *slot != value;
    *slot = value;
    changed
}

pub(crate) fn is_on_the_fader(volume: f32) -> bool {
    VOLUME_RANGE.contains(&volume)
}

fn is_silent(track: &Track, any_soloed: bool, its_bus_soloed: bool) -> bool {
    track.strip.muted || (any_soloed && !track.strip.soloed && !its_bus_soloed)
}

pub fn level_of_the_fader(volume: f32) -> f32 {
    (volume / REST_VOLUME).powi(2)
}

pub fn level_of_the_master(percent: f32) -> f32 {
    level_of_the_fader(percent / f32::from(MASTER_AT_REST) * REST_VOLUME)
}

#[cfg(test)]
mod tests {
    use super::{MASTER_AT_REST, REST_VOLUME, is_on_the_fader, is_silent, level_of_the_fader, level_of_the_master, set_reporting_change};
    use crate::{Sound, Strip, Track, TrackColour, TrackId, TrackKind};

    #[test]
    fn the_fader_runs_from_silent_to_rest_and_a_nan_is_nowhere_on_it() {
        assert!(is_on_the_fader(0.0));
        assert!(is_on_the_fader(REST_VOLUME));
        assert!(!is_on_the_fader(-0.0001));
        assert!(!is_on_the_fader(REST_VOLUME + 0.0001));
        assert!(!is_on_the_fader(f32::NAN));
    }

    #[test]
    fn the_level_rises_with_the_square_of_the_faders_position() {
        assert_eq!(level_of_the_fader(0.0), 0.0);
        assert_eq!(level_of_the_fader(0.5), 0.25);
        assert_eq!(level_of_the_fader(REST_VOLUME), 1.0);
    }

    #[test]
    fn the_masters_level_rises_with_the_square_of_its_percentage_as_a_tracks_does_with_its_fader() {
        assert_eq!(level_of_the_master(0.0), 0.0);
        assert_eq!(level_of_the_master(50.0), level_of_the_fader(0.5));
        assert_eq!(level_of_the_master(f32::from(MASTER_AT_REST)), 1.0);
    }

    #[test]
    fn the_model_is_told_the_faders_position_as_a_whole_percentage_with_rest_at_100() {
        let at = |volume| Track { strip: Strip { volume, ..Strip::AT_REST }, ..Track::new(TrackId(1), "Synth", TrackKind::Instrument(Sound::Synth), TrackColour::FIRST) }.volume_percent();

        assert_eq!(at(REST_VOLUME), 100);
        assert_eq!(at(0.5), 50);
        assert_eq!(at(0.333), 33);
        assert_eq!(at(0.0), 0);
    }

    #[test]
    fn setting_a_value_says_whether_it_was_different_from_the_one_there() {
        let mut slot = false;

        assert!(set_reporting_change(&mut slot, true));
        assert!(slot);
        assert!(!set_reporting_change(&mut slot, true));
    }

    #[test]
    fn a_track_is_silent_when_muted_or_when_another_is_soloed_and_neither_it_nor_its_bus_is() {
        let track = |muted, soloed| Track { strip: Strip { muted, soloed, ..Strip::AT_REST }, ..Track::new(TrackId(1), "Synth", TrackKind::Instrument(Sound::Synth), TrackColour::FIRST) };

        assert!(!is_silent(&track(false, false), false, false));
        assert!(is_silent(&track(true, false), false, false));
        assert!(is_silent(&track(false, false), true, false));
        assert!(!is_silent(&track(false, false), true, true));
        assert!(!is_silent(&track(false, true), true, false));
        assert!(is_silent(&track(true, true), true, false));
    }
}

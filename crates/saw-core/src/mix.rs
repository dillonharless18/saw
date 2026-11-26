//! A track's settings that are saved with the project but are not undo
//! steps: how it is heard (mute, solo, volume) and how its notes are shown
//! beside other tracks'. They are set directly, round the undo history, so
//! undo never silently unmutes a track.

use crate::{CommandError, Project, Track, TrackId};

/// Where a track's volume rests: the top of the fader, at which it plays
/// as written. A fader only turns a track down, so nothing it does can make
/// the tracks together louder than their notes were written (the engine has
/// no limiter yet to catch that).
pub const REST_VOLUME: f32 = 1.0;

/// One of a track's settings, with the value it is to have.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrackSetting {
    /// Silent, whatever else.
    Muted(bool),
    /// Heard alone: while any track is soloed, those that are not are silent.
    Soloed(bool),
    /// The fader's position, 0 (silent) to `REST_VOLUME` at its top.
    Volume(f32),
    /// Whether its notes are drawn behind the other tracks.
    ShownOnOthers(bool),
    /// Whether the other tracks' notes are drawn behind it.
    ShowsOthers(bool),
}

impl Track {
    /// The fader's position as a whole percentage of its travel, as the
    /// model is told it and sets it: 100 is `REST_VOLUME`, the top.
    pub(crate) fn volume_percent(&self) -> u8 {
        (self.volume / REST_VOLUME * 100.0).round() as u8
    }
}

impl Project {
    /// Whether any track's notes are drawn behind another's at all.
    pub fn others_shown(&self) -> bool {
        self.others_shown
    }

    /// Set whether any track's notes are drawn behind another's. Returns
    /// whether that changed anything. Not an undo step.
    pub fn set_others_shown(&mut self, shown: bool) -> bool {
        let changed = self.others_shown != shown;
        self.others_shown = shown;
        changed
    }

    /// Give `track` this setting. Returns whether that changed anything.
    /// Not an undo step.
    pub fn set_track_setting(&mut self, track: TrackId, setting: TrackSetting) -> Result<bool, CommandError> {
        let track = self
            .tracks
            .iter_mut()
            .find(|t| t.id == track)
            .ok_or(CommandError::UnknownTrack(track))?;
        Ok(match setting {
            TrackSetting::Muted(muted) => replaced(&mut track.muted, muted),
            TrackSetting::Soloed(soloed) => replaced(&mut track.soloed, soloed),
            TrackSetting::Volume(volume) => {
                if !is_on_the_fader(volume) {
                    return Err(CommandError::BadVolume);
                }
                replaced(&mut track.volume, volume)
            }
            TrackSetting::ShownOnOthers(shown) => replaced(&mut track.shown_on_others, shown),
            TrackSetting::ShowsOthers(shows) => replaced(&mut track.shows_others, shows),
        })
    }

    /// How loud each track plays, in the order of the list: 1 is as loud as
    /// it plays at rest, 0 is silent. A muted track is silent; while any
    /// track is soloed, so is every track that is not. Otherwise the level
    /// rises with the square of the fader's position, so that the lower half
    /// of the fader is not all near-silence.
    pub fn track_levels(&self) -> Vec<(TrackId, f32)> {
        let any_soloed = self.tracks.iter().any(|t| t.soloed);
        self.tracks
            .iter()
            .map(|t| {
                let level = if is_silent(t, any_soloed) { 0.0 } else { level_at(t.volume) };
                (t.id, level)
            })
            .collect()
    }
}

/// Put `value` in `slot`; whether it was different from what was there.
fn replaced<T: PartialEq>(slot: &mut T, value: T) -> bool {
    let changed = *slot != value;
    *slot = value;
    changed
}

fn is_on_the_fader(volume: f32) -> bool {
    (0.0..=REST_VOLUME).contains(&volume)
}

fn is_silent(track: &Track, any_soloed: bool) -> bool {
    track.muted || (any_soloed && !track.soloed)
}

fn level_at(volume: f32) -> f32 {
    (volume / REST_VOLUME).powi(2)
}

#[cfg(test)]
mod tests {
    use super::{REST_VOLUME, is_on_the_fader, is_silent, level_at};
    use crate::{Sound, Track, TrackId};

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
        assert_eq!(level_at(0.0), 0.0);
        assert_eq!(level_at(0.5), 0.25);
        assert_eq!(level_at(REST_VOLUME), 1.0);
    }

    #[test]
    fn a_track_is_silent_when_muted_or_when_another_is_soloed_and_it_is_not() {
        let track = |muted, soloed| Track { muted, soloed, ..Track::new(TrackId(1), "Synth", Sound::Synth) };

        assert!(!is_silent(&track(false, false), false));
        assert!(is_silent(&track(true, false), false));
        assert!(is_silent(&track(false, false), true));
        assert!(!is_silent(&track(false, true), true));
        assert!(is_silent(&track(true, true), true));
    }
}

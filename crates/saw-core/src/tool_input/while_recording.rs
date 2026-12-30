use super::{SettingsAsked, TrackChangeAsked};

pub const WAIT_WHILE_RECORDING: &str = "The user is recording. Say what you would do, and do it once they stop.";

pub fn refused_while(recording: bool) -> Result<(), String> {
    if recording { Err(WAIT_WHILE_RECORDING.to_string()) } else { Ok(()) }
}

pub fn refused_unless(only_mix: bool, recording: bool) -> Result<(), String> {
    refused_while(recording && !only_mix)
}

impl SettingsAsked {
    pub fn is_only_mix(&self) -> bool {
        let SettingsAsked {
            time_signature,
            length_bars,
            cycle_start_bar,
            cycle_end_bar,
            cycle_start_beat,
            cycle_end_beat,
            cycle_on,
            tempo_bpm,
            key,
            clear_key,
            master_volume: _,
        } = self;
        time_signature.is_none()
            && length_bars.is_none()
            && cycle_start_bar.is_none()
            && cycle_end_bar.is_none()
            && cycle_start_beat.is_none()
            && cycle_end_beat.is_none()
            && cycle_on.is_none()
            && tempo_bpm.is_none()
            && key.is_none()
            && !clear_key
    }
}

impl TrackChangeAsked {
    pub fn is_only_mix(&self) -> bool {
        matches!(
            self,
            TrackChangeAsked::SetPan { .. }
                | TrackChangeAsked::SetGlide { .. }
                | TrackChangeAsked::SetCurve { .. }
                | TrackChangeAsked::ChangePoint { .. }
                | TrackChangeAsked::AddBus { .. }
                | TrackChangeAsked::RenameBus { .. }
                | TrackChangeAsked::DeleteBus { .. }
                | TrackChangeAsked::Route { .. }
                | TrackChangeAsked::SetSend { .. }
                | TrackChangeAsked::RemoveSend { .. }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(changed: serde_json::Value) -> SettingsAsked {
        let mut asked = serde_json::json!({
            "lengthBars": null, "cycleStartBar": null, "cycleEndBar": null, "cycleStartBeat": null, "cycleEndBeat": null,
            "cycleOn": null, "tempoBpm": null, "key": null, "clearKey": false, "masterVolume": null
        });
        asked.as_object_mut().expect("an object").extend(changed.as_object().expect("an object").clone());
        serde_json::from_value(asked).expect("the page's words for set_project")
    }

    fn track_change(json: serde_json::Value) -> TrackChangeAsked {
        serde_json::from_value(json).expect("the page's words for change_track")
    }

    #[test]
    fn the_refusal_tells_the_asker_to_wait_and_say_what_it_would_do() {
        assert_eq!(refused_while(true), Err("The user is recording. Say what you would do, and do it once they stop.".to_string()));
        assert_eq!(refused_while(false), Ok(()));
    }

    #[test]
    fn only_a_change_to_the_mix_goes_ahead_while_recording() {
        assert_eq!(refused_unless(true, true), Ok(()));
        assert_eq!(refused_unless(false, true), Err(WAIT_WHILE_RECORDING.to_string()));
        assert_eq!(refused_unless(false, false), Ok(()));
    }

    #[test]
    fn set_project_is_only_mix_when_it_changes_nothing_but_the_master_volume() {
        assert!(settings(serde_json::json!({ "masterVolume": 80 })).is_only_mix());
        assert!(settings(serde_json::json!({})).is_only_mix());

        for moves_the_music in [
            serde_json::json!({ "tempoBpm": 100.0, "masterVolume": 80 }),
            serde_json::json!({ "lengthBars": 8 }),
            serde_json::json!({ "cycleStartBar": 1, "cycleEndBar": 2, "cycleStartBeat": 0, "cycleEndBeat": 0 }),
            serde_json::json!({ "cycleOn": false }),
            serde_json::json!({ "key": { "root": 0, "scale": "major" } }),
            serde_json::json!({ "clearKey": true }),
        ] {
            assert!(!settings(moves_the_music.clone()).is_only_mix(), "{moves_the_music}");
        }
    }

    #[test]
    fn change_track_is_only_mix_for_pan_glide_curves_buses_and_sends() {
        for mix in [
            serde_json::json!({ "type": "setPan", "track": "Synth", "pan": -20 }),
            serde_json::json!({ "type": "setGlide", "track": "Synth", "ms": 50 }),
            serde_json::json!({ "type": "setCurve", "track": "Synth", "setting": "volume", "to": "", "place": 0, "points": [{ "at": "1", "value": 0, "bend": 0 }] }),
            serde_json::json!({ "type": "changePoint", "track": "Synth", "setting": "send", "to": "Reverb", "place": 0, "points": [{ "at": "1", "value": 0, "bend": 0 }] }),
            serde_json::json!({ "type": "setCurve", "track": "Synth", "setting": "control", "to": "Cutoff", "place": 1, "points": [{ "at": "1", "value": "400 Hz", "bend": 0 }] }),
            serde_json::json!({ "type": "addBus", "name": "Drums" }),
            serde_json::json!({ "type": "renameBus", "bus": "Drums", "name": "Kit" }),
            serde_json::json!({ "type": "deleteBus", "bus": "Drums" }),
            serde_json::json!({ "type": "route", "track": "Synth", "to": "Drums" }),
            serde_json::json!({ "type": "setSend", "track": "Synth", "to": "Reverb", "amount": 20 }),
            serde_json::json!({ "type": "removeSend", "track": "Synth", "to": "Reverb" }),
        ] {
            assert!(track_change(mix.clone()).is_only_mix(), "{mix}");
        }
        for not_mix in [
            serde_json::json!({ "type": "add", "name": null, "sound": "pad" }),
            serde_json::json!({ "type": "duplicate", "track": "Synth", "name": null }),
            serde_json::json!({ "type": "rename", "track": "Synth", "name": "Lead" }),
            serde_json::json!({ "type": "delete", "track": "Synth" }),
            serde_json::json!({ "type": "setSound", "track": "Synth", "sound": "pad" }),
            serde_json::json!({ "type": "addEffect", "track": "Synth", "plugin": "au:aufx:lpas:appl" }),
            serde_json::json!({ "type": "removeEffect", "track": "Synth", "place": 0 }),
        ] {
            assert!(!track_change(not_mix.clone()).is_only_mix(), "{not_mix}");
        }
    }
}

use saw_core::tool_input::{SettingsAsked, TrackChangeAsked};

use crate::AppState;

pub(crate) const CLAUDE_WAITS: &str = "The user is recording. Say what you would do, and do it once they stop.";

pub(crate) fn refused_while(recording: bool) -> Result<(), String> {
    if recording { Err(CLAUDE_WAITS.to_string()) } else { Ok(()) }
}

pub(crate) fn settings_only_mix(settings: &SettingsAsked) -> bool {
    let SettingsAsked {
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
        reverb_size: _,
        reverb_mix: _,
    } = settings;
    let leaves_the_music = [length_bars, cycle_start_bar, cycle_end_bar, cycle_start_beat, cycle_end_beat].iter().all(|field| field.is_none());
    leaves_the_music && cycle_on.is_none() && tempo_bpm.is_none() && key.is_none() && !clear_key
}

pub(crate) fn track_change_only_mix(change: &TrackChangeAsked) -> bool {
    matches!(change, TrackChangeAsked::SetPan { .. } | TrackChangeAsked::SetSend { .. } | TrackChangeAsked::SetGlide { .. })
}

pub(crate) fn claude_waits(state: &AppState) -> Result<(), String> {
    refused_while(state.keys.recording().is_some())
}

pub(crate) fn claude_waits_unless(only_mix: bool, state: &AppState) -> Result<(), String> {
    if only_mix { Ok(()) } else { claude_waits(state) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(json: serde_json::Value) -> SettingsAsked {
        let nothing = serde_json::json!({
            "lengthBars": null, "cycleStartBar": null, "cycleEndBar": null, "cycleStartBeat": null, "cycleEndBeat": null,
            "cycleOn": null, "tempoBpm": null, "key": null, "clearKey": false, "masterVolume": null, "reverbSize": null, "reverbMix": null
        });
        let mut asked = nothing;
        asked.as_object_mut().expect("an object").extend(json.as_object().expect("an object").clone());
        serde_json::from_value(asked).expect("the page's words for set_project")
    }

    fn track_change(json: serde_json::Value) -> TrackChangeAsked {
        serde_json::from_value(json).expect("the page's words for change_track")
    }

    #[test]
    fn the_refusal_tells_claude_to_wait_and_say_what_it_would_do() {
        assert_eq!(refused_while(true), Err("The user is recording. Say what you would do, and do it once they stop.".to_string()));
        assert_eq!(refused_while(false), Ok(()));
    }

    #[test]
    fn set_project_is_only_mix_when_it_changes_nothing_but_the_master_volume_and_the_reverb() {
        assert!(settings_only_mix(&settings(serde_json::json!({ "masterVolume": 80, "reverbSize": 30, "reverbMix": 20 }))));
        assert!(settings_only_mix(&settings(serde_json::json!({}))));

        for moves_the_music in [
            serde_json::json!({ "tempoBpm": 100.0, "masterVolume": 80 }),
            serde_json::json!({ "lengthBars": 8 }),
            serde_json::json!({ "cycleStartBar": 1, "cycleEndBar": 2, "cycleStartBeat": 0, "cycleEndBeat": 0 }),
            serde_json::json!({ "cycleOn": false }),
            serde_json::json!({ "key": { "root": 0, "scale": "major" } }),
            serde_json::json!({ "clearKey": true }),
        ] {
            assert!(!settings_only_mix(&settings(moves_the_music.clone())), "{moves_the_music}");
        }
    }

    #[test]
    fn change_track_is_only_mix_for_pan_send_and_glide() {
        for mix in [
            serde_json::json!({ "type": "setPan", "track": "Synth", "pan": -20 }),
            serde_json::json!({ "type": "setSend", "track": "Synth", "send": 40 }),
            serde_json::json!({ "type": "setGlide", "track": "Synth", "ms": 50 }),
        ] {
            assert!(track_change_only_mix(&track_change(mix.clone())), "{mix}");
        }
        for not_mix in [
            serde_json::json!({ "type": "add", "name": null, "sound": "pad" }),
            serde_json::json!({ "type": "duplicate", "track": "Synth", "name": null }),
            serde_json::json!({ "type": "rename", "track": "Synth", "name": "Lead" }),
            serde_json::json!({ "type": "delete", "track": "Synth" }),
            serde_json::json!({ "type": "setSound", "track": "Synth", "sound": "pad" }),
        ] {
            assert!(!track_change_only_mix(&track_change(not_mix.clone())), "{not_mix}");
        }
    }
}

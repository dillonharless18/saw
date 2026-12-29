use saw_core::{Bus, Project, StripKey, Track};

use crate::kept_helper::{News, NotStarted};
use crate::track_of;
use crate::what_helpers_share::{ANSWER_ITS_WINDOW, HelperAt};

pub struct HeldOn {
    kind: &'static str,
    called: String,
    when_stopped: &'static str,
    without_it: &'static str,
}

impl HeldOn {
    pub fn instrument(track: &Track) -> Self {
        HeldOn { kind: "plugin", called: format!("“{}”", track.name), when_stopped: "so that track is silent", without_it: "so that track is silent" }
    }

    pub fn effect_on_track(track: &Track) -> Self {
        HeldOn { kind: "effect", called: format!("“{}”", track.name), when_stopped: "so that track is silent", without_it: "so the track plays without it" }
    }

    pub fn effect_on_bus(bus: &Bus) -> Self {
        HeldOn { kind: "effect", called: format!("“{}”", bus.name), when_stopped: "so that bus is silent", without_it: "so the bus plays without it" }
    }

    pub fn effect_on_master() -> Self {
        HeldOn { kind: "effect", called: "Master".to_string(), when_stopped: "so nothing is heard", without_it: "so everything plays without it" }
    }
}

pub fn held_on(project: &Project, at: HelperAt) -> Option<HeldOn> {
    match at {
        HelperAt::Instrument(track) => track_of(project, track).filter(|track| track.instrument.is_some()).map(HeldOn::instrument),
        HelperAt::Effect(StripKey::Track(track), _) => track_of(project, track).map(HeldOn::effect_on_track),
        HelperAt::Effect(StripKey::Bus(bus), _) => project.bus_with(bus).map(HeldOn::effect_on_bus),
        HelperAt::Effect(StripKey::Master, _) => Some(HeldOn::effect_on_master()),
    }
}

pub fn stopped_notice(name: &str, on: &HeldOn) -> String {
    format!("The {} “{name}” on {} stopped, {}. Restart it to hear it again.", on.kind, on.called, on.when_stopped)
}

pub fn contents_not_held_notice(name: &str, on: &HeldOn) -> String {
    format!("The {} “{name}” on {} opened without its saved settings. SAW has kept them in the song: restart the {} to try again.", on.kind, on.called, on.kind)
}

pub fn not_started_notice(name: &str, on: &HeldOn, why: &NotStarted) -> String {
    match why {
        NotStarted::TookTooLong => format!("The {} “{name}” on {} took too long to start, {}. {ANSWER_ITS_WINDOW}", on.kind, on.called, on.without_it),
        NotStarted::Failed(why) => format!(
            "The {} “{name}” on {} is missing or could not start ({why}), {}. Its settings are kept for when it can start. Restart it to try again.",
            on.kind, on.called, on.without_it
        ),
    }
}

pub fn notice(name: &str, on: &HeldOn, news: &News) -> String {
    match news {
        News::Stopped => stopped_notice(name, on),
        News::NotStarted(why) => not_started_notice(name, on, why),
        News::ContentsNotHeld => contents_not_held_notice(name, on),
    }
}

#[cfg(test)]
mod tests {
    use saw_core::{Command, Project, Session, Sound, TimeSignature, Track};

    use super::{HeldOn, contents_not_held_notice, not_started_notice, stopped_notice};
    use crate::kept_helper::NotStarted;

    fn strings() -> Track {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let id = project.add_track_playing("Strings", Sound::Synth);
        project.tracks().iter().find(|t| t.id == id).cloned().expect("the track just added")
    }

    #[test]
    fn the_notice_names_the_effect_that_stopped_and_its_track() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let id = project.add_track_playing("Strings", Sound::Synth);
        let track = project.tracks().iter().find(|t| t.id == id).expect("the track just added");
        assert_eq!(stopped_notice("AULowpass", &HeldOn::effect_on_track(track)), "The effect “AULowpass” on “Strings” stopped, so that track is silent. Restart it to hear it again.");
        assert_eq!(
            not_started_notice("AULowpass", &HeldOn::effect_on_track(track), &NotStarted::Failed("no such plugin".to_string())),
            "The effect “AULowpass” on “Strings” is missing or could not start (no such plugin), so the track plays without it. Its settings are kept for when it can start. Restart it to try again."
        );
        assert_eq!(
            not_started_notice("AULowpass", &HeldOn::effect_on_track(track), &NotStarted::TookTooLong),
            "The effect “AULowpass” on “Strings” took too long to start, so the track plays without it. A plugin that shows a window of its own while it loads, such as an update prompt, waits for your answer there. Restart it, then answer that window. Its settings are kept."
        );
    }

    #[test]
    fn the_notice_of_an_effects_contents_not_held_names_it_and_its_strip_and_says_they_are_kept() {
        assert_eq!(
            contents_not_held_notice("Valhalla", &HeldOn::effect_on_master()),
            "The effect “Valhalla” on Master opened without its saved settings. SAW has kept them in the song: restart the effect to try again."
        );
    }

    #[test]
    fn the_notice_for_a_master_effect_says_what_is_heard_without_it() {
        assert_eq!(stopped_notice("AULowpass", &HeldOn::effect_on_master()), "The effect “AULowpass” on Master stopped, so nothing is heard. Restart it to hear it again.");
        assert_eq!(
            not_started_notice("AULowpass", &HeldOn::effect_on_master(), &NotStarted::Failed("no such plugin".to_string())),
            "The effect “AULowpass” on Master is missing or could not start (no such plugin), so everything plays without it. Its settings are kept for when it can start. Restart it to try again."
        );
        assert_eq!(
            not_started_notice("AULowpass", &HeldOn::effect_on_master(), &NotStarted::TookTooLong),
            "The effect “AULowpass” on Master took too long to start, so everything plays without it. A plugin that shows a window of its own while it loads, such as an update prompt, waits for your answer there. Restart it, then answer that window. Its settings are kept."
        );
    }

    #[test]
    fn the_notice_for_a_bus_effect_names_the_bus_and_says_it_is_silent_or_plays_without_it() {
        let mut session = Session::new(Project::new(120.0, TimeSignature::new(4, 4)));
        session.edit(vec![Command::AddBus { name: "Drums".to_string() }]).expect("the bus is made");
        let bus = &session.project().buses()[0];

        assert_eq!(stopped_notice("AULowpass", &HeldOn::effect_on_bus(bus)), "The effect “AULowpass” on “Drums” stopped, so that bus is silent. Restart it to hear it again.");
        assert_eq!(
            not_started_notice("AULowpass", &HeldOn::effect_on_bus(bus), &NotStarted::Failed("no such plugin".to_string())),
            "The effect “AULowpass” on “Drums” is missing or could not start (no such plugin), so the bus plays without it. Its settings are kept for when it can start. Restart it to try again."
        );
    }

    #[test]
    fn the_notice_of_contents_not_held_names_the_plugin_and_its_track_and_says_they_are_kept() {
        assert_eq!(
            contents_not_held_notice("Synthesizer V", &HeldOn::instrument(&strings())),
            "The plugin “Synthesizer V” on “Strings” opened without its saved settings. SAW has kept them in the song: restart the plugin to try again."
        );
    }

    #[test]
    fn the_notice_names_the_plugin_that_stopped_and_its_track() {
        assert_eq!(
            stopped_notice("fake:tone", &HeldOn::instrument(&strings())),
            "The plugin “fake:tone” on “Strings” stopped, so that track is silent. Restart it to hear it again."
        );
    }

    #[test]
    fn the_notice_of_a_plugin_that_could_not_start_says_why_that_its_track_is_silent_and_its_settings_are_kept() {
        assert_eq!(
            not_started_notice("fake:tone", &HeldOn::instrument(&strings()), &NotStarted::Failed("no such plugin".to_string())),
            "The plugin “fake:tone” on “Strings” is missing or could not start (no such plugin), so that track is silent. Its settings are kept for when it can start. Restart it to try again."
        );
    }

    #[test]
    fn the_notice_of_a_plugin_that_took_too_long_to_start_says_so_and_that_a_window_of_its_own_may_wait_for_an_answer() {
        assert_eq!(
            not_started_notice("VOCALOID", &HeldOn::instrument(&strings()), &NotStarted::TookTooLong),
            "The plugin “VOCALOID” on “Strings” took too long to start, so that track is silent. A plugin that shows a window of its own while it loads, such as an update prompt, waits for your answer there. Restart it, then answer that window. Its settings are kept."
        );
    }
}

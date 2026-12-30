use std::io;

use saw_core::{Bus, Command, PluginRef, Project, StripKey, Track, TrackId};
use saw_plugin_host::{Found, Parameter, Pressed};

use crate::kept_effect::KeptEffect;
use crate::kept_helper::{Answered, Edits, KeptHelper, LatencyAndTail, Lent, Look, News, NotStarted, Restating, Taken, ToRestate};
use crate::plugin_scan::name_of;
use crate::track_of;
use crate::what_helpers_share::{ANSWER_ITS_WINDOW, HelperAt, KnobGrabbed, PluginNotice, setting_the_effect};

struct HeldOn {
    kind: &'static str,
    called: String,
    when_stopped: &'static str,
    without_it: &'static str,
}

impl HeldOn {
    fn instrument(track: &Track) -> Self {
        HeldOn { kind: "plugin", called: format!("“{}”", track.name), when_stopped: "so that track is silent", without_it: "so that track is silent" }
    }

    fn effect_on_track(track: &Track) -> Self {
        HeldOn { kind: "effect", called: format!("“{}”", track.name), when_stopped: "so that track is silent", without_it: "so the track plays without it" }
    }

    fn effect_on_bus(bus: &Bus) -> Self {
        HeldOn { kind: "effect", called: format!("“{}”", bus.name), when_stopped: "so that bus is silent", without_it: "so the bus plays without it" }
    }

    fn effect_on_master() -> Self {
        HeldOn { kind: "effect", called: "Master".to_string(), when_stopped: "so nothing is heard", without_it: "so everything plays without it" }
    }
}

fn held_on(project: &Project, at: HelperAt) -> Option<HeldOn> {
    match at {
        HelperAt::Instrument(track) => track_of(project, track).filter(|track| track.instrument.is_some()).map(HeldOn::instrument),
        HelperAt::Effect(StripKey::Track(track), _) => track_of(project, track).map(HeldOn::effect_on_track),
        HelperAt::Effect(StripKey::Bus(bus), _) => project.bus_with(bus).map(HeldOn::effect_on_bus),
        HelperAt::Effect(StripKey::Master, _) => Some(HeldOn::effect_on_master()),
    }
}

fn stopped_notice(name: &str, on: &HeldOn) -> String {
    format!("The {} “{name}” on {} stopped, {}. Restart it to hear it again.", on.kind, on.called, on.when_stopped)
}

fn contents_not_held_notice(name: &str, on: &HeldOn) -> String {
    format!("The {} “{name}” on {} opened without its saved settings. SAW has kept them in the song: restart the {} to try again.", on.kind, on.called, on.kind)
}

fn not_started_notice(name: &str, on: &HeldOn, why: &NotStarted) -> String {
    match why {
        NotStarted::TookTooLong => format!("The {} “{name}” on {} took too long to start, {}. {ANSWER_ITS_WINDOW}", on.kind, on.called, on.without_it),
        NotStarted::Failed(why) => format!(
            "The {} “{name}” on {} is missing or could not start ({why}), {}. Its settings are kept for when it can start. Restart it to try again.",
            on.kind, on.called, on.without_it
        ),
    }
}

fn notice(name: &str, on: &HeldOn, news: &News) -> String {
    match news {
        News::Stopped => stopped_notice(name, on),
        News::NotStarted(why) => not_started_notice(name, on, why),
        News::ContentsNotHeld => contents_not_held_notice(name, on),
    }
}

pub fn recorded_at(at: HelperAt) -> impl Fn(PluginRef) -> Command {
    move |plugin| match at {
        HelperAt::Instrument(track) => Command::SetTrackInstrument { track, instrument: Some(plugin) },
        HelperAt::Effect(strip, place) => setting_the_effect(strip, place, plugin),
    }
}

pub enum KeptPlugin {
    Instrument(KeptHelper<LatencyAndTail>),
    Effect(KeptEffect),
}

macro_rules! either {
    ($kept:expr, $plugin:ident => $answer:expr) => {
        match $kept {
            KeptPlugin::Instrument($plugin) => $answer,
            KeptPlugin::Effect($plugin) => $answer,
        }
    };
}

impl KeptPlugin {
    pub fn plugin(&self) -> &PluginRef {
        either!(self, kept => kept.plugin())
    }

    pub fn heading_for(&self) -> &PluginRef {
        either!(self, kept => kept.heading_for())
    }

    pub fn is_lent(&self) -> bool {
        either!(self, kept => kept.is_lent())
    }

    pub fn is_not_started(&self) -> bool {
        either!(self, kept => kept.is_not_started())
    }

    fn took_too_long(&self) -> bool {
        either!(self, kept => kept.took_too_long())
    }

    fn has_stopped(&mut self) -> bool {
        either!(self, kept => kept.has_stopped())
    }

    pub fn is_down(&mut self) -> bool {
        either!(self, kept => kept.is_down())
    }

    pub fn wants_a_restart(&mut self) -> bool {
        either!(self, kept => kept.wants_a_restart())
    }

    fn wants_reading(&mut self) -> bool {
        either!(self, kept => kept.wants_reading())
    }

    pub fn lend(&mut self) -> io::Result<Lent> {
        either!(self, kept => kept.lend())
    }

    fn lent_as(&self, lent: &Lent) -> bool {
        either!(self, kept => kept.lent_as(lent))
    }

    fn back(&mut self, lent: Lent, answered: Answered) -> Taken {
        either!(self, kept => kept.back(lent, answered))
    }

    fn edits_seen(&mut self, look: Look) -> Edits {
        either!(self, kept => kept.edits_seen(look))
    }

    fn keys(&mut self) -> Vec<Pressed> {
        either!(self, kept => kept.keys())
    }

    fn knobs_grabbed(&mut self) -> Vec<u32> {
        either!(self, kept => kept.knobs_grabbed())
    }

    fn controls_known(&mut self) -> Option<Vec<Parameter>> {
        either!(self, kept => kept.controls_known())
    }

    pub fn controls(&mut self) -> io::Result<Vec<Parameter>> {
        either!(self, kept => kept.controls())
    }

    fn left_for_another_song(&mut self) {
        either!(self, kept => kept.left_for_another_song())
    }

    pub fn state_in_doubt(&self) -> bool {
        either!(self, kept => kept.state_in_doubt())
    }

    fn untold(&mut self) -> Option<(&PluginRef, News<'_>)> {
        either!(self, kept => kept.untold())
    }

    pub fn lent_to_restate(&mut self, wanted: &PluginRef) -> ToRestate {
        either!(self, kept => kept.lent_to_restate(wanted))
    }

    pub fn lent_to_open_its_window(&mut self) -> io::Result<Lent> {
        either!(self, kept => kept.lent_to_open_its_window())
    }
}

fn reported_changed_by(taken: &Taken) -> bool {
    match taken {
        Taken::Set(Ok(set)) => set.edits.reported_changed,
        Taken::Restated(restating) => *restating == Restating::Refused,
        Taken::Set(Err(_)) | Taken::Nothing => false,
    }
}

struct Kept {
    at: HelperAt,
    plugin: KeptPlugin,
    reported_changed: bool,
}

#[derive(Default)]
pub struct KeptHelpers {
    kept: Vec<Kept>,
}

impl KeptHelpers {
    pub fn keep(&mut self, at: HelperAt, plugin: KeptPlugin) {
        self.kept.retain(|kept| kept.at != at);
        let place = match at {
            HelperAt::Instrument(_) => self.kept.iter().position(|kept| matches!(kept.at, HelperAt::Effect(..))).unwrap_or(self.kept.len()),
            HelperAt::Effect(..) => self.kept.len(),
        };
        self.kept.insert(place, Kept { at, plugin, reported_changed: false });
    }

    pub fn taken_off(&mut self, at: HelperAt) -> Option<KeptPlugin> {
        let place = self.kept.iter().position(|kept| kept.at == at)?;
        Some(self.kept.remove(place).plugin)
    }

    pub fn at(&mut self, at: HelperAt) -> Option<&mut KeptPlugin> {
        self.kept.iter_mut().find(|kept| kept.at == at).map(|kept| &mut kept.plugin)
    }

    pub fn instrument(&mut self, track: TrackId) -> Option<&mut KeptHelper<LatencyAndTail>> {
        match self.at(HelperAt::Instrument(track))? {
            KeptPlugin::Instrument(kept) => Some(kept),
            KeptPlugin::Effect(_) => None,
        }
    }

    pub fn effect(&mut self, strip: StripKey, place: usize) -> Option<&mut KeptEffect> {
        match self.at(HelperAt::Effect(strip, place))? {
            KeptPlugin::Effect(kept) => Some(kept),
            KeptPlugin::Instrument(_) => None,
        }
    }

    pub fn edits_left_by(&mut self, at: HelperAt, id: &str) -> Vec<PluginRef> {
        self.at(at).filter(|kept| kept.plugin().id == id).map_or_else(Vec::new, |kept| kept.edits_seen(Look::ByTheWatcher).plugins)
    }

    pub fn reported_changed(&self, at: HelperAt) -> bool {
        self.kept.iter().any(|kept| kept.at == at && kept.reported_changed)
    }

    pub fn on(&self, strip: StripKey) -> impl Iterator<Item = &KeptPlugin> {
        self.kept.iter().filter(move |kept| kept.at.is_an_effect_on(strip)).map(|kept| &kept.plugin)
    }

    pub fn on_mut(&mut self, strip: StripKey) -> impl Iterator<Item = &mut KeptPlugin> {
        self.kept.iter_mut().filter(move |kept| kept.at.is_an_effect_on(strip)).map(|kept| &mut kept.plugin)
    }

    pub fn reported_changed_on(&self, strip: StripKey) -> bool {
        self.kept.iter().any(|kept| kept.reported_changed && kept.at.is_an_effect_on(strip))
    }

    pub fn taken_off_the_strip(&mut self, strip: StripKey) -> Vec<KeptPlugin> {
        let (off, kept): (Vec<Kept>, Vec<Kept>) = std::mem::take(&mut self.kept).into_iter().partition(|kept| kept.at.is_an_effect_on(strip));
        self.kept = kept;
        off.into_iter().map(|kept| kept.plugin).collect()
    }

    pub fn instruments(&self) -> impl Iterator<Item = (TrackId, &KeptPlugin)> {
        self.kept.iter().filter_map(|kept| match kept.at {
            HelperAt::Instrument(track) => Some((track, &kept.plugin)),
            HelperAt::Effect(..) => None,
        })
    }

    fn where_it(&self, is: impl Fn(&Kept) -> bool) -> Vec<HelperAt> {
        self.kept.iter().filter(|kept| is(kept)).map(|kept| kept.at).collect()
    }

    pub fn lent(&self) -> Vec<HelperAt> {
        self.where_it(|kept| kept.plugin.is_lent())
    }

    pub fn missing(&self) -> Vec<HelperAt> {
        self.where_it(|kept| kept.plugin.is_not_started())
    }

    pub fn slow_to_start(&self) -> Vec<HelperAt> {
        self.where_it(|kept| kept.plugin.is_not_started() && kept.plugin.took_too_long())
    }

    pub fn reported_changed_at(&self) -> Vec<HelperAt> {
        self.where_it(|kept| kept.reported_changed)
    }

    pub fn in_doubt(&self) -> Vec<HelperAt> {
        self.where_it(|kept| kept.plugin.state_in_doubt())
    }

    pub fn stopped(&mut self) -> Vec<HelperAt> {
        self.kept.iter_mut().filter_map(|kept| kept.plugin.has_stopped().then_some(kept.at)).collect()
    }

    pub fn any_lent(&self) -> bool {
        self.kept.iter().any(|kept| kept.plugin.is_lent())
    }

    pub fn lent_out(&self, lent: &Lent) -> bool {
        self.kept.iter().any(|kept| kept.plugin.lent_as(lent))
    }

    pub fn given_back(&mut self, lent: Lent, answered: Answered) -> Option<(HelperAt, Taken)> {
        let kept = self.kept.iter_mut().find(|kept| kept.plugin.lent_as(&lent))?;
        let taken = kept.plugin.back(lent, answered);
        kept.reported_changed |= reported_changed_by(&taken);
        Some((kept.at, taken))
    }

    pub fn lent_to_read(&mut self) -> Vec<Lent> {
        self.kept.iter_mut().filter_map(|kept| if kept.plugin.wants_reading() { kept.plugin.lend().ok() } else { None }).collect()
    }

    pub fn lent_to_settle(&mut self) -> Vec<Lent> {
        self.kept.iter_mut().filter_map(|kept| kept.plugin.lend().ok()).collect()
    }

    pub fn lent_to_give_states_back(&mut self) -> Vec<(Lent, Vec<u8>)> {
        self.kept
            .iter_mut()
            .filter_map(|kept| match &mut kept.plugin {
                KeptPlugin::Effect(effect) => effect.lent_to_give_its_state_back(),
                KeptPlugin::Instrument(_) => None,
            })
            .collect()
    }

    pub fn left_for_another_song(&mut self) {
        for kept in &mut self.kept {
            kept.plugin.left_for_another_song();
        }
    }

    pub fn edits_seen(&mut self, look: Look) -> Vec<Command> {
        let mut edits = Vec::new();
        for kept in &mut self.kept {
            let made = kept.plugin.edits_seen(look);
            kept.reported_changed |= made.reported_changed;
            edits.extend(made.plugins.into_iter().map(recorded_at(kept.at)));
        }
        edits
    }

    pub fn window_keys(&mut self) -> Vec<Pressed> {
        self.kept.iter_mut().flat_map(|kept| kept.plugin.keys()).collect()
    }

    pub fn knobs_grabbed(&mut self) -> Vec<KnobGrabbed> {
        let mut grabbed = Vec::new();
        for kept in &mut self.kept {
            let controls = kept.plugin.knobs_grabbed();
            match kept.at {
                HelperAt::Effect(strip, place) => grabbed.extend(controls.into_iter().map(|control| KnobGrabbed { strip, place, control })),
                HelperAt::Instrument(_) => {
                    let _an_instruments_knobs_take_no_curves = controls;
                }
            }
        }
        grabbed
    }

    pub fn controls_known(&mut self, read_at: impl Fn(HelperAt) -> bool) -> Vec<(HelperAt, String, Vec<Parameter>)> {
        self.kept.iter_mut().filter(|kept| read_at(kept.at)).filter_map(|kept| Some((kept.at, kept.plugin.plugin().id.clone(), kept.plugin.controls_known()?))).collect()
    }

    pub fn newly_stopped(&mut self, project: &Project, found: &[Found]) -> Vec<PluginNotice> {
        let mut notices = Vec::new();
        for kept in &mut self.kept {
            let at = kept.at;
            let Some((plugin, news)) = kept.plugin.untold() else { continue };
            let name = name_of(found, &plugin.id);
            notices.extend(held_on(project, at).map(|on| PluginNotice { strip: at.strip(), words: notice(name, &on, &news) }));
        }
        notices
    }
}

#[cfg(test)]
mod tests {
    use saw_core::{Command, PluginRef, Project, Session, Sound, StripKey, TimeSignature, Track, TrackId};

    use super::{HeldOn, KeptHelpers, KeptPlugin, contents_not_held_notice, not_started_notice, stopped_notice};
    use crate::kept_effect::KeptEffect;
    use crate::kept_helper::{Helping, KeptHelper, NotStarted};
    use crate::what_helpers_share::HelperAt;

    fn missing(id: &str) -> PluginRef {
        PluginRef { id: id.to_string(), state: Vec::new() }
    }

    fn instrument(id: &str) -> KeptPlugin {
        KeptPlugin::Instrument(KeptHelper::new(missing(id), Helping::NotStarted(NotStarted::Failed("no such plugin".to_string()))))
    }

    fn effect(id: &str) -> KeptPlugin {
        KeptPlugin::Effect(KeptEffect::of(missing(id), Err(std::io::Error::other("no such plugin"))))
    }

    #[test]
    fn instruments_are_kept_before_effects_and_each_in_the_order_kept() {
        let mut kept = KeptHelpers::default();
        kept.keep(HelperAt::Effect(StripKey::Master, 0), effect("fake:quieter"));
        kept.keep(HelperAt::Instrument(TrackId(2)), instrument("fake:tone"));
        kept.keep(HelperAt::Effect(StripKey::Track(TrackId(1)), 0), effect("fake:quieter"));
        kept.keep(HelperAt::Instrument(TrackId(1)), instrument("fake:tone"));
        assert_eq!(
            kept.missing(),
            vec![HelperAt::Instrument(TrackId(2)), HelperAt::Instrument(TrackId(1)), HelperAt::Effect(StripKey::Master, 0), HelperAt::Effect(StripKey::Track(TrackId(1)), 0)]
        );
    }

    #[test]
    fn a_plugin_kept_where_another_was_takes_its_place_and_moves_to_the_end_of_its_kind() {
        let mut kept = KeptHelpers::default();
        kept.keep(HelperAt::Instrument(TrackId(1)), instrument("fake:tone"));
        kept.keep(HelperAt::Instrument(TrackId(2)), instrument("fake:tone"));
        kept.keep(HelperAt::Instrument(TrackId(1)), instrument("fake:choir"));
        assert_eq!(kept.missing(), vec![HelperAt::Instrument(TrackId(2)), HelperAt::Instrument(TrackId(1))]);
        assert_eq!(kept.at(HelperAt::Instrument(TrackId(1))).map(|kept| kept.plugin().id.clone()), Some("fake:choir".to_string()));
        assert!(kept.taken_off(HelperAt::Instrument(TrackId(1))).is_some());
        assert_eq!(kept.missing(), vec![HelperAt::Instrument(TrackId(2))]);
    }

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

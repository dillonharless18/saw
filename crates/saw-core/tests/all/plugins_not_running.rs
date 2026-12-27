use saw_core::NotRunning::{Late, Missing, Starting, Stopped};
use saw_core::PluginAt::{Effect, Instrument};
use saw_core::{Command, EffectSlotId, NotRunning, PluginAt, PluginRef, PluginsNotRunning, Project, Session, Sound, StripKey, StripRunning, TimeSignature, TrackId, plugins_to_restart};

const NOTHING_DOWN: fn(StripKey) -> StripRunning = |_| StripRunning::Running;
const ALL_DOWN: fn(StripKey) -> StripRunning = |_| StripRunning::Down;
const ALL_STARTING: fn(StripKey) -> StripRunning = |_| StripRunning::Starting;

struct Band {
    session: Session,
    singer: TrackId,
    keys: TrackId,
    bass: TrackId,
    drums: StripKey,
}

fn listed<const N: usize>(not_running: [(PluginAt, NotRunning); N]) -> PluginsNotRunning {
    PluginsNotRunning::from_iter(not_running)
}

fn plugin(id: &str) -> PluginRef {
    PluginRef { id: id.to_string(), state: Vec::new() }
}

fn a_band() -> Band {
    let mut project = Project::empty_with_track_named("Vocal Guide", TimeSignature::new(4, 4));
    let singer = project.tracks()[0].id;
    let keys = project.add_track_playing("Keys", Sound::Synth);
    let bass = project.add_track_playing("Bass", Sound::Synth);
    let mut session = Session::new(project);
    session
        .edit(vec![
            Command::SetTrackInstrument { track: singer, instrument: Some(plugin("au:aumu:Voc5:YMH")) },
            Command::SetTrackInstrument { track: keys, instrument: Some(plugin("au:aumu:Smpl:ACME")) },
            Command::AddEffect { strip: StripKey::Track(keys), effect: plugin("au:aufx:EQ:ACME") },
            Command::AddEffect { strip: StripKey::Track(keys), effect: plugin("au:aufx:Dly:ACME") },
            Command::AddEffect { strip: StripKey::Master, effect: plugin("au:aufx:Comp:ACME") },
            Command::AddBus { name: "Drums".to_string() },
        ])
        .expect("the band is set up");
    let drums = StripKey::Bus(session.project().buses()[0].id);
    session.edit(vec![Command::AddEffect { strip: drums, effect: plugin("au:aufx:Rvb:ACME") }]).expect("the bus takes an effect");
    Band { session, singer, keys, bass, drums }
}

#[test]
fn nothing_is_said_while_every_plugin_runs() {
    let band = a_band();
    assert_eq!(PluginsNotRunning::default().in_words(band.session.project()), "");
}

#[test]
fn a_track_whose_plugin_is_missing_did_not_start_in_time_or_is_starting_is_said_to_be_silent_and_why() {
    let band = a_band();
    let not_running = listed([(Instrument(band.singer), Late), (Instrument(band.keys), Missing), (Instrument(band.bass), Starting)]);
    assert_eq!(
        not_running.in_words(band.session.project()),
        "Plugins not running, as the user sees on their strips, where each can be restarted:\n\
         \"Vocal Guide\": its plugin did not start in time, so the track is silent; a window of the plugin's own, such as an update prompt, may be waiting for the user's answer\n\
         \"Keys\": its plugin is missing or could not start, so the track is silent\n\
         \"Bass\": its plugin is still starting, so the track is silent until it has\n"
    );
}

#[test]
fn a_missing_effect_is_said_by_its_place_with_the_strip_playing_without_it() {
    let band = a_band();
    let not_running = listed([(Effect(StripKey::Track(band.keys), 1), Missing), (Effect(band.drums, 0), Missing), (Effect(StripKey::Master, 0), Missing)]);
    assert_eq!(
        not_running.in_words(band.session.project()),
        "Plugins not running, as the user sees on their strips, where each can be restarted:\n\
         \"Keys\": its effect 2 is missing or could not start, so the track plays without it\n\
         the bus \"Drums\": its effect 1 is missing or could not start, so the bus plays without it\n\
         Master: its effect 1 is missing or could not start, so everything plays without it\n"
    );
}

#[test]
fn an_effect_that_did_not_start_in_time_or_is_still_starting_is_said_so_and_one_restarting_is_said_to_be_starting_as_its_slot_shows() {
    let band = a_band();
    let not_running = listed([
        (Effect(StripKey::Track(band.keys), 0), Late),
        (Effect(StripKey::Track(band.keys), 1), Missing),
        (Effect(band.drums, 0), Late),
        (Effect(band.drums, 0), Starting),
        (Effect(StripKey::Master, 0), Starting),
    ]);
    assert_eq!(
        not_running.in_words(band.session.project()),
        "Plugins not running, as the user sees on their strips, where each can be restarted:\n\
         \"Keys\": its effect 1 did not start in time, so the track plays without it; a window of the effect's own, such as an update prompt, may be waiting for the user's answer\n\
         \"Keys\": its effect 2 is missing or could not start, so the track plays without it\n\
         the bus \"Drums\": its effect 1 is still starting, so the bus plays without it until it has\n\
         Master: its effect 1 is still starting, so everything plays without it until it has\n"
    );
}

#[test]
fn a_plugin_or_effect_that_stopped_is_said_to_leave_its_strip_silent() {
    let band = a_band();
    let not_running = listed([
        (Instrument(band.singer), Stopped),
        (Effect(StripKey::Track(band.keys), 0), Stopped),
        (Effect(band.drums, 0), Stopped),
        (Effect(StripKey::Master, 0), Stopped),
    ]);
    assert_eq!(
        not_running.in_words(band.session.project()),
        "Plugins not running, as the user sees on their strips, where each can be restarted:\n\
         \"Vocal Guide\": its plugin stopped, so the track is silent\n\
         \"Keys\": its effect 1 stopped, so the track is silent\n\
         the bus \"Drums\": its effect 1 stopped, so the bus is silent\n\
         Master: its effect 1 stopped, so nothing is heard\n"
    );
}

#[test]
fn a_track_no_longer_in_the_project_is_left_unsaid() {
    let band = a_band();
    let not_running = listed([(Instrument(TrackId(999)), Missing), (Effect(StripKey::Track(TrackId(999)), 0), Missing)]);
    assert_eq!(not_running.in_words(band.session.project()), "");
}

fn states_of(not_running: &PluginsNotRunning) -> Vec<(PluginAt, NotRunning)> {
    not_running.states().collect()
}

fn slot_at(session: &Session, strip: StripKey, place: usize) -> EffectSlotId {
    session.project().strip(strip).expect("the strip").effect_slots[place].id
}

#[test]
fn an_effect_held_in_a_slot_is_placed_where_its_slot_stands_now_one_whose_slot_is_gone_is_dropped_and_one_with_no_slot_stays() {
    let mut band = a_band();
    let keys = StripKey::Track(band.keys);
    let (eq, delay) = (slot_at(&band.session, keys, 0), slot_at(&band.session, keys, 1));
    let told = PluginsNotRunning::told_with_slots([(Effect(keys, 0), Some(eq), Stopped), (Effect(keys, 1), Some(delay), Missing), (Effect(StripKey::Master, 0), None, Late)]);

    band.session.edit(vec![Command::RemoveEffect { strip: keys, place: 0 }]).expect("the EQ is removed");

    assert_eq!(states_of(&told.placed_in(band.session.project())), vec![(Effect(keys, 0), Missing), (Effect(StripKey::Master, 0), Late)]);
}

#[test]
fn an_effect_moved_to_another_strip_is_placed_on_that_strip() {
    let mut band = a_band();
    let keys = StripKey::Track(band.keys);
    let delay = slot_at(&band.session, keys, 1);
    let told = PluginsNotRunning::told_with_slots([(Effect(keys, 1), Some(delay), Missing)]);

    band.session.edit(vec![Command::MoveEffect { strip: keys, place: 1, to_strip: band.drums, to_place: 0 }]).expect("the delay moves to the drums");

    assert_eq!(states_of(&told.placed_in(band.session.project())), vec![(Effect(band.drums, 0), Missing)]);
}

#[test]
fn claude_is_told_a_missing_effect_at_the_place_it_stands_after_an_effect_above_it_is_removed() {
    let mut band = a_band();
    let keys = StripKey::Track(band.keys);
    let delay = slot_at(&band.session, keys, 1);
    band.session.know_plugins_not_running(PluginsNotRunning::told_with_slots([(Effect(keys, 1), Some(delay), Missing)]));

    band.session.edit(vec![Command::RemoveEffect { strip: keys, place: 0 }]).expect("the EQ is removed");

    assert!(band.session.plugins_not_running_in_words().contains("\"Keys\": its effect 1 is missing"), "{}", band.session.plugins_not_running_in_words());
}

#[test]
fn claude_is_told_in_its_context_once_the_session_knows_and_so_are_outside_apps() {
    let mut band = a_band();
    assert!(!band.session.chat_context(&[], None).contains("Plugins not running"));
    band.session.know_plugins_not_running(listed([(Instrument(band.singer), Missing)]));
    assert!(band.session.chat_context(&[], None).contains("\"Vocal Guide\": its plugin is missing or could not start, so the track is silent\n"), "{}", band.session.chat_context(&[], None));
    assert!(band.session.plugins_not_running_in_words().contains("\"Vocal Guide\": its plugin is missing"));
}

#[test]
fn a_restart_is_asked_of_a_track_a_bus_or_with_no_name_the_master() {
    let band = a_band();
    let project = band.session.project();
    assert_eq!(plugins_to_restart(project, "Vocal Guide", ALL_DOWN), Ok(StripKey::Track(band.singer)));
    assert_eq!(plugins_to_restart(project, "Drums", ALL_DOWN), Ok(band.drums));
    assert_eq!(plugins_to_restart(project, " ", ALL_DOWN), Ok(StripKey::Master));
}

#[test]
fn a_restart_of_a_strip_not_there_names_the_tracks_and_buses_that_are() {
    let band = a_band();
    assert_eq!(
        plugins_to_restart(band.session.project(), "Vocals", ALL_DOWN),
        Err("There is no track or bus named \"Vocals\". The tracks are: \"Vocal Guide\", \"Keys\", \"Bass\"; the buses are: \"Drums\".".to_string())
    );
}

#[test]
fn a_restart_of_a_strip_with_no_plugin_is_refused() {
    let band = a_band();
    assert_eq!(plugins_to_restart(band.session.project(), "Bass", ALL_DOWN), Err("\"Bass\" plays no plugin and has no effects, so there is nothing to restart.".to_string()));
}

#[test]
fn a_restart_of_plugins_that_all_run_is_refused_as_the_restart_button_is_not_shown() {
    let band = a_band();
    assert_eq!(
        plugins_to_restart(band.session.project(), "Keys", NOTHING_DOWN),
        Err("The plugins on \"Keys\" are all running, so nothing was restarted.".to_string())
    );
    assert_eq!(plugins_to_restart(band.session.project(), "", NOTHING_DOWN), Err("The plugins on Master are all running, so nothing was restarted.".to_string()));
}

#[test]
fn a_restart_of_plugins_still_starting_is_refused_as_the_page_shows_no_restart_while_they_start() {
    let band = a_band();
    assert_eq!(
        plugins_to_restart(band.session.project(), "Vocal Guide", ALL_STARTING),
        Err("The plugins on \"Vocal Guide\" are still starting, so nothing was restarted: wait for them.".to_string())
    );
}

#[test]
fn after_a_restart_claude_is_told_whether_the_strip_now_runs_or_what_is_still_down() {
    let band = a_band();
    let project = band.session.project();
    assert_eq!(PluginsNotRunning::default().restarted_in_words(project, StripKey::Track(band.keys), false), "Restarted the plugins on \"Keys\": they are running now.");
    assert_eq!(
        PluginsNotRunning::default().restarted_in_words(project, StripKey::Track(band.keys), true),
        "Restarted the plugins on \"Keys\", but not all of them are running: one stopped again. Tell the user rather than restarting it again."
    );
    let still = listed([(Instrument(band.singer), Late), (Instrument(band.keys), Missing), (Effect(StripKey::Master, 0), Missing)]);
    assert_eq!(
        still.restarted_in_words(project, StripKey::Track(band.singer), true),
        "Restarted the plugins on \"Vocal Guide\", but not all of them are running: its plugin did not start in time, so the track is silent; a window of the plugin's own, such as an update prompt, may be waiting for the user's answer."
    );
}

#[test]
fn a_plugin_listed_as_down_in_several_ways_is_starting_before_late_before_missing_before_stopped() {
    let band = a_band();
    let (singer, keys, drums_effect) = (Instrument(band.singer), Instrument(band.keys), Effect(band.drums, 0));
    let not_running = listed([(singer, Stopped), (singer, Missing), (keys, Stopped), (keys, Late), (drums_effect, Late), (drums_effect, Starting), (Effect(StripKey::Master, 0), Stopped)]);
    assert_eq!(not_running.state_of(singer), Some(Missing));
    assert_eq!(not_running.state_of(keys), Some(Late));
    assert_eq!(not_running.state_of(drums_effect), Some(Starting));
    assert_eq!(not_running.state_of(Instrument(band.bass)), None);
    assert_eq!(not_running.states().collect::<Vec<_>>(), vec![(singer, Missing), (keys, Late), (drums_effect, Starting), (Effect(StripKey::Master, 0), Stopped)]);
}

#[test]
fn a_restarting_instrument_is_said_to_be_starting_as_its_track_shows() {
    let band = a_band();
    let not_running = listed([(Instrument(band.singer), Late), (Instrument(band.keys), Missing), (Instrument(band.singer), Starting), (Instrument(band.keys), Starting)]);
    assert_eq!(not_running.state_of(Instrument(band.singer)), Some(Starting));
    assert_eq!(
        not_running.in_words(band.session.project()),
        "Plugins not running, as the user sees on their strips, where each can be restarted:\n\
         \"Vocal Guide\": its plugin is still starting, so the track is silent until it has\n\
         \"Keys\": its plugin is still starting, so the track is silent until it has\n"
    );
}

#[test]
fn a_restart_whose_instrument_is_still_starting_is_said_to_be_starting() {
    let band = a_band();
    let restarting = listed([(Instrument(band.singer), Late), (Instrument(band.singer), Starting)]);
    assert_eq!(
        restarting.restarted_in_words(band.session.project(), StripKey::Track(band.singer), true),
        "Restarted the plugins on \"Vocal Guide\", but not all of them are running: its plugin is still starting, so the track is silent until it has."
    );
}

#[test]
fn a_restarting_stopped_effect_is_said_to_be_starting_as_its_slot_shows() {
    let band = a_band();
    let not_running = listed([(Effect(StripKey::Master, 0), Stopped), (Effect(StripKey::Master, 0), Starting)]);
    assert_eq!(not_running.state_of(Effect(StripKey::Master, 0)), Some(Starting));
    assert_eq!(
        not_running.in_words(band.session.project()),
        "Plugins not running, as the user sees on their strips, where each can be restarted:\n\
         Master: its effect 1 is still starting, so everything plays without it until it has\n"
    );
}

#[test]
fn a_stopped_effect_not_being_restarted_is_said_to_have_stopped() {
    let band = a_band();
    let not_running = listed([(Effect(StripKey::Master, 0), Stopped), (Effect(StripKey::Track(band.keys), 0), Starting)]);
    assert_eq!(
        not_running.in_words(band.session.project()),
        "Plugins not running, as the user sees on their strips, where each can be restarted:\n\
         Master: its effect 1 stopped, so nothing is heard\n\
         \"Keys\": its effect 1 is still starting, so the track plays without it until it has\n"
    );
}

#[test]
fn each_state_is_given_with_the_slot_its_effect_was_told_with_and_one_still_starting_with_none() {
    let band = a_band();
    let keys = StripKey::Track(band.keys);
    let delay = slot_at(&band.session, keys, 1);
    let told = PluginsNotRunning::told_with_slots([(Effect(keys, 1), Some(delay), Missing), (Effect(keys, 0), None, Starting), (Instrument(band.keys), None, Late)]);

    assert_eq!(told.states_with_slots().collect::<Vec<_>>(), vec![(Effect(keys, 1), Some(delay), Missing), (Effect(keys, 0), None, Starting), (Instrument(band.keys), None, Late)]);
}

#[test]
fn a_place_told_both_starting_and_missing_is_given_as_starting_with_no_slot() {
    let band = a_band();
    let keys = StripKey::Track(band.keys);
    let delay = slot_at(&band.session, keys, 1);
    let told = PluginsNotRunning::told_with_slots([(Effect(keys, 1), Some(delay), Missing), (Effect(keys, 1), None, Starting)]);

    assert_eq!(told.states_with_slots().collect::<Vec<_>>(), vec![(Effect(keys, 1), None, Starting)]);
}

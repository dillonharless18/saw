use saw_core::tool_input::PluginControlsAsked;
use saw_core::{ControlsOf, ON_OR_OFF, PluginControl, PluginControls, PluginPlace, PluginRef, PluginSlot, Project, Session, StripKey, TimeSignature, TrackId};

pub(crate) const SAMPLER: &str = "au:aumu:Smpl:ACME";
pub(crate) const EQ: &str = "au:aufx:NBEQ:ACME";
pub(crate) const DELAY: &str = "au:aufx:Dlay:ACME";

pub(crate) fn plugin(id: &str) -> PluginRef {
    PluginRef { id: id.to_string(), state: vec![1] }
}

pub(crate) fn keys_with_a_sampler_an_eq_and_a_delay() -> (Session, TrackId) {
    let mut project = Project::empty_with_track_named("Keys", TimeSignature::new(4, 4));
    let keys = project.tracks()[0].id;
    project.add_track_playing("Drums", saw_core::Sound::DrumKit);
    let mut session = Session::new(project);
    session
        .edit(vec![
            saw_core::Command::SetTrackInstrument { track: keys, instrument: Some(plugin(SAMPLER)) },
            saw_core::Command::AddEffect { strip: saw_core::StripKey::Track(keys), effect: plugin(EQ) },
            saw_core::Command::AddEffect { strip: saw_core::StripKey::Track(keys), effect: plugin(DELAY) },
        ])
        .expect("the plugins go on the track");
    (session, keys)
}

pub(crate) fn ranged(id: u32, name: &str, least: f32, most: f32, value: f32, unit: &str) -> PluginControl {
    PluginControl { id, name: name.to_string(), unit: unit.to_string(), least, most, value, value_names: Vec::new(), logarithmic: false }
}

pub(crate) fn picked(id: u32, name: &str, value: f32, names: &[&str]) -> PluginControl {
    PluginControl { value_names: names.iter().map(|name| (*name).to_string()).collect(), ..ranged(id, name, 0.0, (names.len() - 1) as f32, value, "") }
}

pub(crate) fn eq_controls() -> Vec<PluginControl> {
    vec![
        ranged(0, "Frequency", 20.0, 20_000.0, 1000.0, "Hz"),
        ranged(1, "Gain", -96.0, 24.0, 0.0, "dB"),
        ranged(2, "Frequency", 20.0, 20_000.0, 4000.0, "Hz"),
        ranged(3, "Bypass", 0.0, 1.0, 1.0, ON_OR_OFF),
        picked(4, "Type", 1.0, &["Parametric", "Shelf"]),
    ]
}

pub(crate) fn sampler_controls() -> Vec<PluginControl> {
    vec![ranged(0, "Cutoff", 20.0, 20_000.0, 1200.0, "Hz"), ranged(1, "Parameter 1", 0.0, 1.0, 0.5, ""), ranged(2, "Parameter 2", 0.0, 1.0, 0.25, "")]
}

pub(crate) fn slot_at(session: &Session, strip: StripKey, place: PluginPlace) -> PluginSlot {
    match (place, strip) {
        (PluginPlace::Instrument, StripKey::Track(track)) => PluginSlot::Instrument(track),
        (PluginPlace::Instrument, _) => panic!("only a track plays an instrument"),
        (PluginPlace::Effect(place), _) => PluginSlot::Effect(session.project().strip(strip).expect("the strip").effect_slots[place].id),
    }
}

pub(crate) fn read(session: &Session, strip: StripKey, place: PluginPlace, plugin: &str, name: &str, controls: Vec<PluginControl>) -> ControlsOf {
    ControlsOf { slot: slot_at(session, strip, place), plugin: plugin.to_string(), name: name.to_string(), controls }
}

pub(crate) fn with_an_eq_on_the_master() -> (Session, TrackId) {
    let (mut session, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    session.edit(vec![saw_core::Command::AddEffect { strip: StripKey::Master, effect: plugin(EQ) }]).expect("the EQ goes on the master");
    (session, keys)
}

pub(crate) fn master_eq_read(session: &Session) -> ControlsOf {
    read(session, StripKey::Master, PluginPlace::Effect(0), EQ, "Fake EQ", eq_controls())
}

pub(crate) fn all_read(session: &Session, keys: TrackId) -> PluginControls {
    PluginControls {
        read: vec![
            read(session, StripKey::Track(keys), PluginPlace::Instrument, SAMPLER, "Fake Sampler", sampler_controls()),
            read(session, StripKey::Track(keys), PluginPlace::Effect(0), EQ, "Fake EQ", eq_controls()),
        ],
    }
}

fn asked(track: &str, place: u32, words: &str) -> PluginControlsAsked {
    PluginControlsAsked { track: track.to_string(), place, words: words.to_string() }
}

fn listed(session: &Session, track: &str, place: u32, words: &str) -> String {
    session.plugin_controls(&asked(track, place, words)).expect("the controls are listed")
}

fn refused(session: &Session, track: &str, place: u32, words: &str) -> String {
    session.plugin_controls(&asked(track, place, words)).expect_err("the read is refused").to_string()
}

#[test]
fn claude_reads_an_effects_controls_by_range_and_unit_named_values_or_on_and_off_with_where_each_is_now() {
    let (mut session, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    session.know_plugin_controls(all_read(&session, keys));

    assert_eq!(
        listed(&session, "Keys", 1, ""),
        "\"Fake EQ\", effect 1 on \"Keys\", has 5 controls:\n\
         Frequency 1: 20 to 20000 Hz, now 1000\n\
         Gain: -96 to 24 dB, now 0\n\
         Frequency 2: 20 to 20000 Hz, now 4000\n\
         Bypass: on or off, now on\n\
         Type: one of Parametric, Shelf, now Shelf\n"
    );
}

#[test]
fn slots_whose_names_say_nothing_are_left_out_and_counted() {
    let (mut session, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    session.know_plugin_controls(all_read(&session, keys));

    assert_eq!(
        listed(&session, "Keys", 0, ""),
        "\"Fake Sampler\", the instrument on \"Keys\", has 1 control:\n\
         Cutoff: 20 to 20000 Hz, now 1200\n\
         It also has 2 slots whose names say nothing of what they do (such as \"Parameter 1\"), left out. \
         A plugin may offer a control by name only once the user assigns it to a slot in the plugin's window (in IK Multimedia's plugins: right-click the control, then Automate); read the controls again once the user has. Some plugins still give an assigned slot no name, and then it cannot be set.\n"
    );
}

#[test]
fn words_narrow_the_list_to_controls_named_with_any_of_them_and_numbers_stay_as_in_the_whole_list() {
    let (mut session, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    session.know_plugin_controls(all_read(&session, keys));

    assert_eq!(
        listed(&session, "Keys", 1, "FREQ, type"),
        "\"Fake EQ\", effect 1 on \"Keys\", has 3 of its 5 controls named with \"FREQ, type\":\n\
         Frequency 1: 20 to 20000 Hz, now 1000\n\
         Frequency 2: 20 to 20000 Hz, now 4000\n\
         Type: one of Parametric, Shelf, now Shelf\n"
    );
}

#[test]
fn words_that_name_no_control_say_how_to_list_them_all() {
    let (mut session, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    session.know_plugin_controls(all_read(&session, keys));

    assert_eq!(
        listed(&session, "Keys", 1, "reverb"),
        "\"Fake EQ\", effect 1 on \"Keys\", has no control named with \"reverb\". Give words \"\" to list all 5.\n"
    );
}

#[test]
fn a_track_place_or_plugin_not_there_or_not_yet_read_is_refused_in_words() {
    let (mut session, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    session.know_plugin_controls(all_read(&session, keys));

    assert_eq!(refused(&session, "Bass", 0, ""), "there is no track named \"Bass\". The tracks are: \"Keys\", \"Drums\".");
    assert_eq!(refused(&session, "Drums", 0, ""), "\"Drums\" plays no instrument plugin, so it has no place 0.");
    assert_eq!(refused(&session, "Keys", 3, ""), "\"Keys\" has 2 effects, so it has no effect 3.");
    assert_eq!(
        refused(&session, "Keys", 2, ""),
        "SAW has not read the controls of effect 2 on \"Keys\" yet: the plugin may still be starting, or be missing. Try again in a moment; if it is still not read, tell the user."
    );
}

#[test]
fn controls_read_of_a_plugin_no_longer_in_that_slot_are_not_told() {
    let (mut session, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    session.know_plugin_controls(PluginControls { read: vec![read(&session, StripKey::Track(keys), PluginPlace::Effect(1), EQ, "Fake EQ", eq_controls())] });

    assert!(refused(&session, "Keys", 2, "").starts_with("SAW has not read the controls of effect 2"));
}

#[test]
fn the_context_counts_each_plugins_controls_named_for_what_they_do_and_its_unnamed_slots() {
    let (mut session, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    session.know_plugin_controls(all_read(&session, keys));

    let context = session.chat_context(&[], None);

    assert!(
        context.contains(
            "Plugins' controls, which plugin_controls lists with where each is now:\n\
             \"Fake Sampler\", the instrument on \"Keys\": 1 control, and 2 unnamed slots\n\
             \"Fake EQ\", effect 1 on \"Keys\": 5 controls\n"
        ),
        "{context}"
    );
}

#[test]
fn with_no_controls_read_the_context_says_nothing_of_them() {
    let (session, _) = keys_with_a_sampler_an_eq_and_a_delay();
    assert!(!session.chat_context(&[], None).contains("plugin_controls"));
}

#[test]
fn the_controls_are_known_until_the_shell_hands_over_new_ones() {
    let (mut session, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    session.know_plugin_controls(all_read(&session, keys));
    assert_eq!(session.plugin_controls_known(), &all_read(&session, keys));
    session.know_plugin_controls(PluginControls::default());
    assert_eq!(session.plugin_controls_known(), &PluginControls::default());
}

#[test]
fn claude_reads_a_master_effects_controls_with_track_left_empty() {
    let (mut session, _) = with_an_eq_on_the_master();
    session.know_plugin_controls(PluginControls { read: vec![master_eq_read(&session)] });

    assert_eq!(
        listed(&session, "", 1, "gain"),
        "\"Fake EQ\", effect 1 on the master, has 1 of its 5 controls named with \"gain\":\n\
         Gain: -96 to 24 dB, now 0\n"
    );
}

#[test]
fn a_master_place_not_there_or_not_yet_read_is_refused_in_words() {
    let (session, _) = with_an_eq_on_the_master();

    assert_eq!(refused(&session, "", 0, ""), "the master plays no instrument plugin, so it has no place 0.");
    assert_eq!(refused(&session, "", 2, ""), "the master has 1 effect, so it has no effect 2.");
    assert!(refused(&session, "", 1, "").starts_with("SAW has not read the controls of effect 1 on the master yet"));
}

#[test]
fn a_tracks_controls_read_are_not_taken_for_the_masters_effect_in_the_same_place() {
    let (mut session, keys) = with_an_eq_on_the_master();
    session.know_plugin_controls(all_read(&session, keys));

    assert!(refused(&session, "", 1, "").starts_with("SAW has not read the controls of effect 1 on the master yet"));
}

#[test]
fn the_context_counts_the_master_effects_controls_after_the_tracks() {
    let (mut session, keys) = with_an_eq_on_the_master();
    let mut controls = all_read(&session, keys);
    controls.read.push(master_eq_read(&session));
    session.know_plugin_controls(controls);

    let context = session.chat_context(&[], None);

    assert!(context.contains("\"Fake EQ\", effect 1 on \"Keys\": 5 controls\n\"Fake EQ\", effect 1 on the master: 5 controls\n"), "{context}");
}

fn delay_read(session: &Session, keys: TrackId, place: usize, time: f32) -> ControlsOf {
    read(session, StripKey::Track(keys), PluginPlace::Effect(place), DELAY, "Fake Delay", vec![ranged(0, "Delay Time", 0.0, 2.0, time, "s")])
}

fn with_the_delay_read_too(session: &Session, keys: TrackId) -> PluginControls {
    let mut controls = all_read(session, keys);
    controls.read.push(delay_read(session, keys, 1, 1.0));
    controls
}

#[test]
fn claude_still_reads_a_plugins_controls_once_the_effect_above_it_is_removed_by_hand() {
    let (mut session, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    session.know_plugin_controls(with_the_delay_read_too(&session, keys));

    session.edit(vec![saw_core::Command::RemoveEffect { strip: StripKey::Track(keys), place: 0 }]).expect("the EQ is removed");

    assert_eq!(listed(&session, "Keys", 1, ""), "\"Fake Delay\", effect 1 on \"Keys\", has 1 control:\nDelay Time: 0 to 2 s, now 1\n");
}

#[test]
fn claude_still_reads_a_plugins_controls_once_it_is_moved_to_the_master() {
    let (mut session, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    session.know_plugin_controls(with_the_delay_read_too(&session, keys));

    session
        .edit(vec![saw_core::Command::MoveEffect { strip: StripKey::Track(keys), place: 1, to_strip: StripKey::Master, to_place: 0 }])
        .expect("the delay moves to the master");

    assert_eq!(listed(&session, "", 1, ""), "\"Fake Delay\", effect 1 on the master, has 1 control:\nDelay Time: 0 to 2 s, now 1\n");
}

#[test]
fn two_of_one_plugin_swapped_by_hand_are_each_read_with_their_own_values() {
    let (mut session, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    let strip = StripKey::Track(keys);
    session.edit(vec![saw_core::Command::AddEffect { strip, effect: plugin(DELAY) }]).expect("a second delay goes on");
    session.know_plugin_controls(PluginControls { read: vec![delay_read(&session, keys, 1, 1.0), delay_read(&session, keys, 2, 0.25)] });

    session.edit(vec![saw_core::Command::MoveEffect { strip, place: 2, to_strip: strip, to_place: 1 }]).expect("the second delay moves above the first");

    assert!(listed(&session, "Keys", 2, "").ends_with("now 0.25\n"));
    assert!(listed(&session, "Keys", 3, "").ends_with("now 1\n"));
}

#[test]
fn a_plugin_put_where_another_of_its_kind_stood_is_not_taken_for_the_one_read_there() {
    let (mut session, _) = with_an_eq_on_the_master();
    session.know_plugin_controls(PluginControls { read: vec![master_eq_read(&session)] });

    session
        .edit(vec![saw_core::Command::RemoveEffect { strip: StripKey::Master, place: 0 }, saw_core::Command::AddEffect { strip: StripKey::Master, effect: plugin(EQ) }])
        .expect("the EQ is removed and another put there");

    assert!(refused(&session, "", 1, "").starts_with("SAW has not read the controls of effect 1 on the master yet"));
}

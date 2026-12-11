use crate::common;

use common::open_proposal_on;
use saw_core::{PluginFound, PluginRef, PluginsFound, Project, Session, Sound, TimeSignature, TrackChange, TrackId, TrackKind};

const SAMPLER: &str = "au:aumu:Smpl:ACME";
const ORGAN: &str = "au:aumu:Orgn:ACME";
const ECHO: &str = "au:aufx:Echo:ACME";
const NOT_FOUND: &str = "au:aumu:Gone:ACME";

struct Band {
    session: Session,
    synth: TrackId,
    drums: TrackId,
}

fn a_synth_drums_and_vocals() -> Band {
    let mut project = Project::empty(TimeSignature::new(4, 4));
    let synth = project.tracks()[0].id;
    let drums = project.add_track_playing("Drums", Sound::DrumKit);
    project.add_track_of_kind("Vocals", TrackKind::Audio);
    Band { session: Session::new(project), synth, drums }
}

fn found(id: &str, name: &str) -> PluginFound {
    PluginFound { id: id.to_string(), name: name.to_string(), maker: "ACME".to_string() }
}

fn the_scan() -> PluginsFound {
    PluginsFound {
        scanning: false,
        instruments: vec![found(SAMPLER, "Fake Sampler"), found(ORGAN, "Fake Organ")],
        effects: vec![found(ECHO, "Fake Echo")],
    }
}

fn still_scanning() -> PluginsFound {
    PluginsFound { scanning: true, ..the_scan() }
}

fn plugin_of(s: &Session, track: TrackId) -> Option<String> {
    s.project().tracks().iter().find(|t| t.id == track).unwrap().instrument.as_ref().map(|plugin| plugin.id.clone())
}

fn refusal(s: &mut Session, change: TrackChange) -> String {
    s.change_track(change).unwrap_err().to_string()
}

#[test]
fn claude_puts_a_found_plugin_on_a_track_as_one_step_with_a_card_and_undo_gives_the_sound_back() {
    let mut band = a_synth_drums_and_vocals();
    let scan = the_scan();
    let open = open_proposal_on(&mut band.session, "Synth", 1);

    let made = band.session.change_track(TrackChange::SetPlugin { track: "Synth", plugin: SAMPLER, found: &scan }).unwrap();

    assert_eq!(made.changes, vec!["The track \"Synth\" plays the plugin \"Fake Sampler\" (it played Synth)".to_string()]);
    assert_eq!(made.proposal_set_aside, None);
    assert_eq!(band.session.proposal(), Some(&open));
    assert_eq!(plugin_of(&band.session, band.synth).as_deref(), Some(SAMPLER));
    band.session.undo().unwrap();
    assert_eq!(plugin_of(&band.session, band.synth), None);
}

#[test]
fn claude_clears_a_plugin_as_one_step_and_the_track_plays_its_built_in_sound() {
    let mut band = a_synth_drums_and_vocals();
    let scan = the_scan();
    band.session.change_track(TrackChange::SetPlugin { track: "Synth", plugin: ORGAN, found: &scan }).unwrap();

    let made = band.session.change_track(TrackChange::ClearPlugin { track: "Synth", found: &scan }).unwrap();

    assert_eq!(made.changes, vec!["The track \"Synth\" plays its built-in sound, Synth (it played the plugin \"Fake Organ\")".to_string()]);
    assert_eq!(plugin_of(&band.session, band.synth), None);
    band.session.undo().unwrap();
    assert_eq!(plugin_of(&band.session, band.synth).as_deref(), Some(ORGAN));
}

#[test]
fn a_plugin_on_several_tracks_is_one_step_for_each() {
    let mut band = a_synth_drums_and_vocals();
    let scan = the_scan();

    let first = band.session.change_track(TrackChange::SetPlugin { track: "Synth", plugin: SAMPLER, found: &scan }).unwrap();
    let second = band.session.change_track(TrackChange::SetPlugin { track: "Drums", plugin: SAMPLER, found: &scan }).unwrap();

    assert_ne!(first.step, second.step);
    assert_eq!(second.changes, vec!["The track \"Drums\" plays the plugin \"Fake Sampler\" (it played Drums)".to_string()]);
    band.session.undo().unwrap();
    assert_eq!((plugin_of(&band.session, band.synth).as_deref(), plugin_of(&band.session, band.drums)), (Some(SAMPLER), None));
    band.session.undo().unwrap();
    assert_eq!(plugin_of(&band.session, band.synth), None);
}

#[test]
fn a_plugin_over_another_names_the_one_it_replaces_and_a_plugin_no_scan_knows_by_its_id() {
    let mut band = a_synth_drums_and_vocals();
    band.session.edit(vec![saw_core::Command::SetTrackInstrument { track: band.synth, instrument: Some(PluginRef { id: NOT_FOUND.to_string(), state: vec![7] }) }]).unwrap();

    let scan = the_scan();
    let made = band.session.change_track(TrackChange::SetPlugin { track: "Synth", plugin: ORGAN, found: &scan }).unwrap();

    assert_eq!(made.changes, vec![format!("The track \"Synth\" plays the plugin \"Fake Organ\" (it played the plugin \"{NOT_FOUND}\")")]);
}

#[test]
fn a_plugin_not_found_an_effect_or_one_asked_for_while_saw_still_looks_is_refused_saying_why() {
    let mut band = a_synth_drums_and_vocals();
    let (scan, scanning) = (the_scan(), still_scanning());
    let set = |plugin, found| TrackChange::SetPlugin { track: "Synth", plugin, found };

    assert_eq!(
        refusal(&mut band.session, set(NOT_FOUND, &scan)),
        format!("nothing was changed: SAW has found no instrument plugin with the id \"{NOT_FOUND}\". Give the id of one of the instrument plugins <project_context> lists.")
    );
    assert_eq!(
        refusal(&mut band.session, set(NOT_FOUND, &scanning)),
        format!("nothing was changed: SAW is still looking for plugins and has not found \"{NOT_FOUND}\" yet. Say so to the user, and try again once it is listed in <project_context>.")
    );
    assert_eq!(
        refusal(&mut band.session, set(ECHO, &scan)),
        "nothing was changed: \"Fake Echo\" is an effect plugin, not an instrument, so it cannot play a track's notes."
    );
    assert_eq!(plugin_of(&band.session, band.synth), None);
}

#[test]
fn a_plugin_found_by_an_earlier_scan_is_put_on_while_saw_looks_again() {
    let mut band = a_synth_drums_and_vocals();
    let scanning = still_scanning();

    band.session.change_track(TrackChange::SetPlugin { track: "Synth", plugin: SAMPLER, found: &scanning }).unwrap();

    assert_eq!(plugin_of(&band.session, band.synth).as_deref(), Some(SAMPLER));
}

#[test]
fn an_audio_track_an_unknown_track_the_plugin_already_on_and_clearing_no_plugin_are_refused() {
    let mut band = a_synth_drums_and_vocals();
    let scan = the_scan();

    assert_eq!(
        refusal(&mut band.session, TrackChange::SetPlugin { track: "Vocals", plugin: SAMPLER, found: &scan }),
        "nothing was changed: \"Vocals\" is an audio track, so it plays no plugin instrument"
    );
    assert_eq!(
        refusal(&mut band.session, TrackChange::SetPlugin { track: "Keys", plugin: SAMPLER, found: &scan }),
        "nothing was changed: there is no track named \"Keys\". The tracks are: \"Synth\", \"Drums\", \"Vocals\"."
    );
    assert_eq!(
        refusal(&mut band.session, TrackChange::ClearPlugin { track: "Synth", found: &scan }),
        "nothing was changed: the track is already as asked"
    );
    band.session.change_track(TrackChange::SetPlugin { track: "Synth", plugin: SAMPLER, found: &scan }).unwrap();
    assert_eq!(
        refusal(&mut band.session, TrackChange::SetPlugin { track: "Synth", plugin: SAMPLER, found: &scan }),
        "nothing was changed: the track is already as asked"
    );
}

#[test]
fn claude_is_told_each_found_instrument_by_name_and_maker_with_its_id() {
    assert_eq!(
        the_scan().in_words(),
        "Instrument plugins SAW has found, each by name and maker, with the id change_track's set_plugin takes: \
         \"Fake Sampler\" by \"ACME\" (id \"au:aumu:Smpl:ACME\"); \"Fake Organ\" by \"ACME\" (id \"au:aumu:Orgn:ACME\").\n"
    );
    assert_eq!(
        still_scanning().in_words(),
        "Instrument plugins SAW has found, each by name and maker, with the id change_track's set_plugin takes: \
         \"Fake Sampler\" by \"ACME\" (id \"au:aumu:Smpl:ACME\"); \"Fake Organ\" by \"ACME\" (id \"au:aumu:Orgn:ACME\"). \
         SAW is still looking for more.\n"
    );
    let none = PluginsFound { scanning: false, instruments: vec![], effects: vec![found(ECHO, "Fake Echo")] };
    assert_eq!(none.in_words(), "SAW has found no instrument plugins.\n");
    assert_eq!(PluginsFound { scanning: true, ..none }.in_words(), "SAW is still looking for plugins and has found no instrument plugin yet.\n");
}

#[test]
fn a_new_sound_on_a_track_that_plays_a_plugin_leaves_the_plugin_on_and_the_card_says_so() {
    let mut band = a_synth_drums_and_vocals();
    let scan = the_scan();
    band.session.change_track(TrackChange::SetPlugin { track: "Synth", plugin: SAMPLER, found: &scan }).unwrap();

    let made = band.session.change_track(TrackChange::SetSound { track: "Synth", sound: "bass" }).unwrap();

    assert_eq!(made.changes, vec![format!("The track \"Synth\"'s built-in sound is Bass (it was Synth); it still plays the plugin \"{SAMPLER}\"")]);
    assert_eq!(plugin_of(&band.session, band.synth).as_deref(), Some(SAMPLER));
}

use crate::common;

use common::open_proposal_on;
use saw_core::{EffectKind, PluginFound, PluginRef, PluginsFound, Project, Session, Sound, TimeSignature, TrackChange, TrackId, TrackKind};

const SAMPLER: &str = "au:aumu:Smpl:ACME";
const ORGAN: &str = "au:aumu:Orgn:ACME";
const ECHO: &str = "au:aufx:Echo:ACME";
const DELAY: &str = "au:aufx:Dlay:ACME";
const NOT_FOUND: &str = "au:aumu:Gone:ACME";

struct Band {
    session: Session,
    synth: TrackId,
    drums: TrackId,
}

fn a_synth_drums_and_vocals() -> Band {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let synth = project.tracks()[0].id;
    let drums = project.add_track_playing("Drums", Sound::DrumKit);
    project.add_track_of_kind("Vocals", TrackKind::Audio);
    Band { session: Session::new(project), synth, drums }
}

fn found(id: &str, name: &str) -> PluginFound {
    PluginFound { id: id.to_string(), name: name.to_string(), maker: "ACME".to_string(), kind: None, starts_with: Vec::new() }
}

fn effect(id: &str, name: &str, kind: EffectKind) -> PluginFound {
    PluginFound { kind: Some(kind), ..found(id, name) }
}

fn the_scan() -> PluginsFound {
    PluginsFound {
        scanning: false,
        instruments: vec![found(SAMPLER, "Fake Sampler"), found(ORGAN, "Fake Organ")],
        effects: vec![effect(ECHO, "Fake Echo", EffectKind::Delay), effect(DELAY, "Fake Delay", EffectKind::Other)],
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

const INSTRUMENTS_FOUND: &str = "Instrument plugins SAW has found, each by name and maker, with the id change_track's set_plugin takes: \
     \"Fake Sampler\" by \"ACME\" (id \"au:aumu:Smpl:ACME\"); \"Fake Organ\" by \"ACME\" (id \"au:aumu:Orgn:ACME\").";
const EFFECTS_FOUND: &str = "Effect plugins SAW has found, each by name, maker and kind, with the id change_track's add_effect takes: \
     \"Fake Echo\" by \"ACME\", kind Delay (id \"au:aufx:Echo:ACME\"); \"Fake Delay\" by \"ACME\", kind Other (id \"au:aufx:Dlay:ACME\").";

#[test]
fn claude_is_told_each_found_instrument_by_name_and_maker_and_each_effect_with_its_kind_too_with_its_id() {
    assert_eq!(the_scan().in_words(), format!("{INSTRUMENTS_FOUND}\n{EFFECTS_FOUND}\n"));
    assert_eq!(
        still_scanning().in_words(),
        format!("{INSTRUMENTS_FOUND} SAW is still looking for more.\n{EFFECTS_FOUND} SAW is still looking for more.\n")
    );
    let none = PluginsFound { scanning: false, instruments: vec![], effects: vec![] };
    assert_eq!(none.in_words(), "SAW has found no instrument plugins.\nSAW has found no effect plugins.\n");
    assert_eq!(
        PluginsFound { scanning: true, ..none }.in_words(),
        "SAW is still looking for plugins and has found no instrument plugin yet.\nSAW is still looking for plugins and has found no effect plugin yet.\n"
    );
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

fn effects_of(s: &Session, track: TrackId) -> Vec<String> {
    s.project().tracks().iter().find(|t| t.id == track).unwrap().strip.effects.iter().map(|effect| effect.id.clone()).collect()
}

#[test]
fn claude_adds_a_found_effect_at_the_end_of_a_track_as_one_step_with_a_card_keeping_a_proposal_open() {
    let mut band = a_synth_drums_and_vocals();
    let scan = the_scan();
    let open = open_proposal_on(&mut band.session, "Synth", 1);

    let first = band.session.change_track(TrackChange::AddEffect { track: "Synth", effect: ECHO, found: &scan }).unwrap();
    let second = band.session.change_track(TrackChange::AddEffect { track: "Synth", effect: DELAY, found: &scan }).unwrap();

    assert_eq!(first.changes, vec!["Added the effect \"Fake Echo\" to the track \"Synth\", in place 1".to_string()]);
    assert_eq!(second.changes, vec!["Added the effect \"Fake Delay\" to the track \"Synth\", in place 2".to_string()]);
    assert_ne!(first.step, second.step);
    assert_eq!((second.proposal_set_aside, band.session.proposal()), (None, Some(&open)));
    assert_eq!(effects_of(&band.session, band.synth), vec![ECHO, DELAY]);
    band.session.undo().unwrap();
    assert_eq!(effects_of(&band.session, band.synth), vec![ECHO]);
}

#[test]
fn an_effect_claude_adds_starts_with_the_state_its_finding_gives() {
    let mut band = a_synth_drums_and_vocals();
    let mut scan = the_scan();
    scan.effects.iter_mut().filter(|found| found.id == ECHO).for_each(|found| found.starts_with = vec![50, 40]);

    band.session.change_track(TrackChange::AddEffect { track: "Synth", effect: ECHO, found: &scan }).unwrap();

    let synth = band.session.project().tracks().iter().find(|t| t.id == band.synth).unwrap();
    assert_eq!(synth.strip.effects, vec![PluginRef { id: ECHO.to_string(), state: vec![50, 40] }]);
}

#[test]
fn claude_adds_the_same_effect_twice_and_effects_on_an_audio_or_drum_track() {
    let mut band = a_synth_drums_and_vocals();
    let scan = the_scan();
    let vocals = band.session.project().tracks()[2].id;

    for track in ["Synth", "Synth", "Drums", "Vocals"] {
        band.session.change_track(TrackChange::AddEffect { track, effect: ECHO, found: &scan }).unwrap();
    }

    assert_eq!(effects_of(&band.session, band.synth), vec![ECHO, ECHO]);
    assert_eq!((effects_of(&band.session, band.drums), effects_of(&band.session, vocals)), (vec![ECHO.to_string()], vec![ECHO.to_string()]));
}

#[test]
fn claude_removes_an_effect_by_its_place_as_one_step_and_undo_puts_it_back_there_with_its_state() {
    let mut band = a_synth_drums_and_vocals();
    let scan = the_scan();
    let echo_turned = PluginRef { id: ECHO.to_string(), state: vec![3, 1] };
    band.session.edit(vec![saw_core::Command::AddEffect { strip: saw_core::StripKey::Track(band.synth), effect: echo_turned.clone() }]).unwrap();
    band.session.change_track(TrackChange::AddEffect { track: "Synth", effect: DELAY, found: &scan }).unwrap();
    let open = open_proposal_on(&mut band.session, "Synth", 1);

    let made = band.session.change_track(TrackChange::RemoveEffect { track: "Synth", place: 0, found: &scan }).unwrap();

    assert_eq!(made.changes, vec!["Removed the effect \"Fake Echo\" from place 1 on the track \"Synth\"".to_string()]);
    assert_eq!((made.proposal_set_aside, band.session.proposal()), (None, Some(&open)));
    assert_eq!(effects_of(&band.session, band.synth), vec![DELAY]);
    band.session.undo().unwrap();
    assert_eq!(band.session.project().tracks()[0].strip.effects[0], echo_turned);
    assert_eq!(effects_of(&band.session, band.synth), vec![ECHO, DELAY]);
}

#[test]
fn an_effect_no_scan_knows_is_removed_and_named_by_its_id() {
    let mut band = a_synth_drums_and_vocals();
    let gone = "au:aufx:Gone:ACME";
    band.session.edit(vec![saw_core::Command::AddEffect { strip: saw_core::StripKey::Track(band.synth), effect: PluginRef { id: gone.to_string(), state: vec![] } }]).unwrap();

    let made = band.session.change_track(TrackChange::RemoveEffect { track: "Synth", place: 0, found: &the_scan() }).unwrap();

    assert_eq!(made.changes, vec![format!("Removed the effect \"{gone}\" from place 1 on the track \"Synth\"")]);
}

#[test]
fn an_effect_not_found_an_instrument_or_one_asked_for_while_saw_still_looks_is_refused_saying_why() {
    let mut band = a_synth_drums_and_vocals();
    let (scan, scanning) = (the_scan(), still_scanning());
    let add = |effect, found| TrackChange::AddEffect { track: "Synth", effect, found };
    let gone = "au:aufx:Gone:ACME";

    assert_eq!(
        refusal(&mut band.session, add(gone, &scan)),
        format!("nothing was changed: SAW has found no effect plugin with the id \"{gone}\". Give the id of one of the effect plugins <project_context> lists.")
    );
    assert_eq!(
        refusal(&mut band.session, add(gone, &scanning)),
        format!("nothing was changed: SAW is still looking for plugins and has not found \"{gone}\" yet. Say so to the user, and try again once it is listed in <project_context>.")
    );
    assert_eq!(
        refusal(&mut band.session, add(SAMPLER, &scan)),
        "nothing was changed: \"Fake Sampler\" is an instrument plugin, not an effect, so it cannot be one of a track's effects. Use set_plugin to have a track play it."
    );
    assert_eq!(
        refusal(&mut band.session, TrackChange::AddEffect { track: "Keys", effect: ECHO, found: &scan }),
        "nothing was changed: there is no track named \"Keys\". The tracks are: \"Synth\", \"Drums\", \"Vocals\"."
    );
    band.session.change_track(add(DELAY, &scanning)).unwrap();
    assert_eq!(effects_of(&band.session, band.synth), vec![DELAY]);
}

#[test]
fn a_place_past_a_tracks_effects_is_refused_naming_the_effects_it_has() {
    let mut band = a_synth_drums_and_vocals();
    let scan = the_scan();
    let remove = |place| TrackChange::RemoveEffect { track: "Synth", place, found: &scan };

    assert_eq!(refusal(&mut band.session, remove(0)), "nothing was changed: the track \"Synth\" has no effects.");
    band.session.change_track(TrackChange::AddEffect { track: "Synth", effect: ECHO, found: &scan }).unwrap();
    band.session.change_track(TrackChange::AddEffect { track: "Synth", effect: DELAY, found: &scan }).unwrap();

    assert_eq!(
        refusal(&mut band.session, remove(2)),
        "nothing was changed: the track \"Synth\" has no effect in place 3. Its effects are: \"Fake Echo\" in place 1, \"Fake Delay\" in place 2."
    );
    assert_eq!(effects_of(&band.session, band.synth), vec![ECHO, DELAY]);
}

#[test]
fn claude_moves_an_effect_onto_another_track_last_among_its_effects_as_one_step_with_its_state() {
    let mut band = a_synth_drums_and_vocals();
    let scan = the_scan();
    let echo_turned = PluginRef { id: ECHO.to_string(), state: vec![3, 1] };
    band.session.edit(vec![saw_core::Command::AddEffect { strip: saw_core::StripKey::Track(band.synth), effect: echo_turned.clone() }]).unwrap();
    band.session.change_track(TrackChange::AddEffect { track: "Vocals", effect: DELAY, found: &scan }).unwrap();
    let open = open_proposal_on(&mut band.session, "Synth", 1);

    let made = band.session.change_track(TrackChange::MoveEffect { track: "Synth", place: 0, to: "Vocals", found: &scan }).unwrap();

    assert_eq!(made.changes, vec!["Moved the effect \"Fake Echo\" from place 1 on the track \"Synth\" to place 2 on the track \"Vocals\"".to_string()]);
    assert_eq!((made.proposal_set_aside, band.session.proposal()), (None, Some(&open)));
    assert!(effects_of(&band.session, band.synth).is_empty());
    assert_eq!(band.session.project().tracks()[2].strip.effects, vec![PluginRef { id: DELAY.to_string(), state: vec![] }, echo_turned]);
    band.session.undo().unwrap();
    assert_eq!(effects_of(&band.session, band.synth), vec![ECHO]);
}

#[test]
fn claude_moving_an_effect_last_on_its_own_track_reorders_it_and_one_last_already_or_in_no_such_place_is_refused() {
    let mut band = a_synth_drums_and_vocals();
    let scan = the_scan();
    band.session.change_track(TrackChange::AddEffect { track: "Synth", effect: ECHO, found: &scan }).unwrap();
    band.session.change_track(TrackChange::AddEffect { track: "Synth", effect: DELAY, found: &scan }).unwrap();
    let moved = |place, to| TrackChange::MoveEffect { track: "Synth", place, to, found: &scan };

    band.session.change_track(moved(0, "Synth")).unwrap();

    assert_eq!(effects_of(&band.session, band.synth), vec![DELAY, ECHO]);
    assert_eq!(refusal(&mut band.session, moved(1, "Synth")), "nothing was changed: the effect is already last on the track \"Synth\".");
    assert_eq!(
        refusal(&mut band.session, moved(2, "Vocals")),
        "nothing was changed: the track \"Synth\" has no effect in place 3. Its effects are: \"Fake Delay\" in place 1, \"Fake Echo\" in place 2."
    );
    assert_eq!(refusal(&mut band.session, moved(0, "Keys")), "nothing was changed: there is no track named \"Keys\". The tracks are: \"Synth\", \"Drums\", \"Vocals\".");
}

#[test]
fn claude_switches_an_effect_off_and_on_as_one_step_each_with_a_card_keeping_a_proposal_open() {
    let mut band = a_synth_drums_and_vocals();
    let scan = the_scan();
    band.session.change_track(TrackChange::AddEffect { track: "Synth", effect: ECHO, found: &scan }).unwrap();
    band.session.change_track(TrackChange::AddEffect { track: "Synth", effect: DELAY, found: &scan }).unwrap();
    let open = open_proposal_on(&mut band.session, "Synth", 1);
    let switched = |place, on| TrackChange::SwitchEffect { track: "Synth", place, on, found: &scan };

    let off = band.session.change_track(switched(1, false)).unwrap();

    assert_eq!(off.changes, vec!["Switched off the effect \"Fake Delay\" in place 2 on the track \"Synth\"".to_string()]);
    assert_eq!((off.proposal_set_aside, band.session.proposal()), (None, Some(&open)));
    assert_eq!(band.session.project().tracks()[0].strip.effects_on, vec![true, false]);
    let on = band.session.change_track(switched(1, true)).unwrap();
    assert_eq!(on.changes, vec!["Switched on the effect \"Fake Delay\" in place 2 on the track \"Synth\"".to_string()]);
    band.session.undo().unwrap();
    assert_eq!(band.session.project().tracks()[0].strip.effects_on, vec![true, false]);
}

#[test]
fn claude_switching_an_effect_to_how_it_is_or_in_no_such_place_is_refused() {
    let mut band = a_synth_drums_and_vocals();
    let scan = the_scan();
    band.session.change_track(TrackChange::AddEffect { track: "Synth", effect: ECHO, found: &scan }).unwrap();
    let switched = |place, on| TrackChange::SwitchEffect { track: "Synth", place, on, found: &scan };

    assert_eq!(refusal(&mut band.session, switched(0, true)), "nothing was changed: the effect \"Fake Echo\" in place 1 on the track \"Synth\" is already on.");
    band.session.change_track(switched(0, false)).unwrap();
    assert_eq!(refusal(&mut band.session, switched(0, false)), "nothing was changed: the effect \"Fake Echo\" in place 1 on the track \"Synth\" is already off.");
    assert_eq!(
        refusal(&mut band.session, switched(1, false)),
        "nothing was changed: the track \"Synth\" has no effect in place 2. Its effects are: \"Fake Echo\" in place 1."
    );
}

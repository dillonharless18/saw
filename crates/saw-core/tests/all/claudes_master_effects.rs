use crate::common;

use common::open_proposal_on;
use saw_core::{EffectKind, PluginFound, PluginsFound, Project, Session, StripKey, TimeSignature, TrackChange};

const ECHO: &str = "au:aufx:Echo:ACME";
const DELAY: &str = "au:aufx:Dlay:ACME";
const ORGAN: &str = "au:aumu:Orgn:ACME";
const MASTER: &str = "";

fn found(id: &str, name: &str, kind: Option<EffectKind>) -> PluginFound {
    PluginFound { id: id.to_string(), name: name.to_string(), maker: "ACME".to_string(), kind, starts_with: Vec::new() }
}

fn the_scan() -> PluginsFound {
    PluginsFound {
        scanning: false,
        instruments: vec![found(ORGAN, "Fake Organ", None)],
        effects: vec![found(ECHO, "Fake Echo", Some(EffectKind::Delay)), found(DELAY, "Fake Delay", Some(EffectKind::Other))],
    }
}

fn a_synth() -> Session {
    Session::new(Project::empty_with_track_named("Synth", TimeSignature::new(4, 4)))
}

fn master_effects(s: &Session) -> Vec<(String, bool)> {
    let master = s.project().strip(StripKey::Master).unwrap();
    master.effects.iter().zip(&master.effects_on).map(|(effect, on)| (effect.id.clone(), *on)).collect()
}

fn track_effects(s: &Session) -> Vec<String> {
    s.project().tracks()[0].strip.effects.iter().map(|effect| effect.id.clone()).collect()
}

fn on(id: &str) -> (String, bool) {
    (id.to_string(), true)
}

fn off(id: &str) -> (String, bool) {
    (id.to_string(), false)
}

fn with_echo_then_delay_on_the_master(scan: &PluginsFound) -> Session {
    let mut s = a_synth();
    s.change_track(TrackChange::AddEffect { track: MASTER, effect: ECHO, found: scan }).unwrap();
    s.change_track(TrackChange::AddEffect { track: MASTER, effect: DELAY, found: scan }).unwrap();
    s
}

fn refusal(s: &mut Session, change: TrackChange) -> String {
    s.change_track(change).unwrap_err().to_string()
}

#[test]
fn claude_adds_an_effect_to_the_master_by_an_empty_track_as_one_step_with_a_card_keeping_a_proposal_open() {
    let mut s = a_synth();
    let scan = the_scan();
    let open = open_proposal_on(&mut s, "Synth", 1);

    let made = s.change_track(TrackChange::AddEffect { track: MASTER, effect: ECHO, found: &scan }).unwrap();

    assert_eq!(made.changes, vec!["Added the effect \"Fake Echo\" to Master, in place 1".to_string()]);
    assert_eq!(made.proposal_set_aside, None);
    assert_eq!(s.proposal(), Some(&open));
    assert_eq!(master_effects(&s), vec![on(ECHO)]);
    assert_eq!(track_effects(&s), Vec::<String>::new());
    s.undo().unwrap();
    assert_eq!(master_effects(&s), vec![]);
    s.redo().unwrap();
    assert_eq!(master_effects(&s), vec![on(ECHO)]);
}

#[test]
fn an_effect_not_found_or_an_instrument_is_refused_on_the_master_as_on_a_track() {
    let mut s = a_synth();
    let scan = the_scan();

    let not_found = refusal(&mut s, TrackChange::AddEffect { track: MASTER, effect: "au:aufx:Gone:ACME", found: &scan });
    let an_instrument = refusal(&mut s, TrackChange::AddEffect { track: MASTER, effect: ORGAN, found: &scan });

    assert!(not_found.contains("au:aufx:Gone:ACME"), "{not_found}");
    assert!(an_instrument.contains("Fake Organ"), "{an_instrument}");
    assert_eq!(master_effects(&s), vec![]);
}

#[test]
fn claude_switches_a_master_effect_off_and_on_as_one_step_each_with_a_card() {
    let scan = the_scan();
    let mut s = with_echo_then_delay_on_the_master(&scan);

    let off_made = s.change_track(TrackChange::SwitchEffect { track: MASTER, place: 1, on: false, found: &scan }).unwrap();
    assert_eq!(off_made.changes, vec!["Switched off the effect \"Fake Delay\" in place 2 on Master".to_string()]);
    assert_eq!(master_effects(&s), vec![on(ECHO), off(DELAY)]);

    let on_made = s.change_track(TrackChange::SwitchEffect { track: MASTER, place: 1, on: true, found: &scan }).unwrap();
    assert_eq!(on_made.changes, vec!["Switched on the effect \"Fake Delay\" in place 2 on Master".to_string()]);
    assert_eq!(master_effects(&s), vec![on(ECHO), on(DELAY)]);

    s.undo().unwrap();
    assert_eq!(master_effects(&s), vec![on(ECHO), off(DELAY)]);
}

#[test]
fn switching_a_master_effect_to_how_it_is_or_in_no_such_place_is_refused_naming_master() {
    let scan = the_scan();
    let mut s = with_echo_then_delay_on_the_master(&scan);

    let already = refusal(&mut s, TrackChange::SwitchEffect { track: MASTER, place: 0, on: true, found: &scan });
    let no_place = refusal(&mut s, TrackChange::SwitchEffect { track: MASTER, place: 2, on: false, found: &scan });

    assert_eq!(already, "nothing was changed: the effect \"Fake Echo\" in place 1 on Master is already on.");
    assert_eq!(no_place, "nothing was changed: Master has no effect in place 3. Its effects are: \"Fake Echo\" in place 1, \"Fake Delay\" in place 2.");
}

#[test]
fn claude_removes_a_master_effect_by_its_place_and_undo_puts_it_back_there_switched_as_it_was() {
    let scan = the_scan();
    let mut s = with_echo_then_delay_on_the_master(&scan);
    s.change_track(TrackChange::SwitchEffect { track: MASTER, place: 0, on: false, found: &scan }).unwrap();

    let made = s.change_track(TrackChange::RemoveEffect { track: MASTER, place: 0, found: &scan }).unwrap();

    assert_eq!(made.changes, vec!["Removed the effect \"Fake Echo\" from place 1 on Master".to_string()]);
    assert_eq!(master_effects(&s), vec![on(DELAY)]);
    s.undo().unwrap();
    assert_eq!(master_effects(&s), vec![off(ECHO), on(DELAY)]);
}

#[test]
fn removing_from_a_master_with_no_effects_is_refused_saying_it_has_none() {
    let mut s = a_synth();
    let scan = the_scan();

    assert_eq!(refusal(&mut s, TrackChange::RemoveEffect { track: MASTER, place: 0, found: &scan }), "nothing was changed: Master has no effects.");
}

#[test]
fn claude_moves_a_master_effect_last_along_the_masters_own_effects_and_one_last_already_is_refused() {
    let scan = the_scan();
    let mut s = with_echo_then_delay_on_the_master(&scan);

    let made = s.change_track(TrackChange::MoveEffect { track: MASTER, place: 0, to: MASTER, found: &scan }).unwrap();

    assert_eq!(made.changes, vec!["Moved the effect \"Fake Echo\" from place 1 on Master to place 2 on Master".to_string()]);
    assert_eq!(master_effects(&s), vec![on(DELAY), on(ECHO)]);
    assert_eq!(
        refusal(&mut s, TrackChange::MoveEffect { track: MASTER, place: 1, to: MASTER, found: &scan }),
        "nothing was changed: the effect is already last on Master."
    );
    s.undo().unwrap();
    assert_eq!(master_effects(&s), vec![on(ECHO), on(DELAY)]);
}

#[test]
fn an_effect_moves_neither_from_the_master_onto_a_track_nor_from_a_track_onto_the_master() {
    let scan = the_scan();
    let mut s = with_echo_then_delay_on_the_master(&scan);
    s.change_track(TrackChange::AddEffect { track: "Synth", effect: ECHO, found: &scan }).unwrap();

    let off_the_master = refusal(&mut s, TrackChange::MoveEffect { track: MASTER, place: 0, to: "Synth", found: &scan });
    let onto_the_master = refusal(&mut s, TrackChange::MoveEffect { track: "Synth", place: 0, to: MASTER, found: &scan });

    let stays = "nothing was changed: an effect moves only along the master's own effects, or between tracks: never between the master and a track.";
    assert_eq!(off_the_master, stays);
    assert_eq!(onto_the_master, stays);
    assert_eq!(master_effects(&s), vec![on(ECHO), on(DELAY)]);
    assert_eq!(track_effects(&s), vec![ECHO.to_string()]);
}

#[test]
fn a_track_named_by_an_empty_name_for_other_operations_is_still_refused_as_no_such_track() {
    let mut s = a_synth();
    let scan = the_scan();

    let refused = refusal(&mut s, TrackChange::SetPlugin { track: MASTER, plugin: ORGAN, found: &scan });

    assert!(refused.contains("no track"), "{refused}");
}

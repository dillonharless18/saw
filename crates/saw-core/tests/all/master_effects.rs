use crate::common;

use common::{open_proposal_on, refused_changing_nothing, saved_json};
use saw_core::{Command, HandStep, PluginRef, Project, Session, StripKey, TimeSignature};
use serde_json::json;

const LOWPASS: &str = "au:aufx:lpas:appl";
const DELAY: &str = "au:aufx:dely:appl";

fn a_synth() -> Session {
    Session::new(Project::empty_with_track_named("Synth", TimeSignature::new(4, 4)))
}

fn effect(id: &str, state: &[u8]) -> PluginRef {
    PluginRef { id: id.to_string(), state: state.to_vec() }
}

fn lowpass() -> PluginRef {
    effect(LOWPASS, &[])
}

fn delay() -> PluginRef {
    effect(DELAY, &[])
}

fn add(effect: PluginRef) -> Vec<Command> {
    vec![Command::AddEffect { strip: StripKey::Master, effect }]
}

fn remove(place: usize) -> Vec<Command> {
    vec![Command::RemoveEffect { strip: StripKey::Master, place }]
}

fn set(place: usize, effect: PluginRef) -> Vec<Command> {
    vec![Command::SetEffect { strip: StripKey::Master, place, effect }]
}

fn moved(place: usize, to_place: usize) -> Vec<Command> {
    vec![Command::MoveEffect { strip: StripKey::Master, place, to_strip: StripKey::Master, to_place }]
}

fn switched(place: usize, on: bool) -> Vec<Command> {
    vec![Command::SwitchEffect { strip: StripKey::Master, place, on }]
}

fn effects_of(project: &Project) -> Vec<PluginRef> {
    project.strip(StripKey::Master).expect("the master has a strip").effects.clone()
}

fn switches_of(project: &Project) -> Vec<bool> {
    project.strip(StripKey::Master).expect("the master has a strip").effects_on.clone()
}

fn master_through_the_lowpass_and_the_delay() -> Session {
    let mut session = a_synth();
    session.edit(add(lowpass())).unwrap();
    session.edit(add(delay())).unwrap();
    session
}

#[test]
fn a_new_project_has_no_master_effects() {
    assert_eq!(effects_of(a_synth().project()), vec![]);
}

#[test]
fn adding_a_master_effect_puts_it_on_at_the_end_of_the_chain_in_one_undo_step() {
    let mut session = a_synth();
    session.edit(add(lowpass())).unwrap();

    let touched = session.edit(add(delay())).unwrap();

    assert_eq!(touched, vec![], "an effect touches no note");
    assert_eq!(effects_of(session.project()), vec![lowpass(), delay()]);
    assert_eq!(switches_of(session.project()), vec![true, true]);
    assert_eq!(session.done_step_ids().len(), 2);
    session.undo().unwrap();
    assert_eq!(effects_of(session.project()), vec![lowpass()]);
    session.redo().unwrap();
    assert_eq!(effects_of(session.project()), vec![lowpass(), delay()]);
}

#[test]
fn removing_a_master_effect_is_one_undo_step_and_undo_puts_it_back_in_its_place_with_its_state_and_switch() {
    let mut session = master_through_the_lowpass_and_the_delay();
    session.edit(set(0, effect(LOWPASS, &[7]))).unwrap();
    session.edit(switched(0, false)).unwrap();

    session.edit(remove(0)).unwrap();

    assert_eq!(effects_of(session.project()), vec![delay()]);
    session.undo().unwrap();
    assert_eq!(effects_of(session.project()), vec![effect(LOWPASS, &[7]), delay()]);
    assert_eq!(switches_of(session.project()), vec![false, true]);
    session.redo().unwrap();
    assert_eq!(effects_of(session.project()), vec![delay()]);
}

#[test]
fn setting_a_master_effects_state_is_one_undo_step_and_the_state_it_holds_makes_none() {
    let mut session = master_through_the_lowpass_and_the_delay();

    session.edit(set(1, effect(DELAY, &[3, 4]))).unwrap();
    session.edit(set(0, lowpass())).unwrap();

    assert_eq!(effects_of(session.project()), vec![lowpass(), effect(DELAY, &[3, 4])]);
    assert_eq!(session.done_step_ids().len(), 3);
    session.undo().unwrap();
    assert_eq!(effects_of(session.project()), vec![lowpass(), delay()]);
    session.redo().unwrap();
    assert_eq!(effects_of(session.project()), vec![lowpass(), effect(DELAY, &[3, 4])]);
}

#[test]
fn moving_a_master_effect_along_the_chain_is_one_undo_step_and_to_where_it_is_makes_none() {
    let mut session = master_through_the_lowpass_and_the_delay();
    session.edit(switched(1, false)).unwrap();

    session.edit(moved(1, 0)).unwrap();
    session.edit(moved(0, 0)).unwrap();

    assert_eq!(effects_of(session.project()), vec![delay(), lowpass()]);
    assert_eq!(switches_of(session.project()), vec![false, true]);
    assert_eq!(session.done_step_ids().len(), 4);
    session.undo().unwrap();
    assert_eq!(effects_of(session.project()), vec![lowpass(), delay()]);
    assert_eq!(switches_of(session.project()), vec![true, false]);
    session.redo().unwrap();
    assert_eq!(effects_of(session.project()), vec![delay(), lowpass()]);
    assert_eq!(switches_of(session.project()), vec![false, true]);
}

#[test]
fn switching_a_master_effect_is_one_undo_step_and_to_how_it_is_makes_none() {
    let mut session = master_through_the_lowpass_and_the_delay();

    session.edit(switched(1, false)).unwrap();
    session.edit(switched(1, false)).unwrap();

    assert_eq!(switches_of(session.project()), vec![true, false]);
    assert_eq!(session.done_step_ids().len(), 3);
    session.undo().unwrap();
    assert_eq!(switches_of(session.project()), vec![true, true]);
    session.redo().unwrap();
    assert_eq!(switches_of(session.project()), vec![true, false]);
}

#[test]
fn a_master_effect_with_a_blank_id_in_no_such_place_or_of_another_plugin_is_refused_and_changes_nothing() {
    let mut session = master_through_the_lowpass_and_the_delay();

    assert_eq!(refused_changing_nothing(&mut session, add(effect(" ", &[]))), "a plugin needs an id");
    assert_eq!(refused_changing_nothing(&mut session, remove(2)), "\"Master\" has no effect in place 3");
    assert_eq!(refused_changing_nothing(&mut session, set(2, delay())), "\"Master\" has no effect in place 3");
    assert_eq!(refused_changing_nothing(&mut session, switched(2, false)), "\"Master\" has no effect in place 3");
    assert_eq!(refused_changing_nothing(&mut session, moved(2, 0)), "\"Master\" has no effect in place 3");
    assert_eq!(refused_changing_nothing(&mut session, moved(0, 2)), "\"Master\" has no effect in place 3");
    assert_eq!(
        refused_changing_nothing(&mut session, set(0, effect(DELAY, &[1]))),
        "the effect in place 1 on \"Master\" is \"au:aufx:lpas:appl\", not \"au:aufx:dely:appl\""
    );
    assert_eq!(session.done_step_ids().len(), 2);
}

#[test]
fn an_open_proposal_stays_open_through_every_master_effect_change() {
    let mut session = a_synth();
    let open = open_proposal_on(&mut session, "Synth", 1);

    for step in [add(lowpass()), add(delay()), set(0, effect(LOWPASS, &[1])), moved(0, 1), switched(0, false), remove(0)] {
        assert!(!session.would_set_aside(&HandStep::Edit(step.clone())));
        session.edit(step).unwrap();
    }
    session.undo().unwrap();

    assert_eq!(session.proposal(), Some(&open));
    assert!(session.set_aside().is_empty());
}

#[test]
fn master_effects_save_and_reopen_in_order_with_their_state_and_switches() {
    let mut session = master_through_the_lowpass_and_the_delay();
    session.edit(set(1, effect(DELAY, &[9]))).unwrap();
    session.edit(switched(0, false)).unwrap();

    let reopened = Project::from_file_text(&session.project().to_file_text()).unwrap();

    assert_eq!(effects_of(&reopened), vec![lowpass(), effect(DELAY, &[9])]);
    assert_eq!(switches_of(&reopened), vec![false, true]);
    assert_eq!(&reopened, session.project());
}

#[test]
fn the_file_lists_the_master_effects_only_when_there_are_some() {
    let mut session = master_through_the_lowpass_and_the_delay();
    session.edit(switched(1, false)).unwrap();

    let slots: Vec<u32> = session.project().strip(StripKey::Master).unwrap().effect_slots.iter().map(|slot| slot.id.0).collect();
    assert_eq!(
        saved_json(session.project())["master_effects"],
        json!([{"id": LOWPASS, "state": "", "slot": slots[0]}, {"id": DELAY, "state": "", "on": false, "slot": slots[1]}])
    );
    assert!(saved_json(a_synth().project()).get("master_effects").is_none());
}

#[test]
fn a_file_with_a_blank_master_effect_id_is_refused_as_damaged() {
    let mut file = saved_json(master_through_the_lowpass_and_the_delay().project());
    file["master_effects"][1]["id"] = json!(" ");

    let refusal = Project::from_file_text(&file.to_string()).unwrap_err().to_string();

    assert!(refusal.contains("the master") && refusal.contains("effect 2"), "{refusal}");
}

#[test]
fn a_saved_master_effect_with_no_switch_opens_switched_on() {
    let mut file = saved_json(master_through_the_lowpass_and_the_delay().project());
    file["master_effects"] = json!([{"id": DELAY, "state": ""}]);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(effects_of(&opened), vec![delay()]);
    assert_eq!(switches_of(&opened), vec![true]);
}

#[test]
fn claudes_context_names_the_master_effects_in_order_with_any_switched_off() {
    let mut session = master_through_the_lowpass_and_the_delay();
    session.edit(switched(1, false)).unwrap();

    let context = session.chat_context(&[], None);

    assert!(context.contains(&format!(" Master heard through the effects \"{LOWPASS}\" then \"{DELAY}\" (switched off).")), "{context}");
}

#[test]
fn claudes_context_names_a_single_master_effect_and_nothing_where_there_are_none() {
    let mut session = a_synth();
    assert!(!session.chat_context(&[], None).contains("Master heard"));

    session.edit(add(delay())).unwrap();

    let context = session.chat_context(&[], None);
    assert!(context.contains(&format!(" Master heard through the effect \"{DELAY}\".")), "{context}");
}

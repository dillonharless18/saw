use std::time::Instant;

use saw_plugin_host::{Edit, Host, Probed, Preset, Refused, Reply, Request, Setup, fake, no_sounds_of_its_own, preset_numbered};

use crate::common::{A4, MOST_FRAMES_A_BLOCK, SAMPLE_RATE, loaded, on, rendered};

const SOUNDS: &str = "sounds";
const FAKE_SOUNDS: &str = "fake:sounds";
const FULL: [u8; 4] = 1.0f32.to_le_bytes();
const HALF: [u8; 4] = 0.5f32.to_le_bytes();
const WHISPER: [u8; 4] = 0.125f32.to_le_bytes();
const SOFT: i32 = 1;
const UNLISTED: i32 = 7;

fn fake(name: &str) -> Box<dyn Probed> {
    fake::probed(name, Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: MOST_FRAMES_A_BLOCK }).expect("a fake loads")
}

fn preset(number: i32, name: &str) -> Preset {
    Preset { number, name: name.to_string() }
}

fn state_of(host: &mut Host) -> Vec<u8> {
    let Reply::State { state } = host.answer(Request::GetState) else { panic!("a state") };
    state
}

fn ticked(host: &mut Host) -> Vec<Vec<u8>> {
    host.tick(Instant::now());
    host.take_edited().into_iter().map(|edited| edited.state).collect()
}

#[test]
fn the_fake_with_sounds_lists_its_factory_presets_by_number_and_name() {
    assert_eq!(fake(SOUNDS).presets(), vec![preset(0, "Full"), preset(1, "Soft"), preset(2, "Whisper")]);
}

#[test]
fn picking_a_sound_changes_the_state_a_project_saves_and_is_heard_as_a_whole_state_change() {
    let mut sounds = fake(SOUNDS);
    assert_eq!(sounds.pick_preset(SOFT), Ok(()));
    assert_eq!(sounds.state(), Ok(HALF.to_vec()));
    assert_eq!(sounds.edits(), vec![Edit::Replaced]);
}

#[test]
fn a_picked_sound_is_heard_and_a_project_holding_its_state_sounds_the_same() {
    let mut picked = loaded(FAKE_SOUNDS);
    let mut restored = loaded(FAKE_SOUNDS);
    let untouched = rendered(&mut loaded(FAKE_SOUNDS), &[on(0, A4)]);
    picked.answer(Request::OpenWindow { title: "Bass".to_string() });
    restored.answer(Request::SetState { state: state_of(&mut picked) });
    let soft = rendered(&mut picked, &[on(0, A4)]);
    assert_ne!(soft, untouched);
    assert_eq!(soft, rendered(&mut restored, &[on(0, A4)]));
}

#[test]
fn a_sound_the_plugin_does_not_list_is_refused_and_changes_nothing() {
    let mut sounds = fake(SOUNDS);
    assert_eq!(sounds.pick_preset(UNLISTED), Err(Refused(format!("this plugin lists no sound numbered {UNLISTED}"))));
    assert_eq!(sounds.state(), Ok(FULL.to_vec()));
    assert_eq!(sounds.edits(), Vec::<Edit>::new());
}

#[test]
fn a_plugin_with_no_sounds_of_its_own_lists_none_and_refuses_a_pick() {
    let mut controls = fake("controls");
    assert_eq!(controls.presets(), Vec::<Preset>::new());
    assert_eq!(controls.pick_preset(0), Err(Refused("this plugin has no sounds of its own".to_string())));
}

#[test]
fn a_restored_state_is_heard_as_a_whole_state_change_as_an_audio_units_is() {
    let mut sounds = fake(SOUNDS);
    sounds.set_state(&HALF).expect("a level is taken");
    assert_eq!(sounds.edits(), vec![Edit::Replaced]);
}

#[test]
fn after_a_state_is_restored_the_window_picks_the_sound_after_the_one_it_holds() {
    let mut host = loaded(FAKE_SOUNDS);
    host.answer(Request::SetState { state: HALF.to_vec() });
    host.answer(Request::OpenWindow { title: "Bass".to_string() });
    assert_eq!(state_of(&mut host), WHISPER.to_vec());
}

#[test]
fn a_preset_is_found_by_its_number_among_those_listed() {
    let presets = [preset(0, "Small Room"), preset(4, "Large Hall")];
    assert_eq!(preset_numbered(&presets, 4), Ok(&presets[1]));
    assert!(preset_numbered(&presets, 1).is_err());
    assert_eq!(preset_numbered(&[], 0), Err(no_sounds_of_its_own()));
}

#[test]
fn a_sound_picked_in_the_window_is_one_undoable_edit_and_undo_makes_none() {
    let mut host = loaded(FAKE_SOUNDS);
    assert_eq!(host.answer(Request::OpenWindow { title: "Bass".to_string() }), Reply::WindowOpened);
    assert_eq!(ticked(&mut host), vec![HALF.to_vec()]);
    assert_eq!(host.answer(Request::SetState { state: FULL.to_vec() }), Reply::StateSet);
    assert_eq!(ticked(&mut host), Vec::<Vec<u8>>::new());
    assert_eq!(state_of(&mut host), FULL.to_vec());
}

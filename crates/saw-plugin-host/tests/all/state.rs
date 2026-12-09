use saw_plugin_host::{Reply, Request};

use crate::common::{A4, FAKE_TONE, host_with_the_fake, loaded, on, rendered};

fn state_of(host: &mut saw_plugin_host::Host) -> Vec<u8> {
    let Reply::State { state } = host.answer(Request::GetState) else {
        panic!("a state")
    };
    state
}

const HALF_LEVEL: [u8; 4] = 0.5f32.to_le_bytes();

#[test]
fn a_state_set_comes_back_as_the_same_bytes() {
    let mut host = loaded(FAKE_TONE);
    assert_eq!(
        host.answer(Request::SetState {
            state: HALF_LEVEL.to_vec()
        }),
        Reply::StateSet
    );
    assert_eq!(state_of(&mut host), HALF_LEVEL);
}

#[test]
fn a_state_taken_out_of_one_plugin_makes_another_sound_the_same() {
    let mut first = loaded(FAKE_TONE);
    first.answer(Request::SetState {
        state: HALF_LEVEL.to_vec(),
    });
    let state = state_of(&mut first);
    let mut second = loaded(FAKE_TONE);
    second.answer(Request::SetState { state });
    let quiet = rendered(&mut first, &[on(0, A4)]);
    assert_eq!(quiet, rendered(&mut second, &[on(0, A4)]));
    assert_ne!(quiet, rendered(&mut loaded(FAKE_TONE), &[on(0, A4)]));
}

#[test]
fn a_fresh_fake_starts_at_full_level() {
    assert_eq!(state_of(&mut loaded(FAKE_TONE)), 1.0f32.to_le_bytes());
}

#[test]
fn a_state_the_plugin_cannot_read_is_refused_and_changes_nothing() {
    let mut host = loaded(FAKE_TONE);
    for state in [
        vec![1, 2, 3],
        f32::NAN.to_le_bytes().to_vec(),
        (-1.0f32).to_le_bytes().to_vec(),
    ] {
        assert!(matches!(
            host.answer(Request::SetState { state }),
            Reply::Refused { .. }
        ));
    }
    assert_eq!(state_of(&mut host), 1.0f32.to_le_bytes());
}

#[test]
fn no_state_without_a_plugin() {
    let mut host = host_with_the_fake();
    assert_eq!(
        host.answer(Request::GetState),
        Reply::Refused {
            reason: "no plugin is loaded".to_string()
        }
    );
    assert_eq!(
        host.answer(Request::SetState {
            state: HALF_LEVEL.to_vec()
        }),
        Reply::Refused {
            reason: "no plugin is loaded".to_string()
        }
    );
}

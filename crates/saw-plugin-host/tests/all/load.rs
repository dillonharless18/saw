use saw_plugin_host::{Reply, Request};

use crate::common::host_with_the_fake;

fn refusal_of(id: &str) -> String {
    let Reply::Refused { reason } = host_with_the_fake().answer(Request::Load { id: id.to_string() }) else { panic!("{id} refused") };
    reason
}

#[test]
fn a_format_the_host_was_not_given_is_refused_in_words() {
    assert_eq!(refusal_of("vst3:0123"), "this host has no plugin format \"vst3\"");
}

#[test]
fn an_id_with_no_format_is_refused_in_words() {
    assert_eq!(refusal_of("tone"), "\"tone\" names no plugin format before a colon");
}

#[test]
fn the_fake_format_loads_only_its_tone_its_late_tone_its_fragile_tone_its_delayed_tone_its_knob_its_stuck_tone_its_quieter_effect_its_tone_that_needs_an_app_its_brittle_effect_its_lagging_effect_its_chatty_tone_its_tone_with_sounds_its_typist_its_tone_with_programs_its_heavy_tone_its_tone_with_controls_its_tone_that_keeps_time_its_slow_tone_its_slow_pass_through_effect_its_plugins_that_forget_or_are_slow_to_take_their_contents_and_its_swept_effects() {
    assert_eq!(refusal_of("fake:choir"), "the fake format has only \"tone\", \"late\", \"fragile\", \"delayed\", \"knob\", \"stuck\", \"quieter\", \"needs-an-app\", \"brittle\", \"lagging\", \"chatty\", \"sounds\", \"typist\", \"programs\", \"heavy\", \"controls\", \"keeps-time\", \"slow\", \"slow-through\", \"told-time\", \"forgetful\", \"forgetful-told\", \"never-holds\", \"slow-to-take\", \"swept\", \"swept-untold-hand\" and \"swept-told-hand\", not \"choir\"");
}

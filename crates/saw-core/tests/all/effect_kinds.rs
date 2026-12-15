use saw_core::EffectKind;

fn kind_of(declared: &[&str]) -> EffectKind {
    EffectKind::declared_by(&declared.iter().map(|text| text.to_string()).collect::<Vec<_>>())
}

#[test]
fn apples_audio_units_are_grouped_by_the_tags_their_bundles_declare() {
    assert_eq!(kind_of(&["Effects", "Equalizer"]), EffectKind::Eq);
    assert_eq!(kind_of(&["Effects", "Delay"]), EffectKind::Delay);
    assert_eq!(kind_of(&["Effects", "Dynamics Processor"]), EffectKind::Dynamics);
    assert_eq!(kind_of(&["Effects", "Reverb"]), EffectKind::Reverb);
    assert_eq!(kind_of(&["Effects", "Distortion"]), EffectKind::Distortion);
    assert_eq!(kind_of(&["Effects", "Filter"]), EffectKind::Filter);
    assert_eq!(kind_of(&["Effects", "Pitch"]), EffectKind::Pitch);
    assert_eq!(kind_of(&["Time Effect", "Pitch"]), EffectKind::Pitch);
}

#[test]
fn vst3_effects_are_grouped_by_their_sub_categories() {
    assert_eq!(kind_of(&["Fx|EQ"]), EffectKind::Eq);
    assert_eq!(kind_of(&["Fx|Dynamics"]), EffectKind::Dynamics);
    assert_eq!(kind_of(&["Fx|Delay"]), EffectKind::Delay);
    assert_eq!(kind_of(&["Fx|Reverb"]), EffectKind::Reverb);
    assert_eq!(kind_of(&["Fx|Modulation"]), EffectKind::Modulation);
    assert_eq!(kind_of(&["Fx|Distortion"]), EffectKind::Distortion);
    assert_eq!(kind_of(&["Fx|Filter"]), EffectKind::Filter);
    assert_eq!(kind_of(&["Fx|Pitch Shift"]), EffectKind::Pitch);
    assert_eq!(kind_of(&["Fx|Reverb|Stereo"]), EffectKind::Reverb);
}

#[test]
fn a_plugin_declaring_several_kinds_goes_under_the_one_first_in_the_kinds_order_whatever_order_it_declares_them() {
    assert_eq!(kind_of(&["Effects", "Filter", "Equalizer"]), EffectKind::Eq);
    assert_eq!(kind_of(&["Fx|Filter|EQ"]), EffectKind::Eq);
    assert_eq!(kind_of(&["Fx|Distortion", "Fx|Dynamics"]), EffectKind::Dynamics);
}

#[test]
fn a_kind_is_read_whatever_its_case() {
    assert_eq!(kind_of(&["fx|reverb"]), EffectKind::Reverb);
    assert_eq!(kind_of(&["EQUALIZER"]), EffectKind::Eq);
}

#[test]
fn a_plugin_that_declares_nothing_usable_goes_under_other() {
    assert_eq!(kind_of(&[]), EffectKind::Other);
    assert_eq!(kind_of(&["Effect"]), EffectKind::Other);
    assert_eq!(kind_of(&["Effect", "ARA"]), EffectKind::Other);
    assert_eq!(kind_of(&["Fx"]), EffectKind::Other);
    assert_eq!(kind_of(&["Fx|Analyzer"]), EffectKind::Other);
    assert_eq!(kind_of(&["Effects"]), EffectKind::Other);
}

#[test]
fn the_kinds_come_in_a_fixed_order_each_with_its_word() {
    let words: Vec<&str> = EffectKind::ALL.iter().map(|kind| kind.word()).collect();
    assert_eq!(words, ["EQ", "Dynamics", "Delay", "Reverb", "Modulation", "Distortion", "Filter", "Pitch", "Other"]);
}

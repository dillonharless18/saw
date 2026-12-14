use crate::common;

use common::open_proposal_on;
use saw_core::{
    PluginRef, Project, Session, Sound, SoundSetting, SoundSettingAsked, SoundSettings, SoundSettingsRefusal, TimeSignature, TrackChange, TrackId, TrackKind,
    Wave, WaveKind, sound_settings_applied, sound_settings_asked,
};

struct Band {
    session: Session,
    flute: TrackId,
}

fn a_flute_bass_drums_and_vocals() -> Band {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let flute = project.add_track_playing("Flute", Sound::Flute);
    project.add_track_playing("Bass", Sound::Bass);
    project.add_track_playing("Drums", Sound::DrumKit);
    project.add_track_of_kind("Vocals", TrackKind::Audio);
    Band { session: Session::new(project), flute }
}

fn flute() -> SoundSettings {
    Sound::Flute.default_settings().unwrap()
}

fn settings_of(s: &Session, track: TrackId) -> SoundSettings {
    s.project().tracks().iter().find(|t| t.id == track).unwrap().sound_settings().unwrap()
}

fn tweak_of(s: &Session, track: TrackId) -> Option<SoundSettings> {
    s.project().tracks().iter().find(|t| t.id == track).unwrap().settings_tweaked
}

fn set(s: &mut Session, track: &str, said: &str) -> Vec<String> {
    s.change_track(TrackChange::SetSoundSettings { track, said }).unwrap().changes
}

fn refusal(s: &mut Session, track: &str, said: &str) -> String {
    s.change_track(TrackChange::SetSoundSettings { track, said }).unwrap_err().to_string()
}

fn applied(said: &str, now: SoundSettings) -> Result<SoundSettings, SoundSettingsRefusal> {
    sound_settings_applied(&sound_settings_asked(said)?, now, &flute())
}

#[test]
fn the_text_names_each_setting_with_a_number_or_default_in_any_of_the_usual_separators() {
    assert_eq!(
        sound_settings_asked("breath 0.3, vibrato=0.01; attack: default\nwave pulse, wave default, default"),
        Ok(vec![
            SoundSettingAsked::Set(SoundSetting::Breath, 0.3),
            SoundSettingAsked::Set(SoundSetting::Vibrato, 0.01),
            SoundSettingAsked::Back(SoundSetting::Attack),
            SoundSettingAsked::WaveTo(WaveKind::Pulse),
            SoundSettingAsked::WaveBack,
            SoundSettingAsked::AllBack,
        ])
    );
}

#[test]
fn text_that_names_no_setting_or_an_unknown_one_or_no_number_is_refused_saying_why() {
    assert_eq!(sound_settings_asked(" , "), Err(SoundSettingsRefusal::NothingAsked));
    assert_eq!(
        sound_settings_asked("airiness 0.3").unwrap_err().to_string(),
        "there is no sound setting \"airiness\". The settings are wave, apart, width, fm_depth, fm_ratio, sine_1, sine_2, sine_3, sine_4, \
         sine_6, loudness, attack, decay, sustain, release, brightness, start_brightness, start_fades, sine_under, vibrato, breath"
    );
    assert_eq!(sound_settings_asked("breath lots").unwrap_err().to_string(), "breath takes a number, or \"default\" (got \"lots\")");
    assert_eq!(sound_settings_asked("breath").unwrap_err().to_string(), "breath has no value: give a number, or \"default\"");
    assert_eq!(sound_settings_asked("breath NaN").unwrap_err().to_string(), "breath takes a number, or \"default\" (got \"NaN\")");
    assert_eq!(
        sound_settings_asked("wave square").unwrap_err().to_string(),
        "there is no wave \"square\". The waves are saw, two_saws, pulse, fm, sines, or \"default\""
    );
}

#[test]
fn asked_settings_apply_in_order_so_a_new_wave_takes_its_own_setting_after_it() {
    let pulse = applied("wave pulse, width 0.3", flute()).unwrap();
    assert_eq!(pulse.wave, Wave::Pulse { width: 0.3 });

    assert_eq!(
        applied("width 0.3", flute()).unwrap_err().to_string(),
        "width is a setting of the pulse wave, and the sound's wave is fm: give \"wave pulse\" before it"
    );
}

#[test]
fn default_puts_one_setting_back_and_alone_puts_back_the_whole_sound() {
    let tweaked = applied("breath 0.4, vibrato 0.02", flute()).unwrap();

    assert_eq!(applied("breath default", tweaked).unwrap(), SoundSettings { breath: flute().breath, ..tweaked });
    assert_eq!(applied("default", tweaked).unwrap(), flute());
}

#[test]
fn a_wave_the_sound_does_not_have_starts_and_goes_back_as_the_window_starts_it() {
    let sines = applied("wave sines, sine_2 0.9", flute()).unwrap();

    assert_eq!(sines.wave, Wave::Sines { levels: [1.0, 0.9, 0.3, 0.2, 0.1] });
    assert_eq!(applied("sine_2 default", sines).unwrap().wave, WaveKind::Sines.starting());
    assert_eq!(applied("wave default", sines).unwrap().wave, flute().wave);
    assert_eq!(applied("wave fm", sines).unwrap().wave, flute().wave);
}

#[test]
fn claude_sets_two_settings_as_one_step_with_a_card_and_undo_puts_them_back() {
    let mut band = a_flute_bass_drums_and_vocals();

    let card = set(&mut band.session, "Flute", "breath 0.3, vibrato 0.01");

    assert_eq!(card, vec!["Sound settings of \"Flute\": vibrato 0.004 → 0.01, breath 0.05 → 0.3".to_string()]);
    assert_eq!(settings_of(&band.session, band.flute), SoundSettings { breath: 0.3, vibrato_depth: 0.01, ..flute() });
    band.session.undo().unwrap();
    assert_eq!(tweak_of(&band.session, band.flute), None);
}

#[test]
fn claude_puts_the_whole_sound_back_and_the_card_says_it_is_the_sounds_own_again() {
    let mut band = a_flute_bass_drums_and_vocals();
    set(&mut band.session, "Flute", "breath 0.3, wave pulse");

    let card = set(&mut band.session, "Flute", "default");

    assert_eq!(card, vec!["Sound settings of \"Flute\": wave pulse → fm, fm_depth 0.5, fm_ratio 1, breath 0.3 → 0.05, all as Flute's own".to_string()]);
    assert_eq!(tweak_of(&band.session, band.flute), None);
}

#[test]
fn a_change_of_sound_settings_keeps_an_open_proposal_open() {
    let mut band = a_flute_bass_drums_and_vocals();
    let open = open_proposal_on(&mut band.session, "Flute", 1);

    let made = band.session.change_track(TrackChange::SetSoundSettings { track: "Flute", said: "breath 0.2" }).unwrap();

    assert_eq!(made.proposal_set_aside, None);
    assert_eq!(band.session.proposal(), Some(&open));
}

#[test]
fn claude_is_refused_politely_on_a_plugin_track_an_audio_track_and_the_drum_kit() {
    let mut band = a_flute_bass_drums_and_vocals();
    band.session
        .edit(vec![saw_core::Command::SetTrackInstrument { track: band.flute, instrument: Some(PluginRef { id: "au:aumu:Smpl:ACME".to_string(), state: Vec::new() }) }])
        .unwrap();

    assert_eq!(
        refusal(&mut band.session, "Flute", "breath 0.3"),
        "nothing was changed: the track \"Flute\" plays the plugin \"au:aumu:Smpl:ACME\" in place of its built-in sound, so its sound \
         settings are not heard. Give it its built-in sound back first (clear_plugin) to change them."
    );
    assert_eq!(refusal(&mut band.session, "Vocals", "breath 0.3"), "nothing was changed: \"Vocals\" is an audio track, so it has no sound settings");
    assert_eq!(refusal(&mut band.session, "Drums", "breath 0.3"), "nothing was changed: \"Drums\" plays Drums, which has no sound settings");
}

#[test]
fn a_value_out_of_bounds_an_unknown_setting_and_settings_already_as_asked_are_refused_and_change_nothing() {
    let mut band = a_flute_bass_drums_and_vocals();

    assert_eq!(refusal(&mut band.session, "Flute", "breath 2"), "nothing was changed: the breath is a number from 0 to 1 (got 2)");
    assert!(refusal(&mut band.session, "Flute", "airiness 2").starts_with("nothing was changed: there is no sound setting \"airiness\"."));
    assert_eq!(refusal(&mut band.session, "Flute", "breath 0.05"), "nothing was changed: the track is already as asked");
    assert_eq!(tweak_of(&band.session, band.flute), None);
    assert_eq!(band.session.undo().unwrap(), None);
}

#[test]
fn claudes_context_lists_only_the_settings_that_differ_from_the_sounds_own() {
    let mut band = a_flute_bass_drums_and_vocals();
    assert!(!band.session.project().overview().contains("sound settings"));

    set(&mut band.session, "Flute", "breath 0.3, brightness 1800");

    let overview = band.session.project().overview();
    assert!(
        overview.contains("\"Flute\" (a flute; sound settings changed from Flute's: brightness 1800 (Flute's 2600) and breath 0.3 (Flute's 0.05)):"),
        "{overview}"
    );
    assert_eq!(overview.matches("sound settings").count(), 1, "{overview}");
}

#[test]
fn the_ranges_claude_is_told_are_the_ones_the_core_holds_settings_to() {
    let words: serde_json::Value = serde_json::from_str(include_str!("../../src/sound_setting_words.json")).unwrap();

    assert_eq!(words["ranges"], saw_core::sound_setting_ranges_in_words());
}

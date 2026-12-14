use crate::common;

use common::{refused_changing_nothing, saved_json, saved_track, track_in};
use saw_core::{Command, LiveSetting, Project, SOUNDS, Session, Sound, SoundSettings, TimeSignature, TrackId, TrackKind, Wave};
use serde_json::{Value, json};

struct Band {
    session: Session,
    flute: TrackId,
    drums: TrackId,
    vocals: TrackId,
}

fn a_flute_a_kit_and_an_audio_track() -> Band {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let flute = project.add_track_playing("Flute", Sound::Flute);
    let drums = project.add_track_playing("Drums", Sound::DrumKit);
    let mut session = Session::new(project);
    session.edit(vec![Command::AddTrack { name: "Vocals".to_string(), kind: TrackKind::Audio }]).unwrap();
    let vocals = session.project().tracks().iter().find(|t| t.name == "Vocals").unwrap().id;
    Band { session, flute, drums, vocals }
}

fn settings_of(p: &Project, track: TrackId) -> Option<SoundSettings> {
    p.tracks().iter().find(|t| t.id == track).unwrap().sound_settings()
}

fn flute() -> SoundSettings {
    Sound::Flute.default_settings().unwrap()
}

fn less_breathy_flute() -> SoundSettings {
    SoundSettings { breath: 0.01, ..flute() }
}

fn set(track: TrackId, settings: Option<SoundSettings>) -> Vec<Command> {
    vec![Command::SetSoundSettings { track, settings }]
}

#[test]
fn a_track_starts_with_its_sounds_settings_and_a_kit_and_an_audio_track_have_none() {
    let band = a_flute_a_kit_and_an_audio_track();
    let p = band.session.project();

    assert_eq!(settings_of(p, band.flute), Some(flute()));
    assert_eq!(settings_of(p, band.drums), None);
    assert_eq!(settings_of(p, band.vocals), None);
}

#[test]
fn every_sound_but_the_kit_has_settings_within_their_bounds() {
    for sound in SOUNDS {
        let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
        let track = project.add_track_playing("Track", sound);
        let mut s = Session::new(project);
        let defaults = sound.default_settings();

        assert_eq!(defaults.is_none(), sound == Sound::DrumKit, "{sound:?}");
        if let Some(defaults) = defaults {
            let louder = SoundSettings { gain: defaults.gain / 2.0, ..defaults };
            s.edit(set(track, Some(louder))).unwrap_or_else(|e| panic!("{sound:?}: {e}"));
        }
    }
}

#[test]
fn changing_a_tracks_settings_is_one_undo_step() {
    let mut band = a_flute_a_kit_and_an_audio_track();

    let touched = band.session.edit(set(band.flute, Some(less_breathy_flute()))).unwrap();

    assert_eq!(touched, vec![], "sound settings touch no note");
    assert_eq!(settings_of(band.session.project(), band.flute), Some(less_breathy_flute()));
    band.session.undo().unwrap();
    assert_eq!(settings_of(band.session.project(), band.flute), Some(flute()));
    band.session.redo().unwrap();
    assert_eq!(settings_of(band.session.project(), band.flute), Some(less_breathy_flute()));
}

#[test]
fn back_to_the_defaults_is_one_undo_step_and_settings_equal_to_them_are_the_defaults() {
    let mut band = a_flute_a_kit_and_an_audio_track();
    band.session.edit(set(band.flute, Some(less_breathy_flute()))).unwrap();

    band.session.edit(set(band.flute, None)).unwrap();
    assert_eq!(settings_of(band.session.project(), band.flute), Some(flute()));
    band.session.undo().unwrap();
    assert_eq!(settings_of(band.session.project(), band.flute), Some(less_breathy_flute()));

    band.session.edit(set(band.flute, Some(flute()))).unwrap();
    assert_eq!(saved_track(band.session.project(), band.flute).get("sound_settings"), None);
}

#[test]
fn settings_already_as_asked_make_no_undo_step() {
    let mut band = a_flute_a_kit_and_an_audio_track();
    band.session.edit(set(band.flute, Some(less_breathy_flute()))).unwrap();

    band.session.edit(set(band.flute, Some(less_breathy_flute()))).unwrap();
    band.session.undo().unwrap();

    assert_eq!(settings_of(band.session.project(), band.flute), Some(flute()));
}

#[test]
fn a_kit_and_an_audio_track_refuse_sound_settings() {
    let mut band = a_flute_a_kit_and_an_audio_track();
    let (drums, vocals) = (band.drums, band.vocals);

    assert_eq!(refused_changing_nothing(&mut band.session, set(drums, Some(flute()))), "\"Drums\" plays Drums, which has no sound settings");
    assert_eq!(
        refused_changing_nothing(&mut band.session, set(vocals, None)),
        "\"Vocals\" is an audio track, so it has no sound settings"
    );
}

#[test]
fn a_setting_outside_its_bounds_is_refused_by_name() {
    let mut band = a_flute_a_kit_and_an_audio_track();
    let flute_track = band.flute;
    let refused = |s: &mut Session, settings| refused_changing_nothing(s, set(flute_track, Some(settings)));

    assert_eq!(refused(&mut band.session, SoundSettings { breath: 1.5, ..flute() }), "the breath is a number from 0 to 1 (got 1.5)");
    assert_eq!(refused(&mut band.session, SoundSettings { attack_s: 0.0, ..flute() }), "the attack is a number from 0.001 to 10 (got 0)");
    assert_eq!(refused(&mut band.session, SoundSettings { gain: f32::NAN, ..flute() }), "the loudness is a number from 0 to 1 (got NaN)");
    assert_eq!(
        refused(&mut band.session, SoundSettings { wave: Wave::Fm { depth: 0.5, ratio: 1.5 }, ..flute() }),
        "the FM ratio is a whole number from 1 to 8 (got 1.5)"
    );
    assert_eq!(
        refused(&mut band.session, SoundSettings { wave: Wave::Sines { levels: [1.0, 1.0, 2.0, 0.0, 0.0] }, ..flute() }),
        "the third harmonic is a number from 0 to 1 (got 2)"
    );
}

#[test]
fn changing_the_sound_resets_its_settings_and_undo_brings_back_both() {
    let mut band = a_flute_a_kit_and_an_audio_track();
    band.session.edit(set(band.flute, Some(less_breathy_flute()))).unwrap();

    band.session.edit(vec![Command::SetTrackSound { track: band.flute, sound: Sound::AltoSax }]).unwrap();
    assert_eq!(settings_of(band.session.project(), band.flute), Sound::AltoSax.default_settings());

    band.session.undo().unwrap();
    let track = band.session.project().tracks().iter().find(|t| t.id == band.flute).unwrap();
    assert_eq!((track.sound(), track.sound_settings()), (Some(Sound::Flute), Some(less_breathy_flute())));

    band.session.redo().unwrap();
    assert_eq!(settings_of(band.session.project(), band.flute), Sound::AltoSax.default_settings());
}

#[test]
fn a_duplicated_track_keeps_its_settings() {
    let mut band = a_flute_a_kit_and_an_audio_track();
    band.session.edit(set(band.flute, Some(less_breathy_flute()))).unwrap();

    band.session.edit(vec![Command::DuplicateTrack { track: band.flute, name: "Flute 2".to_string() }]).unwrap();

    let copy = band.session.project().tracks().iter().find(|t| t.name == "Flute 2").unwrap();
    assert_eq!(copy.sound_settings(), Some(less_breathy_flute()));
}

#[test]
fn a_tracks_settings_are_saved_and_open_again_as_saved() {
    let mut band = a_flute_a_kit_and_an_audio_track();
    let organ = SoundSettings { wave: Wave::Sines { levels: [1.0, 0.0, 0.5, 0.0, 0.25] }, ..less_breathy_flute() };
    band.session.edit(set(band.flute, Some(organ))).unwrap();
    let p = band.session.project();

    let back = Project::from_file_text(&p.to_file_text()).unwrap();

    assert_eq!(settings_of(&back, band.flute), Some(organ));
    assert_eq!(&back, p);
    assert_eq!(saved_track(p, band.flute)["sound_settings"]["wave"], json!({ "kind": "sines", "levels": [1.0, 0.0, 0.5, 0.0, 0.25] }));
}

#[test]
fn a_track_at_its_defaults_writes_no_settings_and_a_file_without_them_opens_at_the_defaults() {
    let band = a_flute_a_kit_and_an_audio_track();
    let p = band.session.project();

    assert!(saved_json(p)["tracks"].as_array().unwrap().iter().all(|t| t.get("sound_settings").is_none()));
    assert_eq!(settings_of(&Project::from_file_text(&p.to_file_text()).unwrap(), band.flute), Some(flute()));
}

fn reopened_with_settings(p: &Project, track: TrackId, settings: Value) -> Result<Project, String> {
    let mut file = saved_json(p);
    track_in(&mut file, track)["sound_settings"] = settings;
    Project::from_file_text(&file.to_string()).map_err(|e| e.to_string())
}

fn saved_settings_of(p: &Project, flute: TrackId) -> Value {
    let mut tweaked = p.clone();
    tweaked.apply(Command::SetSoundSettings { track: flute, settings: Some(less_breathy_flute()) }).unwrap();
    saved_track(&tweaked, flute)["sound_settings"].clone()
}

#[test]
fn settings_out_of_bounds_or_on_a_kit_or_an_audio_track_are_refused_as_damaged() {
    let band = a_flute_a_kit_and_an_audio_track();
    let p = band.session.project();
    let saved = saved_settings_of(p, band.flute);
    let mut too_breathy = saved.clone();
    too_breathy["breath"] = json!(3.0);

    assert_eq!(
        reopened_with_settings(p, band.flute, too_breathy).unwrap_err(),
        "it is damaged: the sound settings of track \"Flute\": the breath is a number from 0 to 1 (got 3)"
    );
    assert_eq!(
        reopened_with_settings(p, band.drums, saved.clone()).unwrap_err(),
        "it is damaged: the sound settings of track \"Drums\": \"Drums\" plays Drums, which has no sound settings"
    );
    assert_eq!(
        reopened_with_settings(p, band.vocals, saved).unwrap_err(),
        "it is damaged: the sound settings of track \"Vocals\": \"Vocals\" is an audio track, so it has no sound settings"
    );
}

fn breath(track: TrackId, breath: f32) -> LiveSetting {
    LiveSetting::SoundSettings { track, settings: Some(SoundSettings { breath, ..flute() }) }
}

#[test]
fn a_drag_of_a_tracks_settings_changes_them_as_it_moves_and_is_one_undo_step() {
    let mut band = a_flute_a_kit_and_an_audio_track();
    let before = band.session.done_step_ids().len();

    for amount in [0.1, 0.2, 0.3] {
        band.session.drag(breath(band.flute, amount)).unwrap();
        assert_eq!(settings_of(band.session.project(), band.flute).unwrap().breath, amount);
    }
    band.session.end_drag();

    assert_eq!(band.session.done_step_ids().len(), before + 1);
    band.session.undo().unwrap();
    assert_eq!(settings_of(band.session.project(), band.flute), Some(flute()));
    assert_eq!(band.session.project().tracks().iter().find(|t| t.id == band.flute).unwrap().settings_tweaked, None);
}

#[test]
fn a_drag_back_to_the_defaults_keeps_no_tweak() {
    let mut band = a_flute_a_kit_and_an_audio_track();
    let before = band.session.done_step_ids();

    band.session.drag(breath(band.flute, 0.3)).unwrap();
    band.session.drag(LiveSetting::SoundSettings { track: band.flute, settings: None }).unwrap();
    band.session.end_drag();

    assert_eq!(band.session.project().tracks().iter().find(|t| t.id == band.flute).unwrap().settings_tweaked, None);
    assert_eq!(band.session.done_step_ids(), before);
}

#[test]
fn a_drag_of_settings_out_of_bounds_or_on_a_kit_is_refused() {
    let mut band = a_flute_a_kit_and_an_audio_track();

    assert!(band.session.drag(breath(band.flute, 2.0)).is_err());
    assert!(band.session.drag(breath(band.drums, 0.1)).is_err());
    assert_eq!(settings_of(band.session.project(), band.flute), Some(flute()));
}

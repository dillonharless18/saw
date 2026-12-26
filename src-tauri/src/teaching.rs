use std::path::{Path, PathBuf};

use saw_core::{TaughtSoundId, TaughtSounds};
use saw_engine::{CapturedBlock, Listening, MicState, MonoSound, clip_at_rate, clip_of, clips_in_step, hits, keep_recording_removed, keep_split, keep_taught_sounds, taught_sounds_in};
use serde::Serialize;

use crate::teaching_rules::{Aim, TaughtView, aim_of, clips_cut, one_after_another, pad_called, phrase_heard_as, phrase_taught, taught_view};
use crate::{AppState, lock};

const NO_CLIP: &str = "SAW has no clip of that sound to play: teach it again to hear it";
const NOTHING_ON_THE_PAD: &str = "No sound you taught is on that drum yet";
const NOTHING_TAUGHT: &str = "SAW could not teach that phrase: try it again";
const GAP_BETWEEN_SOUNDS_SECONDS: f32 = 0.25;

pub(crate) struct Phrase {
    listening: Listening,
    blocks: Vec<CapturedBlock>,
    aim: Aim,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PhraseHeard {
    pub(crate) samples: Vec<f32>,
    pub(crate) rate: u32,
    pub(crate) refused: bool,
    pub(crate) aim: Aim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TeachingAnswer {
    Listening,
    NoMicrophone,
    Recording,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PhraseEnded {
    Taught,
    NoHits,
    MicRefused,
    NotListening,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Taught {
    pub(crate) ended: PhraseEnded,
    pub(crate) taught: TaughtView,
}

impl Phrase {
    pub(crate) fn listening_to(listening: Listening, aim: Aim) -> Self {
        Self { listening, blocks: Vec::new(), aim }
    }

    pub(crate) fn hear(&mut self) {
        self.blocks.extend(self.listening.read());
    }

    pub(crate) fn ended(mut self) -> PhraseHeard {
        self.hear();
        let refused = self.listening.mic() == MicState::Refused;
        let rate = self.listening.info().sample_rate;
        self.listening.close();
        PhraseHeard { samples: self.blocks.into_iter().flat_map(|block| block.samples).collect(), rate, refused, aim: self.aim }
    }
}

pub(crate) fn saw_folder(state: &AppState) -> Result<PathBuf, String> {
    lock(&state.voice, "voice")?.saw_folder().ok_or_else(|| "SAW's own folder is not known, so taught sounds cannot be kept".to_string())
}

pub(crate) fn taught_now(folder: &Path) -> Result<TaughtSounds, String> {
    let kept = taught_sounds_in(folder);
    kept.refused.map_or(Ok(kept.taught), Err)
}

fn changed(state: &AppState, change: impl FnOnce(&TaughtSounds) -> Option<TaughtSounds>) -> Result<TaughtView, String> {
    let folder = saw_folder(state)?;
    let _one_change_at_a_time = lock(&state.keeping_taught_sounds, "taught sounds")?;
    let taught = taught_now(&folder)?;
    let Some(new) = change(&taught) else { return Ok(taught_view(&taught, None)) };
    keep_taught_sounds(&folder, &new, &[])?;
    Ok(taught_view(&new, None))
}

pub(crate) fn taught_sounds_shown(state: &AppState) -> Result<TaughtView, String> {
    let kept = taught_sounds_in(&saw_folder(state)?);
    Ok(taught_view(&kept.taught, kept.refused))
}

pub(crate) fn teaching_started(state: &AppState, aim: Aim) -> Result<TeachingAnswer, String> {
    taught_now(&saw_folder(state)?)?;
    lock(&state.voice, "voice")?.start_teaching(aim)
}

pub(crate) fn teaching_cancelled(state: &AppState) -> Result<(), String> {
    lock(&state.voice, "voice")?.end_teaching();
    Ok(())
}

pub(crate) fn teaching_stopped(state: &AppState) -> Result<Taught, String> {
    let folder = saw_folder(state)?;
    let Some(phrase) = lock(&state.voice, "voice")?.end_teaching() else { return told(PhraseEnded::NotListening, &folder) };
    let heard = phrase.ended();
    if heard.refused {
        return told(PhraseEnded::MicRefused, &folder);
    }
    let found = hits(&heard.samples, heard.rate);
    if found.is_empty() {
        return told(PhraseEnded::NoHits, &folder);
    }
    let _one_change_at_a_time = lock(&state.keeping_taught_sounds, "taught sounds")?;
    let taught = taught_now(&folder)?;
    let examples = phrase_heard_as(&found, heard.rate, taught.next_phrase());
    let (new, whose) = phrase_taught(&taught, &examples, heard.aim).ok_or_else(|| NOTHING_TAUGHT.to_string())?;
    keep_taught_sounds(&folder, &new, &clips_cut(&heard.samples, heard.rate, &found, &whose))?;
    Ok(Taught { ended: PhraseEnded::Taught, taught: taught_view(&new, None) })
}

fn told(ended: PhraseEnded, folder: &Path) -> Result<Taught, String> {
    let kept = taught_sounds_in(folder);
    Ok(Taught { ended, taught: taught_view(&kept.taught, kept.refused) })
}

pub(crate) fn taught_sound_moved(state: &AppState, id: u64, pad: &str) -> Result<TaughtView, String> {
    let pad = pad_called(pad)?;
    changed(state, |taught| taught.put_on(TaughtSoundId(id), pad))
}

pub(crate) fn taught_sound_renamed(state: &AppState, id: u64, name: &str) -> Result<TaughtView, String> {
    changed(state, |taught| taught.renamed(TaughtSoundId(id), Some(name.to_string())))
}

pub(crate) fn taught_sound_deleted(state: &AppState, id: u64) -> Result<TaughtView, String> {
    changed(state, |taught| taught.without(TaughtSoundId(id)))
}

pub(crate) fn taught_recording_removed(state: &AppState, recording: Option<u64>) -> Result<TaughtView, String> {
    let folder = saw_folder(state)?;
    let _one_change_at_a_time = lock(&state.keeping_taught_sounds, "taught sounds")?;
    let taught = taught_now(&folder)?;
    let Some(removed) = taught.without_recording(recording) else { return Ok(taught_view(&taught, None)) };
    keep_recording_removed(&folder, &removed)?;
    Ok(taught_view(&removed.taught, None))
}

pub(crate) fn taught_hit_split(state: &AppState, id: u64, hit: usize) -> Result<TaughtView, String> {
    let folder = saw_folder(state)?;
    let _one_change_at_a_time = lock(&state.keeping_taught_sounds, "taught sounds")?;
    let taught = taught_now(&folder)?;
    let Some((split, alone)) = taught.split_off(TaughtSoundId(id), hit) else { return Ok(taught_view(&taught, None)) };
    if in_step(&folder, &taught, TaughtSoundId(id)) {
        keep_split(&folder, &split, TaughtSoundId(id), hit, alone)?;
    } else {
        keep_taught_sounds(&folder, &split, &[])?;
    }
    Ok(taught_view(&split, None))
}

pub(crate) fn heard_on_the_output(state: &AppState, clip: &MonoSound) -> Result<(), String> {
    let buffer = clip_at_rate(clip, state.sample_rate)?;
    lock(&state.engine, "engine")?.hear_the_clip(buffer);
    Ok(())
}

pub(crate) fn taught_sound_played(state: &AppState, id: u64) -> Result<(), String> {
    taught_hit_played(state, id, 0)
}

pub(crate) fn taught_hit_played(state: &AppState, id: u64, hit: usize) -> Result<(), String> {
    let folder = saw_folder(state)?;
    let id = TaughtSoundId(id);
    let place = if in_step(&folder, &taught_now(&folder)?, id) { hit } else { 0 };
    let clip = clip_of(&folder, id, place).ok_or_else(|| NO_CLIP.to_string())?;
    heard_on_the_output(state, &clip)
}

fn in_step(folder: &Path, taught: &TaughtSounds, id: TaughtSoundId) -> bool {
    taught.sounds().iter().find(|sound| sound.id == id).is_some_and(|sound| clips_in_step(folder, id, sound.examples.len()))
}

pub(crate) fn taught_pad_played(state: &AppState, pad: &str) -> Result<(), String> {
    let pad = pad_called(pad)?;
    let folder = saw_folder(state)?;
    let on_the_pad: Vec<MonoSound> = taught_now(&folder)?
        .sounds()
        .iter()
        .filter(|sound| sound.pad == pad)
        .filter_map(|sound| clip_of(&folder, sound.id, 0))
        .collect();
    let clip = one_after_another(&on_the_pad, GAP_BETWEEN_SOUNDS_SECONDS).ok_or_else(|| NOTHING_ON_THE_PAD.to_string())?;
    heard_on_the_output(state, &clip)
}

#[tauri::command]
pub(crate) fn taught_sounds(state: tauri::State<'_, AppState>) -> Result<TaughtView, String> {
    taught_sounds_shown(&state)
}

#[tauri::command]
pub(crate) fn start_teaching(state: tauri::State<'_, AppState>, on_pad: Option<String>) -> Result<TeachingAnswer, String> {
    teaching_started(&state, aim_of(on_pad.as_deref())?)
}

#[tauri::command]
pub(crate) fn stop_teaching(state: tauri::State<'_, AppState>) -> Result<Taught, String> {
    teaching_stopped(&state)
}

#[tauri::command]
pub(crate) fn cancel_teaching(state: tauri::State<'_, AppState>) -> Result<(), String> {
    teaching_cancelled(&state)
}

#[tauri::command]
pub(crate) fn move_taught_sound(state: tauri::State<'_, AppState>, id: u64, pad: String) -> Result<TaughtView, String> {
    taught_sound_moved(&state, id, &pad)
}

#[tauri::command]
pub(crate) fn rename_taught_sound(state: tauri::State<'_, AppState>, id: u64, name: String) -> Result<TaughtView, String> {
    taught_sound_renamed(&state, id, &name)
}

#[tauri::command]
pub(crate) fn delete_taught_sound(state: tauri::State<'_, AppState>, id: u64) -> Result<TaughtView, String> {
    taught_sound_deleted(&state, id)
}

#[tauri::command]
pub(crate) fn remove_taught_recording(state: tauri::State<'_, AppState>, recording: Option<u64>) -> Result<TaughtView, String> {
    taught_recording_removed(&state, recording)
}

#[tauri::command]
pub(crate) fn split_taught_hit(state: tauri::State<'_, AppState>, id: u64, hit: usize) -> Result<TaughtView, String> {
    taught_hit_split(&state, id, hit)
}

#[tauri::command]
pub(crate) fn play_taught_sound(state: tauri::State<'_, AppState>, id: u64) -> Result<(), String> {
    taught_sound_played(&state, id)
}

#[tauri::command]
pub(crate) fn play_taught_hit(state: tauri::State<'_, AppState>, id: u64, hit: usize) -> Result<(), String> {
    taught_hit_played(&state, id, hit)
}

#[tauri::command]
pub(crate) fn play_taught_pad(state: tauri::State<'_, AppState>, pad: String) -> Result<(), String> {
    taught_pad_played(&state, &pad)
}

#[cfg(test)]
mod tests {
    use saw_core::{Example, HeardAt, Matched, PADS, Pad, Project, Session};
    use saw_engine::{AudioProcessor, Moment, VoiceInput, clips_of};

    use super::*;
    use crate::humming::{Listens, NotStarted, Voice, VoiceTakeKind, listens_for};
    use crate::testing::app_state_on_an_engine;
    use crate::testing::synthetic_hits::{MIC_RATE, boom_ts_psh, mic_hearing, noise, phrase_of, silence, sounds_of, thump};
    use crate::testing::NoMic;

    const SAMPLE_RATE: u32 = 48_000;

    fn hit_count(view: &TaughtView) -> usize {
        view.sounds.iter().map(|sound| sound.hits.len()).sum()
    }

    fn saw_folder(name: &str) -> PathBuf {
        saw_test_folders::scratch(&format!("teaching-{name}"))
    }

    struct Teaching {
        state: AppState,
        processor: AudioProcessor,
        folder: PathBuf,
    }

    impl Teaching {
        fn hearing(name: &str, mic: impl VoiceInput + Send + 'static) -> Self {
            let (state, processor) = app_state_on_an_engine(Session::new(Project::demo()), SAMPLE_RATE);
            let folder = saw_folder(name);
            let mut voice = Voice::from(Box::new(mic));
            voice.taught_sounds_kept_in(folder.clone());
            *state.voice.lock().unwrap() = voice;
            Self { state, processor, folder }
        }

        fn beatboxing(name: &str, phrase: &[f32]) -> Self {
            Self::hearing(name, mic_hearing(phrase, Moment::from_nanos(1_000_000_000)))
        }

        fn teach(&self, aim: Aim) -> Taught {
            assert_eq!(teaching_started(&self.state, aim), Ok(TeachingAnswer::Listening));
            teaching_stopped(&self.state).expect("the phrase is taught")
        }

        fn kept(&self) -> TaughtSounds {
            let kept = taught_sounds_in(&self.folder);
            assert_eq!(kept.refused, None);
            kept.taught
        }
    }

    fn pads_of(view: &TaughtView) -> Vec<&'static str> {
        view.sounds.iter().map(|sound| sound.pad).collect()
    }

    #[test]
    fn a_taught_phrase_is_kept_for_saw_with_a_clip_for_each_hit_and_shown_with_every_pad_to_pick() {
        let teaching = Teaching::beatboxing("taught", &boom_ts_psh());

        let taught = teaching.teach(Aim::NewSounds);

        assert_eq!(taught.ended, PhraseEnded::Taught);
        assert_eq!(taught.taught, taught_view(&teaching.kept(), None));
        assert_eq!(taught.taught.sounds.len(), 3);
        assert_eq!(taught.taught.pads, PADS.map(Pad::name));
        assert_eq!(hit_count(&taught.taught), 6);
        for sound in teaching.kept().sounds() {
            assert_eq!(clips_of(&teaching.folder, sound.id).len(), sound.examples.len());
        }
        assert_eq!(taught_sounds_shown(&teaching.state), Ok(taught.taught));
    }

    #[test]
    fn moving_a_sound_to_another_pad_is_kept_and_the_next_beatbox_take_uses_it() {
        let teaching = Teaching::beatboxing("moved", &boom_ts_psh());
        let first = teaching.teach(Aim::NewSounds).taught.sounds[0].id;

        let shown = taught_sound_moved(&teaching.state, first, "low tom").unwrap();

        assert_eq!(shown.sounds[0].pad, "low tom");
        assert_eq!(teaching.kept().sounds()[0].pad, Pad::LowTom);
        let Listens::Beatbox(next_take) = listens_for(VoiceTakeKind::Beatbox, Some(teaching.folder.clone())) else { panic!("a beatbox") };
        assert_eq!(next_take, teaching.kept());
        assert_eq!(next_take.matched(&next_take.sounds()[0].examples[0].sound).pad, Pad::LowTom);
    }

    #[test]
    fn a_sound_moved_to_a_hand_percussion_pad_is_kept_there_played_there_and_the_next_beatbox_take_uses_it() {
        let teaching = Teaching::beatboxing("moved-to-the-cowbell", &boom_ts_psh());
        let first = teaching.teach(Aim::NewSounds).taught.sounds[0].id;

        let shown = taught_sound_moved(&teaching.state, first, "cowbell").unwrap();

        assert_eq!(shown.sounds[0].pad, "cowbell");
        assert_eq!(teaching.kept().sounds()[0].pad, Pad::Cowbell);
        assert_eq!(taught_pad_played(&teaching.state, "cowbell"), Ok(()));
        let Listens::Beatbox(next_take) = listens_for(VoiceTakeKind::Beatbox, Some(teaching.folder.clone())) else { panic!("a beatbox") };
        assert_eq!(next_take.matched(&next_take.sounds()[0].examples[0].sound), Matched { pad: Pad::Cowbell, clear: true });
    }

    #[test]
    fn a_phrase_taught_on_the_crash_alone_is_one_sound_there() {
        let teaching = Teaching::beatboxing("only-the-crash", &boom_ts_psh());

        let taught = teaching.teach(aim_of(Some("crash")).unwrap());

        assert_eq!(pads_of(&taught.taught), ["crash"]);
        assert_eq!(teaching.kept().sounds()[0].pad, Pad::Crash);
    }

    #[test]
    fn two_sounds_may_share_a_pad() {
        let teaching = Teaching::beatboxing("shared", &boom_ts_psh());
        let ids: Vec<u64> = teaching.teach(Aim::NewSounds).taught.sounds.iter().map(|sound| sound.id).collect();

        taught_sound_moved(&teaching.state, ids[1], "snare").unwrap();
        let shown = taught_sound_moved(&teaching.state, ids[2], "snare").unwrap();

        assert_eq!(pads_of(&shown)[1..], ["snare", "snare"]);
        assert_eq!(teaching.kept().sounds().len(), 3);
    }

    #[test]
    fn deleting_a_sound_is_kept_with_its_clips_gone() {
        let teaching = Teaching::beatboxing("deleted", &boom_ts_psh());
        let gone = teaching.teach(Aim::NewSounds).taught.sounds[0].id;

        let shown = taught_sound_deleted(&teaching.state, gone).unwrap();

        assert_eq!(shown.sounds.len(), 2);
        assert!(teaching.kept().sounds().iter().all(|sound| sound.id != TaughtSoundId(gone)));
        assert!(clips_of(&teaching.folder, TaughtSoundId(gone)).is_empty());
    }

    #[test]
    fn the_same_phrase_taught_twice_joins_the_sounds_taught_with_its_clips_and_its_own_phrase() {
        let teaching = Teaching::beatboxing("twice", &boom_ts_psh());
        let first = teaching.teach(Aim::NewSounds);

        let second = teaching.teach(Aim::NewSounds);

        assert_eq!(second.ended, PhraseEnded::Taught);
        assert_eq!(second.taught.sounds.iter().map(|sound| sound.id).collect::<Vec<_>>(), first.taught.sounds.iter().map(|sound| sound.id).collect::<Vec<_>>());
        assert_eq!(hit_count(&second.taught), 12);
        let phrases: Vec<Option<u64>> = second.taught.sounds.iter().flat_map(|sound| &sound.hits).map(|hit| hit.phrase).collect();
        assert_eq!(phrases.iter().filter(|phrase| **phrase == Some(1)).count(), 6);
        for sound in teaching.kept().sounds() {
            assert_eq!(clips_of(&teaching.folder, sound.id).len(), sound.examples.len());
        }
    }

    #[test]
    fn teaching_one_drum_at_a_time_puts_every_hit_on_that_pad() {
        let teaching = Teaching::beatboxing("one-drum", &boom_ts_psh());

        let taught = teaching.teach(Aim::OnPad(Pad::HighTom));

        let [sound] = taught.taught.sounds.as_slice() else { panic!("one sound: {taught:?}") };
        assert_eq!((sound.pad, sound.hits.len()), ("high tom", 6));
        assert_eq!(clips_of(&teaching.folder, TaughtSoundId(sound.id)).len(), 6);
    }

    #[test]
    fn a_hit_split_off_is_kept_as_a_sound_of_its_own_with_its_clip() {
        let teaching = Teaching::beatboxing("split", &phrase_of(&[thump(0.5), thump(0.7), thump(0.6)]));
        let kick = teaching.teach(Aim::NewSounds).taught.sounds[0].clone();
        let second_clip = clips_of(&teaching.folder, TaughtSoundId(kick.id))[1].clone();

        let shown = taught_hit_split(&teaching.state, kick.id, 1).unwrap();

        assert_eq!(shown.sounds.iter().map(|sound| (sound.pad, sound.hits.len())).collect::<Vec<_>>(), [("kick", 2), ("kick", 1)]);
        assert_eq!(shown.sounds[1].hits[0], kick.hits[1]);
        assert_eq!(clips_of(&teaching.folder, TaughtSoundId(shown.sounds[1].id)), vec![second_clip]);
        assert_eq!(clips_of(&teaching.folder, TaughtSoundId(kick.id)).len(), 2);
        assert_eq!(taught_view(&teaching.kept(), None), shown);
    }

    #[test]
    fn a_hit_split_off_a_sound_whose_clips_are_out_of_step_leaves_the_clips_where_they_are() {
        let teaching = Teaching::beatboxing("split-out-of-step", &phrase_of(&[thump(0.5)]));
        let kicks = sounds_of(&phrase_of(&[thump(0.5), thump(0.7)]));
        let (taught, kick) = TaughtSounds::default().taught(Pad::Kick, kicks).unwrap();
        let clip = |seed: f32| MonoSound { samples: (0..480).map(|n| (n as f32 * seed).sin() * 0.5).collect(), rate: MIC_RATE };
        keep_taught_sounds(&teaching.folder, &taught, &[(kick, clip(0.01)), (kick, clip(0.02)), (kick, clip(0.03))]).unwrap();

        let shown = taught_hit_split(&teaching.state, kick.0, 1).unwrap();

        assert_eq!(shown.sounds.len(), 2);
        assert_eq!(clips_of(&teaching.folder, kick).len(), 3);
        assert!(clips_of(&teaching.folder, TaughtSoundId(shown.sounds[1].id)).is_empty());
        assert_eq!(taught_hit_played(&teaching.state, kick.0, 0), Ok(()));
    }

    #[test]
    fn a_renamed_sound_is_kept_by_its_name() {
        let teaching = Teaching::beatboxing("renamed", &phrase_of(&[thump(0.5)]));
        let id = teaching.teach(Aim::NewSounds).taught.sounds[0].id;

        let shown = taught_sound_renamed(&teaching.state, id, "pencil tap").unwrap();

        assert_eq!(shown.sounds[0].name.as_deref(), Some("pencil tap"));
        assert_eq!(teaching.kept().sounds()[0].name.as_deref(), Some("pencil tap"));
    }

    #[test]
    fn a_phrase_with_no_hits_teaches_nothing() {
        let hush: Vec<f32> = noise(1.0, 3).iter().map(|sample| sample * 0.0005).collect();
        let teaching = Teaching::beatboxing("quiet", &hush);

        let taught = teaching.teach(Aim::NewSounds);

        assert_eq!(taught.ended, PhraseEnded::NoHits);
        assert!(taught.taught.sounds.is_empty());
        assert!(!teaching.folder.exists(), "nothing is written");
    }

    #[test]
    fn a_phrase_the_mic_was_refused_for_teaches_nothing_and_says_so() {
        let teaching = Teaching::beatboxing("refused", &silence(1.0));

        let taught = teaching.teach(Aim::NewSounds);

        assert_eq!(taught.ended, PhraseEnded::MicRefused);
        assert!(!teaching.folder.exists(), "nothing is written");
    }

    #[test]
    fn stopping_when_not_listening_says_so() {
        let teaching = Teaching::beatboxing("not-listening", &boom_ts_psh());

        assert_eq!(teaching_stopped(&teaching.state).map(|taught| taught.ended), Ok(PhraseEnded::NotListening));
    }

    #[test]
    fn with_no_mic_teaching_does_not_start() {
        let teaching = Teaching::hearing("no-mic", NoMic);

        assert_eq!(teaching_started(&teaching.state, Aim::NewSounds), Ok(TeachingAnswer::NoMicrophone));
    }

    #[test]
    fn teaching_and_a_voice_take_never_share_the_mic() {
        let teaching = Teaching::beatboxing("shared-mic", &boom_ts_psh());
        assert_eq!(teaching_started(&teaching.state, Aim::NewSounds), Ok(TeachingAnswer::Listening));

        let take = teaching.state.voice.lock().unwrap().start(Listens::Hum);

        assert_eq!(take, Err(NotStarted::Teaching));
        teaching_cancelled(&teaching.state).unwrap();
        teaching.state.voice.lock().unwrap().start(Listens::Hum).unwrap();
        assert_eq!(teaching_started(&teaching.state, Aim::NewSounds), Ok(TeachingAnswer::Recording));
    }

    #[test]
    fn a_sound_played_back_is_heard_on_the_output() {
        let mut teaching = Teaching::beatboxing("played", &phrase_of(&[thump(0.5)]));
        let id = teaching.teach(Aim::NewSounds).taught.sounds[0].id;

        taught_sound_played(&teaching.state, id).unwrap();
        let mut out = vec![0.0; SAMPLE_RATE as usize / 5 * 2];
        teaching.processor.process(&mut out, 2);

        assert!(out.iter().any(|sample| sample.abs() > 0.05), "the clip is heard");
    }

    #[test]
    fn one_hit_played_back_is_heard_on_the_output() {
        let mut teaching = Teaching::beatboxing("hit-played", &phrase_of(&[thump(0.5), thump(0.6)]));
        let id = teaching.teach(Aim::NewSounds).taught.sounds[0].id;

        taught_hit_played(&teaching.state, id, 1).unwrap();
        let mut out = vec![0.0; SAMPLE_RATE as usize / 5 * 2];
        teaching.processor.process(&mut out, 2);

        assert!(out.iter().any(|sample| sample.abs() > 0.05), "the clip is heard");
        assert_eq!(taught_hit_played(&teaching.state, id, 2), Err(NO_CLIP.to_string()));
    }

    #[test]
    fn a_drum_played_back_plays_its_sounds_and_one_with_none_says_so() {
        let mut teaching = Teaching::beatboxing("pad-played", &boom_ts_psh());
        teaching.teach(Aim::OnPad(Pad::Snare));

        taught_pad_played(&teaching.state, "snare").unwrap();
        let mut out = vec![0.0; SAMPLE_RATE as usize / 5 * 2];
        teaching.processor.process(&mut out, 2);

        assert!(out.iter().any(|sample| sample.abs() > 0.05), "the clip is heard");
        assert_eq!(taught_pad_played(&teaching.state, "clap"), Err(NOTHING_ON_THE_PAD.to_string()));
    }

    #[test]
    fn a_taught_sounds_file_saw_cannot_read_is_shown_in_words_and_left_untouched() {
        let teaching = Teaching::beatboxing("unreadable", &boom_ts_psh());
        let file = teaching.folder.join(saw_engine::TAUGHT_SOUNDS_FOLDER).join(saw_core::storage::TAUGHT_SOUNDS_FILE);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "not a taught sounds file").unwrap();

        let shown = taught_sounds_shown(&teaching.state).unwrap();
        let moved = taught_sound_moved(&teaching.state, 0, "kick");
        let started = teaching_started(&teaching.state, Aim::NewSounds);

        assert!(shown.refused.is_some());
        assert!(shown.sounds.is_empty());
        assert!(moved.is_err());
        assert_eq!(started, Err(shown.refused.unwrap()), "the mic is not opened");
        assert_eq!(teaching_stopped(&teaching.state).map(|taught| taught.ended), Ok(PhraseEnded::NotListening));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "not a taught sounds file");
    }

    fn two_recordings_kept(teaching: &Teaching) -> (TaughtSoundId, TaughtSoundId, [MonoSound; 4]) {
        let clip = |seed: f32| MonoSound { samples: (0..480).map(|n| (n as f32 * seed).sin() * 0.5).collect(), rate: MIC_RATE };
        let [a, b, c, d] = [clip(0.01), clip(0.02), clip(0.03), clip(0.04)];
        let kicks = sounds_of(&phrase_of(&[thump(0.5), thump(0.6), thump(0.7)]));
        let in_recording = |sound, phrase| Example { sound, heard: Some(HeardAt { phrase, seconds: 0.1 }) };
        let (taught, kick) = TaughtSounds::default().taught(Pad::Kick, [in_recording(kicks[0], 0), in_recording(kicks[1], 1), in_recording(kicks[2], 0)]).unwrap();
        let (taught, only_in_0) = taught.taught(Pad::Snare, [in_recording(kicks[0], 0)]).unwrap();
        keep_taught_sounds(&teaching.folder, &taught, &[(kick, a.clone()), (kick, b.clone()), (kick, c.clone()), (only_in_0, d.clone())]).unwrap();
        (kick, only_in_0, [a, b, c, d])
    }

    #[test]
    fn removing_a_recording_takes_its_hits_and_clips_and_leaves_the_others_clips_in_their_places() {
        let teaching = Teaching::beatboxing("recording-removed", &phrase_of(&[thump(0.5)]));
        let (kick, only_in_0, [_, b, _, _]) = two_recordings_kept(&teaching);

        let shown = taught_recording_removed(&teaching.state, Some(0)).unwrap();

        assert_eq!(shown, taught_view(&teaching.kept(), None));
        assert_eq!(shown.sounds.iter().map(|sound| (sound.id, sound.hits.len())).collect::<Vec<_>>(), [(kick.0, 1)]);
        assert_eq!(clips_of(&teaching.folder, kick), vec![b]);
        assert!(clips_of(&teaching.folder, only_in_0).is_empty());
        assert_eq!(taught_hit_played(&teaching.state, kick.0, 0), Ok(()));
        assert_eq!(taught_recording_removed(&teaching.state, Some(0)), Ok(shown), "a recording already gone removes nothing");
    }

    #[test]
    fn a_taught_sounds_folder_saw_cannot_write_leaves_every_recording_as_it_was_and_says_so() {
        use std::os::unix::fs::PermissionsExt;
        let teaching = Teaching::beatboxing("recording-not-removed", &phrase_of(&[thump(0.5)]));
        two_recordings_kept(&teaching);
        let store = teaching.folder.join(saw_engine::TAUGHT_SOUNDS_FOLDER);
        let before = (teaching.kept(), every_clip_in(&teaching.folder));
        std::fs::set_permissions(&store, std::fs::Permissions::from_mode(0o555)).unwrap();

        let refused = taught_recording_removed(&teaching.state, Some(0));

        std::fs::set_permissions(&store, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(refused.as_ref().is_err_and(|why| why.starts_with("SAW could not keep your taught sounds")), "{refused:?}");
        assert_eq!((teaching.kept(), every_clip_in(&teaching.folder)), before);
    }

    fn every_clip_in(folder: &Path) -> Vec<Vec<MonoSound>> {
        (0..4).map(|id| clips_of(folder, TaughtSoundId(id))).collect()
    }

    #[test]
    fn a_sound_with_no_clip_kept_says_so_when_played() {
        let teaching = Teaching::beatboxing("no-clip", &phrase_of(&[thump(0.5)]));
        let (taught, id) = TaughtSounds::default().taught(Pad::Kick, sounds_of(&phrase_of(&[thump(0.5)]))).unwrap();
        keep_taught_sounds(&teaching.folder, &taught, &[]).unwrap();

        assert_eq!(taught_sound_played(&teaching.state, id.0), Err(NO_CLIP.to_string()));
    }

    #[test]
    fn teaching_and_changing_sounds_never_touch_the_open_project() {
        let teaching = Teaching::beatboxing("project-untouched", &boom_ts_psh());
        let before = teaching.state.session.lock().unwrap().project().clone();

        let id = teaching.teach(Aim::NewSounds).taught.sounds[0].id;
        taught_sound_moved(&teaching.state, id, "open hat").unwrap();
        taught_sound_renamed(&teaching.state, id, "pencil").unwrap();
        taught_hit_split(&teaching.state, id, 0).unwrap();
        taught_sound_deleted(&teaching.state, id).unwrap();

        assert_eq!(*teaching.state.session.lock().unwrap().project(), before);
    }
}

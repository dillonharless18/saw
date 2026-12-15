use std::path::{Path, PathBuf};

use saw_core::{HitSound, PADS, Pad, TaughtSoundId, TaughtSounds, sounds_heard};
use saw_engine::{CapturedBlock, Hit, Listening, MicState, MonoSound, clip_at_rate, clips_of, hits, keep_taught_sounds, taught_sounds_in};
use serde::Serialize;

use crate::{AppState, lock};

const NO_CLIP: &str = "SAW has no clip of that sound to play: record more of it to hear it";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aim {
    NewSounds,
    MoreOf(TaughtSoundId),
}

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

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TaughtSoundView {
    pub(crate) id: u64,
    pub(crate) pad: &'static str,
    pub(crate) examples: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TaughtView {
    pub(crate) sounds: Vec<TaughtSoundView>,
    pub(crate) pads: Vec<&'static str>,
    pub(crate) refused: Option<String>,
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
    SoundGone,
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

pub(crate) fn phrase_taught(taught: &TaughtSounds, phrase: &[HitSound], aim: Aim) -> Option<(TaughtSounds, Vec<(TaughtSoundId, usize)>)> {
    match aim {
        Aim::MoreOf(id) => Some((taught.sharpened(id, phrase.to_vec())?, (0..phrase.len()).map(|hit| (id, hit)).collect())),
        Aim::NewSounds => sounds_heard(phrase).into_iter().try_fold((taught.clone(), Vec::new()), |(sounds, mut clips), heard| {
            let examples = heard.hits.iter().map(|&hit| phrase[hit]).collect();
            let (sounds, id) = sounds.taught(heard.pad, examples)?;
            clips.extend(heard.hits.iter().map(|&hit| (id, hit)));
            Some((sounds, clips))
        }),
    }
}

pub(crate) fn clips_cut(samples: &[f32], rate: u32, heard: &[Hit], whose: &[(TaughtSoundId, usize)]) -> Vec<(TaughtSoundId, MonoSound)> {
    whose
        .iter()
        .filter_map(|&(id, hit)| {
            let Hit { start, length, .. } = *heard.get(hit)?;
            let cut = samples.get(start..(start + length).min(samples.len()))?;
            Some((id, MonoSound { samples: cut.to_vec(), rate }))
        })
        .collect()
}

pub(crate) fn taught_view(taught: &TaughtSounds, refused: Option<String>) -> TaughtView {
    TaughtView {
        sounds: taught.sounds().iter().map(|sound| TaughtSoundView { id: sound.id.0, pad: sound.pad.name(), examples: sound.examples.len() }).collect(),
        pads: PADS.map(Pad::name).to_vec(),
        refused,
    }
}

pub(crate) fn pad_named(name: &str) -> Option<Pad> {
    PADS.into_iter().find(|pad| pad.name() == name)
}

pub(crate) fn aim_of(more_of: Option<u64>) -> Aim {
    more_of.map_or(Aim::NewSounds, |id| Aim::MoreOf(TaughtSoundId(id)))
}

fn saw_folder(state: &AppState) -> Result<PathBuf, String> {
    lock(&state.voice, "voice")?.saw_folder().ok_or_else(|| "SAW's own folder is not known, so taught sounds cannot be kept".to_string())
}

fn taught_now(folder: &Path) -> Result<TaughtSounds, String> {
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
    let sounds: Vec<HitSound> = found.iter().map(|hit| hit.sound).collect();
    let _one_change_at_a_time = lock(&state.keeping_taught_sounds, "taught sounds")?;
    let taught = taught_now(&folder)?;
    let Some((new, whose)) = phrase_taught(&taught, &sounds, heard.aim) else {
        return Ok(Taught { ended: PhraseEnded::SoundGone, taught: taught_view(&taught, None) });
    };
    keep_taught_sounds(&folder, &new, &clips_cut(&heard.samples, heard.rate, &found, &whose))?;
    Ok(Taught { ended: PhraseEnded::Taught, taught: taught_view(&new, None) })
}

fn told(ended: PhraseEnded, folder: &Path) -> Result<Taught, String> {
    let kept = taught_sounds_in(folder);
    Ok(Taught { ended, taught: taught_view(&kept.taught, kept.refused) })
}

pub(crate) fn taught_sound_moved(state: &AppState, id: u64, pad: &str) -> Result<TaughtView, String> {
    let pad = pad_named(pad).ok_or_else(|| format!("a drum kit has no pad called {pad:?}"))?;
    changed(state, |taught| taught.put_on(TaughtSoundId(id), pad))
}

pub(crate) fn taught_sound_deleted(state: &AppState, id: u64) -> Result<TaughtView, String> {
    changed(state, |taught| taught.without(TaughtSoundId(id)))
}

pub(crate) fn taught_sound_played(state: &AppState, id: u64) -> Result<(), String> {
    let folder = saw_folder(state)?;
    let Some(clip) = clips_of(&folder, TaughtSoundId(id)).into_iter().next() else { return Err(NO_CLIP.to_string()) };
    let buffer = clip_at_rate(&clip, state.sample_rate)?;
    lock(&state.engine, "engine")?.hear_the_clip(buffer);
    Ok(())
}

#[tauri::command]
pub(crate) fn taught_sounds(state: tauri::State<'_, AppState>) -> Result<TaughtView, String> {
    taught_sounds_shown(&state)
}

#[tauri::command]
pub(crate) fn start_teaching(state: tauri::State<'_, AppState>, more_of: Option<u64>) -> Result<TeachingAnswer, String> {
    teaching_started(&state, aim_of(more_of))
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
pub(crate) fn delete_taught_sound(state: tauri::State<'_, AppState>, id: u64) -> Result<TaughtView, String> {
    taught_sound_deleted(&state, id)
}

#[tauri::command]
pub(crate) fn play_taught_sound(state: tauri::State<'_, AppState>, id: u64) -> Result<(), String> {
    taught_sound_played(&state, id)
}

#[cfg(test)]
mod tests {
    use saw_core::{Project, Session};
    use saw_engine::{AudioProcessor, Moment, VoiceInput};

    use super::*;
    use crate::humming::{Listens, NotStarted, Voice, VoiceTake, listens_for};
    use crate::testing::app_state_on_an_engine;
    use crate::testing::synthetic_hits::{MIC_RATE, TemporaryFolder, burst, mic_hearing, noise, silence, thump, tick};
    use crate::testing::NoMic;

    const SAMPLE_RATE: u32 = 48_000;
    const GAP: f32 = 0.2;

    fn phrase_of(hits: &[Vec<f32>]) -> Vec<f32> {
        let mut phrase = silence(0.1);
        for hit in hits {
            phrase.extend(hit);
            phrase.extend(silence(GAP));
        }
        phrase.extend(silence(0.3));
        phrase
    }

    fn boom_ts_psh() -> Vec<f32> {
        phrase_of(&[thump(0.5), tick(0.5), burst(0.5), tick(0.5), thump(0.5), burst(0.5)])
    }

    fn sounds_of(samples: &[f32]) -> Vec<HitSound> {
        hits(samples, MIC_RATE).into_iter().map(|hit| hit.sound).collect()
    }

    fn saw_folder(name: &str) -> TemporaryFolder {
        let folder = TemporaryFolder(std::env::temp_dir().join(format!("saw-teaching-{}-{name}", std::process::id())));
        let _ = std::fs::remove_dir_all(&folder.0);
        folder
    }

    struct Teaching {
        state: AppState,
        processor: AudioProcessor,
        folder: TemporaryFolder,
    }

    impl Teaching {
        fn hearing(name: &str, mic: impl VoiceInput + Send + 'static) -> Self {
            let (state, processor) = app_state_on_an_engine(Session::new(Project::demo()), SAMPLE_RATE);
            let folder = saw_folder(name);
            let mut voice = Voice::from(Box::new(mic));
            voice.taught_sounds_kept_in(folder.0.clone());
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
            let kept = taught_sounds_in(&self.folder.0);
            assert_eq!(kept.refused, None);
            kept.taught
        }
    }

    fn pads_of(view: &TaughtView) -> Vec<&'static str> {
        view.sounds.iter().map(|sound| sound.pad).collect()
    }

    #[test]
    fn a_phrase_of_new_sounds_teaches_each_sound_heard_on_its_guessed_pad_with_the_hits_it_grouped() {
        let phrase = sounds_of(&boom_ts_psh());
        assert_eq!(phrase.len(), 6);

        let (taught, whose) = phrase_taught(&TaughtSounds::default(), &phrase, Aim::NewSounds).unwrap();

        let heard = sounds_heard(&phrase);
        assert_eq!(taught.sounds().len(), heard.len());
        assert_eq!(heard.len(), 3, "{heard:?}");
        for (sound, heard) in taught.sounds().iter().zip(&heard) {
            assert_eq!(sound.pad, heard.pad);
            assert_eq!(sound.examples.len(), heard.hits.len());
            let mut its_hits: Vec<usize> = whose.iter().filter(|(id, _)| *id == sound.id).map(|(_, hit)| *hit).collect();
            its_hits.sort_unstable();
            assert_eq!(its_hits, heard.hits);
        }
    }

    #[test]
    fn a_phrase_for_more_of_one_sound_adds_every_hit_to_it_and_an_unknown_sound_is_refused() {
        let first = sounds_of(&phrase_of(&[thump(0.5)]));
        let (taught, kick) = TaughtSounds::default().taught(Pad::Kick, first).unwrap();
        let more = sounds_of(&phrase_of(&[thump(0.4), thump(0.6)]));

        let (sharpened, whose) = phrase_taught(&taught, &more, Aim::MoreOf(kick)).unwrap();

        assert_eq!(sharpened.sounds()[0].examples.len(), 3);
        assert_eq!(whose, vec![(kick, 0), (kick, 1)]);
        assert_eq!(phrase_taught(&taught, &more, Aim::MoreOf(TaughtSoundId(99))), None);
    }

    #[test]
    fn each_hits_clip_is_cut_from_the_phrase_at_the_mics_rate() {
        let samples: Vec<f32> = (0..10).map(|n| n as f32).collect();
        let a_thump = sounds_of(&phrase_of(&[thump(0.5)]))[0];
        let heard = [Hit { start: 2, length: 3, loudness: 1.0, sound: a_thump }, Hit { start: 8, length: 5, loudness: 1.0, sound: a_thump }];

        let clips = clips_cut(&samples, MIC_RATE, &heard, &[(TaughtSoundId(4), 1), (TaughtSoundId(3), 0)]);

        assert_eq!(clips, vec![(TaughtSoundId(4), MonoSound { samples: vec![8.0, 9.0], rate: MIC_RATE }), (TaughtSoundId(3), MonoSound { samples: vec![2.0, 3.0, 4.0], rate: MIC_RATE })]);
    }

    #[test]
    fn the_page_asks_for_new_sounds_with_no_id_and_for_more_of_one_by_its_id() {
        assert_eq!(aim_of(None), Aim::NewSounds);
        assert_eq!(aim_of(Some(3)), Aim::MoreOf(TaughtSoundId(3)));
    }

    #[test]
    fn a_pad_is_named_as_the_kit_names_it() {
        assert_eq!(pad_named("closed hat"), Some(Pad::ClosedHat));
        assert_eq!(pad_named("cowbell"), None);
    }

    #[test]
    fn a_taught_phrase_is_kept_for_saw_with_a_clip_for_each_hit_and_shown_with_every_pad_to_pick() {
        let teaching = Teaching::beatboxing("taught", &boom_ts_psh());

        let taught = teaching.teach(Aim::NewSounds);

        assert_eq!(taught.ended, PhraseEnded::Taught);
        assert_eq!(taught.taught, taught_view(&teaching.kept(), None));
        assert_eq!(taught.taught.sounds.len(), 3);
        assert_eq!(taught.taught.pads, ["kick", "snare", "clap", "low tom", "mid tom", "high tom", "closed hat", "open hat"]);
        assert_eq!(taught.taught.sounds.iter().map(|sound| sound.examples).sum::<usize>(), 6);
        for sound in teaching.kept().sounds() {
            assert_eq!(clips_of(&teaching.folder.0, sound.id).len(), sound.examples.len());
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
        let Listens::Beatbox(next_take) = listens_for(VoiceTake::Beatbox, Some(teaching.folder.0.clone())) else { panic!("a beatbox") };
        assert_eq!(next_take, teaching.kept());
        assert_eq!(next_take.matched(&next_take.sounds()[0].examples[0]).pad, Pad::LowTom);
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
        assert!(clips_of(&teaching.folder.0, TaughtSoundId(gone)).is_empty());
    }

    #[test]
    fn recording_more_of_one_sound_adds_the_phrases_hits_and_clips_to_it_alone() {
        let teaching = Teaching::beatboxing("more", &phrase_of(&[thump(0.5), thump(0.7)]));
        let first = teaching.teach(Aim::NewSounds);
        let [kick] = first.taught.sounds.as_slice() else { panic!("one sound: {first:?}") };

        let more = teaching.teach(Aim::MoreOf(TaughtSoundId(kick.id)));

        assert_eq!(more.ended, PhraseEnded::Taught);
        assert_eq!(more.taught.sounds.len(), 1);
        assert_eq!(more.taught.sounds[0].examples, 4);
        assert_eq!(teaching.kept().sounds()[0].examples.len(), 4);
        assert_eq!(clips_of(&teaching.folder.0, TaughtSoundId(kick.id)).len(), 4);
    }

    #[test]
    fn more_of_a_sound_deleted_meanwhile_teaches_nothing_and_says_so() {
        let teaching = Teaching::beatboxing("gone", &phrase_of(&[thump(0.5)]));
        let id = teaching.teach(Aim::NewSounds).taught.sounds[0].id;
        taught_sound_deleted(&teaching.state, id).unwrap();

        let more = teaching.teach(Aim::MoreOf(TaughtSoundId(id)));

        assert_eq!(more.ended, PhraseEnded::SoundGone);
        assert!(more.taught.sounds.is_empty());
    }

    #[test]
    fn a_phrase_with_no_hits_teaches_nothing() {
        let hush: Vec<f32> = noise(1.0, 3).iter().map(|sample| sample * 0.0005).collect();
        let teaching = Teaching::beatboxing("quiet", &hush);

        let taught = teaching.teach(Aim::NewSounds);

        assert_eq!(taught.ended, PhraseEnded::NoHits);
        assert!(taught.taught.sounds.is_empty());
        assert!(!teaching.folder.0.exists(), "nothing is written");
    }

    #[test]
    fn a_phrase_the_mic_was_refused_for_teaches_nothing_and_says_so() {
        let teaching = Teaching::beatboxing("refused", &silence(1.0));

        let taught = teaching.teach(Aim::NewSounds);

        assert_eq!(taught.ended, PhraseEnded::MicRefused);
        assert!(!teaching.folder.0.exists(), "nothing is written");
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
    fn a_taught_sounds_file_saw_cannot_read_is_shown_in_words_and_left_untouched() {
        let teaching = Teaching::beatboxing("unreadable", &boom_ts_psh());
        let file = teaching.folder.0.join(saw_engine::TAUGHT_SOUNDS_FOLDER).join(saw_core::storage::TAUGHT_SOUNDS_FILE);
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

    #[test]
    fn a_sound_with_no_clip_kept_says_so_when_played() {
        let teaching = Teaching::beatboxing("no-clip", &phrase_of(&[thump(0.5)]));
        let (taught, id) = TaughtSounds::default().taught(Pad::Kick, sounds_of(&phrase_of(&[thump(0.5)]))).unwrap();
        keep_taught_sounds(&teaching.folder.0, &taught, &[]).unwrap();

        assert_eq!(taught_sound_played(&teaching.state, id.0), Err(NO_CLIP.to_string()));
    }

    #[test]
    fn teaching_and_changing_sounds_never_touch_the_open_project() {
        let teaching = Teaching::beatboxing("project-untouched", &boom_ts_psh());
        let before = teaching.state.session.lock().unwrap().project().clone();

        let id = teaching.teach(Aim::NewSounds).taught.sounds[0].id;
        taught_sound_moved(&teaching.state, id, "open hat").unwrap();
        taught_sound_deleted(&teaching.state, id).unwrap();

        assert_eq!(*teaching.state.session.lock().unwrap().project(), before);
    }
}

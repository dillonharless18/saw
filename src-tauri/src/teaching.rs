use std::path::{Path, PathBuf};

use saw_core::{Example, HeardAt, HitSound, PADS, Pad, TaughtSoundId, TaughtSounds, sounds_heard};
use saw_engine::{
    CapturedBlock, Hit, Listening, MicState, MonoSound, clip_at_rate, clip_of, clips_in_step, hits, keep_split, keep_taught_sounds, taught_sounds_in,
};
use serde::Serialize;

use crate::{AppState, lock};

const NO_CLIP: &str = "SAW has no clip of that sound to play: teach it again to hear it";
const NOTHING_ON_THE_PAD: &str = "No sound you taught is on that drum yet";
const NOTHING_TAUGHT: &str = "SAW could not teach that phrase: try it again";
const GAP_BETWEEN_SOUNDS_SECONDS: f32 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aim {
    NewSounds,
    OnPad(Pad),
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

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TaughtHitView {
    pub(crate) phrase: Option<u64>,
    pub(crate) seconds: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TaughtSoundView {
    pub(crate) id: u64,
    pub(crate) pad: &'static str,
    pub(crate) colour: usize,
    pub(crate) name: Option<String>,
    pub(crate) hits: Vec<TaughtHitView>,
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
    NotListening,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Taught {
    pub(crate) ended: PhraseEnded,
    pub(crate) taught: TaughtView,
}

struct Group {
    pad: Pad,
    hits: Vec<usize>,
    joins: Option<TaughtSoundId>,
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

fn groups_of(taught: &TaughtSounds, sounds: &[HitSound], aim: Aim) -> Option<Vec<Group>> {
    match aim {
        Aim::NewSounds => Some(
            sounds_heard(sounds)
                .into_iter()
                .map(|heard| Group { pad: heard.pad, joins: taught.like(&heard.middle), hits: heard.hits })
                .collect(),
        ),
        Aim::OnPad(pad) => {
            let middle = HitSound::middle_of(sounds)?;
            Some(vec![Group { pad, hits: (0..sounds.len()).collect(), joins: taught.like_on(pad, &middle) }])
        }
    }
}

pub(crate) fn phrase_taught(taught: &TaughtSounds, phrase: &[Example], aim: Aim) -> Option<(TaughtSounds, Vec<(TaughtSoundId, usize)>)> {
    let sounds: Vec<HitSound> = phrase.iter().map(|example| example.sound).collect();
    groups_of(taught, &sounds, aim)?.into_iter().try_fold((taught.clone(), Vec::new()), |(sounds, mut clips), group| {
        let examples: Vec<Example> = group.hits.iter().map(|&hit| phrase[hit]).collect();
        let (sounds, id) = match group.joins {
            Some(id) => (sounds.sharpened(id, examples)?, id),
            None => sounds.taught(group.pad, examples)?,
        };
        clips.extend(group.hits.iter().map(|&hit| (id, hit)));
        Some((sounds, clips))
    })
}

pub(crate) fn phrase_heard_as(heard: &[Hit], rate: u32, phrase: u64) -> Vec<Example> {
    heard
        .iter()
        .map(|hit| Example { sound: hit.sound, heard: Some(HeardAt { phrase, seconds: hit.start as f32 / rate as f32 }) })
        .collect()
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

pub(crate) fn one_after_another(clips: &[MonoSound], gap_seconds: f32) -> Option<MonoSound> {
    let rate = clips.first()?.rate;
    let gap = vec![0.0; (gap_seconds * rate as f32) as usize];
    let at_rate: Vec<&[f32]> = clips.iter().filter(|clip| clip.rate == rate).map(|clip| clip.samples.as_slice()).collect();
    Some(MonoSound { samples: at_rate.join(gap.as_slice()), rate })
}

pub(crate) fn taught_view(taught: &TaughtSounds, refused: Option<String>) -> TaughtView {
    let hit_view = |example: &Example| TaughtHitView { phrase: example.heard.map(|at| at.phrase), seconds: example.heard.map(|at| at.seconds) };
    TaughtView {
        sounds: taught
            .sounds()
            .iter()
            .map(|sound| TaughtSoundView {
                id: sound.id.0,
                pad: sound.pad.name(),
                colour: sound.colour,
                name: sound.name.clone(),
                hits: sound.examples.iter().map(hit_view).collect(),
            })
            .collect(),
        pads: PADS.map(Pad::name).to_vec(),
        refused,
    }
}

pub(crate) fn pad_named(name: &str) -> Option<Pad> {
    PADS.into_iter().find(|pad| pad.name() == name)
}

pub(crate) fn pad_called(name: &str) -> Result<Pad, String> {
    pad_named(name).ok_or_else(|| format!("a drum kit has no pad called {name:?}"))
}

pub(crate) fn aim_of(on_pad: Option<&str>) -> Result<Aim, String> {
    on_pad.map_or(Ok(Aim::NewSounds), |name| pad_called(name).map(Aim::OnPad))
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
    use saw_core::{Project, Session};
    use saw_engine::{AudioProcessor, Moment, VoiceInput, clips_of};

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

    fn heard_in_phrase(samples: &[f32], phrase: u64) -> Vec<Example> {
        phrase_heard_as(&hits(samples, MIC_RATE), MIC_RATE, phrase)
    }

    fn hit_count(view: &TaughtView) -> usize {
        view.sounds.iter().map(|sound| sound.hits.len()).sum()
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
        let phrase = heard_in_phrase(&boom_ts_psh(), 0);
        assert_eq!(phrase.len(), 6);

        let (taught, whose) = phrase_taught(&TaughtSounds::default(), &phrase, Aim::NewSounds).unwrap();

        let heard = sounds_heard(&sounds_of(&boom_ts_psh()));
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
    fn a_second_phrases_sounds_join_the_taught_sounds_they_are_like_and_only_new_ones_are_added() {
        let (first, _) = phrase_taught(&TaughtSounds::default(), &heard_in_phrase(&phrase_of(&[thump(0.5), thump(0.6)]), 0), Aim::NewSounds).unwrap();
        let [kick] = first.sounds() else { panic!("one sound: {first:?}") };

        let (second, whose) = phrase_taught(&first, &heard_in_phrase(&boom_ts_psh(), 1), Aim::NewSounds).unwrap();

        assert_eq!(second.sounds().len(), 3);
        assert_eq!(second.sounds()[0].id, kick.id);
        assert_eq!(second.sounds()[0].examples.len(), 4);
        assert_eq!(second.sounds()[1..].iter().map(|sound| sound.colour).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(whose.iter().filter(|(id, _)| *id == kick.id).count(), 2);
    }

    #[test]
    fn a_phrase_on_one_pad_teaches_every_hit_as_one_sound_there_without_grouping() {
        let phrase = heard_in_phrase(&boom_ts_psh(), 0);

        let (taught, whose) = phrase_taught(&TaughtSounds::default(), &phrase, Aim::OnPad(Pad::Clap)).unwrap();

        let [sound] = taught.sounds() else { panic!("one sound: {taught:?}") };
        assert_eq!((sound.pad, sound.examples.len()), (Pad::Clap, 6));
        assert_eq!(whose, (0..6).map(|hit| (sound.id, hit)).collect::<Vec<_>>());
    }

    #[test]
    fn a_phrase_on_one_pad_joins_that_pads_sound_it_is_like_and_no_other_pads() {
        let (taught, kick) = TaughtSounds::default().taught(Pad::Kick, sounds_of(&phrase_of(&[thump(0.5)]))).unwrap();
        let more = heard_in_phrase(&phrase_of(&[thump(0.4), thump(0.6)]), 1);

        let (on_the_kick, _) = phrase_taught(&taught, &more, Aim::OnPad(Pad::Kick)).unwrap();
        let (on_the_tom, _) = phrase_taught(&taught, &more, Aim::OnPad(Pad::LowTom)).unwrap();

        assert_eq!(on_the_kick.sounds().iter().map(|sound| (sound.id, sound.examples.len())).collect::<Vec<_>>(), [(kick, 3)]);
        assert_eq!(on_the_tom.sounds().iter().map(|sound| (sound.pad, sound.examples.len())).collect::<Vec<_>>(), [(Pad::Kick, 1), (Pad::LowTom, 2)]);
    }

    #[test]
    fn each_hit_is_heard_in_its_phrase_at_its_time() {
        let phrase = heard_in_phrase(&phrase_of(&[thump(0.5), thump(0.5)]), 7);

        let heard: Vec<HeardAt> = phrase.iter().filter_map(|example| example.heard).collect();
        assert_eq!(heard.iter().map(|at| at.phrase).collect::<Vec<_>>(), [7, 7]);
        assert!((heard[0].seconds - 0.1).abs() < 0.01, "{heard:?}");
        assert!(heard[1].seconds - heard[0].seconds > GAP, "{heard:?}");
    }

    #[test]
    fn clips_one_after_another_have_a_gap_between_and_one_at_another_rate_is_left_out() {
        let clip = |samples: Vec<f32>, rate| MonoSound { samples, rate };

        let joined = one_after_another(&[clip(vec![1.0, 2.0], 4), clip(vec![9.0], 8), clip(vec![3.0], 4)], 0.5).unwrap();

        assert_eq!(joined, clip(vec![1.0, 2.0, 0.0, 0.0, 3.0], 4));
        assert_eq!(one_after_another(&[], 0.5), None);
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
    fn the_page_asks_for_new_sounds_with_no_pad_and_for_one_drum_by_its_name() {
        assert_eq!(aim_of(None), Ok(Aim::NewSounds));
        assert_eq!(aim_of(Some("open hat")), Ok(Aim::OnPad(Pad::OpenHat)));
        assert!(aim_of(Some("cowbell")).is_err());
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
        assert_eq!(hit_count(&taught.taught), 6);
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
        assert_eq!(next_take.matched(&next_take.sounds()[0].examples[0].sound).pad, Pad::LowTom);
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
            assert_eq!(clips_of(&teaching.folder.0, sound.id).len(), sound.examples.len());
        }
    }

    #[test]
    fn teaching_one_drum_at_a_time_puts_every_hit_on_that_pad() {
        let teaching = Teaching::beatboxing("one-drum", &boom_ts_psh());

        let taught = teaching.teach(Aim::OnPad(Pad::HighTom));

        let [sound] = taught.taught.sounds.as_slice() else { panic!("one sound: {taught:?}") };
        assert_eq!((sound.pad, sound.hits.len()), ("high tom", 6));
        assert_eq!(clips_of(&teaching.folder.0, TaughtSoundId(sound.id)).len(), 6);
    }

    #[test]
    fn a_hit_split_off_is_kept_as_a_sound_of_its_own_with_its_clip() {
        let teaching = Teaching::beatboxing("split", &phrase_of(&[thump(0.5), thump(0.7), thump(0.6)]));
        let kick = teaching.teach(Aim::NewSounds).taught.sounds[0].clone();
        let second_clip = clips_of(&teaching.folder.0, TaughtSoundId(kick.id))[1].clone();

        let shown = taught_hit_split(&teaching.state, kick.id, 1).unwrap();

        assert_eq!(shown.sounds.iter().map(|sound| (sound.pad, sound.hits.len())).collect::<Vec<_>>(), [("kick", 2), ("kick", 1)]);
        assert_eq!(shown.sounds[1].hits[0], kick.hits[1]);
        assert_eq!(clips_of(&teaching.folder.0, TaughtSoundId(shown.sounds[1].id)), vec![second_clip]);
        assert_eq!(clips_of(&teaching.folder.0, TaughtSoundId(kick.id)).len(), 2);
        assert_eq!(taught_view(&teaching.kept(), None), shown);
    }

    #[test]
    fn a_hit_split_off_a_sound_whose_clips_are_out_of_step_leaves_the_clips_where_they_are() {
        let teaching = Teaching::beatboxing("split-out-of-step", &phrase_of(&[thump(0.5)]));
        let kicks = sounds_of(&phrase_of(&[thump(0.5), thump(0.7)]));
        let (taught, kick) = TaughtSounds::default().taught(Pad::Kick, kicks).unwrap();
        let clip = |seed: f32| MonoSound { samples: (0..480).map(|n| (n as f32 * seed).sin() * 0.5).collect(), rate: MIC_RATE };
        keep_taught_sounds(&teaching.folder.0, &taught, &[(kick, clip(0.01)), (kick, clip(0.02)), (kick, clip(0.03))]).unwrap();

        let shown = taught_hit_split(&teaching.state, kick.0, 1).unwrap();

        assert_eq!(shown.sounds.len(), 2);
        assert_eq!(clips_of(&teaching.folder.0, kick).len(), 3);
        assert!(clips_of(&teaching.folder.0, TaughtSoundId(shown.sounds[1].id)).is_empty());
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
        taught_sound_renamed(&teaching.state, id, "pencil").unwrap();
        taught_hit_split(&teaching.state, id, 0).unwrap();
        taught_sound_deleted(&teaching.state, id).unwrap();

        assert_eq!(*teaching.state.session.lock().unwrap().project(), before);
    }
}

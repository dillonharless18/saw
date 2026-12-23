use saw_core::{Example, HeardAt, HitSound, PADS_BEFORE_THE_RIM_AND_CYMBALS, Pad, TaughtSoundId, TaughtSounds, sounds_heard};
use saw_engine::{Hit, MonoSound};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aim {
    NewSounds,
    OnPad(Pad),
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

struct Group {
    pad: Pad,
    hits: Vec<usize>,
    joins: Option<TaughtSoundId>,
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
        pads: PADS_TAUGHT_ON.map(Pad::name).to_vec(),
        refused,
    }
}

const PADS_TAUGHT_ON: [Pad; 8] = PADS_BEFORE_THE_RIM_AND_CYMBALS;

pub(crate) fn pad_named(name: &str) -> Option<Pad> {
    PADS_TAUGHT_ON.into_iter().find(|pad| pad.name() == name)
}

pub(crate) fn pad_called(name: &str) -> Result<Pad, String> {
    pad_named(name).ok_or_else(|| format!("the teaching screen offers no pad called {name:?}"))
}

pub(crate) fn aim_of(on_pad: Option<&str>) -> Result<Aim, String> {
    on_pad.map_or(Ok(Aim::NewSounds), |name| pad_called(name).map(Aim::OnPad))
}

#[cfg(test)]
mod tests {
    use saw_engine::hits;

    use super::*;
    use crate::testing::synthetic_hits::{GAP_AFTER_EACH_HIT, MIC_RATE, boom_ts_psh, phrase_of, sounds_of, thump};

    fn heard_in_phrase(samples: &[f32], phrase: u64) -> Vec<Example> {
        phrase_heard_as(&hits(samples, MIC_RATE), MIC_RATE, phrase)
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
        assert!(heard[1].seconds - heard[0].seconds > GAP_AFTER_EACH_HIT, "{heard:?}");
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
    fn the_rim_and_cymbals_are_not_taught_on_until_beatbox_reaches_every_pad() {
        assert_eq!(pad_named("rim"), None);
        assert_eq!(pad_named("crash"), None);
        assert_eq!(pad_called("rim"), Err("the teaching screen offers no pad called \"rim\"".to_string()));
        assert_eq!(taught_view(&TaughtSounds::default(), None).pads.len(), 8);
    }
}

use crate::bands::{BandLevels, OCTAVE_BANDS_HZ, WINDOW_SECONDS, band_edges_hz};
use crate::loudness::Loudness;

const HEARD_ABOVE_DB: f64 = -50.0;
const STRONG_WITHIN_DB: f64 = 6.0;
const TOGETHER_AT_LEAST_ONE_IN: usize = 4;
const LEVEL_TOLERANCE_LU: f64 = 1.0;
const STREAMING_LUFS: f64 = -14.0;
const BROADCAST_LUFS: f64 = -23.0;
const CEILING_DBTP: f64 = -1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Streaming,
    Broadcast,
    K20,
    K14,
    K12,
}

impl Target {
    pub fn named(name: &str) -> Option<Target> {
        Some(match name {
            "streaming" => Target::Streaming,
            "broadcast" => Target::Broadcast,
            "k20" => Target::K20,
            "k14" => Target::K14,
            "k12" => Target::K12,
            _ => return None,
        })
    }

    pub fn lufs(self) -> f64 {
        match self {
            Target::Streaming => STREAMING_LUFS,
            Target::Broadcast => BROADCAST_LUFS,
            Target::K20 => -20.0,
            Target::K14 => -14.0,
            Target::K12 => -12.0,
        }
    }

    pub fn ceiling_dbtp(self) -> f64 {
        CEILING_DBTP
    }

    fn words(self) -> &'static str {
        match self {
            Target::Streaming => "streaming (−14 LUFS, as Spotify plays back)",
            Target::Broadcast => "broadcast (EBU R 128, −23 LUFS)",
            Target::K20 => "K-20, read as −20 LUFS (the K-System meters RMS, so this is near, not exact)",
            Target::K14 => "K-14, read as −14 LUFS (the K-System meters RMS, so this is near, not exact)",
            Target::K12 => "K-12, read as −12 LUFS (the K-System meters RMS, so this is near, not exact)",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackMeasured {
    pub name: String,
    pub loudness: Loudness,
    pub bands: BandLevels,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixMeasured {
    pub mix: Loudness,
    pub tracks: Vec<TrackMeasured>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Finding {
    Masking { band_hz: f64, tracks: [String; 2], levels_db: [f64; 2], windows_together: usize, windows_heard: usize, first_window: usize },
    TooLoud { integrated_lufs: f64, target: Target },
    TooQuiet { integrated_lufs: f64, target: Target },
    OverTheCeiling { true_peak_dbtp: f64, target: Target },
}

fn strong_bands(window: &[Option<f64>; OCTAVE_BANDS_HZ.len()]) -> [Option<f64>; OCTAVE_BANDS_HZ.len()] {
    let loudest = window.iter().flatten().copied().fold(f64::NEG_INFINITY, f64::max);
    window.map(|level| level.filter(|&level| level >= HEARD_ABOVE_DB && level >= loudest - STRONG_WITHIN_DB))
}

fn heard(window: &[Option<f64>; OCTAVE_BANDS_HZ.len()]) -> bool {
    window.iter().flatten().any(|&level| level >= HEARD_ABOVE_DB)
}

fn mean(levels: &[f64]) -> f64 {
    levels.iter().sum::<f64>() / levels.len() as f64
}

fn masking_between(one: &TrackMeasured, other: &TrackMeasured) -> Vec<Finding> {
    let windows: Vec<_> = one.bands.windows.iter().zip(&other.bands.windows).collect();
    let windows_heard = windows.iter().filter(|(a, b)| heard(a) || heard(b)).count();
    let strong: Vec<_> = windows.iter().map(|(a, b)| (strong_bands(a), strong_bands(b))).collect();
    (0..OCTAVE_BANDS_HZ.len())
        .filter_map(|band| {
            let together: Vec<(usize, f64, f64)> =
                strong.iter().enumerate().filter_map(|(at, (a, b))| Some((at, a[band]?, b[band]?))).collect();
            let first_window = together.first()?.0;
            (together.len() * TOGETHER_AT_LEAST_ONE_IN >= windows_heard).then(|| Finding::Masking {
                band_hz: OCTAVE_BANDS_HZ[band],
                tracks: [one.name.clone(), other.name.clone()],
                levels_db: [mean(&together.iter().map(|t| t.1).collect::<Vec<_>>()), mean(&together.iter().map(|t| t.2).collect::<Vec<_>>())],
                windows_together: together.len(),
                windows_heard,
                first_window,
            })
        })
        .collect()
}

fn level_against(mix: &Loudness, target: Target) -> Option<Finding> {
    let integrated_lufs = mix.integrated_lufs?;
    let off_by = integrated_lufs - target.lufs();
    if off_by > LEVEL_TOLERANCE_LU {
        Some(Finding::TooLoud { integrated_lufs, target })
    } else if off_by < -LEVEL_TOLERANCE_LU {
        Some(Finding::TooQuiet { integrated_lufs, target })
    } else {
        None
    }
}

fn peak_against(mix: &Loudness, target: Target) -> Option<Finding> {
    mix.true_peak_dbtp.filter(|&peak| peak > target.ceiling_dbtp()).map(|true_peak_dbtp| Finding::OverTheCeiling { true_peak_dbtp, target })
}

pub fn findings(measured: &MixMeasured, target: Target) -> Vec<Finding> {
    let tracks = &measured.tracks;
    let masking = tracks.iter().enumerate().flat_map(|(at, one)| tracks[at + 1..].iter().flat_map(move |other| masking_between(one, other)));
    level_against(&measured.mix, target).into_iter().chain(peak_against(&measured.mix, target)).chain(masking).collect()
}

fn hz_words(hz: f64) -> String {
    if hz >= 1_000.0 { format!("{} kHz", hz / 1_000.0) } else { format!("{} Hz", hz.round()) }
}

fn one_place(value: f64) -> String {
    format!("{value:.1}").replace('-', "−")
}

pub fn finding_words(finding: &Finding, where_window: impl Fn(usize) -> String) -> String {
    match finding {
        Finding::Masking { band_hz, tracks: [one, other], levels_db: [one_level, other_level], windows_together, windows_heard, first_window } => {
            let (low, high) = band_edges_hz(*band_hz);
            format!(
                "Masking around {} ({}–{}): “{one}” ({} dB) and “{other}” ({} dB) are both strong there at once for {} s of the {} s either is heard, from {}.",
                hz_words(*band_hz),
                hz_words(low),
                hz_words(high),
                one_place(*one_level),
                one_place(*other_level),
                one_place(*windows_together as f64 * WINDOW_SECONDS),
                one_place(*windows_heard as f64 * WINDOW_SECONDS),
                where_window(*first_window),
            )
        }
        Finding::TooLoud { integrated_lufs, target } => {
            format!("Too loud: the mix is {} LUFS integrated, {} LU over {}.", one_place(*integrated_lufs), one_place(integrated_lufs - target.lufs()), target.words())
        }
        Finding::TooQuiet { integrated_lufs, target } => {
            format!("Too quiet: the mix is {} LUFS integrated, {} LU under {}.", one_place(*integrated_lufs), one_place(target.lufs() - integrated_lufs), target.words())
        }
        Finding::OverTheCeiling { true_peak_dbtp, target } => format!(
            "Peaks over the ceiling: the mix's true peak is {} dBTP, {} dB over the {} dBTP ceiling.",
            one_place(*true_peak_dbtp),
            one_place(true_peak_dbtp - target.ceiling_dbtp()),
            one_place(target.ceiling_dbtp()),
        ),
    }
}

fn measure_words(value: Option<f64>, unit: &str) -> String {
    value.map_or_else(|| "none (silent)".to_string(), |value| format!("{} {unit}", one_place(value)))
}

pub fn loudness_words(loudness: &Loudness) -> String {
    format!(
        "{} integrated, loudest 3 s {}, true peak {}, crest factor {}",
        measure_words(loudness.integrated_lufs, "LUFS"),
        measure_words(loudness.loudest_short_term_lufs, "LUFS"),
        measure_words(loudness.true_peak_dbtp, "dBTP"),
        measure_words(loudness.crest_db(), "dB"),
    )
}

fn strongest_band_words(bands: &BandLevels) -> String {
    let heard: Vec<_> = bands.windows.iter().filter(|window| heard(window)).collect();
    let average = |band: usize| {
        let levels: Vec<f64> = heard.iter().filter_map(|window| window[band]).collect();
        (!levels.is_empty()).then(|| mean(&levels))
    };
    (0..OCTAVE_BANDS_HZ.len())
        .filter_map(|band| Some((band, average(band)?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or_else(String::new, |(band, level)| format!(", strongest around {} ({} dB)", hz_words(OCTAVE_BANDS_HZ[band]), one_place(level)))
}

pub fn mix_check_words(measured: &MixMeasured, target: Target, where_window: impl Fn(usize) -> String) -> String {
    let found = findings(measured, target);
    let findings_words = if found.is_empty() {
        format!("No masking, and the level and peaks are fine for {}.", target.words())
    } else {
        found.iter().map(|finding| finding_words(finding, &where_window)).collect::<Vec<_>>().join("\n")
    };
    let tracks = measured.tracks.iter().map(|track| format!("“{}”: {}{}.", track.name, loudness_words(&track.loudness), strongest_band_words(&track.bands)));
    std::iter::once(findings_words).chain(std::iter::once(format!("The mix: {}.", loudness_words(&measured.mix)))).chain(tracks).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::*;
    use crate::Stereo;

    const RATE: u32 = 48_000;

    fn sine(hz: f64, dbfs: f64, seconds: f64) -> Vec<Stereo> {
        let amplitude = 10f64.powf(dbfs / 20.0);
        (0..(seconds * f64::from(RATE)) as usize).map(|n| Stereo::centred((amplitude * (2.0 * PI * hz * n as f64 / f64::from(RATE)).sin()) as f32)).collect()
    }

    fn track(name: &str, frames: &[Stereo]) -> TrackMeasured {
        TrackMeasured { name: name.to_string(), loudness: Loudness::of(frames, RATE), bands: BandLevels::of(frames, RATE) }
    }

    fn mix_of(tracks: &[&[Stereo]]) -> Vec<Stereo> {
        (0..tracks[0].len()).map(|n| tracks.iter().fold(Stereo::SILENCE, |sum, track| Stereo { left: sum.left + track[n].left, right: sum.right + track[n].right })).collect()
    }

    fn measured(tracks: &[(&str, Vec<Stereo>)]) -> MixMeasured {
        let frames: Vec<&[Stereo]> = tracks.iter().map(|(_, frames)| frames.as_slice()).collect();
        MixMeasured { mix: Loudness::of(&mix_of(&frames), RATE), tracks: tracks.iter().map(|(name, frames)| track(name, frames)).collect() }
    }

    fn masking(found: &[Finding]) -> Vec<(f64, [String; 2])> {
        found.iter().filter_map(|finding| match finding {
            Finding::Masking { band_hz, tracks, .. } => Some((*band_hz, tracks.clone())),
            _ => None,
        }).collect()
    }

    #[test]
    fn two_tones_in_the_same_band_on_two_tracks_mask_each_other() {
        let found = findings(&measured(&[("Bass", sine(55.0, -20.0, 4.0)), ("Kick", sine(65.0, -20.0, 4.0))]), Target::Streaming);
        assert_eq!(masking(&found), vec![(63.0, ["Bass".to_string(), "Kick".to_string()])]);
    }

    #[test]
    fn two_tones_in_different_bands_do_not() {
        let found = findings(&measured(&[("Bass", sine(60.0, -20.0, 4.0)), ("Lead", sine(2_000.0, -20.0, 4.0))]), Target::Streaming);
        assert_eq!(masking(&found), vec![]);
    }

    #[test]
    fn tones_in_the_same_band_at_different_times_do_not() {
        let silence = vec![Stereo::SILENCE; RATE as usize * 4];
        let first_half: Vec<Stereo> = sine(60.0, -20.0, 4.0).into_iter().chain(silence.clone()).collect();
        let second_half: Vec<Stereo> = silence.into_iter().chain(sine(60.0, -20.0, 4.0)).collect();
        let found = findings(&measured(&[("Bass", first_half), ("Kick", second_half)]), Target::Streaming);
        assert_eq!(masking(&found), vec![]);
    }

    #[test]
    fn a_track_too_quiet_to_hear_masks_nothing() {
        let found = findings(&measured(&[("Bass", sine(60.0, -20.0, 4.0)), ("Hum", sine(60.0, -70.0, 4.0))]), Target::Streaming);
        assert_eq!(masking(&found), vec![]);
    }

    #[test]
    fn the_mix_is_checked_against_the_target_level_within_1_lu() {
        let at = |dbfs: f64, target: Target| findings(&measured(&[("Keys", sine(1_000.0, dbfs, 4.0))]), target);
        assert!(matches!(at(-6.0, Target::Streaming)[..], [Finding::TooLoud { .. }, ..]));
        assert!(matches!(at(-30.0, Target::Streaming)[..], [Finding::TooQuiet { .. }]));
        assert_eq!(at(-14.5, Target::Streaming), vec![]);
        assert!(matches!(at(-14.5, Target::Broadcast)[..], [Finding::TooLoud { .. }]));
        assert!(matches!(at(-14.5, Target::K20)[..], [Finding::TooLoud { .. }]));
    }

    #[test]
    fn a_true_peak_over_the_ceiling_is_found() {
        let found = findings(&measured(&[("Keys", sine(1_000.0, -0.5, 4.0))]), Target::Streaming);
        let Some(Finding::OverTheCeiling { true_peak_dbtp, .. }) = found.iter().find(|f| matches!(f, Finding::OverTheCeiling { .. })) else {
            panic!("no peak found in {found:?}");
        };
        assert!((true_peak_dbtp + 0.5).abs() < 0.1);
    }

    #[test]
    fn the_words_give_the_numbers_and_where() {
        let words = mix_check_words(&measured(&[("Bass", sine(55.0, -20.0, 4.0)), ("Kick", sine(65.0, -20.0, 4.0))]), Target::Streaming, |window| format!("window {window}"));
        assert!(words.contains("Masking around 63 Hz (45 Hz–89 Hz): “Bass” (−23.4 dB) and “Kick” (−23.0 dB) are both strong there at once for 4.0 s of the 4.0 s either is heard, from window 0."), "{words}");
        assert!(words.contains("Too quiet: the mix is "), "{words}");
        assert!(words.contains("“Bass”: "), "{words}");
        assert!(words.contains("strongest around 63 Hz"), "{words}");
    }
}

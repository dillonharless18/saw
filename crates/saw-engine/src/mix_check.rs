use crate::bands::{BandLevels, OCTAVE_BANDS_HZ, WINDOW_SECONDS, band_edges_hz};
use crate::loudness::{Loudness, SECONDS_A_BLOCK, SECONDS_SHORT_TERM};
use crate::sides::{Placed, apart, averaged, on_a_side};

const HEARD_ABOVE_DB: f64 = -50.0;
const STRONG_WITHIN_DB: f64 = 6.0;
const TOGETHER_AT_LEAST_ONE_IN: usize = 4;
const TOGETHER_AT_LEAST_WINDOWS: usize = 2;
const LEVEL_TOLERANCE_LU: f64 = 1.0;
const STREAMING_LUFS: f64 = -14.0;
const BROADCAST_LUFS: f64 = -23.0;
const K20_LUFS: f64 = -20.0;
const K14_LUFS: f64 = -14.0;
const K12_LUFS: f64 = -12.0;
pub const CEILING_DBTP: f64 = -1.0;
const MASKING_TOLD_AT_MOST: usize = 8;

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
            Target::K20 => K20_LUFS,
            Target::K14 => K14_LUFS,
            Target::K12 => K12_LUFS,
        }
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InStereo {
    Together,
    Apart { left: String, right: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Finding {
    Masking {
        band_hz: f64,
        tracks: [String; 2],
        levels_db: [f64; 2],
        windows_together: usize,
        windows_both_heard: usize,
        first_window: usize,
        in_stereo: InStereo,
    },
    TooLoud { integrated_lufs: f64, target: Target },
    TooQuiet { integrated_lufs: f64, target: Target },
    OverTheCeiling { true_peak_dbtp: f64 },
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

fn placed_in(track: &TrackMeasured, band: usize, windows: &[usize]) -> Placed {
    on_a_side(averaged(windows.iter().map(|&at| track.bands.sides[at][band])))
}

fn in_stereo(one: &TrackMeasured, other: &TrackMeasured, band: usize, windows: &[usize]) -> InStereo {
    let (one_placed, other_placed) = (placed_in(one, band, windows), placed_in(other, band, windows));
    let (left, right) = if one_placed == Placed::Left { (one, other) } else { (other, one) };
    if apart(one_placed, other_placed) { InStereo::Apart { left: left.name.clone(), right: right.name.clone() } } else { InStereo::Together }
}

fn masking_between(one: &TrackMeasured, other: &TrackMeasured) -> Vec<Finding> {
    let windows: Vec<_> = one.bands.windows.iter().zip(&other.bands.windows).collect();
    let windows_both_heard = windows.iter().filter(|(a, b)| heard(a) && heard(b)).count();
    let strong: Vec<_> = windows.iter().map(|(a, b)| (strong_bands(a), strong_bands(b))).collect();
    (0..OCTAVE_BANDS_HZ.len())
        .filter_map(|band| {
            let together: Vec<(usize, f64, f64)> =
                strong.iter().enumerate().filter_map(|(at, (a, b))| Some((at, a[band]?, b[band]?))).collect();
            let first_window = together.first()?.0;
            (together.len() >= TOGETHER_AT_LEAST_WINDOWS && together.len() * TOGETHER_AT_LEAST_ONE_IN >= windows_both_heard).then(|| Finding::Masking {
                band_hz: OCTAVE_BANDS_HZ[band],
                tracks: [one.name.clone(), other.name.clone()],
                levels_db: [mean(&together.iter().map(|t| t.1).collect::<Vec<_>>()), mean(&together.iter().map(|t| t.2).collect::<Vec<_>>())],
                windows_together: together.len(),
                windows_both_heard,
                first_window,
                in_stereo: in_stereo(one, other, band, &together.iter().map(|t| t.0).collect::<Vec<_>>()),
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

fn peak_against(mix: &Loudness) -> Option<Finding> {
    mix.true_peak_dbtp.filter(|&peak| peak > CEILING_DBTP).map(|true_peak_dbtp| Finding::OverTheCeiling { true_peak_dbtp })
}

pub fn findings(measured: &MixMeasured, target: Target) -> Vec<Finding> {
    let tracks = &measured.tracks;
    let masking = tracks.iter().enumerate().flat_map(|(at, one)| tracks[at + 1..].iter().flat_map(move |other| masking_between(one, other)));
    level_against(&measured.mix, target).into_iter().chain(peak_against(&measured.mix)).chain(masking).collect()
}

fn hz_words(hz: f64) -> String {
    if hz >= 1_000.0 { format!("{} kHz", format!("{:.1}", hz / 1_000.0).trim_end_matches(".0")) } else { format!("{} Hz", hz.round()) }
}

fn one_place(value: f64) -> String {
    format!("{value:.1}").replace('-', "−")
}

fn in_stereo_words(in_stereo: &InStereo) -> String {
    match in_stereo {
        InStereo::Together => String::new(),
        InStereo::Apart { left, right } => {
            format!(" In stereo, panning keeps them apart: “{left}” sits left and “{right}” right in this band, so the clash is heard mostly in mono.")
        }
    }
}

pub fn finding_words(finding: &Finding, where_window: impl Fn(usize) -> String) -> String {
    match finding {
        Finding::Masking { band_hz, tracks: [one, other], levels_db: [one_level, other_level], windows_together, windows_both_heard, first_window, in_stereo } => {
            let (low, high) = band_edges_hz(*band_hz);
            let (louder, quieter) = if one_level >= other_level { (one, other) } else { (other, one) };
            format!(
                "Masking around {} ({}–{}): this band is among the loudest of both “{one}” ({} dB in the band) and “{other}” ({} dB), \
                 at once for {} s of the {} s both are heard, from {}; “{quieter}” is {} dB under “{louder}” there.{}",
                hz_words(*band_hz),
                hz_words(low),
                hz_words(high),
                one_place(*one_level),
                one_place(*other_level),
                one_place(*windows_together as f64 * WINDOW_SECONDS),
                one_place(*windows_both_heard as f64 * WINDOW_SECONDS),
                where_window(*first_window),
                one_place((one_level - other_level).abs()),
                in_stereo_words(in_stereo),
            )
        }
        Finding::TooLoud { integrated_lufs, target } => {
            format!("Too loud: the mix is {} LUFS integrated, {} LU over {}.", one_place(*integrated_lufs), one_place(integrated_lufs - target.lufs()), target.words())
        }
        Finding::TooQuiet { integrated_lufs, target } => {
            format!("Too quiet: the mix is {} LUFS integrated, {} LU under {}.", one_place(*integrated_lufs), one_place(target.lufs() - integrated_lufs), target.words())
        }
        Finding::OverTheCeiling { true_peak_dbtp } => format!(
            "Peaks over the ceiling: the mix's true peak is {} dBTP, {} dB over the {} dBTP ceiling.",
            one_place(*true_peak_dbtp),
            one_place(true_peak_dbtp - CEILING_DBTP),
            one_place(CEILING_DBTP),
        ),
    }
}

fn measure_words(value: Option<f64>, unit: &str, loudness: &Loudness, needs_seconds: f64) -> String {
    match value {
        Some(value) => format!("{} {unit}", one_place(value)),
        None if loudness.seconds < needs_seconds => format!("not measured (needs {needs_seconds} s)"),
        None => "none (silent)".to_string(),
    }
}

pub fn loudness_words(loudness: &Loudness) -> String {
    format!(
        "{} integrated, loudest 3 s {}, true peak {}, crest factor {}",
        measure_words(loudness.integrated_lufs, "LUFS", loudness, SECONDS_A_BLOCK),
        measure_words(loudness.loudest_short_term_lufs, "LUFS", loudness, SECONDS_SHORT_TERM),
        measure_words(loudness.true_peak_dbtp, "dBTP", loudness, 0.0),
        measure_words(loudness.crest_db(), "dB", loudness, 0.0),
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

fn level_fine_words(mix: &Loudness, target: Target) -> String {
    match mix.integrated_lufs {
        Some(integrated_lufs) => format!("The level is fine: {} LUFS integrated, within 1 LU of {}.", one_place(integrated_lufs), target.words()),
        None if mix.true_peak_dbtp.is_none() => "The mix is silent in these bars.".to_string(),
        None => format!("These bars are too short to measure loudness (it needs {SECONDS_A_BLOCK} s)."),
    }
}

fn masking_told(masking: Vec<&Finding>, where_window: impl Fn(usize) -> String) -> Vec<String> {
    if masking.is_empty() {
        return vec!["No masking found.".to_string()];
    }
    let more = masking.len().saturating_sub(MASKING_TOLD_AT_MOST);
    let told = masking.iter().take(MASKING_TOLD_AT_MOST).map(|finding| finding_words(finding, &where_window));
    let and_more = (more > 0).then(|| format!("…and masking in {more} more pairs of tracks and bands, each heard together for less time than those above."));
    told.chain(and_more).collect()
}

fn together_for(finding: &Finding) -> usize {
    match finding {
        Finding::Masking { windows_together, .. } => *windows_together,
        _ => 0,
    }
}

pub fn mix_check_words(measured: &MixMeasured, target: Target, where_window: impl Fn(usize) -> String) -> String {
    let found = findings(measured, target);
    let (mut masking, level_and_peaks): (Vec<&Finding>, Vec<&Finding>) = found.iter().partition(|finding| matches!(finding, Finding::Masking { .. }));
    masking.sort_by_key(|finding| std::cmp::Reverse(together_for(finding)));
    let level_is_off = level_and_peaks.iter().any(|finding| matches!(finding, Finding::TooLoud { .. } | Finding::TooQuiet { .. }));
    let level_fine = (!level_is_off).then(|| level_fine_words(&measured.mix, target));
    let level_and_peaks = level_and_peaks.into_iter().map(|finding| finding_words(finding, &where_window));
    let mix = format!("The mix: {}.", loudness_words(&measured.mix));
    let tracks = measured.tracks.iter().map(|track| format!("“{}”: {}{}.", track.name, loudness_words(&track.loudness), strongest_band_words(&track.bands)));
    level_and_peaks.chain(level_fine).chain(masking_told(masking, &where_window)).chain(std::iter::once(mix)).chain(tracks).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::*;
    use crate::Stereo;
    use crate::pan::{Pan, PanLaw};

    const RATE: u32 = 48_000;

    fn sine(hz: f64, dbfs: f64, seconds: f64) -> Vec<Stereo> {
        let amplitude = 10f64.powf(dbfs / 20.0);
        (0..(seconds * f64::from(RATE)) as usize).map(|n| Stereo::centred((amplitude * (2.0 * PI * hz * n as f64 / f64::from(RATE)).sin()) as f32)).collect()
    }

    fn panned(law: PanLaw, towards_the_right: f32, frames: Vec<Stereo>) -> Vec<Stereo> {
        let gains = law.gains(Pan::new(towards_the_right));
        frames.into_iter().map(|frame| Stereo { left: frame.left * gains.left, right: frame.right * gains.right }).collect()
    }

    fn in_stereo_of_bass_and_kick(law: PanLaw, bass_pan: f32, kick_pan: f32) -> Vec<InStereo> {
        let bass = panned(law, bass_pan, sine(55.0, -20.0, 4.0));
        let kick = panned(law, kick_pan, sine(65.0, -20.0, 4.0));
        findings(&measured(&[("Bass", bass), ("Kick", kick)]), Target::Streaming)
            .into_iter()
            .filter_map(|finding| match finding {
                Finding::Masking { in_stereo, .. } => Some(in_stereo),
                _ => None,
            })
            .collect()
    }

    fn apart(left: &str, right: &str) -> Vec<InStereo> {
        vec![InStereo::Apart { left: left.to_string(), right: right.to_string() }]
    }

    const HARD_LEFT: f32 = -1.0;
    const HARD_RIGHT: f32 = 1.0;
    const CENTRE: f32 = 0.0;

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
    fn two_tones_in_one_band_hard_left_and_hard_right_are_one_masking_apart_in_stereo() {
        assert_eq!(in_stereo_of_bass_and_kick(PanLaw::ConstantPower, HARD_LEFT, HARD_RIGHT), apart("Bass", "Kick"));
        assert_eq!(in_stereo_of_bass_and_kick(PanLaw::ConstantPower, HARD_RIGHT, HARD_LEFT), apart("Kick", "Bass"));
    }

    #[test]
    fn a_pair_that_shares_a_side_is_together() {
        assert_eq!(in_stereo_of_bass_and_kick(PanLaw::ConstantPower, CENTRE, CENTRE), vec![InStereo::Together]);
        assert_eq!(in_stereo_of_bass_and_kick(PanLaw::ConstantPower, -0.6, -0.6), vec![InStereo::Together]);
        assert_eq!(in_stereo_of_bass_and_kick(PanLaw::ConstantPower, CENTRE, HARD_RIGHT), vec![InStereo::Together]);
    }

    #[test]
    fn instrument_tracks_are_apart_past_about_40_percent_each_way() {
        assert_eq!(in_stereo_of_bass_and_kick(PanLaw::ConstantPower, -0.35, 0.35), vec![InStereo::Together]);
        assert_eq!(in_stereo_of_bass_and_kick(PanLaw::ConstantPower, -0.45, 0.45), apart("Bass", "Kick"));
    }

    #[test]
    fn audio_tracks_are_apart_past_about_55_percent_each_way() {
        assert_eq!(in_stereo_of_bass_and_kick(PanLaw::Balance, -0.5, 0.5), vec![InStereo::Together]);
        assert_eq!(in_stereo_of_bass_and_kick(PanLaw::Balance, -0.6, 0.6), apart("Bass", "Kick"));
    }

    #[test]
    fn a_masking_panning_keeps_apart_says_so_after_the_clash() {
        let bass = panned(PanLaw::ConstantPower, HARD_LEFT, sine(55.0, -20.0, 4.0));
        let kick = panned(PanLaw::ConstantPower, HARD_RIGHT, sine(65.0, -20.0, 4.0));
        let words = mix_check_words(&measured(&[("Bass", bass), ("Kick", kick)]), Target::Streaming, |_| String::new());
        assert!(
            words.contains(
                " there. In stereo, panning keeps them apart: “Bass” sits left and “Kick” right in this band, so the clash is heard mostly in mono."
            ),
            "{words}"
        );
        let centred = mix_check_words(&measured(&[("Bass", sine(55.0, -20.0, 4.0)), ("Kick", sine(65.0, -20.0, 4.0))]), Target::Streaming, |_| String::new());
        assert!(!centred.contains("In stereo"), "{centred}");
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
        assert!(
            words.contains(
                "Masking around 63 Hz (45 Hz–89 Hz): this band is among the loudest of both “Bass” (−23.4 dB in the band) and “Kick” (−23.0 dB), \
                 at once for 4.0 s of the 4.0 s both are heard, from window 0; “Bass” is 0.4 dB under “Kick” there."
            ),
            "{words}"
        );
        assert!(words.contains("Too quiet: the mix is "), "{words}");
        assert!(words.contains("“Bass”: "), "{words}");
        assert!(words.contains("strongest around 63 Hz"), "{words}");
    }

    #[test]
    fn bands_from_1_khz_up_are_named_in_khz_to_one_place() {
        let words = mix_check_words(&measured(&[("Lead", sine(2_000.0, -20.0, 4.0)), ("Keys", sine(2_100.0, -20.0, 4.0))]), Target::Streaming, |_| String::new());
        assert!(words.contains("Masking around 2 kHz (1.4 kHz–2.8 kHz)"), "{words}");
    }

    #[test]
    fn a_part_heard_only_now_and_then_still_masks_what_it_plays_over() {
        let silence = |seconds: f64| vec![Stereo::SILENCE; (seconds * f64::from(RATE)) as usize];
        let now_and_then: Vec<Stereo> = sine(65.0, -20.0, 2.0).into_iter().chain(silence(14.0)).collect();
        let found = findings(&measured(&[("Bass", sine(55.0, -20.0, 16.0)), ("Stab", now_and_then)]), Target::Streaming);
        assert_eq!(masking(&found), vec![(63.0, ["Bass".to_string(), "Stab".to_string()])]);
    }

    #[test]
    fn silent_bars_and_bars_too_short_to_measure_say_so_rather_than_that_the_level_is_fine() {
        let silent = mix_check_words(&measured(&[("Keys", vec![Stereo::SILENCE; RATE as usize * 4])]), Target::Streaming, |_| String::new());
        assert!(silent.starts_with("The mix is silent in these bars.\nNo masking found."), "{silent}");
        let short = mix_check_words(&measured(&[("Keys", sine(1_000.0, -14.0, 0.3))]), Target::Streaming, |_| String::new());
        assert!(short.contains("These bars are too short to measure loudness (it needs 0.4 s)."), "{short}");
        assert!(short.contains("loudest 3 s not measured (needs 3 s)"), "{short}");
        let fine = mix_check_words(&measured(&[("Keys", sine(1_000.0, -14.0, 4.0))]), Target::Streaming, |_| String::new());
        assert!(fine.starts_with("The level is fine: −14.0 LUFS integrated, within 1 LU of streaming"), "{fine}");
    }

    #[test]
    fn at_most_8_maskings_are_told_the_longest_first_and_the_rest_counted() {
        let tracks: Vec<(String, Vec<Stereo>)> = (0..6).map(|n| (format!("Bass {n}"), sine(50.0 + 5.0 * f64::from(n), -20.0, 4.0))).collect();
        let named: Vec<(&str, Vec<Stereo>)> = tracks.iter().map(|(name, frames)| (name.as_str(), frames.clone())).collect();
        let words = mix_check_words(&measured(&named), Target::Streaming, |_| String::new());
        assert_eq!(words.matches("Masking around").count(), 8, "{words}");
        assert!(words.contains("…and masking in 7 more pairs of tracks and bands"), "{words}");
    }
}

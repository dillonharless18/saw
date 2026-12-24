use saw_core::{Project, StripKey};

use crate::effect::Effect;
use crate::effect_chain::Strip;
use crate::frame_curve::FrameCurve;
use crate::stereo::Stereo;
use crate::transport::Transport;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectPlace {
    pub place: usize,
    pub plugin: String,
}

pub struct Placed {
    at: EffectPlace,
    effect: Box<dyn Effect>,
}

impl Placed {
    pub fn boxed(place: usize, plugin: &str, effect: Box<dyn Effect>) -> Box<dyn Effect> {
        Box::new(Placed { at: EffectPlace { place, plugin: plugin.to_string() }, effect })
    }
}

impl Effect for Placed {
    fn told(&mut self, now: Transport) {
        self.effect.told(now);
    }

    fn will_process(&mut self, audio: &[Stereo]) {
        self.effect.will_process(audio);
    }

    fn will_process_following(&mut self, audio: &[Stereo], knobs: Knobs<'_>) {
        self.effect.will_process_following(audio, knobs);
    }

    fn process(&mut self, audio: &mut [Stereo]) {
        self.effect.process(audio);
    }

    fn process_following(&mut self, audio: &mut [Stereo], knobs: Knobs<'_>) {
        self.effect.process_following(audio, knobs);
    }

    fn reset(&mut self) {
        self.effect.reset();
    }

    fn latency_frames(&self) -> u32 {
        self.effect.latency_frames()
    }

    fn placed(&self) -> Option<&EffectPlace> {
        Some(&self.at)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KnobFrameCurve {
    pub control: u32,
    pub curve: FrameCurve,
}

#[derive(Debug, Clone, PartialEq)]
struct EffectCurves {
    strip: Strip,
    at: EffectPlace,
    knobs: Vec<KnobFrameCurve>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct EffectsCurves(Vec<EffectCurves>);

fn engine_strip(key: StripKey) -> Strip {
    match key {
        StripKey::Track(track) => Strip::Track(track.0),
        StripKey::Bus(bus) => Strip::Bus(bus.0),
        StripKey::Master => Strip::Master,
    }
}

fn strip_keys(project: &Project) -> impl Iterator<Item = StripKey> + '_ {
    let tracks = project.tracks().iter().map(|track| StripKey::Track(track.id));
    let buses = project.buses().iter().map(|bus| StripKey::Bus(bus.id));
    tracks.chain(buses).chain([StripKey::Master])
}

impl EffectsCurves {
    pub const NONE: EffectsCurves = EffectsCurves(Vec::new());

    pub fn of(project: &Project, frame_at: impl Fn(u64) -> u64 + Copy) -> EffectsCurves {
        let mut curves = Vec::new();
        for key in strip_keys(project) {
            let Some(strip) = project.strip(key) else { continue };
            for (place, (plugin, slot)) in strip.effects.iter().zip(&strip.effect_slots).enumerate().filter(|(_, (_, slot))| !slot.curves.is_empty()) {
                let knobs = slot.curves.iter().map(|knob| KnobFrameCurve { control: knob.control.0, curve: FrameCurve::of(&knob.curve, frame_at) }).collect();
                curves.push(EffectCurves { strip: engine_strip(key), at: EffectPlace { place, plugin: plugin.id.clone() }, knobs });
            }
        }
        EffectsCurves(curves)
    }

    pub fn knobs_of(&self, strip: Strip, at: Option<&EffectPlace>) -> &[KnobFrameCurve] {
        let Some(at) = at else { return &[] };
        self.0.iter().find(|curves| curves.strip == strip && curves.at == *at).map_or(&[], |curves| curves.knobs.as_slice())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Knobs<'a> {
    curves: &'a [KnobFrameCurve],
    now: Transport,
}

impl<'a> Knobs<'a> {
    pub const NONE: Knobs<'static> = Knobs { curves: &[], now: Transport::STOPPED_AT_THE_START };

    pub fn following(curves: &'a [KnobFrameCurve], now: Transport) -> Knobs<'a> {
        Knobs { curves, now }
    }

    pub fn is_empty(&self) -> bool {
        self.curves.is_empty()
    }

    pub fn of_the_first(self, knobs: u32) -> Knobs<'a> {
        let kept = self.curves.partition_point(|knob| knob.control < knobs);
        Knobs { curves: &self.curves[..kept], now: self.now }
    }

    pub fn each_at(&self, at: usize) -> impl Iterator<Item = (u32, f32)> + 'a {
        let frame = self.now.moved_by(at as i64).frame;
        self.curves.iter().filter_map(move |knob| knob.curve.value_at(frame).map(|position| (knob.control, position)))
    }

    pub fn each_step(&self, frames: usize, every: u64) -> impl Iterator<Item = KnobStep> + 'a {
        let curves = self.curves;
        steps_in_a_run(self.now, frames, every).flat_map(move |(at, frame)| {
            curves.iter().filter_map(move |knob| knob.curve.value_at(frame).map(|position| KnobStep { at, control: knob.control, position }))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KnobStep {
    pub at: usize,
    pub control: u32,
    pub position: f32,
}

fn steps_in_a_run(now: Transport, frames: usize, every: u64) -> impl Iterator<Item = (usize, u64)> {
    let every = every.max(1);
    let frame_at = move |at: usize| now.moved_by(at as i64).frame;
    let jumps_at = move |at: usize| at > 0 && frame_at(at) != frame_at(at - 1) + 1;
    let step_at = move |at: usize| {
        let frame = frame_at(at);
        match (at == 0, jumps_at(at), frame % every == 0) {
            (_, true, _) => Some((at, frame)),
            (true, false, _) => Some((at, frame - frame % every)),
            (false, false, on_the_grid) => on_the_grid.then_some((at, frame)),
        }
    };
    let frames = if now.playing { frames } else { frames.min(1) };
    (0..frames).filter_map(step_at)
}

#[cfg(test)]
mod tests {
    use saw_core::{Automated, AutomationPoint, Command, ControlId, Curve, CurveEdit, PluginRef, TimeSignature, TrackId};

    use super::*;
    use crate::effect::ScaledAndRaised;
    use crate::filter::Filter;

    const CUTOFF: u32 = Filter::CUTOFF;
    const RESONANCE: u32 = Filter::RESONANCE;
    const FILTER: &str = "saw:filter";

    fn ramp(from: (u64, f32), to: (u64, f32)) -> FrameCurve {
        let points = vec![AutomationPoint::straight(from.0, from.1), AutomationPoint::straight(to.0, to.1)];
        FrameCurve::of(&Curve::checked(points, Automated::Volume(TrackId(1))).unwrap(), |tick| tick)
    }

    fn playing_at(frame: u64) -> Transport {
        Transport { playing: true, frame, tempo_bpm: 120.0, meter: TimeSignature::new(4, 4), looped: None }
    }

    fn a_ramp_on_cutoff_and_resonance_held() -> Vec<KnobFrameCurve> {
        vec![KnobFrameCurve { control: CUTOFF, curve: ramp((100, 0.0), (200, 1.0)) }, KnobFrameCurve { control: RESONANCE, curve: ramp((0, 0.5), (0, 0.5)) }]
    }

    #[test]
    fn each_knob_with_a_curve_is_at_its_curves_value_at_each_frame_of_the_run_counted_from_the_frame_told() {
        let curves = a_ramp_on_cutoff_and_resonance_held();
        let knobs = Knobs::following(&curves, playing_at(140));
        assert_eq!(knobs.each_at(0).collect::<Vec<_>>(), [(CUTOFF, 0.4), (RESONANCE, 0.5)]);
        assert_eq!(knobs.each_at(10).collect::<Vec<_>>(), [(CUTOFF, 0.5), (RESONANCE, 0.5)]);
        assert_eq!(knobs.each_at(500).collect::<Vec<_>>(), [(CUTOFF, 1.0), (RESONANCE, 0.5)]);
    }

    #[test]
    fn stopped_every_frame_hears_the_curves_at_the_playhead() {
        let curves = a_ramp_on_cutoff_and_resonance_held();
        let knobs = Knobs::following(&curves, Transport { playing: false, ..playing_at(150) });
        assert_eq!(knobs.each_at(0).collect::<Vec<_>>(), knobs.each_at(300).collect::<Vec<_>>());
        assert_eq!(knobs.each_at(300).next(), Some((CUTOFF, 0.5)));
    }

    #[test]
    fn a_looped_run_reads_the_curves_from_the_loops_start_past_its_end() {
        let curves = a_ramp_on_cutoff_and_resonance_held();
        let looped = Transport { looped: Some(crate::transport::Looped { start: 100, end: 200 }), ..playing_at(190) };
        assert_eq!(Knobs::following(&curves, looped).each_at(20).next(), Some((CUTOFF, 0.1)));
    }

    fn steps(knobs: Knobs<'_>, frames: usize) -> Vec<(usize, u32, f32)> {
        knobs.each_step(frames, 64).map(|step| (step.at, step.control, step.position)).collect()
    }

    #[test]
    fn a_run_steps_each_curved_knob_at_its_first_frame_and_at_each_song_frame_on_the_grid_of_64_with_the_curves_value_there() {
        let curves = vec![KnobFrameCurve { control: CUTOFF, curve: ramp((0, 0.0), (640, 1.0)) }];
        let steps = steps(Knobs::following(&curves, playing_at(100)), 200);
        assert_eq!(steps, [(0, CUTOFF, 0.1), (28, CUTOFF, 0.2), (92, CUTOFF, 0.3), (156, CUTOFF, 0.4)]);
    }

    #[test]
    fn two_curved_knobs_step_together_in_frame_order() {
        let curves = a_ramp_on_cutoff_and_resonance_held();
        let steps = steps(Knobs::following(&curves, playing_at(128)), 65);
        assert_eq!(steps, [(0, CUTOFF, 0.28), (0, RESONANCE, 0.5), (64, CUTOFF, 0.92), (64, RESONANCE, 0.5)]);
    }

    #[test]
    fn stopped_a_run_steps_each_knob_once_at_the_playhead() {
        let curves = a_ramp_on_cutoff_and_resonance_held();
        let stopped = Transport { playing: false, ..playing_at(150) };
        assert_eq!(steps(Knobs::following(&curves, stopped), 512), [(0, CUTOFF, 0.28), (0, RESONANCE, 0.5)]);
    }

    #[test]
    fn where_a_loop_wraps_the_knob_steps_at_once_to_the_curve_at_the_loops_start() {
        let curves = vec![KnobFrameCurve { control: CUTOFF, curve: ramp((0, 0.0), (1_000, 1.0)) }];
        let looped = Transport { looped: Some(crate::transport::Looped { start: 300, end: 650 }), ..playing_at(600) };
        assert_eq!(steps(Knobs::following(&curves, looped), 100), [(0, CUTOFF, 0.576), (40, CUTOFF, 0.64), (50, CUTOFF, 0.3), (70, CUTOFF, 0.32)]);
    }

    #[test]
    fn no_curves_give_no_knobs() {
        assert!(Knobs::NONE.is_empty() && Knobs::NONE.each_at(0).next().is_none() && Knobs::NONE.each_step(512, 64).next().is_none());
    }

    fn a_track_with_two_effects_the_second_curved() -> (Project, StripKey) {
        let mut project = Project::empty_with_track_named("Bass", TimeSignature::new(4, 4));
        let strip = StripKey::Track(project.tracks()[0].id);
        for id in ["fake:quieter", FILTER] {
            project.apply(Command::AddEffect { strip, effect: PluginRef { id: id.to_string(), state: Vec::new() } }).unwrap();
        }
        let slot = project.strip(strip).unwrap().effect_slots[1].id;
        let of = Automated::Control { strip, effect: slot, control: ControlId(CUTOFF) };
        for (tick, value) in [(0, 0.2), (10, 0.8)] {
            project.apply(Command::EditCurve { of, edit: CurveEdit::Add { tick, value } }).unwrap();
        }
        (project, strip)
    }

    #[test]
    fn the_songs_effect_curves_are_found_by_the_strip_the_effects_place_on_it_and_its_plugin() {
        let (project, key) = a_track_with_two_effects_the_second_curved();
        let curves = EffectsCurves::of(&project, |tick| tick * 100);
        let strip = engine_strip(key);
        let second = EffectPlace { place: 1, plugin: FILTER.to_string() };

        let found = curves.knobs_of(strip, Some(&second));

        assert_eq!(found.len(), 1);
        assert_eq!((found[0].control, found[0].curve.value_at(500)), (CUTOFF, Some(0.5)), "in frames by the song's clock");
        assert!(curves.knobs_of(strip, Some(&EffectPlace { place: 0, plugin: "fake:quieter".to_string() })).is_empty());
        assert!(curves.knobs_of(strip, Some(&EffectPlace { place: 1, plugin: "fake:quieter".to_string() })).is_empty(), "another plugin still running in that place");
        assert!(curves.knobs_of(Strip::Master, Some(&second)).is_empty());
        assert!(curves.knobs_of(strip, None).is_empty(), "an effect not placed follows nothing");
    }

    #[test]
    fn an_effect_follows_only_the_curves_on_the_knobs_it_has() {
        let held = |control: u32| KnobFrameCurve { control, curve: ramp((0, 0.5), (0, 0.5)) };
        let curves: Vec<KnobFrameCurve> = [CUTOFF, RESONANCE, Filter::KNOBS, 40, 4_000_000].into_iter().map(held).collect();
        let knobs = Knobs::following(&curves, playing_at(0));
        let followed = |knobs: Knobs<'_>| knobs.each_at(0).map(|(control, _)| control).collect::<Vec<_>>();

        assert_eq!(followed(knobs.of_the_first(Filter::KNOBS)), [CUTOFF, RESONANCE]);
        assert_eq!(followed(knobs.of_the_first(41)), [CUTOFF, RESONANCE, Filter::KNOBS, 40]);
        assert!(knobs.of_the_first(CUTOFF).is_empty());
    }

    #[test]
    fn an_effects_curves_reach_the_engine_in_the_order_of_their_controls() {
        let (mut project, key) = a_track_with_two_effects_the_second_curved();
        let slot = project.strip(key).unwrap().effect_slots[1].id;
        for control in [9, 0, 4] {
            let of = Automated::Control { strip: key, effect: slot, control: ControlId(control) };
            project.apply(Command::EditCurve { of, edit: CurveEdit::Add { tick: 0, value: 0.5 } }).unwrap();
        }
        let curves = EffectsCurves::of(&project, |tick| tick);

        let found = curves.knobs_of(engine_strip(key), Some(&EffectPlace { place: 1, plugin: FILTER.to_string() }));

        assert_eq!(found.iter().map(|knob| knob.control).collect::<Vec<_>>(), [0, CUTOFF, 4, 9]);
    }

    #[test]
    fn a_song_with_no_knob_curves_has_none_to_follow() {
        let (mut project, _) = a_track_with_two_effects_the_second_curved();
        assert_ne!(EffectsCurves::of(&project, |tick| tick), EffectsCurves::NONE);
        project.apply(Command::RemoveEffect { strip: StripKey::Track(project.tracks()[0].id), place: 1 }).unwrap();
        assert_eq!(EffectsCurves::of(&project, |tick| tick), EffectsCurves::NONE);
    }

    #[test]
    fn a_placed_effect_says_where_it_is_and_works_as_the_effect_inside_it() {
        let mut placed = Placed::boxed(2, FILTER, Box::new(ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 }));
        let mut audio = [Stereo::centred(1.0)];
        placed.process_following(&mut audio, Knobs::NONE);
        assert_eq!(audio, [Stereo::centred(0.5)]);
        assert_eq!(placed.placed(), Some(&EffectPlace { place: 2, plugin: FILTER.to_string() }));
        assert_eq!(ScaledAndRaised { scaled_by: 1.0, then_raised_by: 0.0 }.placed(), None);
    }
}

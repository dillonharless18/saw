use saw_core::{Automated, Clip, Command, ControlId, CurveEdit, Note, Output, PluginRef, Project, Sound, StripKey, TimeSignature, TrackId};
use saw_engine::{
    BusId, Effect, Filter, FilterSetting, MOST_FRAMES_A_BLOCK, Placed, PlayingThrough, RENDER_SAMPLE_RATE, Reverb, ReverbSetting, Sequence, Stereo, Wobble, WobbleRate, WobbleShape, create_engine,
    render_stem_playing_through_into, render_to_the_end, render_to_the_end_through,
};

const RATE: u32 = RENDER_SAMPLE_RATE;
const A_BAR: u64 = 3_840;
const TWO_BARS: u64 = 2 * A_BAR;
const FRAMES_A_BAR: usize = 2 * RATE as usize;
const SOFT: u8 = 70;
const A2: u8 = 45;
const CHANNELS: usize = 2;
const SAWS_FILTER: &str = "saw:filter";
const SAWS_REVERB: &str = "saw:reverb";
const LEAST_HZ: f32 = 20.0;
const MOST_HZ: f32 = 20_000.0;
const SWEEP_FROM_HZ: f32 = 200.0;
const SWEEP_TO_HZ: f32 = 8_000.0;
const CUTOFFS_HELD: usize = 24;
const STEPS_ALONG_THE_SWEEP: usize = 16;
const SINGING: FilterSetting = FilterSetting { resonance: 0.6, ..FilterSetting::AS_ADDED };
const SETTLED_AFTER_A_SEEK: usize = RATE as usize / 20;
const SAME_BRIGHTNESS: f32 = 0.03;
const PLAYBACK_STARTS_ITS_OWN_WAY: usize = RATE as usize / 4;

fn position_of(hz: f32) -> f32 {
    (hz / LEAST_HZ).ln() / (MOST_HZ / LEAST_HZ).ln()
}

fn a_held_bass_note() -> (Project, TrackId) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let clip = project.add_clip(Clip::midi(TWO_BARS, vec![Note::new(A2, 0, TWO_BARS, SOFT)]));
    let track = project.add_track_playing("Bass", Sound::Synth);
    project.place_clip(track, clip, 0);
    (project, track)
}

fn with_effect(mut project: Project, strip: StripKey, id: &str, state: Vec<u8>) -> Project {
    project.apply(Command::AddEffect { strip, effect: PluginRef { id: id.to_string(), state } }).expect("the effect goes on");
    project
}

fn with_curve(mut project: Project, strip: StripKey, place: usize, control: u32, points: &[(u64, f32)]) -> Project {
    let effect = project.strip(strip).expect("the strip").effect_slots[place].id;
    let of = Automated::Control { strip, effect, control: ControlId(control) };
    for &(tick, value) in points {
        project.apply(Command::EditCurve { of, edit: CurveEdit::Add { tick, value } }).expect("the point is drawn");
    }
    project
}

fn a_bass_swept_open(setting: FilterSetting) -> (Project, TrackId) {
    let (project, track) = a_held_bass_note();
    let strip = StripKey::Track(track);
    let project = with_effect(project, strip, SAWS_FILTER, setting.state().to_vec());
    (with_curve(project, strip, 0, Filter::CUTOFF, &[(0, position_of(SWEEP_FROM_HZ)), (TWO_BARS, position_of(SWEEP_TO_HZ))]), track)
}

fn placed_filter(setting: FilterSetting) -> Vec<Box<dyn Effect>> {
    vec![Placed::boxed(0, SAWS_FILTER, Box::new(Filter::at(RATE, setting)))]
}

fn through(effects: Vec<Box<dyn Effect>>, track: TrackId) -> PlayingThrough {
    PlayingThrough { effects: vec![(track, effects)], ..PlayingThrough::default() }
}

fn mix_file(project: &Project, through: PlayingThrough) -> Vec<Stereo> {
    render_to_the_end_through(project, &[], through).frames
}

fn stem(project: &Project, track: TrackId, through: PlayingThrough) -> Vec<Stereo> {
    let mut frames = Vec::new();
    render_stem_playing_through_into(project, track, &[], through, |run: &[Stereo]| {
        frames.extend_from_slice(run);
        Ok::<(), ()>(())
    })
    .expect("the stem renders");
    frames
}

fn played(project: &Project, track: TrackId, effects: Vec<Box<dyn Effect>>, mut seek_to: Option<(usize, u64)>, frames: usize) -> Vec<Stereo> {
    let (mut handle, mut processor) = create_engine(RATE);
    handle.put_effects_on(track, effects);
    handle.load(Sequence::from_project(project, RATE));
    handle.play();
    let mut call = vec![0.0; MOST_FRAMES_A_BLOCK * CHANNELS];
    let mut heard = Vec::new();
    while heard.len() < frames || seek_to.is_some() {
        if let Some((_, to)) = seek_to.take_if(|(after, _)| heard.len() >= *after) {
            handle.seek(to);
            heard.clear();
        }
        processor.process(&mut call, CHANNELS);
        heard.extend(call.chunks(CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }));
    }
    heard
}

fn loudness(frames: &[Stereo]) -> f32 {
    (frames.iter().map(|frame| frame.left * frame.left).sum::<f32>() / frames.len() as f32).sqrt()
}

fn brightness(frames: &[Stereo]) -> f32 {
    let steps: Vec<Stereo> = frames.windows(2).map(|pair| Stereo::centred(pair[1].left - pair[0].left)).collect();
    loudness(&steps) / loudness(frames)
}

fn largest_step(frames: &[Stereo]) -> f32 {
    frames.windows(2).map(|pair| (pair[1].left - pair[0].left).abs().max((pair[1].right - pair[0].right).abs())).fold(0.0, f32::max)
}

fn apart(one: &[Stereo], other: &[Stereo]) -> f32 {
    one.iter().zip(other).map(|(one, other)| (one.left - other.left).abs().max((one.right - other.right).abs())).fold(0.0, f32::max)
}

fn bits(frames: &[Stereo]) -> Vec<(u32, u32)> {
    frames.iter().map(|frame| (frame.left.to_bits(), frame.right.to_bits())).collect()
}

fn the_dry_sound_through(setting: FilterSetting, dry: &[Stereo]) -> Vec<Stereo> {
    let mut filter = Filter::at(RATE, setting);
    let mut heard = dry.to_vec();
    for run in heard.chunks_mut(MOST_FRAMES_A_BLOCK) {
        filter.process(run);
    }
    heard
}

#[test]
fn a_cutoff_curve_from_200_hz_to_8_khz_over_two_bars_opens_the_filter_smoothly_with_no_step_or_click() {
    let (project, track) = a_bass_swept_open(SINGING);
    let dry = render_to_the_end(&project, &[]).frames;

    let swept = mix_file(&project, through(placed_filter(SINGING), track));

    let two_bars = &swept[..2 * FRAMES_A_BAR];
    let along: Vec<f32> = two_bars.chunks(two_bars.len() / STEPS_ALONG_THE_SWEEP).map(brightness).collect();
    let below_the_notes_top_harmonics = &along[..STEPS_ALONG_THE_SWEEP * 5 / 8];
    assert!(below_the_notes_top_harmonics.windows(2).all(|pair| pair[1] > pair[0]), "brightens step by step: {along:?}");
    assert!(along[STEPS_ALONG_THE_SWEEP - 1] > 3.0 * along[0], "{along:?}");
    let held = (0..=CUTOFFS_HELD)
        .map(|step| SWEEP_FROM_HZ * (SWEEP_TO_HZ / SWEEP_FROM_HZ).powf(step as f32 / CUTOFFS_HELD as f32))
        .map(|cutoff_hz| largest_step(&the_dry_sound_through(FilterSetting { cutoff_hz, ..SINGING }, &dry[..2 * FRAMES_A_BAR])))
        .fold(0.0, f32::max);
    assert!(largest_step(two_bars) <= held, "a step of {} where the filter held still anywhere on the sweep steps {held} at most", largest_step(two_bars));
    let first = &two_bars[..FRAMES_A_BAR / 8];
    let at_200 = the_dry_sound_through(FilterSetting { cutoff_hz: SWEEP_FROM_HZ, ..SINGING }, &dry[..FRAMES_A_BAR / 8]);
    assert!((brightness(first) / brightness(&at_200) - 1.0).abs() < 0.1, "it starts near 200 Hz, not the saved 20 kHz: {} against {}", brightness(first), brightness(&at_200));
}

#[test]
fn a_swept_saws_filter_sounds_the_same_in_playback_in_its_stem_and_in_the_mix_file() {
    let (project, track) = a_bass_swept_open(SINGING);

    let mix = mix_file(&project, through(placed_filter(SINGING), track));
    let its_stem = stem(&project, track, through(placed_filter(SINGING), track));
    let heard = played(&project, track, placed_filter(SINGING), None, 2 * FRAMES_A_BAR);

    assert_eq!(bits(&its_stem), bits(&mix), "the stem and the mix file");
    let past_the_start = PLAYBACK_STARTS_ITS_OWN_WAY..2 * FRAMES_A_BAR;
    assert!(apart(&heard[past_the_start.clone()], &mix[past_the_start.clone()]) < 1e-6, "playback: {}", apart(&heard[past_the_start.clone()], &mix[past_the_start]));
    assert!(apart(&mix, &mix_file(&project, through(vec![Box::new(Filter::at(RATE, SINGING))], track))) > 1e-2, "the curve is heard");
}

#[test]
fn seeking_into_the_middle_of_a_curve_starts_at_the_curves_value_there() {
    let (project, track) = a_bass_swept_open(SINGING);
    let mix = mix_file(&project, through(placed_filter(SINGING), track));
    let middle = FRAMES_A_BAR;

    let heard = played(&project, track, placed_filter(SINGING), Some((FRAMES_A_BAR / 4, middle as u64)), FRAMES_A_BAR / 4);

    let after_the_seek = brightness(&heard[SETTLED_AFTER_A_SEEK..]);
    let in_the_mix_there = brightness(&mix[middle + SETTLED_AFTER_A_SEEK..middle + heard.len()]);
    let at_the_start = brightness(&mix[SETTLED_AFTER_A_SEEK..heard.len()]);
    assert!((after_the_seek / in_the_mix_there - 1.0).abs() < SAME_BRIGHTNESS, "{after_the_seek} after the seek against {in_the_mix_there} there in the mix file");
    assert!(after_the_seek > at_the_start * 1.2, "brighter than where it was before the seek: {after_the_seek} against {at_the_start}");
}

fn reverb_on_the_bass(saved: ReverbSetting, curves: &[(u32, f32)]) -> Vec<Stereo> {
    let (project, track) = a_held_bass_note();
    let strip = StripKey::Track(track);
    let project = curves.iter().fold(with_effect(project, strip, SAWS_REVERB, saved.state().to_vec()), |project, &(control, held)| with_curve(project, strip, 0, control, &[(0, held)]));
    let reverb = Placed::boxed(0, SAWS_REVERB, Box::new(Reverb::at(RATE, saved)));
    mix_file(&project, through(vec![reverb], track))
}

#[test]
fn saws_reverbs_size_and_mix_follow_their_curves() {
    let saved = ReverbSetting { size: 0.1, mix: 0.2 };
    let followed = reverb_on_the_bass(saved, &[(Reverb::SIZE, 0.9), (Reverb::MIX, 0.7)]);
    let as_if_saved_there = reverb_on_the_bass(ReverbSetting { size: 0.9, mix: 0.7 }, &[]);
    assert_eq!(bits(&followed), bits(&as_if_saved_there));
    assert!(apart(&followed, &reverb_on_the_bass(saved, &[])) > 1e-2);
}

#[test]
fn saws_reverbs_mix_swept_from_dry_to_wet_grows_wetter_along_the_curve() {
    let (project, track) = a_held_bass_note();
    let strip = StripKey::Track(track);
    let project = with_curve(with_effect(project, strip, SAWS_REVERB, ReverbSetting::AS_ADDED.state().to_vec()), strip, 0, Reverb::MIX, &[(0, 0.0), (A_BAR, 0.0), (TWO_BARS, 1.0)]);
    let dry = render_to_the_end(&project, &[]).frames;
    let wet = mix_file(&project, through(vec![Placed::boxed(0, SAWS_REVERB, Box::new(Reverb::at(RATE, ReverbSetting::AS_ADDED)))], track));
    assert_eq!(bits(&wet[..FRAMES_A_BAR]), bits(&dry[..FRAMES_A_BAR]), "dry while the mix is 0");
    let quarter = FRAMES_A_BAR / 4;
    let wetness: Vec<f32> = (0..4).map(|beat| FRAMES_A_BAR + beat * quarter).map(|from| apart(&wet[from..from + quarter], &dry[from..from + quarter])).collect();
    assert!(wetness.windows(2).all(|pair| pair[1] > pair[0]), "wetter beat by beat: {wetness:?}");
}

fn with_a_bus(project: &mut Project, track: TrackId) -> saw_core::BusId {
    project.apply(Command::AddBus { name: "Low".into() }).expect("the bus is made");
    let bus = project.buses()[0].id;
    project.apply(Command::RouteTrack { track, output: Output::Bus(bus) }).expect("the bass goes to the bus");
    bus
}

fn the_same_effects_on_a_track_a_bus_and_the_master(placed: bool) -> Vec<Stereo> {
    let (mut project, track) = a_held_bass_note();
    let bus = with_a_bus(&mut project, track);
    let wobbling = FilterSetting { cutoff_hz: 900.0, resonance: 0.5, wobble: Wobble { rate: WobbleRate::Eighth, depth: 0.5, shape: WobbleShape::Triangle }, ..FilterSetting::AS_ADDED };
    let effects = || -> Vec<Box<dyn Effect>> {
        let filter: Box<dyn Effect> = Box::new(Filter::at(RATE, wobbling));
        let reverb: Box<dyn Effect> = Box::new(Reverb::at(RATE, ReverbSetting::AS_ADDED));
        if placed { vec![Placed::boxed(0, SAWS_FILTER, filter), Placed::boxed(1, SAWS_REVERB, reverb)] } else { vec![filter, reverb] }
    };
    for strip in [StripKey::Track(track), StripKey::Bus(bus), StripKey::Master] {
        project = with_effect(with_effect(project, strip, SAWS_FILTER, wobbling.state().to_vec()), strip, SAWS_REVERB, ReverbSetting::AS_ADDED.state().to_vec());
    }
    mix_file(&project, PlayingThrough { effects: vec![(track, effects())], bus_effects: vec![(BusId(bus.0), effects())], master_effects: effects(), ..PlayingThrough::default() })
}

#[test]
fn with_no_curves_effects_on_a_track_a_bus_and_the_master_render_bit_for_bit_as_before() {
    assert_eq!(bits(&the_same_effects_on_a_track_a_bus_and_the_master(true)), bits(&the_same_effects_on_a_track_a_bus_and_the_master(false)));
}

#[test]
fn a_curve_on_a_bus_or_the_masters_filter_is_followed_too() {
    for on_the_master in [false, true] {
        let (mut project, track) = a_held_bass_note();
        let bus = with_a_bus(&mut project, track);
        let strip = if on_the_master { StripKey::Master } else { StripKey::Bus(bus) };
        let project = with_curve(with_effect(project, strip, SAWS_FILTER, FilterSetting::AS_ADDED.state().to_vec()), strip, 0, Filter::CUTOFF, &[(0, position_of(SWEEP_FROM_HZ))]);
        let filter = || placed_filter(FilterSetting::AS_ADDED);
        let through = if on_the_master { PlayingThrough { master_effects: filter(), ..PlayingThrough::default() } } else { PlayingThrough { bus_effects: vec![(BusId(bus.0), filter())], ..PlayingThrough::default() } };

        let heard = mix_file(&project, through);

        let dry = render_to_the_end(&project, &[]).frames;
        let at_200 = the_dry_sound_through(FilterSetting { cutoff_hz: SWEEP_FROM_HZ, ..FilterSetting::AS_ADDED }, &dry);
        assert!(apart(&heard, &at_200) < 1e-4, "{strip}: {}", apart(&heard, &at_200));
    }
}


const MEASURED_TRACKS: usize = 16;
const MEASURED_CALLS: usize = 2_000;
const MEASURED_TIMES: usize = 5;

fn sixteen_tracks_each_with_saws_filter_and_reverb(curved: &[(usize, u32)]) -> (Project, Vec<TrackId>) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let mut tracks = Vec::new();
    for _ in 0..MEASURED_TRACKS {
        let clip = project.add_clip(Clip::midi(TWO_BARS, vec![Note::new(A2, 0, TWO_BARS, SOFT)]));
        let track = project.add_track_playing("Bass", Sound::Synth);
        project.place_clip(track, clip, 0);
        let strip = StripKey::Track(track);
        project = with_effect(with_effect(project, strip, SAWS_FILTER, SINGING.state().to_vec()), strip, SAWS_REVERB, ReverbSetting::AS_ADDED.state().to_vec());
        project = curved.iter().fold(project, |project, &(place, control)| with_curve(project, strip, place, control, &[(0, 0.2), (A_BAR, 0.9), (TWO_BARS, 0.4)]));
        tracks.push(track);
    }
    (project, tracks)
}

fn nanoseconds_a_frame(curved: &[(usize, u32)], placed: bool) -> f64 {
    let (project, tracks) = sixteen_tracks_each_with_saws_filter_and_reverb(curved);
    let (mut handle, mut processor) = create_engine(RATE);
    for &track in &tracks {
        let (filter, reverb): (Box<dyn Effect>, Box<dyn Effect>) = (Box::new(Filter::at(RATE, SINGING)), Box::new(Reverb::at(RATE, ReverbSetting::AS_ADDED)));
        handle.put_effects_on(track, if placed { vec![Placed::boxed(0, SAWS_FILTER, filter), Placed::boxed(1, SAWS_REVERB, reverb)] } else { vec![filter, reverb] });
    }
    handle.load(Sequence::from_project(&project, RATE));
    handle.play();
    let mut call = vec![0.0; MOST_FRAMES_A_BLOCK * CHANNELS];
    (0..MEASURED_TIMES)
        .map(|_| {
            let started = std::time::Instant::now();
            for _ in 0..MEASURED_CALLS {
                processor.process(&mut call, CHANNELS);
            }
            started.elapsed().as_nanos() as f64 / (MEASURED_CALLS * MOST_FRAMES_A_BLOCK) as f64
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
#[ignore = "prints what following curves costs a frame in the test build, for the plan"]
fn what_following_curves_costs_a_frame() {
    let every_knob = [(0, Filter::MODE), (0, Filter::CUTOFF), (0, Filter::RESONANCE), (0, Filter::WOBBLE_RATE), (0, Filter::WOBBLE_DEPTH), (0, Filter::WOBBLE_SHAPE), (1, Reverb::SIZE), (1, Reverb::MIX)];
    let measured = [("not placed, as before 57", &[][..], false), ("no curves", &[][..], true), ("one curve, Cutoff", &[(0, Filter::CUTOFF)][..], true), ("every knob, 8 curves", &every_knob[..], true)];
    for (named, curved, placed) in measured {
        println!("{MEASURED_TRACKS} tracks, each SAW's Filter and Reverb, {named}: {:.0} ns a frame", nanoseconds_a_frame(curved, placed));
    }
}

use saw_core::{Clip, Command, Note, Project, Sound, TimeSignature, TrackId, TrackSetting};
use saw_engine::{AudioProcessor, Effect, EngineHandle, MasterLevel, ScaledAndRaised, Sequence, SinePerNote, TrackLevel, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BLOCK_FRAMES: usize = 512;
const BLOCKS: usize = 20;
const BAR: u64 = 3_840;
const LOUD: u8 = 110;
const C4: u8 = 60;
const HEARD: f32 = 1e-3;
const TURNED_DOWN: f32 = 0.3;
const ONLY_A_QUARTER: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.0, then_raised_by: 0.25 };
const MASTER_HALF_WAY: u8 = 50;
const HARD_LEFT: i8 = -100;
const PAST_FULL_SCALE: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.0, then_raised_by: 1.5 };

fn a_project() -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, BAR);
    p
}

fn add_playing(p: &mut Project, sound: Sound) -> TrackId {
    let clip = p.add_clip(Clip::midi(BAR, vec![Note::new(C4, 0, BAR, LOUD)]));
    let track = p.add_track_playing("Playing", sound);
    p.place_clip(track, clip, 0);
    track
}

fn add_silent(p: &mut Project) -> TrackId {
    p.add_track_playing("Silent", Sound::Synth)
}

fn started(p: &Project, before_play: impl FnOnce(&mut EngineHandle)) -> (EngineHandle, AudioProcessor) {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    before_play(&mut handle);
    handle.load(Sequence::from_project(p, SAMPLE_RATE));
    handle.play();
    (handle, processor)
}

fn played_for_a_while(processor: &mut AudioProcessor) {
    let mut block = vec![0.0; BLOCK_FRAMES * CHANNELS];
    for _ in 0..BLOCKS {
        processor.process(&mut block, CHANNELS);
    }
}

fn levels_after_playing(p: &Project, before_play: impl FnOnce(&mut EngineHandle)) -> Vec<TrackLevel> {
    let (handle, mut processor) = started(p, before_play);
    played_for_a_while(&mut processor);
    handle.take_levels()
}

fn level_of(levels: &[TrackLevel], track: TrackId) -> Option<f32> {
    levels.iter().find(|level| level.track == track).map(|level| level.peak)
}

fn through(effect: ScaledAndRaised) -> Vec<Box<dyn Effect>> {
    vec![Box::new(effect)]
}

#[test]
fn a_track_that_plays_reads_a_level_and_a_silent_one_reads_none() {
    let mut p = a_project();
    let playing = add_playing(&mut p, Sound::Synth);
    let silent = add_silent(&mut p);

    let levels = levels_after_playing(&p, |_| {});

    assert!(level_of(&levels, playing).is_some_and(|peak| peak > HEARD), "{levels:?}");
    assert_eq!(level_of(&levels, silent), None);
}

#[test]
fn a_muted_track_reads_silent() {
    let mut p = a_project();
    let muted = add_playing(&mut p, Sound::Synth);
    p.set_track_setting(muted, TrackSetting::Muted(true)).unwrap();

    assert_eq!(level_of(&levels_after_playing(&p, |_| {}), muted), None);
}

#[test]
fn a_track_reads_its_level_after_its_fader() {
    let mut p = a_project();
    let track = add_playing(&mut p, Sound::Synth);
    let as_written = level_of(&levels_after_playing(&p, |_| {}), track).unwrap();
    p.set_track_setting(track, TrackSetting::Volume(TURNED_DOWN)).unwrap();

    let turned_down = level_of(&levels_after_playing(&p, |_| {}), track).unwrap();

    assert!(HEARD < turned_down && turned_down < as_written, "{turned_down} against {as_written}");
}

#[test]
fn a_track_reads_its_level_after_its_effects() {
    let mut p = a_project();
    let track = add_silent(&mut p);

    let levels = levels_after_playing(&p, |handle| handle.put_effects_on(track, through(ONLY_A_QUARTER)));

    assert!(level_of(&levels, track).is_some_and(|peak| peak > HEARD && peak <= 0.25), "{levels:?}");
}

#[test]
fn a_track_played_through_an_instrument_reads_what_comes_back_from_it() {
    let mut p = a_project();
    let track = add_playing(&mut p, Sound::Synth);

    let levels = levels_after_playing(&p, |handle| handle.play_through(track, Box::new(SinePerNote::new(SAMPLE_RATE))));

    assert!(level_of(&levels, track).is_some_and(|peak| peak > HEARD), "{levels:?}");
}

#[test]
fn levels_are_taken_once_so_nothing_played_since_reads_nothing() {
    let mut p = a_project();
    add_playing(&mut p, Sound::Synth);
    let (handle, mut processor) = started(&p, |_| {});
    played_for_a_while(&mut processor);

    assert!(!handle.take_levels().is_empty());
    assert_eq!(handle.take_levels(), vec![]);
}

#[test]
fn a_track_past_full_scale_reads_past_it() {
    let mut p = a_project();
    let track = add_silent(&mut p);

    let levels = levels_after_playing(&p, |handle| handle.put_effects_on(track, through(PAST_FULL_SCALE)));

    assert!(level_of(&levels, track).is_some_and(|peak| peak > 1.0), "{levels:?}");
}

fn master_after_playing(p: &Project, before_play: impl FnOnce(&mut EngineHandle)) -> MasterLevel {
    let (handle, mut processor) = started(p, before_play);
    played_for_a_while(&mut processor);
    handle.take_master_level()
}

fn both_heard(level: MasterLevel) -> bool {
    level.left > HEARD && level.right > HEARD
}

#[test]
fn the_master_reads_a_level_on_each_side_while_the_song_plays() {
    let mut p = a_project();
    add_playing(&mut p, Sound::Synth);

    let master = master_after_playing(&p, |_| {});

    assert!(both_heard(master), "{master:?}");
}

#[test]
fn the_master_reads_silent_with_nothing_playing() {
    let mut p = a_project();
    add_silent(&mut p);

    assert_eq!(master_after_playing(&p, |_| {}), MasterLevel::SILENT);
}

#[test]
fn the_master_reads_what_the_tracks_make_together() {
    let mut p = a_project();
    add_playing(&mut p, Sound::Synth);
    let alone = master_after_playing(&p, |_| {});
    add_playing(&mut p, Sound::Synth);

    let together = master_after_playing(&p, |_| {});

    assert!(together.left > alone.left && together.right > alone.right, "{together:?} against {alone:?}");
}

#[test]
fn the_master_reads_its_level_after_the_master_volume() {
    let mut p = a_project();
    add_playing(&mut p, Sound::Synth);
    let as_written = master_after_playing(&p, |_| {});
    p.apply(Command::SetMasterVolume { percent: MASTER_HALF_WAY }).unwrap();

    let turned_down = master_after_playing(&p, |_| {});

    assert!(both_heard(turned_down) && turned_down.left < as_written.left && turned_down.right < as_written.right, "{turned_down:?} against {as_written:?}");
}

#[test]
fn a_track_panned_hard_left_is_read_on_the_masters_left_side_only() {
    let mut p = a_project();
    let track = add_playing(&mut p, Sound::Synth);
    p.apply(Command::SetTrackPan { track, pan: HARD_LEFT }).unwrap();

    let master = master_after_playing(&p, |_| {});

    assert!(master.left > HEARD && master.right < HEARD, "{master:?}");
}

#[test]
fn a_mix_past_full_scale_reads_past_it_on_the_master_though_the_limiter_holds_what_is_heard() {
    let mut p = a_project();
    let track = add_silent(&mut p);

    let master = master_after_playing(&p, |handle| handle.put_effects_on(track, through(PAST_FULL_SCALE)));

    assert!(master.left > 1.0 && master.right > 1.0, "{master:?}");
}

#[test]
fn the_master_level_is_taken_once_so_nothing_played_since_reads_silent() {
    let mut p = a_project();
    add_playing(&mut p, Sound::Synth);
    let (handle, mut processor) = started(&p, |_| {});
    played_for_a_while(&mut processor);

    assert!(both_heard(handle.take_master_level()));
    assert_eq!(handle.take_master_level(), MasterLevel::SILENT);
}

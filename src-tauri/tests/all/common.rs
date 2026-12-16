use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use saw_core::{Clip, Note, Project, Sound, TimeSignature, TrackId};
use saw_engine::{Instrument, NoteEvent, RENDER_SAMPLE_RATE, Sequence, Stereo, create_engine};
use saw_lib::helper_bundle::bundled_in_place_of_older_bundles;
use saw_lib::plugin_helper::{InAHelper, at_its_frame, started_in_a_helper};
use saw_plugin_host::link::{Asker, Helper};
use saw_plugin_host::{Deadline, Frame, Host, NoteAt, Reply, Request, Setup, fake};

pub const SAMPLE_RATE: u32 = RENDER_SAMPLE_RATE;
pub const BLOCK_FRAMES: usize = 512;
pub const TWO_CHANNELS: usize = 2;
pub const BEAT: u64 = 960;
pub const FRAMES_A_BEAT: usize = SAMPLE_RATE as usize / 2;
pub const TWO_BARS: u64 = 8 * BEAT;
pub const A4: u8 = 69;
pub const C5: u8 = 72;
pub const LOUD: u8 = 110;
pub const FAKE_TONE: &str = "fake:tone";
pub const FAKE_HEAVY: &str = "fake:heavy";
pub const FAKE_QUIETER: &str = "fake:quieter";
pub const LONG_ENOUGH_FOR_A_BUSY_MACHINE: Duration = Duration::from_secs(5);

pub fn the_fake_helper() -> &'static Path {
    static IN_ITS_BUNDLE: OnceLock<PathBuf> = OnceLock::new();
    IN_ITS_BUNDLE.get_or_init(|| bundled_in_place_of_older_bundles(Path::new(env!("CARGO_BIN_EXE_saw-fake-plugin-helper"))).expect("the fake helper is bundled as an app"))
}

pub fn in_a_helper_with(id: &str, deadline: Deadline) -> (Helper, InAHelper) {
    started_in_a_helper(the_fake_helper(), id, SAMPLE_RATE, deadline).expect("the helper starts and loads the plugin")
}

pub fn in_a_helper(id: &str) -> (Helper, InAHelper) {
    in_a_helper_with(id, Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE))
}

pub fn an_effect_in_a_helper() -> (Helper, Asker) {
    an_effect_in_a_helper_loaded_with(FAKE_QUIETER)
}

pub fn an_effect_in_a_helper_loaded_with(id: &str) -> (Helper, Asker) {
    let (mut helper, asker) = Helper::start(the_fake_helper(), SAMPLE_RATE).expect("the helper starts");
    assert_eq!(helper.answer(&Request::Load { id: id.to_string() }).expect("the helper answers"), Reply::Loaded);
    (helper, asker)
}

pub fn a_ramp_apart_on_each_side(frames: usize) -> impl Iterator<Item = Frame> {
    (0..frames).map(move |index| Frame { left: index as f32 / frames as f32, right: -(index as f32) / frames as f32 })
}

pub struct InThisProcess {
    host: Host,
    heard: Vec<NoteAt>,
    rendered: Vec<Frame>,
}

pub fn the_fake_tone_in_this_process() -> InThisProcess {
    let mut host = Host::new([fake::FORMAT], Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: BLOCK_FRAMES });
    assert_eq!(host.answer(Request::Load { id: FAKE_TONE.to_string() }), Reply::Loaded);
    InThisProcess { host, heard: Vec::new(), rendered: Vec::new() }
}

impl Instrument for InThisProcess {
    fn hear(&mut self, at: usize, event: NoteEvent) {
        self.heard.push(at_its_frame(at, event));
    }

    fn process(&mut self, out: &mut [Stereo]) {
        for piece in out.chunks_mut(BLOCK_FRAMES) {
            self.rendered.resize(piece.len(), Frame::SILENCE);
            self.host.render(&self.heard, &mut self.rendered).expect("a block within the most");
            self.heard.clear();
            piece.iter_mut().zip(&self.rendered).for_each(|(to, frame)| *to = Stereo { left: frame.left, right: frame.right });
        }
    }

    fn reset(&mut self) {
        self.heard.clear();
        self.host.answer(Request::Reset);
    }

    fn latency_frames(&self) -> u32 {
        0
    }
}

pub fn project_playing(notes: Vec<Note>) -> (Project, TrackId) {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, TWO_BARS);
    let clip = p.add_clip(Clip::midi(TWO_BARS, notes));
    let track = p.add_track_playing("Track", Sound::Synth);
    p.place_clip(track, clip, 0);
    (p, track)
}

pub fn played_back(project: &Project, through: Vec<(TrackId, Box<dyn Instrument>)>, frames: usize) -> Vec<Stereo> {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    for (track, instrument) in through {
        handle.play_through(track, instrument);
    }
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    handle.play();
    let mut out = vec![0.0; frames * TWO_CHANNELS];
    for block in out.chunks_mut(BLOCK_FRAMES * TWO_CHANNELS) {
        processor.process(block, TWO_CHANNELS);
    }
    out.chunks(TWO_CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }).collect()
}

pub fn first_sounding(frames: &[Stereo]) -> Option<usize> {
    frames.iter().position(|frame| *frame != Stereo::SILENCE)
}

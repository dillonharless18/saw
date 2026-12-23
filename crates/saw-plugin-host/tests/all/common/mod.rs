pub mod counting;
#[cfg(target_os = "macos")]
pub mod mallocs;

use std::time::Duration;

use saw_plugin_host::{Format, Frame, Host, NoteAt, NoteEvent, Reply, Request, Setup, fake};

pub const SAMPLE_RATE: u32 = 48_000;
pub const BLOCK: usize = 512;
pub const MOST_FRAMES_A_BLOCK: usize = 2 * BLOCK;
pub const LONG_ENOUGH_TO_BE_TOLD: Duration = Duration::from_secs(2);
pub const A4: u8 = 69;
pub const LOUD: u8 = 127;
pub const FAKE_TONE: &str = "fake:tone";

pub fn host_with(format: Format) -> Host {
    Host::new([format], Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: MOST_FRAMES_A_BLOCK })
}

pub fn host_with_the_fake() -> Host {
    host_with(fake::FORMAT)
}

pub fn loaded_with(format: Format, id: &str) -> Host {
    let mut host = host_with(format);
    assert_eq!(host.answer(Request::Load { id: id.to_string() }), Reply::Loaded);
    host
}

pub fn loaded(id: &str) -> Host {
    loaded_with(fake::FORMAT, id)
}

pub fn on(frame: u32, pitch: u8) -> NoteAt {
    NoteAt { frame, event: NoteEvent::On { pitch, velocity: LOUD } }
}

pub fn off(frame: u32, pitch: u8) -> NoteAt {
    NoteAt { frame, event: NoteEvent::Off { pitch } }
}

pub fn rendered(host: &mut Host, notes: &[NoteAt]) -> Vec<Frame> {
    let mut out = vec![Frame::SILENCE; BLOCK];
    host.render(notes, &mut out).expect("a block within the most");
    out
}

pub fn first_sounding(block: &[Frame]) -> Option<usize> {
    block.iter().position(|frame| *frame != Frame::SILENCE)
}

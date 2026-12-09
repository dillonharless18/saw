pub mod counting;

use saw_plugin_host::{Frame, Host, NoteAt, NoteEvent, Reply, Request, Setup, fake};

pub const SAMPLE_RATE: u32 = 48_000;
pub const BLOCK: usize = 512;
pub const A4: u8 = 69;
pub const LOUD: u8 = 127;
pub const FAKE_TONE: &str = "fake:tone";

pub fn host_with_the_fake() -> Host {
    Host::new(
        [fake::FORMAT],
        Setup {
            sample_rate: SAMPLE_RATE,
        },
    )
}

pub fn loaded(id: &str) -> Host {
    let mut host = host_with_the_fake();
    assert_eq!(
        host.answer(Request::Load { id: id.to_string() }),
        Reply::Loaded
    );
    host
}

pub fn on(frame: u32, pitch: u8) -> NoteAt {
    NoteAt {
        frame,
        event: NoteEvent::On {
            pitch,
            velocity: LOUD,
        },
    }
}

pub fn off(frame: u32, pitch: u8) -> NoteAt {
    NoteAt {
        frame,
        event: NoteEvent::Off { pitch },
    }
}

pub fn rendered(host: &mut Host, notes: &[NoteAt]) -> Vec<Frame> {
    let mut out = vec![Frame::SILENCE; BLOCK];
    host.render(notes, &mut out);
    out
}

pub fn first_sounding(block: &[Frame]) -> Option<usize> {
    block.iter().position(|frame| *frame != Frame::SILENCE)
}

use std::fmt;
use std::sync::Arc;

use crate::stereo::Stereo;

type Frames = dyn AsRef<[Stereo]> + Send + Sync;

#[derive(Clone)]
pub struct SampleBuffer(Arc<Frames>);

impl SampleBuffer {
    pub fn new(frames: impl AsRef<[Stereo]> + Send + Sync + 'static) -> Self {
        Self(Arc::new(frames))
    }

    pub fn frames(&self) -> &[Stereo] {
        (*self.0).as_ref()
    }

    pub(crate) fn held_only_here(&self) -> bool {
        Arc::strong_count(&self.0) == 1
    }

    pub fn is(&self, other: &SampleBuffer) -> bool {
        std::ptr::addr_eq(Arc::as_ptr(&self.0), Arc::as_ptr(&other.0))
    }
}

impl PartialEq for SampleBuffer {
    fn eq(&self, other: &Self) -> bool {
        self.is(other)
    }
}

impl fmt::Debug for SampleBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SampleBuffer({} frames)", self.frames().len())
    }
}

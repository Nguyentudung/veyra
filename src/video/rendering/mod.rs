mod decoder;
pub(crate) mod frame;
mod gpu;
mod renderer;

use std::time::Duration;

/// The UI polls the latest-frame mailbox at this cadence while video is
/// playing.  Keep the producer's presentation admission threshold in sync
/// with it: converting more source frames than this cannot increase the
/// current CPU-image handoff rate.
pub(crate) const PRESENTATION_INTERVAL: Duration = Duration::from_millis(16);

pub(crate) use decoder::{PresentationClock, decode_video, finish_pending, publish_completed};
pub use frame::VideoFrame;
pub(crate) use renderer::VideoRenderer;

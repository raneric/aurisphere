//! PipeWire front end for Aurisphere.
//!
//! [`run_virtual_sink`] registers a multichannel sink node (for example
//! "Aurisphere 7.1.4") that applications can play into. Every buffer it
//! receives is rendered to binaural stereo and played on the headphones
//! through a second, ordinary playback stream.

mod channel_map;
mod error;
mod format;
mod sink;

pub use error::SinkError;
pub use sink::{SinkConfiguration, run_virtual_sink};

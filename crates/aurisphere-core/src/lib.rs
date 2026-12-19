//! Binaural rendering engine for Aurisphere.
//!
//! This crate turns a multichannel speaker feed (stereo, 5.1, 7.1 or 7.1.4)
//! into a two-channel headphone signal by convolving every speaker channel
//! with the head-related impulse responses (HRIRs) measured for that
//! speaker's direction. It knows nothing about PipeWire or files on disk
//! beyond SOFA loading, so it can be unit tested in isolation.
//!
//! # Examples
//!
//! ```
//! use aurisphere_core::{Direction, SpeakerLayout};
//!
//! let layout: SpeakerLayout = "7.1.4".parse()?;
//! assert_eq!(layout.channel_count(), 12);
//!
//! let front_left = Direction::new(30.0, 0.0)?;
//! assert!(front_left.to_unit_vector().y > 0.0, "positive azimuth points left");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod direction;
mod error;
mod hrir;
mod layout;
mod renderer;
mod stream;

pub use direction::{Direction, UnitVector};
pub use error::{DirectionError, HrirError, LayoutParseError, RenderError};
pub use hrir::{HrirPair, HrirSource, SofaHrirSource};
pub use layout::{Speaker, SpeakerLayout};
pub use renderer::BinauralRenderer;
pub use stream::StreamRenderer;

//! Error types returned by this crate.

use std::path::PathBuf;

/// A direction could not be built from the given angles.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum DirectionError {
    /// One of the angles is NaN or infinite.
    #[error("direction angles must be finite numbers")]
    NotFinite,
    /// The elevation is outside `-90..=90` degrees.
    #[error("elevation {elevation_degrees} is outside -90..=90 degrees")]
    ElevationOutOfRange {
        /// The rejected elevation.
        elevation_degrees: f32,
    },
}

/// A speaker layout name was not recognised.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown speaker layout {name:?}, expected one of 2.0, 5.1, 7.1 or 7.1.4")]
pub struct LayoutParseError {
    /// The name that failed to parse.
    pub name: String,
}

/// HRIR data could not be loaded.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum HrirError {
    /// The SOFA file could not be opened or parsed.
    #[error("failed to load sofa file {path}")]
    Sofa {
        /// The file that failed to load.
        path: PathBuf,
        /// The underlying reader error.
        #[source]
        source: sofar::reader::Error,
    },
}

/// The binaural renderer could not be built or could not process audio.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum RenderError {
    /// The convolution engine rejected its configuration or input.
    #[error("convolution engine error")]
    Convolution(#[from] sofar::render::Error),
    /// A block of audio did not have the length the renderer was built for.
    #[error("expected {expected} samples, got {actual}")]
    BlockLength {
        /// Number of samples the renderer needs.
        expected: usize,
        /// Number of samples it received.
        actual: usize,
    },
    /// Interleaved input did not contain a whole number of frames.
    #[error("{sample_count} interleaved samples is not a multiple of {channel_count} channels")]
    PartialFrame {
        /// Number of samples received.
        sample_count: usize,
        /// Number of channels per frame.
        channel_count: usize,
    },
}

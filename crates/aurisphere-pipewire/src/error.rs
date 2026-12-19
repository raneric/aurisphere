//! Error type for the PipeWire sink.

/// The virtual sink could not be created or stopped unexpectedly.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SinkError {
    /// A PipeWire call failed (connection, stream creation, ...).
    #[error("pipewire error")]
    PipeWire(#[from] pipewire::Error),
    /// The audio format description could not be serialised.
    #[error("failed to build the audio format description")]
    FormatDescription,
}

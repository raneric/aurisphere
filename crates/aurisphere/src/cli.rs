//! Command-line interface definition.

use std::path::PathBuf;

use aurisphere_core::SpeakerLayout;
use clap::{Args, Parser, Subcommand};

/// Frames rendered per block. 256 frames is 5.3 ms at 48 kHz: low enough
/// for games and video, large enough for efficient FFT convolution.
pub const DEFAULT_BLOCK_LEN: usize = 256;

/// Headphone virtual surround: renders 5.1, 7.1 and 7.1.4 audio to
/// binaural stereo using head-related transfer functions (HRTFs).
#[derive(Debug, Parser)]
#[command(version, about)]
pub struct Arguments {
    /// What to do.
    #[command(subcommand)]
    pub command: Command,
}

/// Subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Render a multichannel WAV file to a binaural stereo WAV file.
    Render(RenderArguments),
    /// Create a virtual surround sink in PipeWire and play it on headphones.
    #[cfg(feature = "pipewire")]
    Sink(SinkArguments),
}

/// Options shared by every rendering command.
#[derive(Debug, Args)]
pub struct RenderingOptions {
    /// SOFA file with the HRTF set to use, for example from the SADIE II database.
    #[arg(long, value_name = "FILE")]
    pub sofa: PathBuf,
    /// Speaker layout of the input: 2.0, 5.1, 7.1 or 7.1.4.
    #[arg(long, default_value_t = SpeakerLayout::default())]
    pub layout: SpeakerLayout,
    /// Frames rendered per block; also the added latency.
    #[arg(long, default_value_t = DEFAULT_BLOCK_LEN)]
    pub block_len: usize,
}

/// Arguments of `aurisphere render`.
#[derive(Debug, Args)]
pub struct RenderArguments {
    /// HRTF and layout options.
    #[command(flatten)]
    pub rendering: RenderingOptions,
    /// Multichannel WAV file to read.
    pub input: PathBuf,
    /// Stereo WAV file to write (32-bit float).
    pub output: PathBuf,
}

/// Arguments of `aurisphere sink`.
#[cfg(feature = "pipewire")]
#[derive(Debug, Args)]
pub struct SinkArguments {
    /// HRTF and layout options.
    #[command(flatten)]
    pub rendering: RenderingOptions,
    /// Sample rate of the sink, in hertz.
    #[arg(long, default_value_t = 48_000)]
    pub sample_rate_hz: u32,
    /// PipeWire node name of the sink.
    #[arg(long, default_value = "aurisphere")]
    pub node_name: String,
    /// Node name of the headphones to play to (see `pw-cli ls Node`).
    /// Required when Aurisphere is the default output, to avoid a feedback loop.
    #[arg(long)]
    pub target: Option<String>,
}

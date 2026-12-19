//! Subcommand implementations.

mod render;
#[cfg(feature = "pipewire")]
mod sink;

use anyhow::Context as _;
use aurisphere_core::{BinauralRenderer, SofaHrirSource, StreamRenderer};

use crate::cli::{Command, RenderingOptions};

/// Runs the chosen subcommand.
pub fn run(command: Command) -> anyhow::Result<()> {
    match command {
        Command::Render(render_arguments) => render::run(&render_arguments),
        #[cfg(feature = "pipewire")]
        Command::Sink(sink_arguments) => sink::run(&sink_arguments),
    }
}

/// Loads the HRTF set and builds a streaming renderer for `sample_rate_hz`.
fn build_stream_renderer(
    rendering: &RenderingOptions,
    sample_rate_hz: u32,
) -> anyhow::Result<(StreamRenderer, usize)> {
    #[expect(
        clippy::cast_precision_loss,
        reason = "audio sample rates are far below 2^24"
    )]
    let hrir_source = SofaHrirSource::open(&rendering.sofa, sample_rate_hz as f32)
        .context("failed to load the hrtf set")?;
    let impulse_response_len = aurisphere_core::HrirSource::impulse_response_len(&hrir_source);
    let renderer = BinauralRenderer::new(rendering.layout, &hrir_source, rendering.block_len)
        .context("failed to build the binaural renderer")?;
    Ok((StreamRenderer::new(renderer), impulse_response_len))
}

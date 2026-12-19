//! `aurisphere sink`: live virtual surround through PipeWire.

use anyhow::Context as _;
use aurisphere_pipewire::{SinkConfiguration, run_virtual_sink};

use super::build_stream_renderer;
use crate::cli::SinkArguments;

/// Creates the virtual sink and blocks until the process is stopped.
pub fn run(arguments: &SinkArguments) -> anyhow::Result<()> {
    let (stream_renderer, _impulse_response_len) =
        build_stream_renderer(&arguments.rendering, arguments.sample_rate_hz)?;
    let layout = arguments.rendering.layout;
    let configuration = SinkConfiguration {
        node_name: arguments.node_name.clone(),
        node_description: format!("Aurisphere {layout} (headphones)"),
        layout,
        sample_rate_hz: arguments.sample_rate_hz,
        playback_target: arguments.target.clone(),
    };
    eprintln!(
        "aurisphere: sink {:?} ready ({layout}, {} Hz); press Ctrl+C to stop",
        configuration.node_name, configuration.sample_rate_hz
    );
    run_virtual_sink(&configuration, stream_renderer).context("virtual sink stopped")
}

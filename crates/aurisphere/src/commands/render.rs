//! `aurisphere render`: offline rendering of WAV files.

use std::path::Path;

use anyhow::{Context as _, bail};
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};

use super::build_stream_renderer;
use crate::cli::RenderArguments;

const OUTPUT_CHANNEL_COUNT: u16 = 2;
const OUTPUT_BITS_PER_SAMPLE: u16 = 32;

/// Renders `arguments.input` to binaural stereo in `arguments.output`.
pub fn run(arguments: &RenderArguments) -> anyhow::Result<()> {
    let (input_spec, mut interleaved_input) = read_wav(&arguments.input)?;
    let layout = arguments.rendering.layout;
    if usize::from(input_spec.channels) != layout.channel_count() {
        bail!(
            "input has {} channels but layout {layout} needs {}",
            input_spec.channels,
            layout.channel_count()
        );
    }
    let (mut stream_renderer, impulse_response_len) =
        build_stream_renderer(&arguments.rendering, input_spec.sample_rate)?;

    // Pad with silence so the reverberant tail and the block latency are flushed.
    let tail_frames = impulse_response_len + stream_renderer.latency_frames();
    interleaved_input.resize(
        interleaved_input.len() + tail_frames * layout.channel_count(),
        0.0,
    );

    let mut interleaved_output =
        Vec::with_capacity(interleaved_input.len() / layout.channel_count() * 2);
    stream_renderer
        .process_interleaved(&interleaved_input, |left, right| {
            interleaved_output.extend([left, right]);
        })
        .context("failed to render audio")?;

    write_wav(
        &arguments.output,
        input_spec.sample_rate,
        &interleaved_output,
    )
}

fn read_wav(path: &Path) -> anyhow::Result<(WavSpec, Vec<f32>)> {
    let reader =
        WavReader::open(path).with_context(|| format!("failed to open {}", path.display()))?;
    let spec = reader.spec();
    let samples = match spec.sample_format {
        SampleFormat::Float => reader.into_samples::<f32>().collect::<Result<Vec<_>, _>>(),
        SampleFormat::Int => {
            let full_scale = integer_full_scale(spec.bits_per_sample);
            reader
                .into_samples::<i32>()
                .map(|sample| {
                    sample.map(|integer_sample| integer_to_float(integer_sample, full_scale))
                })
                .collect()
        }
    }
    .with_context(|| format!("failed to read samples from {}", path.display()))?;
    Ok((spec, samples))
}

/// The value of a full-scale sample for integer WAV data.
fn integer_full_scale(bits_per_sample: u16) -> f32 {
    2_f32.powi(i32::from(bits_per_sample) - 1)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "f32 keeps 24 bits, the resolution of the best WAV files"
)]
fn integer_to_float(integer_sample: i32, full_scale: f32) -> f32 {
    integer_sample as f32 / full_scale
}

fn write_wav(path: &Path, sample_rate_hz: u32, interleaved_output: &[f32]) -> anyhow::Result<()> {
    let spec = WavSpec {
        channels: OUTPUT_CHANNEL_COUNT,
        sample_rate: sample_rate_hz,
        bits_per_sample: OUTPUT_BITS_PER_SAMPLE,
        sample_format: SampleFormat::Float,
    };
    let mut writer = WavWriter::create(path, spec)
        .with_context(|| format!("failed to create {}", path.display()))?;
    for sample in interleaved_output {
        writer.write_sample(*sample)?;
    }
    writer
        .finalize()
        .with_context(|| format!("failed to finish writing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_16_bit_extremes_to_unit_range() {
        let full_scale = integer_full_scale(16);

        assert!((integer_to_float(i32::from(i16::MIN), full_scale) + 1.0).abs() < f32::EPSILON);
        assert!(integer_to_float(i32::from(i16::MAX), full_scale) < 1.0);
    }
}

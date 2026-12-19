//! Fixed-block binaural rendering of a multichannel speaker feed.

use sofar::render::{Renderer, RendererPlan};

use crate::error::RenderError;
use crate::hrir::HrirSource;
use crate::layout::SpeakerLayout;

/// Gain applied to the low-frequency channel in each ear (about -6 dB), so
/// that the summed bass level matches a single subwoofer in the room.
const LOW_FREQUENCY_EAR_GAIN: f32 = 0.5;

/// How one input channel reaches the two ears.
enum ChannelPath {
    /// Convolved with the HRIR pair of the speaker's direction.
    Spatial(Box<Renderer>),
    /// Added to both ears unfiltered: bass carries no direction cues.
    LowFrequency,
}

/// Renders blocks of a multichannel speaker feed to stereo headphones.
///
/// Every call to [`process_block`](Self::process_block) takes exactly
/// [`block_len`](Self::block_len) frames per channel and does not allocate,
/// so it is safe to call from a real-time audio thread.
pub struct BinauralRenderer {
    channel_paths: Vec<ChannelPath>,
    block_len: usize,
}

impl BinauralRenderer {
    /// Builds a renderer for `layout`, using `hrir_source` for the speaker
    /// directions and processing `block_len` frames at a time.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::Convolution`] when `block_len` or the HRIR
    /// length is rejected by the convolution engine (for example zero).
    pub fn new(
        layout: SpeakerLayout,
        hrir_source: &impl HrirSource,
        block_len: usize,
    ) -> Result<Self, RenderError> {
        let plan = RendererPlan::builder(hrir_source.impulse_response_len())
            .with_sample_rate(hrir_source.sample_rate_hz())
            .with_partition_len(block_len)
            .build()?;
        let channel_paths = layout
            .speakers()
            .iter()
            .map(|speaker| match speaker.direction() {
                Some(direction) => {
                    let mut renderer = Renderer::new(&plan);
                    renderer.set_filter(&hrir_source.hrir_pair(direction))?;
                    Ok(ChannelPath::Spatial(Box::new(renderer)))
                }
                None => Ok(ChannelPath::LowFrequency),
            })
            .collect::<Result<_, RenderError>>()?;
        Ok(Self {
            channel_paths,
            block_len,
        })
    }

    /// Frames per channel in every block.
    #[must_use]
    pub const fn block_len(&self) -> usize {
        self.block_len
    }

    /// Number of input channels.
    #[must_use]
    pub fn channel_count(&self) -> usize {
        self.channel_paths.len()
    }

    /// Renders one block.
    ///
    /// `planar_input` holds the channels one after another
    /// (`channel_count * block_len` samples). `left` and `right` must each
    /// hold `block_len` samples and are overwritten.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::BlockLength`] when a buffer has the wrong
    /// length, or [`RenderError::Convolution`] if the engine fails.
    pub fn process_block(
        &mut self,
        planar_input: &[f32],
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), RenderError> {
        self.check_block_lengths(planar_input, left, right)?;
        left.fill(0.0);
        right.fill(0.0);
        let channel_blocks = planar_input.chunks_exact(self.block_len);
        for (channel_path, channel_block) in self.channel_paths.iter_mut().zip(channel_blocks) {
            match channel_path {
                ChannelPath::Spatial(renderer) => {
                    renderer.process_block_add(channel_block, left, right)?;
                }
                ChannelPath::LowFrequency => {
                    add_scaled(channel_block, LOW_FREQUENCY_EAR_GAIN, left);
                    add_scaled(channel_block, LOW_FREQUENCY_EAR_GAIN, right);
                }
            }
        }
        Ok(())
    }

    fn check_block_lengths(
        &self,
        planar_input: &[f32],
        left: &[f32],
        right: &[f32],
    ) -> Result<(), RenderError> {
        let expected_input_len = self.channel_count() * self.block_len;
        let mismatched_len = [
            (expected_input_len, planar_input.len()),
            (self.block_len, left.len()),
            (self.block_len, right.len()),
        ]
        .into_iter()
        .find(|(expected, actual)| expected != actual);
        match mismatched_len {
            Some((expected, actual)) => Err(RenderError::BlockLength { expected, actual }),
            None => Ok(()),
        }
    }
}

fn add_scaled(source: &[f32], gain: f32, destination: &mut [f32]) {
    for (destination_sample, source_sample) in destination.iter_mut().zip(source) {
        *destination_sample += source_sample * gain;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::direction::Direction;
    use crate::hrir::HrirPair;

    pub(crate) const TEST_SAMPLE_RATE_HZ: f32 = 48_000.0;
    pub(crate) const TEST_IMPULSE_RESPONSE_LEN: usize = 8;
    pub(crate) const TEST_BLOCK_LEN: usize = 8;
    const RIGHT_EAR_GAIN: f32 = 0.25;
    const TOLERANCE: f32 = 1e-5;

    /// Every direction maps to a unit impulse in the left ear and a quieter
    /// impulse in the right ear, so outputs are easy to predict.
    pub(crate) struct ImpulseHrirSource;

    impl HrirSource for ImpulseHrirSource {
        fn sample_rate_hz(&self) -> f32 {
            TEST_SAMPLE_RATE_HZ
        }

        fn impulse_response_len(&self) -> usize {
            TEST_IMPULSE_RESPONSE_LEN
        }

        fn hrir_pair(&self, _direction: Direction) -> HrirPair {
            let mut hrir_pair = HrirPair::new(TEST_IMPULSE_RESPONSE_LEN);
            hrir_pair.left[0] = 1.0;
            hrir_pair.right[0] = RIGHT_EAR_GAIN;
            hrir_pair
        }
    }

    fn assert_close(actual: &[f32], expected: &[f32]) {
        for (index, (actual_sample, expected_sample)) in actual.iter().zip(expected).enumerate() {
            assert!(
                (actual_sample - expected_sample).abs() < TOLERANCE,
                "sample {index}: got {actual_sample}, expected {expected_sample}"
            );
        }
    }

    #[test]
    fn sums_spatial_channels_through_their_impulse_responses() {
        let mut renderer =
            BinauralRenderer::new(SpeakerLayout::Stereo, &ImpulseHrirSource, TEST_BLOCK_LEN)
                .expect("valid configuration");
        let planar_input: Vec<f32> =
            [vec![1.0; TEST_BLOCK_LEN], vec![2.0; TEST_BLOCK_LEN]].concat();
        let mut left = vec![0.0; TEST_BLOCK_LEN];
        let mut right = vec![0.0; TEST_BLOCK_LEN];

        renderer
            .process_block(&planar_input, &mut left, &mut right)
            .expect("buffers have the right length");

        assert_close(&left, &[3.0; TEST_BLOCK_LEN]);
        assert_close(&right, &[3.0 * RIGHT_EAR_GAIN; TEST_BLOCK_LEN]);
    }

    #[test]
    fn feeds_low_frequency_channel_equally_to_both_ears() {
        let mut renderer = BinauralRenderer::new(
            SpeakerLayout::Surround5_1,
            &ImpulseHrirSource,
            TEST_BLOCK_LEN,
        )
        .expect("valid configuration");
        let low_frequency_channel_index = 3;
        let mut planar_input = vec![0.0; 6 * TEST_BLOCK_LEN];
        planar_input[low_frequency_channel_index * TEST_BLOCK_LEN..][..TEST_BLOCK_LEN].fill(1.0);
        let mut left = vec![0.0; TEST_BLOCK_LEN];
        let mut right = vec![0.0; TEST_BLOCK_LEN];

        renderer
            .process_block(&planar_input, &mut left, &mut right)
            .expect("buffers have the right length");

        assert_close(&left, &[LOW_FREQUENCY_EAR_GAIN; TEST_BLOCK_LEN]);
        assert_close(&right, &[LOW_FREQUENCY_EAR_GAIN; TEST_BLOCK_LEN]);
    }

    #[test]
    fn rejects_input_with_wrong_channel_count() {
        let mut renderer =
            BinauralRenderer::new(SpeakerLayout::Stereo, &ImpulseHrirSource, TEST_BLOCK_LEN)
                .expect("valid configuration");
        let mono_input = vec![0.0; TEST_BLOCK_LEN];
        let mut left = vec![0.0; TEST_BLOCK_LEN];
        let mut right = vec![0.0; TEST_BLOCK_LEN];

        let result = renderer.process_block(&mono_input, &mut left, &mut right);

        assert!(matches!(
            result,
            Err(RenderError::BlockLength {
                expected: 16,
                actual: 8
            })
        ));
    }

    #[test]
    fn rejects_zero_block_length() {
        let result = BinauralRenderer::new(SpeakerLayout::Stereo, &ImpulseHrirSource, 0);

        assert!(matches!(result, Err(RenderError::Convolution(_))));
    }
}

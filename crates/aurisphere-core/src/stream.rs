//! Adapts the fixed-block renderer to interleaved audio of any length.

use crate::error::RenderError;
use crate::renderer::BinauralRenderer;

/// Wraps a [`BinauralRenderer`] so callers can push interleaved frames in
/// chunks of any size, as audio servers deliver them.
///
/// Frames are collected until a full block is available, so output lags
/// input by [`BinauralRenderer::block_len`] frames. Nothing allocates after
/// construction.
pub struct StreamRenderer {
    renderer: BinauralRenderer,
    pending_planar_input: Vec<f32>,
    pending_frame_count: usize,
    left_block: Vec<f32>,
    right_block: Vec<f32>,
}

impl StreamRenderer {
    /// Wraps `renderer`, pre-allocating its block buffers.
    #[must_use]
    pub fn new(renderer: BinauralRenderer) -> Self {
        let block_len = renderer.block_len();
        let channel_count = renderer.channel_count();
        Self {
            renderer,
            pending_planar_input: vec![0.0; channel_count * block_len],
            pending_frame_count: 0,
            left_block: vec![0.0; block_len],
            right_block: vec![0.0; block_len],
        }
    }

    /// Number of interleaved input channels expected per frame.
    #[must_use]
    pub fn channel_count(&self) -> usize {
        self.renderer.channel_count()
    }

    /// Frames of delay between input and output.
    #[must_use]
    pub const fn latency_frames(&self) -> usize {
        self.renderer.block_len()
    }

    /// Feeds interleaved frames and calls `emit_stereo_frame(left, right)`
    /// once for every rendered output frame that became available.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::PartialFrame`] when `interleaved_input` does
    /// not hold a whole number of frames, or any error from the renderer.
    pub fn process_interleaved(
        &mut self,
        interleaved_input: &[f32],
        mut emit_stereo_frame: impl FnMut(f32, f32),
    ) -> Result<(), RenderError> {
        let channel_count = self.channel_count();
        if !interleaved_input.len().is_multiple_of(channel_count) {
            return Err(RenderError::PartialFrame {
                sample_count: interleaved_input.len(),
                channel_count,
            });
        }
        for frame in interleaved_input.chunks_exact(channel_count) {
            self.push_frame(frame);
            if self.pending_frame_count == self.renderer.block_len() {
                self.render_pending_block(&mut emit_stereo_frame)?;
            }
        }
        Ok(())
    }

    fn push_frame(&mut self, frame: &[f32]) {
        let block_len = self.renderer.block_len();
        for (channel_index, sample) in frame.iter().enumerate() {
            self.pending_planar_input[channel_index * block_len + self.pending_frame_count] =
                *sample;
        }
        self.pending_frame_count += 1;
    }

    fn render_pending_block(
        &mut self,
        emit_stereo_frame: &mut impl FnMut(f32, f32),
    ) -> Result<(), RenderError> {
        self.pending_frame_count = 0;
        self.renderer.process_block(
            &self.pending_planar_input,
            &mut self.left_block,
            &mut self.right_block,
        )?;
        for (left_sample, right_sample) in self.left_block.iter().zip(&self.right_block) {
            emit_stereo_frame(*left_sample, *right_sample);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::SpeakerLayout;
    use crate::renderer::tests::{ImpulseHrirSource, TEST_BLOCK_LEN};

    fn stereo_stream_renderer() -> StreamRenderer {
        let renderer =
            BinauralRenderer::new(SpeakerLayout::Stereo, &ImpulseHrirSource, TEST_BLOCK_LEN)
                .expect("valid configuration");
        StreamRenderer::new(renderer)
    }

    #[test]
    fn emits_nothing_until_a_full_block_arrives() {
        let mut stream_renderer = stereo_stream_renderer();
        let almost_one_block = vec![0.5; (TEST_BLOCK_LEN - 1) * 2];
        let mut emitted_frame_count = 0;

        stream_renderer
            .process_interleaved(&almost_one_block, |_left, _right| emitted_frame_count += 1)
            .expect("whole frames");

        assert_eq!(emitted_frame_count, 0);
    }

    #[test]
    fn emits_one_block_per_block_of_input_across_uneven_chunks() {
        let mut stream_renderer = stereo_stream_renderer();
        let first_chunk = vec![0.5; 3 * 2];
        let second_chunk = vec![0.5; (2 * TEST_BLOCK_LEN - 3) * 2];
        let mut emitted_frame_count = 0;

        for chunk in [&first_chunk, &second_chunk] {
            stream_renderer
                .process_interleaved(chunk, |_left, _right| emitted_frame_count += 1)
                .expect("whole frames");
        }

        assert_eq!(emitted_frame_count, 2 * TEST_BLOCK_LEN);
    }

    #[test]
    fn rejects_partial_frame() {
        let mut stream_renderer = stereo_stream_renderer();

        let result = stream_renderer.process_interleaved(&[0.0; 3], |_left, _right| {});

        assert!(matches!(
            result,
            Err(RenderError::PartialFrame {
                sample_count: 3,
                channel_count: 2
            })
        ));
    }
}

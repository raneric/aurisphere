//! Sources of head-related impulse responses (HRIRs).

use std::path::Path;

use sofar::reader::{OpenOptions, Sofar};

use crate::direction::Direction;
use crate::error::HrirError;

/// A left/right pair of impulse responses for one direction.
///
/// Re-exported from `sofar` so the convolution engine can use it directly.
pub use sofar::reader::Filter as HrirPair;

/// Anything that can provide HRIRs for a direction.
///
/// The renderer depends on this trait rather than on a SOFA file so that
/// tests can use synthetic impulse responses.
pub trait HrirSource {
    /// Sample rate of the impulse responses, in hertz.
    fn sample_rate_hz(&self) -> f32;

    /// Number of taps in every impulse response this source returns.
    fn impulse_response_len(&self) -> usize;

    /// The HRIR pair measured closest to `direction`, interpolated if the
    /// source supports it. Both responses have
    /// [`impulse_response_len`](Self::impulse_response_len) taps.
    fn hrir_pair(&self, direction: Direction) -> HrirPair;
}

/// HRIRs loaded from a SOFA (`.sofa`) file, such as those from the SADIE II
/// or MIT KEMAR databases.
pub struct SofaHrirSource {
    sofa: Sofar,
}

impl SofaHrirSource {
    /// Opens a SOFA file, resampling its impulse responses to
    /// `sample_rate_hz` when the file was measured at another rate.
    ///
    /// # Errors
    ///
    /// Returns [`HrirError::Sofa`] when the file cannot be read, is not a
    /// valid SOFA file, or cannot be resampled.
    pub fn open(path: &Path, sample_rate_hz: f32) -> Result<Self, HrirError> {
        let sofa = OpenOptions::new()
            .sample_rate(sample_rate_hz)
            .open(path)
            .map_err(|source| HrirError::Sofa {
                path: path.to_path_buf(),
                source,
            })?;
        Ok(Self { sofa })
    }
}

// `Sofar` has no `Debug` impl, so show only the summary fields.
impl std::fmt::Debug for SofaHrirSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SofaHrirSource")
            .field("sample_rate_hz", &self.sofa.sample_rate())
            .field("impulse_response_len", &self.sofa.filter_len())
            .finish_non_exhaustive()
    }
}

impl HrirSource for SofaHrirSource {
    fn sample_rate_hz(&self) -> f32 {
        self.sofa.sample_rate()
    }

    fn impulse_response_len(&self) -> usize {
        self.sofa.filter_len()
    }

    fn hrir_pair(&self, direction: Direction) -> HrirPair {
        let unit_vector = direction.to_unit_vector();
        let mut hrir_pair = HrirPair::new(self.sofa.filter_len());
        self.sofa
            .filter(unit_vector.x, unit_vector.y, unit_vector.z, &mut hrir_pair);
        hrir_pair
    }
}

//! Directions around the listener's head.

use crate::error::DirectionError;

const MAX_ELEVATION_DEGREES: f32 = 90.0;
const FULL_TURN_DEGREES: f32 = 360.0;

/// A direction around the listener, using the SOFA convention.
///
/// Azimuth is measured in the horizontal plane: 0° is straight ahead and
/// angles grow counter-clockwise seen from above, so +90° is the left ear.
/// Elevation is 0° at ear height, +90° straight up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Direction {
    azimuth_degrees: f32,
    elevation_degrees: f32,
}

/// A unit-length vector in SOFA Cartesian coordinates: `x` points forward,
/// `y` to the left and `z` up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitVector {
    /// Forward component.
    pub x: f32,
    /// Leftward component.
    pub y: f32,
    /// Upward component.
    pub z: f32,
}

impl Direction {
    /// Builds a direction, normalising the azimuth into `0..360` degrees.
    ///
    /// # Errors
    ///
    /// Returns [`DirectionError::NotFinite`] for NaN or infinite angles and
    /// [`DirectionError::ElevationOutOfRange`] when the elevation is outside
    /// `-90..=90` degrees.
    pub fn new(azimuth_degrees: f32, elevation_degrees: f32) -> Result<Self, DirectionError> {
        if !azimuth_degrees.is_finite() || !elevation_degrees.is_finite() {
            return Err(DirectionError::NotFinite);
        }
        if elevation_degrees.abs() > MAX_ELEVATION_DEGREES {
            return Err(DirectionError::ElevationOutOfRange { elevation_degrees });
        }
        Ok(Self {
            azimuth_degrees: azimuth_degrees.rem_euclid(FULL_TURN_DEGREES),
            elevation_degrees,
        })
    }

    /// Builds a direction from angles known at compile time to be valid.
    ///
    /// Only used for the fixed speaker table; a unit test checks every entry
    /// against [`Direction::new`].
    pub(crate) const fn from_valid_degrees(azimuth_degrees: f32, elevation_degrees: f32) -> Self {
        Self {
            azimuth_degrees,
            elevation_degrees,
        }
    }

    /// Azimuth in degrees, in `0..360`.
    #[must_use]
    pub const fn azimuth_degrees(self) -> f32 {
        self.azimuth_degrees
    }

    /// Elevation in degrees, in `-90..=90`.
    #[must_use]
    pub const fn elevation_degrees(self) -> f32 {
        self.elevation_degrees
    }

    /// Converts the direction to a unit vector, the form SOFA lookups expect.
    #[must_use]
    pub fn to_unit_vector(self) -> UnitVector {
        let azimuth_radians = self.azimuth_degrees.to_radians();
        let elevation_radians = self.elevation_degrees.to_radians();
        UnitVector {
            x: elevation_radians.cos() * azimuth_radians.cos(),
            y: elevation_radians.cos() * azimuth_radians.sin(),
            z: elevation_radians.sin(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: f32 = 1e-6;

    #[test]
    fn normalises_negative_azimuth_into_full_turn() {
        let direction = Direction::new(-30.0, 0.0).expect("angles are valid");

        assert!((direction.azimuth_degrees() - 330.0).abs() < TOLERANCE);
    }

    #[test]
    fn rejects_elevation_above_zenith() {
        let result = Direction::new(0.0, 91.0);

        assert_eq!(
            result,
            Err(DirectionError::ElevationOutOfRange {
                elevation_degrees: 91.0
            })
        );
    }

    #[test]
    fn rejects_non_finite_angles() {
        assert_eq!(
            Direction::new(f32::NAN, 0.0),
            Err(DirectionError::NotFinite)
        );
        assert_eq!(
            Direction::new(0.0, f32::INFINITY),
            Err(DirectionError::NotFinite)
        );
    }

    #[test]
    fn left_ear_direction_points_along_positive_y() {
        let left = Direction::new(90.0, 0.0).expect("angles are valid");

        let unit_vector = left.to_unit_vector();

        assert!(unit_vector.x.abs() < TOLERANCE);
        assert!((unit_vector.y - 1.0).abs() < TOLERANCE);
        assert!(unit_vector.z.abs() < TOLERANCE);
    }

    #[test]
    fn zenith_points_along_positive_z() {
        let zenith = Direction::new(0.0, 90.0).expect("angles are valid");

        assert!((zenith.to_unit_vector().z - 1.0).abs() < TOLERANCE);
    }
}

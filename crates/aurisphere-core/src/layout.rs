//! Virtual speaker positions and the channel layouts built from them.

use std::fmt;
use std::str::FromStr;

use crate::direction::Direction;
use crate::error::LayoutParseError;

/// One virtual loudspeaker around the listener.
///
/// Angles follow the Dolby/ITU-R BS.775 recommendations for home theatre
/// placement, with height speakers raised 45°.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Speaker {
    /// Front left, 30° left.
    FrontLeft,
    /// Front right, 30° right.
    FrontRight,
    /// Front centre, straight ahead.
    FrontCenter,
    /// Low-frequency effects (subwoofer); not localisable.
    LowFrequency,
    /// Side left, 90° left.
    SideLeft,
    /// Side right, 90° right.
    SideRight,
    /// Rear left, 150° left.
    RearLeft,
    /// Rear right, 150° right.
    RearRight,
    /// Top front left, 45° left and 45° up.
    TopFrontLeft,
    /// Top front right, 45° right and 45° up.
    TopFrontRight,
    /// Top rear left, 135° left and 45° up.
    TopRearLeft,
    /// Top rear right, 135° right and 45° up.
    TopRearRight,
}

impl Speaker {
    /// Where the speaker sits, or `None` for [`Speaker::LowFrequency`],
    /// which has no direction and is fed to both ears equally.
    #[must_use]
    pub const fn direction(self) -> Option<Direction> {
        let (azimuth_degrees, elevation_degrees) = match self {
            Self::FrontLeft => (30.0, 0.0),
            Self::FrontRight => (330.0, 0.0),
            Self::FrontCenter => (0.0, 0.0),
            Self::LowFrequency => return None,
            Self::SideLeft => (90.0, 0.0),
            Self::SideRight => (270.0, 0.0),
            Self::RearLeft => (150.0, 0.0),
            Self::RearRight => (210.0, 0.0),
            Self::TopFrontLeft => (45.0, 45.0),
            Self::TopFrontRight => (315.0, 45.0),
            Self::TopRearLeft => (135.0, 45.0),
            Self::TopRearRight => (225.0, 45.0),
        };
        Some(Direction::from_valid_degrees(
            azimuth_degrees,
            elevation_degrees,
        ))
    }
}

/// A multichannel layout the renderer can virtualise.
///
/// Channel order matches PipeWire and WAVE (`WAVEFORMATEXTENSIBLE`) order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum SpeakerLayout {
    /// Two front speakers.
    Stereo,
    /// 5.1 surround.
    Surround5_1,
    /// 7.1 surround.
    Surround7_1,
    /// 7.1.4 surround with four height speakers, the usual home Atmos bed.
    #[default]
    Surround7_1_4,
}

const STEREO_SPEAKERS: &[Speaker] = &[Speaker::FrontLeft, Speaker::FrontRight];

const SURROUND_5_1_SPEAKERS: &[Speaker] = &[
    Speaker::FrontLeft,
    Speaker::FrontRight,
    Speaker::FrontCenter,
    Speaker::LowFrequency,
    Speaker::RearLeft,
    Speaker::RearRight,
];

const SURROUND_7_1_SPEAKERS: &[Speaker] = &[
    Speaker::FrontLeft,
    Speaker::FrontRight,
    Speaker::FrontCenter,
    Speaker::LowFrequency,
    Speaker::RearLeft,
    Speaker::RearRight,
    Speaker::SideLeft,
    Speaker::SideRight,
];

const SURROUND_7_1_4_SPEAKERS: &[Speaker] = &[
    Speaker::FrontLeft,
    Speaker::FrontRight,
    Speaker::FrontCenter,
    Speaker::LowFrequency,
    Speaker::RearLeft,
    Speaker::RearRight,
    Speaker::SideLeft,
    Speaker::SideRight,
    Speaker::TopFrontLeft,
    Speaker::TopFrontRight,
    Speaker::TopRearLeft,
    Speaker::TopRearRight,
];

impl SpeakerLayout {
    /// The speakers of this layout, in channel order.
    #[must_use]
    pub const fn speakers(self) -> &'static [Speaker] {
        match self {
            Self::Stereo => STEREO_SPEAKERS,
            Self::Surround5_1 => SURROUND_5_1_SPEAKERS,
            Self::Surround7_1 => SURROUND_7_1_SPEAKERS,
            Self::Surround7_1_4 => SURROUND_7_1_4_SPEAKERS,
        }
    }

    /// Number of input channels.
    #[must_use]
    pub const fn channel_count(self) -> usize {
        self.speakers().len()
    }

    /// The conventional short name, such as `7.1.4`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Stereo => "2.0",
            Self::Surround5_1 => "5.1",
            Self::Surround7_1 => "7.1",
            Self::Surround7_1_4 => "7.1.4",
        }
    }
}

impl fmt::Display for SpeakerLayout {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

impl FromStr for SpeakerLayout {
    type Err = LayoutParseError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "2.0" | "stereo" => Ok(Self::Stereo),
            "5.1" => Ok(Self::Surround5_1),
            "7.1" => Ok(Self::Surround7_1),
            "7.1.4" => Ok(Self::Surround7_1_4),
            _ => Err(LayoutParseError {
                name: name.to_owned(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_LAYOUTS: [SpeakerLayout; 4] = [
        SpeakerLayout::Stereo,
        SpeakerLayout::Surround5_1,
        SpeakerLayout::Surround7_1,
        SpeakerLayout::Surround7_1_4,
    ];

    #[test]
    fn every_speaker_direction_passes_validation() {
        let speakers = ALL_LAYOUTS
            .iter()
            .flat_map(|layout| layout.speakers().iter().copied());

        for speaker in speakers {
            let Some(direction) = speaker.direction() else {
                continue;
            };
            let validated =
                Direction::new(direction.azimuth_degrees(), direction.elevation_degrees());
            assert_eq!(
                validated,
                Ok(direction),
                "{speaker:?} has an invalid direction"
            );
        }
    }

    #[test]
    fn layout_names_round_trip_through_parse() {
        for layout in ALL_LAYOUTS {
            let parsed: SpeakerLayout = layout.name().parse().expect("own name parses");

            assert_eq!(parsed, layout);
        }
    }

    #[test]
    fn rejects_unknown_layout_name() {
        let result = "9.1.6".parse::<SpeakerLayout>();

        assert_eq!(
            result,
            Err(LayoutParseError {
                name: "9.1.6".to_owned()
            })
        );
    }

    #[test]
    fn only_low_frequency_speaker_has_no_direction() {
        let directionless_speakers: Vec<_> = SpeakerLayout::Surround7_1_4
            .speakers()
            .iter()
            .filter(|speaker| speaker.direction().is_none())
            .collect();

        assert_eq!(directionless_speakers, [&Speaker::LowFrequency]);
    }
}

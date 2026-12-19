//! Mapping between Aurisphere speakers and PipeWire channel positions.

use aurisphere_core::{Speaker, SpeakerLayout};
use pipewire::spa::sys as spa_sys;

/// The SPA channel position id PipeWire uses for `speaker`.
fn spa_channel_position(speaker: Speaker) -> u32 {
    match speaker {
        Speaker::FrontLeft => spa_sys::SPA_AUDIO_CHANNEL_FL,
        Speaker::FrontRight => spa_sys::SPA_AUDIO_CHANNEL_FR,
        Speaker::FrontCenter => spa_sys::SPA_AUDIO_CHANNEL_FC,
        Speaker::LowFrequency => spa_sys::SPA_AUDIO_CHANNEL_LFE,
        Speaker::SideLeft => spa_sys::SPA_AUDIO_CHANNEL_SL,
        Speaker::SideRight => spa_sys::SPA_AUDIO_CHANNEL_SR,
        Speaker::RearLeft => spa_sys::SPA_AUDIO_CHANNEL_RL,
        Speaker::RearRight => spa_sys::SPA_AUDIO_CHANNEL_RR,
        Speaker::TopFrontLeft => spa_sys::SPA_AUDIO_CHANNEL_TFL,
        Speaker::TopFrontRight => spa_sys::SPA_AUDIO_CHANNEL_TFR,
        Speaker::TopRearLeft => spa_sys::SPA_AUDIO_CHANNEL_TRL,
        Speaker::TopRearRight => spa_sys::SPA_AUDIO_CHANNEL_TRR,
        // `Speaker` is non-exhaustive; a speaker added later without a
        // mapping here is left for PipeWire to place.
        _ => spa_sys::SPA_AUDIO_CHANNEL_UNKNOWN,
    }
}

/// Channel positions of `layout`, in channel order.
pub(crate) fn spa_channel_positions(layout: SpeakerLayout) -> Vec<u32> {
    layout
        .speakers()
        .iter()
        .map(|speaker| spa_channel_position(*speaker))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_every_7_1_4_speaker_to_a_distinct_known_position() {
        let mut positions = spa_channel_positions(SpeakerLayout::Surround7_1_4);
        positions.sort_unstable();
        positions.dedup();

        assert_eq!(
            positions.len(),
            SpeakerLayout::Surround7_1_4.channel_count()
        );
        assert!(!positions.contains(&spa_sys::SPA_AUDIO_CHANNEL_UNKNOWN));
    }
}

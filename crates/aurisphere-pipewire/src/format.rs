//! Serialised SPA audio format descriptions used to connect streams.

use pipewire::spa;
use spa::param::audio::{AudioFormat, AudioInfoRaw};
use spa::pod::serialize::PodSerializer;
use spa::pod::{Object, Value};

use crate::error::SinkError;

/// Size in bytes of one `f32` sample.
pub(crate) const SAMPLE_SIZE_BYTES: usize = size_of::<f32>();

/// Builds a serialised `EnumFormat` pod for 32-bit float interleaved audio
/// at `sample_rate_hz` with the given channel positions.
pub(crate) fn float_audio_format(
    sample_rate_hz: u32,
    channel_positions: &[u32],
) -> Result<Vec<u8>, SinkError> {
    let channel_count =
        u32::try_from(channel_positions.len()).map_err(|_| SinkError::FormatDescription)?;
    let mut position_table = [0; spa::sys::SPA_AUDIO_MAX_CHANNELS as usize];
    position_table
        .get_mut(..channel_positions.len())
        .ok_or(SinkError::FormatDescription)?
        .copy_from_slice(channel_positions);

    let mut audio_info = AudioInfoRaw::new();
    audio_info.set_format(AudioFormat::F32LE);
    audio_info.set_rate(sample_rate_hz);
    audio_info.set_channels(channel_count);
    audio_info.set_position(position_table);

    let format_object = Object {
        type_: spa::utils::SpaTypes::ObjectParamFormat.as_raw(),
        id: spa::param::ParamType::EnumFormat.as_raw(),
        properties: audio_info.into(),
    };
    let (serialised, _) = PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &Value::Object(format_object),
    )
    .map_err(|_| SinkError::FormatDescription)?;
    Ok(serialised.into_inner())
}

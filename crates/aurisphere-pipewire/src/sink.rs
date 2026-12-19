//! The virtual surround sink: a capture stream that looks like a sound card
//! to applications, and a playback stream to the headphones.

use aurisphere_core::{SpeakerLayout, StreamRenderer};
use pipewire as pw;
use pw::properties::{PropertiesBox, properties};
use pw::spa::pod::Pod;
use pw::spa::sys as spa_sys;
use pw::spa::utils::Direction;
use pw::stream::{Stream, StreamBox, StreamFlags};
use ringbuf::traits::{Consumer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

use crate::channel_map::spa_channel_positions;
use crate::error::SinkError;
use crate::format::{SAMPLE_SIZE_BYTES, float_audio_format};

const STEREO_CHANNEL_COUNT: usize = 2;
/// Rendered audio buffered between the two streams. Large enough to absorb
/// differing quantum sizes, small enough to keep latency low.
const HANDOFF_CAPACITY_FRAMES: usize = 4096;
/// Largest capture buffer converted without allocating in the audio thread.
const MAX_EXPECTED_QUANTUM_FRAMES: usize = 8192;

/// Settings for the virtual sink.
#[derive(Debug, Clone)]
pub struct SinkConfiguration {
    /// PipeWire node name, used by tools such as `pw-link`.
    pub node_name: String,
    /// Name shown in the KDE volume applet.
    pub node_description: String,
    /// Speaker layout the sink advertises.
    pub layout: SpeakerLayout,
    /// Sample rate of both streams, in hertz.
    pub sample_rate_hz: u32,
    /// Node name of the headphones to play to; `None` lets WirePlumber choose.
    /// Set it when Aurisphere is the default sink, or the output would loop
    /// back into the sink.
    pub playback_target: Option<String>,
}

/// State owned by the capture stream's real-time callback.
struct CaptureState {
    stream_renderer: StreamRenderer,
    rendered_producer: HeapProd<f32>,
    interleaved_input: Vec<f32>,
}

/// Creates the sink and runs the PipeWire main loop until the process is
/// stopped.
///
/// # Errors
///
/// Returns [`SinkError::PipeWire`] when the PipeWire daemon cannot be
/// reached or a stream cannot be created, and
/// [`SinkError::FormatDescription`] for an unsupported layout.
pub fn run_virtual_sink(
    configuration: &SinkConfiguration,
    stream_renderer: StreamRenderer,
) -> Result<(), SinkError> {
    pw::init();
    let main_loop = pw::main_loop::MainLoopRc::new(None)?;
    let context = pw::context::ContextRc::new(&main_loop, None)?;
    let core = context.connect_rc(None)?;

    let (rendered_producer, rendered_consumer) =
        HeapRb::<f32>::new(HANDOFF_CAPACITY_FRAMES * STEREO_CHANNEL_COUNT).split();
    let channel_count = configuration.layout.channel_count();
    let capture_state = CaptureState {
        stream_renderer,
        rendered_producer,
        interleaved_input: Vec::with_capacity(MAX_EXPECTED_QUANTUM_FRAMES * channel_count),
    };

    let capture_stream = StreamBox::new(
        &core,
        "aurisphere-capture",
        capture_properties(configuration),
    )?;
    let _capture_listener = capture_stream
        .add_local_listener_with_user_data(capture_state)
        .process(on_capture_process)
        .register()?;

    let playback_stream = StreamBox::new(
        &core,
        "aurisphere-playback",
        playback_properties(configuration),
    )?;
    let _playback_listener = playback_stream
        .add_local_listener_with_user_data(rendered_consumer)
        .process(on_playback_process)
        .register()?;

    let stream_flags =
        StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS | StreamFlags::RT_PROCESS;
    let capture_format = float_audio_format(
        configuration.sample_rate_hz,
        &spa_channel_positions(configuration.layout),
    )?;
    capture_stream.connect(
        Direction::Input,
        None,
        stream_flags,
        &mut [pod(&capture_format)?],
    )?;
    let playback_format = float_audio_format(
        configuration.sample_rate_hz,
        &[spa_sys::SPA_AUDIO_CHANNEL_FL, spa_sys::SPA_AUDIO_CHANNEL_FR],
    )?;
    playback_stream.connect(
        Direction::Output,
        None,
        stream_flags,
        &mut [pod(&playback_format)?],
    )?;

    main_loop.run();
    Ok(())
}

fn pod(serialised: &[u8]) -> Result<&Pod, SinkError> {
    Pod::from_bytes(serialised).ok_or(SinkError::FormatDescription)
}

fn capture_properties(configuration: &SinkConfiguration) -> PropertiesBox {
    let mut capture_properties = properties! {
        *pw::keys::MEDIA_TYPE => "Audio",
        *pw::keys::MEDIA_CLASS => "Audio/Sink",
    };
    capture_properties.insert(*pw::keys::NODE_NAME, configuration.node_name.as_str());
    capture_properties.insert(
        *pw::keys::NODE_DESCRIPTION,
        configuration.node_description.as_str(),
    );
    capture_properties
}

fn playback_properties(configuration: &SinkConfiguration) -> PropertiesBox {
    let mut playback_properties = properties! {
        *pw::keys::MEDIA_TYPE => "Audio",
        *pw::keys::MEDIA_CATEGORY => "Playback",
        *pw::keys::MEDIA_ROLE => "Music",
    };
    let playback_node_name = format!("{}-output", configuration.node_name);
    playback_properties.insert(*pw::keys::NODE_NAME, playback_node_name.as_str());
    if let Some(playback_target) = &configuration.playback_target {
        playback_properties.insert(*pw::keys::TARGET_OBJECT, playback_target.as_str());
    }
    playback_properties
}

/// Real-time callback: renders the multichannel buffer applications wrote
/// into the sink and hands the stereo result to the playback stream.
fn on_capture_process(stream: &Stream, capture_state: &mut CaptureState) {
    let Some(mut buffer) = stream.dequeue_buffer() else {
        return;
    };
    let Some(data) = buffer.datas_mut().first_mut() else {
        return;
    };
    let chunk_offset = data.chunk().offset() as usize;
    let chunk_size = data.chunk().size() as usize;
    let Some(valid_bytes) = data
        .data()
        .and_then(|bytes| bytes.get(chunk_offset..chunk_offset + chunk_size))
    else {
        return;
    };

    let CaptureState {
        stream_renderer,
        rendered_producer,
        interleaved_input,
    } = capture_state;
    interleaved_input.clear();
    interleaved_input.extend(
        valid_bytes
            .as_chunks::<SAMPLE_SIZE_BYTES>()
            .0
            .iter()
            .map(|sample_bytes| f32::from_le_bytes(*sample_bytes)),
    );
    // A malformed buffer (partial frame) is dropped: there is no way to
    // report from the real-time thread, and the next buffer recovers.
    let _partial_frame_dropped =
        stream_renderer.process_interleaved(interleaved_input, |left, right| {
            // When the playback side stalls the hand-off fills up; dropping
            // frames keeps latency bounded instead of growing without limit.
            let _left_dropped = rendered_producer.try_push(left);
            let _right_dropped = rendered_producer.try_push(right);
        });
}

/// Real-time callback: copies rendered stereo audio to the headphones,
/// padding with silence when not enough has been rendered yet.
fn on_playback_process(stream: &Stream, rendered_consumer: &mut HeapCons<f32>) {
    let Some(mut buffer) = stream.dequeue_buffer() else {
        return;
    };
    let requested_frames = usize::try_from(buffer.requested()).unwrap_or(usize::MAX);
    let Some(data) = buffer.datas_mut().first_mut() else {
        return;
    };
    let frame_size_bytes = SAMPLE_SIZE_BYTES * STEREO_CHANNEL_COUNT;
    let written_frames = data.data().map_or(0, |bytes| {
        let frame_count = (bytes.len() / frame_size_bytes).min(requested_frames.max(1));
        let (sample_slots, _) =
            bytes[..frame_count * frame_size_bytes].as_chunks_mut::<SAMPLE_SIZE_BYTES>();
        for sample_bytes in sample_slots {
            *sample_bytes = rendered_consumer.try_pop().unwrap_or(0.0).to_le_bytes();
        }
        frame_count
    });
    let chunk = data.chunk_mut();
    *chunk.offset_mut() = 0;
    *chunk.stride_mut() = i32::try_from(frame_size_bytes).unwrap_or(i32::MAX);
    *chunk.size_mut() = u32::try_from(written_frames * frame_size_bytes).unwrap_or(u32::MAX);
}

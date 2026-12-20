//! Ruviform media-I/O バックエンドへのアダプタ(Issue #100)。
//!
//! container の demux/decode は Ruviform backend
//! (WAV/ISOBMFF は `ruviform-io-symphonia`、AVI は `ruviform-io-avi`)
//! に委譲し、AudioLens 側は既存の観測契約 — `IngestResult` /
//! `StreamProbe` / `StreamTiming` / `Mp4Facts` / integrity
//! observation — への接続を担う。`NativeAudioFrame` の非破壊
//! (native scale f64)経路のみを使い、f32 正規化は導入しない。
//!
//! 暫定境界: container の事実観測パーサ (wav/avi/mp4.rs) は
//! AudioLens の永続契約が要求する詳細(skipped boxes・edit list・
//! sync samples・chunk facts)を Ruviform の現行観測面
//! (StreamFacts/ContainerInfo)がまだ提供しないため残置し、
//! decoder のみを Ruviform に移す。汎用パーサの最終撤去は
//! Issue #104 で追跡する。

use std::io::Cursor;

use ruviform_audio_core::SampleRate;
use ruviform_media_core::{Fact, StreamId, StreamKind};
use ruviform_media_io::{
    AudioEditProjection, DecodedExtent, Decoder, Demuxer, Error, ErrorKind, ExtensibleFacts, Frame,
    IsobmffEditList, IsobmffEditListEntry, IsobmffMediaHeaderFacts, IsobmffMovieFacts,
    IsobmffTrackFacts, OrderStatus, Packet, Subformat, WavFormat, project_audio_edits,
};

use crate::decoder::{
    DecodeRequest, IngestResult, MediaDecoder, MediaProbe, NativeDecoder, Unavailable,
};
use crate::format::{MediaFormat, detect_format};
use crate::metadata::{
    IntegrityObservation, MediaError, SampleFormat, WavBextFacts, WavChannelOrderFacts,
    WavChannelOrderStatus, WavExtensibleFacts, WavIngestFacts, WavSubformatKind,
};
use crate::mp4::{Mp4Facts, Mp4Track};
use crate::presentation::{AudioPresentationMap, apply_audio_edit_projection};
use crate::wav::{DecodedAudio, wav_layout};

/// The pinned Ruviform revision — recorded in provenance so manifests
/// keep the exact backend revision in use. Derived from the resolved
/// `Cargo.lock` entry (AL#115), so it cannot drift from the pin.
use al_core::RUVIFORM_REV;

/// Normalize a Ruviform boundary error into the ingest error contract:
/// `InputUnavailable` for capability gaps, `Malformed` for corrupt
/// input, `Io` for source failures.
fn map_error(error: Error) -> MediaError {
    match error.kind() {
        ErrorKind::Unsupported => MediaError::input_unavailable(error.to_string()),
        ErrorKind::Io => MediaError::Io(std::io::Error::other(error.to_string())),
        ErrorKind::InvalidData
        | ErrorKind::InvalidValue
        | ErrorKind::TimeOverflow
        | ErrorKind::UnexpectedEos => MediaError::malformed(error.to_string()),
        _ => MediaError::malformed(error.to_string()),
    }
}

/// Ruviform demuxers kept concrete: `make_native_decoder` /
/// `make_decoder` are backend entry points, not `Demuxer` trait items.
enum RuvDemux {
    Symphonia(ruviform_io_symphonia::SymphoniaDemuxer),
    Avi(ruviform_io_avi::AviDemuxer),
}

impl RuvDemux {
    fn as_demuxer(&mut self) -> &mut dyn Demuxer {
        match self {
            Self::Symphonia(d) => d,
            Self::Avi(d) => d,
        }
    }
}

fn open_demux(format: MediaFormat, source: &[u8]) -> Result<RuvDemux, MediaError> {
    let cursor = Cursor::new(source.to_vec());
    match format {
        MediaFormat::Wav | MediaFormat::Mp4 => ruviform_io_symphonia::open_demuxer(cursor)
            .map(RuvDemux::Symphonia)
            .map_err(map_error),
        MediaFormat::Avi => ruviform_io_avi::open_demuxer(cursor)
            .map(RuvDemux::Avi)
            .map_err(map_error),
    }
}

fn make_native_decoder(demux: &RuvDemux, stream: StreamId) -> Result<Box<dyn Decoder>, MediaError> {
    match demux {
        RuvDemux::Symphonia(d) => d
            .make_native_decoder(stream)
            .map(|d| Box::new(d) as Box<dyn Decoder>)
            .map_err(map_error),
        RuvDemux::Avi(d) => d
            .make_native_decoder(stream)
            .map(|d| Box::new(d) as Box<dyn Decoder>)
            .map_err(map_error),
    }
}

/// Canonical (f32) decoder — the route for codecs like AAC whose
/// decoded form is not the source's lossless PCM encoding.
fn make_decoder(demux: &RuvDemux, stream: StreamId) -> Result<Box<dyn Decoder>, MediaError> {
    match demux {
        RuvDemux::Symphonia(d) => d
            .make_decoder(stream)
            .map(|d| Box::new(d) as Box<dyn Decoder>)
            .map_err(map_error),
        RuvDemux::Avi(d) => d
            .make_decoder(stream)
            .map(|d| Box::new(d) as Box<dyn Decoder>)
            .map_err(map_error),
    }
}

fn hex_bytes(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(char::from(HEX[usize::from(byte >> 4)]));
        out.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    out
}

fn speaker_name(bit: u32) -> String {
    match bit {
        0 => "front_left".into(),
        1 => "front_right".into(),
        2 => "front_center".into(),
        3 => "low_frequency".into(),
        4 => "back_left".into(),
        5 => "back_right".into(),
        6 => "front_left_of_center".into(),
        7 => "front_right_of_center".into(),
        8 => "back_center".into(),
        9 => "side_left".into(),
        10 => "side_right".into(),
        other => format!("reserved_bit_{other}"),
    }
}

fn channel_order_facts(facts: &ExtensibleFacts) -> WavChannelOrderFacts {
    let status = match facts.order {
        OrderStatus::Declared => WavChannelOrderStatus::Declared,
        OrderStatus::Unspecified => WavChannelOrderStatus::Unspecified,
        OrderStatus::Conflict => WavChannelOrderStatus::Conflict,
        OrderStatus::UnsupportedBits => WavChannelOrderStatus::UnsupportedBits,
        _ => WavChannelOrderStatus::UnsupportedBits,
    };
    let usable = status == WavChannelOrderStatus::Declared && facts.kind != Subformat::Other;
    if !usable {
        return WavChannelOrderFacts {
            status,
            layout: "unknown".into(),
            speakers: vec![],
        };
    }
    let speakers = (0..32)
        .filter(|bit| facts.channel_mask & (1u32 << bit) != 0)
        .map(speaker_name)
        .collect();
    let layout = match facts.channel_mask {
        0x3f => "5.1",
        0x60f => "5.1(side)",
        _ => "custom_mask",
    }
    .into();
    WavChannelOrderFacts {
        status,
        layout,
        speakers,
    }
}

fn extensible_facts(facts: ExtensibleFacts) -> WavExtensibleFacts {
    WavExtensibleFacts {
        subformat_guid_le: hex_bytes(&facts.raw_guid_le),
        subformat: match facts.kind {
            Subformat::Pcm => WavSubformatKind::Pcm,
            Subformat::IeeeFloat => WavSubformatKind::IeeeFloat,
            Subformat::Other => WavSubformatKind::Other,
            _ => WavSubformatKind::Other,
        },
        container_bits: facts.container_bits,
        valid_bits: facts.valid_bits,
        channel_mask: facts.channel_mask,
        channels: facts.channels,
        channel_order: channel_order_facts(&facts),
    }
}

/// Copy WAV facts exposed by the pinned RF parsers into the persisted
/// ingest shape. The existing RIFF scanner supplies only chunk boundaries;
/// RF owns the fmt extension and bext payload parsers.
fn wav_facts(source: &[u8]) -> Result<Option<WavIngestFacts>, MediaError> {
    let layout = wav_layout(&mut Cursor::new(source))?;
    let fmt_body = layout.fmt_body;
    let mut prefix = [0u8; 16];
    prefix.copy_from_slice(&fmt_body[..16]);
    let format = WavFormat::from_fmt16(prefix);
    let extensible = match format
        .read_extensible_fmt(&mut Cursor::new(&fmt_body[16..]), fmt_body.len() as u64)
        .map_err(|error| {
            MediaError::malformed(format!("cannot inspect WAV fmt extension: {error}"))
        })? {
        Fact::Known(facts) => Some(extensible_facts(facts)),
        _ => None,
    };
    let mut cursor = Cursor::new(source);
    let bext = match ruviform_io_wav::observe_bext_timing(&mut cursor, layout.bext_locations)
        .map_err(map_error)?
    {
        Fact::Known(timing) => Some(WavBextFacts {
            version: timing.version,
            time_reference_samples: timing.reference.samples_since_midnight.to_string(),
        }),
        _ => None,
    };
    if extensible.is_none() && bext.is_none() {
        return Ok(None);
    }
    Ok(Some(WavIngestFacts {
        format_tag: format.tag,
        extensible,
        bext,
    }))
}

/// Map the decoder's native sample format onto the ingest contract.
/// `f64` storage keeps every ≤32-bit integer encoding exact.
fn sample_format(format: ruviform_audio_core::SampleFormat) -> SampleFormat {
    use ruviform_audio_core::SampleFormat as F;
    match format {
        F::U8 => SampleFormat::PcmU8,
        F::S8 => SampleFormat::PcmS8,
        F::S16 | F::U16 => SampleFormat::PcmS16,
        F::S24 | F::U24 => SampleFormat::PcmS24,
        F::S32 | F::U32 => SampleFormat::PcmS32,
        F::F32 => SampleFormat::Float32,
        F::F64 => SampleFormat::Float64,
        _ => SampleFormat::Other,
    }
}

/// Codec name for provenance. `pcm_*` names keep the container's
/// endianness where it is recoverable; compressed codecs use the
/// canonical Ruviform codec name (`aac`, ...).
fn codec_name(
    container: MediaFormat,
    info: &ruviform_media_io::StreamInfo,
    format: SampleFormat,
    bits: u16,
) -> String {
    use ruviform_media_io::CodecId;
    match info.codec.codec {
        CodecId::Pcm => {
            let endian = match container {
                MediaFormat::Wav => "le",
                _ => match info.facts.codec_tag {
                    Some(ruviform_media_io::CodecTag::FourCc(tag)) => match &tag {
                        b"sowt" => "le",
                        _ => "be",
                    },
                    _ => "le",
                },
            };
            match (format, bits) {
                (SampleFormat::PcmU8, _) => "pcm_u8".into(),
                (SampleFormat::PcmS8, _) => "pcm_s8".into(),
                (SampleFormat::PcmS16, _) => format!("pcm_s16{endian}"),
                (SampleFormat::PcmS24, _) => format!("pcm_s24{endian}"),
                (SampleFormat::PcmS32, _) => format!("pcm_s32{endian}"),
                (SampleFormat::Float32, _) => format!("pcm_f32{endian}"),
                (SampleFormat::Float64, _) => format!("pcm_f64{endian}"),
                _ => "pcm".into(),
            }
        }
        codec => codec.name().into(),
    }
}

/// Whether a Ruviform stream is audio-typed.
fn is_audio(info: &ruviform_media_io::StreamInfo) -> bool {
    info.stream.kind == StreamKind::Audio
}

/// Run the demux → native-decode pipeline for one stream, collecting
/// `NativeAudioFrame`s into a single interleaved f64 sample vector and
/// the first frame's PTS ticks (with provenance).
fn decode_audio_native(
    demux: &mut RuvDemux,
    stream: StreamId,
    packets: Vec<Packet>,
) -> Result<(Vec<f64>, u64), MediaError> {
    let mut decoder = make_native_decoder(demux, stream)?;
    let mut samples = Vec::new();
    let mut first_pts: Option<u64> = None;
    let collect = |frame: Frame,
                   samples: &mut Vec<f64>,
                   first_pts: &mut Option<u64>|
     -> Result<(), MediaError> {
        match frame {
            Frame::NativeAudio(frame) => {
                if first_pts.is_none() {
                    *first_pts = Some(frame.pts().ticks.max(0) as u64);
                }
                samples.extend_from_slice(frame.samples());
                Ok(())
            }
            _ => Err(MediaError::malformed(
                "native decoder emitted a non-native frame",
            )),
        }
    };
    for packet in packets {
        decoder.send_packet(packet).map_err(map_error)?;
        while let Some(frame) = decoder.receive_frame().map_err(map_error)? {
            collect(frame, &mut samples, &mut first_pts)?;
        }
    }
    decoder.drain().map_err(map_error)?;
    while let Some(frame) = decoder.receive_frame().map_err(map_error)? {
        collect(frame, &mut samples, &mut first_pts)?;
    }
    Ok((samples, first_pts.unwrap_or(0)))
}

/// Canonical (f32) decode pipeline for compressed audio. Samples are
/// interleaved into f64 storage without changing the exposed sample format.
fn decode_audio_canonical(
    demux: &mut RuvDemux,
    stream: StreamId,
    packets: Vec<Packet>,
) -> Result<Vec<f64>, MediaError> {
    let mut decoder = make_decoder(demux, stream)?;
    let mut samples = Vec::new();
    let collect = |frame: Frame, samples: &mut Vec<f64>| {
        if let Frame::Audio(frame) = frame {
            let buffer = frame.buffer();
            for i in 0..buffer.frames() {
                for c in 0..buffer.channels() {
                    samples.push(f64::from(buffer.channel(c).map_or(0.0, |ch| ch[i])));
                }
            }
        }
    };
    for packet in packets {
        decoder.send_packet(packet).map_err(map_error)?;
        while let Some(frame) = decoder.receive_frame().map_err(map_error)? {
            collect(frame, &mut samples);
        }
    }
    decoder.drain().map_err(map_error)?;
    while let Some(frame) = decoder.receive_frame().map_err(map_error)? {
        collect(frame, &mut samples);
    }
    Ok(samples)
}

#[derive(Clone, Copy)]
enum AudioDecodePath {
    Native,
    Canonical,
}

fn decode_audio_with_path(
    demux: &mut RuvDemux,
    path: AudioDecodePath,
    stream: StreamId,
    packets: Vec<Packet>,
) -> Result<Vec<f64>, MediaError> {
    match path {
        AudioDecodePath::Native => decode_audio_native(demux, stream, packets).map(|(s, _)| s),
        AudioDecodePath::Canonical => decode_audio_canonical(demux, stream, packets),
    }
}

fn without_codec_trim(packets: &[Packet]) -> Vec<Packet> {
    packets
        .iter()
        .cloned()
        .map(|mut packet| {
            packet.trim_start = 0;
            packet.trim_end = 0;
            packet
        })
        .collect()
}

fn same_sample_bits(left: &[f64], right: &[f64]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(left, right)| left.to_bits() == right.to_bits())
}

/// Measure the decoder's actual contiguous edge consumption by decoding
/// the same packets once with trim declarations removed. The pinned
/// decoder implementations either honor the packet trim pair or ignore
/// it; partial or non-contiguous evidence stays unsupported rather than
/// becoming a guessed `DecodedExtent`.
fn measure_decoder_edge_trim(
    untrimmed: &[f64],
    delivered: &[f64],
    channels: u16,
    declared_front: u64,
    declared_back: u64,
) -> Result<(u64, u64), MediaError> {
    let channels = usize::from(channels);
    if channels == 0
        || !untrimmed.len().is_multiple_of(channels)
        || !delivered.len().is_multiple_of(channels)
    {
        return Err(MediaError::malformed(
            "decoded PCM violates interleaved channel layout while measuring codec trim",
        ));
    }
    if same_sample_bits(untrimmed, delivered) {
        return Ok((0, 0));
    }
    let untrimmed_frames = (untrimmed.len() / channels) as u64;
    let delivered_frames = (delivered.len() / channels) as u64;
    let expected_raw = delivered_frames
        .checked_add(declared_front)
        .and_then(|frames| frames.checked_add(declared_back))
        .ok_or_else(|| {
            MediaError::input_unavailable(
                "mp4 edit timing unsupported: measured raw frame count overflows",
            )
        })?;
    if untrimmed_frames != expected_raw {
        return Err(MediaError::input_unavailable(
            "mp4 edit timing unsupported: decoder trim evidence is partial or inconsistent",
        ));
    }
    let start = usize::try_from(declared_front)
        .ok()
        .and_then(|front| front.checked_mul(channels))
        .ok_or_else(|| {
            MediaError::input_unavailable(
                "mp4 edit timing unsupported: measured front trim overflows",
            )
        })?;
    let end = start.checked_add(delivered.len()).ok_or_else(|| {
        MediaError::input_unavailable("mp4 edit timing unsupported: measured trim slice overflows")
    })?;
    if end <= untrimmed.len() && same_sample_bits(&untrimmed[start..end], delivered) {
        return Ok((declared_front, declared_back));
    }
    Err(MediaError::input_unavailable(
        "mp4 edit timing unsupported: decoder output is not a contiguous trimmed extent",
    ))
}

/// Codec trim is contiguous edge evidence only when it is declared at
/// the stream edges. Interior trim would leave non-contiguous delivered
/// PCM, which `DecodedExtent` intentionally cannot represent.
fn declared_packet_edge_trim(packets: &[Packet]) -> Result<(u64, u64), MediaError> {
    let mut front = 0u64;
    let mut back = 0u64;
    for (position, packet) in packets.iter().enumerate() {
        if packet.trim_start != 0 {
            if position != 0 {
                return Err(MediaError::input_unavailable(
                    "mp4 edit timing unsupported: codec front trim is declared away from the stream edge",
                ));
            }
            front = front.checked_add(packet.trim_start).ok_or_else(|| {
                MediaError::input_unavailable(
                    "mp4 edit timing unsupported: codec front trim overflows",
                )
            })?;
        }
        if packet.trim_end != 0 {
            if position + 1 != packets.len() {
                return Err(MediaError::input_unavailable(
                    "mp4 edit timing unsupported: codec back trim is declared away from the stream edge",
                ));
            }
            back = back.checked_add(packet.trim_end).ok_or_else(|| {
                MediaError::input_unavailable(
                    "mp4 edit timing unsupported: codec back trim overflows",
                )
            })?;
        }
    }
    Ok((front, back))
}

/// Decode one audio stream of `source` through Ruviform. `requested`
/// is a zero-based container position (`StreamFacts.index`), not a
/// backend handle, container track id, language order, or audio-only
/// array offset. `None` keeps the historical first-decodable-audio
/// policy. Returns the `DecodedAudio`, the selected container position,
/// and measured codec edge trim for observation joins.
fn ruviform_audio(
    format: MediaFormat,
    source: &[u8],
    requested: Option<u32>,
) -> Result<(DecodedAudio, u32, u64, u64), MediaError> {
    let mut demux = open_demux(format, source)?;
    let (stream_id, index, info) = {
        let d = demux.as_demuxer();
        let streams = d.streams();
        let info = match requested {
            None => streams
                .iter()
                .find(|s| is_audio(s) && s.facts.decodable.is_known())
                .cloned()
                .ok_or_else(|| {
                    MediaError::input_unavailable(
                        "Ruviform backend reports no decodable audio stream",
                    )
                })?,
            Some(index) => {
                let info = streams
                    .iter()
                    .find(|s| s.facts.index == index)
                    .cloned()
                    .ok_or_else(|| {
                        MediaError::input_unavailable(format!(
                            "stream selection failed: container stream index {index} cannot be mapped to a Ruviform stream"
                        ))
                    })?;
                if !is_audio(&info) {
                    return Err(MediaError::input_unavailable(format!(
                        "stream selection failed: container stream index {index} is {:?}, not audio",
                        info.stream.kind
                    )));
                }
                info
            }
        };
        (info.stream.id, info.facts.index, info)
    };
    // The packet feed filters to the audio stream — the demux walks
    // the container once while other streams' packets are dropped.
    let mut packets = Vec::new();
    loop {
        match demux.as_demuxer().read_packet() {
            Ok(Some(p)) => {
                if p.stream == stream_id {
                    packets.push(p);
                }
            }
            Ok(None) => break,
            Err(e) => return Err(map_error(e)),
        }
    }
    let (declared_front, declared_back) = if matches!(format, MediaFormat::Mp4) {
        declared_packet_edge_trim(&packets)?
    } else {
        (0, 0)
    };
    let untrimmed_packets =
        ((declared_front, declared_back) != (0, 0)).then(|| without_codec_trim(&packets));
    // The non-destructive native path is used when the stream declares
    // a native audio encoding — PCM keeps its exact integer/f64 scale.
    // Codecs without a lossless native form (AAC: `native_format` is
    // `NotDeclared`) decode through the canonical f32 frame path and
    // are labelled `Float32`, matching the ingest contract the old
    // symphonia fallback established.
    let native_fmt = match info.codec.native_format.get() {
        Some(ruviform_media_io::CodecFormat::Audio(f)) => Some(*f),
        _ => None,
    };
    let (samples, fmt, bits, decode_path) = match native_fmt {
        Some(f) => match decode_audio_native(&mut demux, stream_id, packets.clone()) {
            Ok((samples, _first_pts)) if !samples.is_empty() => (
                samples,
                sample_format(f.sample_format),
                f.sample_format.bits_per_sample(),
                AudioDecodePath::Native,
            ),
            _ => (
                decode_audio_canonical(&mut demux, stream_id, packets)?,
                SampleFormat::Float32,
                32,
                AudioDecodePath::Canonical,
            ),
        },
        None => (
            decode_audio_canonical(&mut demux, stream_id, packets)?,
            SampleFormat::Float32,
            32,
            AudioDecodePath::Canonical,
        ),
    };
    if samples.is_empty() {
        return Err(MediaError::input_unavailable(
            "Ruviform audio stream decoded to no samples",
        ));
    }
    let (sample_rate, channels) = match info.codec.format {
        ruviform_media_io::CodecFormat::Audio(f) => {
            (f.sample_rate.get(), f.layout.channels() as u16)
        }
        _ => (0, 0),
    };
    if channels == 0 || sample_rate == 0 {
        return Err(MediaError::input_unavailable(
            "Ruviform audio format lacks rate/channels",
        ));
    }
    let (decoder_front, decoder_back) = if let Some(untrimmed_packets) = untrimmed_packets {
        let untrimmed =
            decode_audio_with_path(&mut demux, decode_path, stream_id, untrimmed_packets)?;
        measure_decoder_edge_trim(
            &untrimmed,
            &samples,
            channels,
            declared_front,
            declared_back,
        )?
    } else {
        (0, 0)
    };
    Ok((
        DecodedAudio {
            samples,
            channels,
            sample_rate,
            bits_per_sample: bits,
            sample_format: fmt,
            codec: codec_name(format, &info, fmt, bits),
        },
        index,
        decoder_front,
        decoder_back,
    ))
}

const MAX_PROJECTED_EDITS: usize = 4096;

fn isobmff_track_facts(track: &Mp4Track) -> Result<IsobmffTrackFacts, MediaError> {
    let handler: [u8; 4] = track
        .handler
        .as_bytes()
        .try_into()
        .map_err(|_| MediaError::malformed("mp4 handler is not a fourcc"))?;
    let edit_list = track.edit_list.as_ref().map(|list| IsobmffEditList {
        version: list.version,
        entries: list
            .entries
            .iter()
            .map(|entry| IsobmffEditListEntry {
                segment_duration: entry.segment_duration_movie_ticks,
                media_time: entry.media_time_ticks,
                media_rate_integer: entry.media_rate_integer,
                media_rate_fraction: entry.media_rate_fraction,
            })
            .collect(),
    });
    Ok(IsobmffTrackFacts {
        index: track.track_index,
        track_id: Fact::from_option(track.track_id),
        handler: Fact::Known(handler),
        media: Fact::Known(IsobmffMediaHeaderFacts {
            version: 0,
            timescale: track.timescale,
            duration: track.duration_ticks,
            language_packed: 0,
            language: track.language.clone(),
        }),
        movie_duration: Fact::from_option(track.movie_duration_ticks),
        codec: Fact::NotDeclared,
        sample_entries: Fact::NotDeclared,
        edit_list: Fact::from_option(edit_list),
        sync_samples: Fact::NotDeclared,
        sample_count: Fact::Known(track.sample_count),
        sample_table: Fact::NotDeclared,
    })
}

fn selected_mp4_track(mp4: &Mp4Facts, track_index: u32) -> Result<&Mp4Track, MediaError> {
    mp4.tracks
        .iter()
        .find(|track| track.track_index == track_index)
        .ok_or_else(|| {
            MediaError::malformed(format!(
                "selected Ruviform stream index {track_index} has no MP4 track facts"
            ))
        })
}

fn mp4_edit_projection(
    audio: &DecodedAudio,
    mp4: &Mp4Facts,
    track: &Mp4Track,
    decoder_front: u64,
    decoder_back: u64,
) -> Result<AudioEditProjection, MediaError> {
    let track_index = track.track_index;
    let movie_timescale = mp4.movie_timescale.ok_or_else(|| {
        MediaError::input_unavailable(
            "mp4 edit timing unsupported: movie timescale is not declared",
        )
    })?;
    let movie = IsobmffMovieFacts {
        version: 0,
        timescale: movie_timescale,
        duration: mp4.movie_duration_ticks.unwrap_or(0),
    };
    let track_facts = isobmff_track_facts(track)?;
    let delivered_frames = audio.frames();
    // `decoder_front`/`decoder_back` are measured decoder-consumed frames.
    // They are never inferred from the edit list itself; that separation is
    // what prevents a second container-side subtraction.
    let raw_frames = delivered_frames
        .checked_add(decoder_front)
        .and_then(|frames| frames.checked_add(decoder_back))
        .ok_or_else(|| {
            MediaError::input_unavailable(format!(
                "mp4 edit timing unsupported: raw frame count overflows for track {track_index}"
            ))
        })?;
    let extent = DecodedExtent::new(raw_frames, decoder_front, decoder_back, delivered_frames)
        .map_err(|error| {
        MediaError::input_unavailable(format!(
            "mp4 edit timing unsupported: invalid decoded extent for track {track_index}: {error}"
        ))
    })?;
    let rate = SampleRate::new(audio.sample_rate).map_err(|error| {
        MediaError::input_unavailable(format!(
            "mp4 edit timing unsupported: invalid sample rate {} for track {track_index}: {error}",
            audio.sample_rate
        ))
    })?;
    project_audio_edits(&movie, &track_facts, rate, extent, MAX_PROJECTED_EDITS).map_err(
        |error| {
            MediaError::input_unavailable(format!(
                "mp4 edit timing unsupported for track {track_index} (movie_timescale={movie_timescale}, media_timescale={}, media_duration={}, entries={}): {error}",
                track.timescale,
                track.duration_ticks,
                track.edit_list
                    .as_ref()
                    .map_or(0, |list| list.entries.len())
            ))
        },
    )
}

/// Pre-projection MP4 decoding always clamped decoded output to the
/// mdhd duration, even when no edit list existed. Keep that legacy tail
/// truncation for the no-edit path so existing decoded PCM remains
/// byte-compatible; edit-listed tracks use the exact projection instead.
fn apply_legacy_no_edit_duration_truncation(audio: &mut DecodedAudio, track: &Mp4Track) {
    let timescale = u64::from(track.timescale).max(1);
    let playable_frames = track
        .duration_ticks
        .saturating_mul(u64::from(audio.sample_rate))
        / timescale;
    let frames = usize::try_from(playable_frames).unwrap_or(usize::MAX);
    audio
        .samples
        .truncate(frames.saturating_mul(usize::from(audio.channels)));
}

fn apply_mp4_audio_timing(
    audio: &mut DecodedAudio,
    mp4: &Mp4Facts,
    track_index: u32,
    decoder_front: u64,
    decoder_back: u64,
) -> Result<Option<AudioPresentationMap>, MediaError> {
    let track = selected_mp4_track(mp4, track_index)?;
    if track.edit_list.is_none() {
        apply_legacy_no_edit_duration_truncation(audio, track);
        return Ok(None);
    }
    let projection = mp4_edit_projection(audio, mp4, track, decoder_front, decoder_back)?;
    apply_audio_edit_projection(audio, &projection).map(Some)
}

fn unselected_audio_failure(explicit_selection: bool) -> Unavailable {
    if explicit_selection {
        Unavailable::capability(
            "audio track not selected; pinned stream selection targets another track",
        )
    } else {
        Unavailable::capability("secondary audio track; first decodable track already selected")
    }
}

/// Ruviform backend: decode crosses to `ruviform-io-*` backends while
/// container-fact observation stays on the AudioLens parsers.
pub struct RuviformDecoder;

impl MediaDecoder for RuviformDecoder {
    fn id(&self) -> &'static str {
        "ruviform"
    }
    fn version(&self) -> &'static str {
        RUVIFORM_REV
    }
    fn detect(&self, source: &[u8]) -> Option<MediaFormat> {
        detect_format(source)
    }

    /// Probe facts reuse the AudioLens container parsers (the persisted
    /// observation contract). Ruviform stream capabilities then update
    /// each stream's `decode` flag — e.g. an MP4 AAC track the native
    /// parser could only observe now reports decodable.
    fn probe(&self, source: &[u8]) -> Result<MediaProbe, MediaError> {
        let span = tracing::info_span!("media::probe", method = self.id(), len = source.len());
        let _enter = span.enter();
        let mut probe = NativeDecoder.probe(source)?;
        probe.backend = self.id().into();
        if probe.format == MediaFormat::Wav {
            probe.wav = wav_facts(source)?;
        }
        let Ok(mut demux) = open_demux(probe.format, source) else {
            // The AudioLens parser accepted the container but the
            // Ruviform backend cannot open it — a capability fact, not
            // a probe failure. Streams keep their native capability
            // flags; decode() will surface the backend error.
            return Ok(probe);
        };
        let streams: Vec<(u32, StreamKind, Fact<()>)> = {
            let d = demux.as_demuxer();
            d.streams()
                .iter()
                .map(|s| (s.facts.index, s.stream.kind, s.facts.decodable))
                .collect()
        };
        let mut audio_seen = false;
        let mut video_seen = false;
        for facts in &mut probe.streams {
            let ruv = streams.iter().find(|(i, _, _)| *i == facts.stream);
            match (facts.kind.as_str(), ruv) {
                ("audio", Some((_, StreamKind::Audio, decodable))) => {
                    if !audio_seen && decodable.is_known() {
                        facts.decode = Ok(());
                    }
                    audio_seen = true;
                }
                ("video", Some((_, StreamKind::Video, decodable))) => {
                    if !video_seen && decodable.is_known() {
                        facts.decode = Ok(());
                    }
                    video_seen = true;
                }
                _ => {}
            }
        }
        Ok(probe)
    }

    fn decode(
        &self,
        source: &[u8],
        probe: &MediaProbe,
        request: &DecodeRequest,
    ) -> Result<IngestResult, MediaError> {
        if probe.backend != self.id()
            || probe.source_hash != al_core::sha256_hex(source)
            || self.detect(source) != Some(probe.format)
        {
            return Err(MediaError::malformed(
                "probe does not refer to the pinned backend/input",
            ));
        }
        // Facts/timing stay on the AudioLens observation path; the
        // payload decode crosses to Ruviform. AVI video features are
        // still produced by the native DIB path (gate 3, tracked for
        // #104) — recorded in provenance.
        if let Some(index) = request.audio_stream {
            let Some(stream) = probe.streams.iter().find(|s| s.stream == index) else {
                return Err(MediaError::input_unavailable(format!(
                    "stream selection failed: audio stream index {index} does not exist"
                )));
            };
            if stream.kind != "audio" {
                return Err(MediaError::input_unavailable(format!(
                    "stream selection failed: stream index {index} is {}, not audio",
                    stream.kind
                )));
            }
        }
        let mut fact_request = request.clone();
        fact_request.audio = false;
        let mut result = NativeDecoder.decode(source, &native_probe(probe), &fact_request)?;
        result.wav = probe.wav.clone();
        if let Some(extensible) = result.wav.as_ref().and_then(|wav| wav.extensible.as_ref())
            && extensible.channel_order.status == WavChannelOrderStatus::Conflict
        {
            result.integrity.push(IntegrityObservation {
                kind: "wav_channel_order_conflict".into(),
                detail: serde_json::json!({
                    "channel_mask": extensible.channel_mask,
                    "channels": extensible.channels,
                    "set_bits": extensible.channel_mask.count_ones(),
                }),
            });
        }
        result.provenance.settings["ruviform"] = serde_json::json!({
            "rev": RUVIFORM_REV,
            "io": ["ruviform-io-symphonia", "ruviform-io-avi"],
        });
        if matches!(probe.format, MediaFormat::Avi) && request.video {
            result.provenance.settings["ruviform"]["video_path"] = "native_dib".into();
        }
        if !request.audio {
            return Ok(result);
        }
        let first_audio_stream = probe
            .streams
            .iter()
            .find(|s| s.kind == "audio")
            .map(|s| s.stream);
        let requested_audio_stream = request.audio_stream.or(first_audio_stream);
        let mut selected_audio = requested_audio_stream;
        let decoded_audio = ruviform_audio(probe.format, source, request.audio_stream).and_then(
            |(mut audio, index, decoder_front, decoder_back)| {
                let presentation =
                    if let (MediaFormat::Mp4, Some(mp4)) = (probe.format, result.mp4.as_ref()) {
                        apply_mp4_audio_timing(&mut audio, mp4, index, decoder_front, decoder_back)?
                    } else {
                        None
                    };
                Ok::<(DecodedAudio, u32, Option<AudioPresentationMap>), MediaError>((
                    audio,
                    index,
                    presentation,
                ))
            },
        );
        match decoded_audio {
            Ok((audio, index, presentation)) => {
                if let Some(requested) = request.audio_stream
                    && requested != index
                {
                    return Err(MediaError::input_unavailable(format!(
                        "stream selection failed: Ruviform decoded container stream index {index}, not pinned index {requested}"
                    )));
                }
                let Some(stream) = probe
                    .streams
                    .iter()
                    .find(|s| s.kind == "audio" && s.stream == index)
                else {
                    return Err(MediaError::input_unavailable(format!(
                        "stream selection failed: Ruviform container stream index {index} cannot be mapped to an AudioLens audio track"
                    )));
                };
                let audio_stream = Some(stream.stream);
                selected_audio = audio_stream;
                result.audio_presentation = presentation;
                result.audio = Some(audio);
                result
                    .provenance
                    .streams
                    .push(crate::decoder::StreamResult::new(
                        audio_stream,
                        "audio",
                        request.audio_stream.is_some(),
                        true,
                        true,
                        None,
                    ));
                // Other audio tracks stay unselected — the same fact
                // the native MP4 parser recorded for secondary `soun`
                // tracks. `soun` entries precede the synthesized video
                // observations, matching trak-order emission.
                let mut secondary = Vec::new();
                for s in probe
                    .streams
                    .iter()
                    .filter(|s| s.kind == "audio" && s.stream != index)
                {
                    let failure = unselected_audio_failure(request.audio_stream.is_some());
                    let detail = if let Some(mp4) = result.mp4.as_ref() {
                        let codec = mp4
                            .tracks
                            .iter()
                            .find(|t| t.track_index == s.stream)
                            .and_then(|t| t.codec.clone())
                            .unwrap_or_default();
                        serde_json::json!({
                            "track_index": s.stream,
                            "handler": "soun",
                            "codec": codec,
                        })
                    } else {
                        serde_json::json!({ "track_index": s.stream })
                    };
                    secondary.push(IntegrityObservation::decode_unavailable(
                        "audio", &failure, detail,
                    ));
                    result
                        .provenance
                        .streams
                        .push(crate::decoder::StreamResult::new(
                            Some(s.stream),
                            "audio",
                            false,
                            false,
                            false,
                            Some(failure),
                        ));
                }
                result.integrity.splice(0..0, secondary);
            }
            Err(e) => {
                let failure = Unavailable::from_error(&e);
                // Ruviform が decode できない入力は capability/malformed
                // の観測として記録する(#104 で暫定 native 比較経路を
                // 撤去 — decoder of record は Ruviform 一本)。
                // Per-track unavailability mirrors the MP4 observation
                // contract (one entry per `soun` track); other
                // containers keep a single backend-scoped observation.
                // `soun` entries precede the backend-generated video
                // observations, matching the trak-order emission of the
                // native MP4 parser.
                let mut track_entries = Vec::new();
                if let Some(mp4) = result.mp4.as_ref() {
                    for track in mp4.tracks.iter().filter(|t| t.handler == "soun") {
                        let targeted = Some(track.track_index) == requested_audio_stream;
                        let track_failure = if targeted {
                            failure.clone()
                        } else {
                            unselected_audio_failure(request.audio_stream.is_some())
                        };
                        track_entries.push(IntegrityObservation::decode_unavailable(
                            "audio",
                            &track_failure,
                            serde_json::json!({
                                "track_index": track.track_index,
                                "handler": "soun",
                                "codec": track.codec.clone().unwrap_or_default(),
                            }),
                        ));
                    }
                }
                let observed = !track_entries.is_empty();
                result.integrity.splice(0..0, track_entries);
                if !observed {
                    result
                        .integrity
                        .push(IntegrityObservation::decode_unavailable(
                            "audio",
                            &failure,
                            if let Some(track_index) = requested_audio_stream {
                                serde_json::json!({"backend": "ruviform", "track_index": track_index})
                            } else {
                                serde_json::json!({"backend": "ruviform"})
                            },
                        ));
                }
                result
                    .provenance
                    .streams
                    .push(crate::decoder::StreamResult::new(
                        requested_audio_stream,
                        "audio",
                        request.audio_stream.is_some(),
                        true,
                        false,
                        Some(failure.clone()),
                    ));
                // Remaining audio streams are unselected — the
                // native unselected-stream contract carries each
                // stream's own decode verdict.
                for s in probe
                    .streams
                    .iter()
                    .filter(|s| s.kind == "audio" && Some(s.stream) != requested_audio_stream)
                {
                    result
                        .provenance
                        .streams
                        .push(crate::decoder::StreamResult::new(
                            Some(s.stream),
                            "audio",
                            false,
                            false,
                            false,
                            Some(unselected_audio_failure(request.audio_stream.is_some())),
                        ));
                }
                result.audio_unavailable = Some(failure.reason);
            }
        }
        // `provenance.streams` keeps the native emission contract:
        // requested-kind entries come first (audio before video), then
        // unselected streams in probe order. The fact decode only emits
        // video-side entries, so the audio entries appended above are
        // re-ordered here.
        let selected_video = request.video_stream.or_else(|| {
            probe
                .streams
                .iter()
                .find(|s| s.kind == "video")
                .map(|s| s.stream)
        });
        order_stream_results(
            &mut result.provenance.streams,
            probe,
            selected_audio,
            selected_video,
        );
        Ok(result)
    }
}

/// Order `provenance.streams` the way `NativeDecoder::decode` emits
/// them: the selected audio entry, then the selected video entry, then
/// every unselected stream in probe order.
fn order_stream_results(
    streams: &mut [crate::decoder::StreamResult],
    probe: &MediaProbe,
    selected_audio: Option<u32>,
    selected_video: Option<u32>,
) {
    let rank = |stream: Option<u32>, kind: &str| {
        probe
            .streams
            .iter()
            .position(|s| Some(s.stream) == stream && s.kind == kind)
            .unwrap_or(usize::MAX)
    };
    streams.sort_by_key(|s| {
        if s.kind == "audio" && s.stream == selected_audio {
            (0, 0usize)
        } else if s.kind == "video" && s.stream == selected_video {
            (0, 1)
        } else {
            (1, rank(s.stream, s.kind.as_str()))
        }
    });
}

/// Re-wrap a Ruviform-labelled probe so `NativeDecoder::decode` accepts
/// it (its pin requires `probe.backend == "native"`).
fn native_probe(probe: &MediaProbe) -> MediaProbe {
    let mut p = probe.clone();
    p.backend = "native".into();
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decoder::{DecodeRequest, MediaDecoder};

    fn wav16() -> Vec<u8> {
        let cursor = std::io::Cursor::new(Vec::new());
        let mut w =
            crate::wav::WavWriter::new(cursor, crate::wav::WavEncoding::PcmS16, 1, 48_000).unwrap();
        w.write_samples(&[0.0, 100.0, -200.0, 300.0]).unwrap();
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn ruviform_decodes_wav_pcm() {
        let data = wav16();
        let backend = RuviformDecoder;
        let probe = backend.probe(&data).expect("probe");
        assert_eq!(probe.backend, "ruviform");
        let result = backend
            .decode(&data, &probe, &DecodeRequest::default())
            .expect("decode");
        let audio = result.audio.expect("audio decoded");
        assert_eq!(audio.samples, vec![0.0, 100.0, -200.0, 300.0]);
        assert_eq!(audio.sample_format, SampleFormat::PcmS16);
    }

    fn trim_packet(index: u64, trim_start: u64, trim_end: u64) -> Packet {
        Packet {
            stream: StreamId(0),
            index,
            pts: None,
            dts: None,
            duration: Some(1024),
            trim_start,
            trim_end,
            flags: ruviform_media_io::PacketFlags::NONE,
            data: Vec::new(),
        }
    }

    #[test]
    fn pinned_symphonia_mp4_packets_do_not_declare_codec_edge_trim() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/aac_lc_48k_stereo.mp4");
        let bytes = std::fs::read(path).expect("AAC fixture");
        let mut demux = open_demux(MediaFormat::Mp4, &bytes).expect("demuxer");
        let mut packets = Vec::new();
        loop {
            match demux.as_demuxer().read_packet() {
                Ok(Some(packet)) => packets.push(packet),
                Ok(None) => break,
                Err(error) => panic!("packet read failed: {error}"),
            }
        }
        assert!(!packets.is_empty());
        assert!(
            packets
                .iter()
                .all(|packet| packet.trim_start == 0 && packet.trim_end == 0)
        );
        assert_eq!(declared_packet_edge_trim(&packets).unwrap(), (0, 0));
    }

    #[test]
    fn codec_edge_trim_is_declared_only_at_stream_edges() {
        let packets = vec![trim_packet(0, 1024, 0), trim_packet(1, 0, 288)];
        assert_eq!(declared_packet_edge_trim(&packets).unwrap(), (1024, 288));
        assert_eq!(
            declared_packet_edge_trim(&[trim_packet(0, 1024, 288)]).unwrap(),
            (1024, 288)
        );
    }

    #[test]
    fn interior_codec_trim_is_not_misrepresented_as_a_contiguous_extent() {
        let interior_front = vec![trim_packet(0, 0, 0), trim_packet(1, 1024, 0)];
        let interior_back = vec![trim_packet(0, 0, 288), trim_packet(1, 0, 0)];
        assert!(declared_packet_edge_trim(&interior_front).is_err());
        assert!(declared_packet_edge_trim(&interior_back).is_err());
    }

    #[test]
    fn decoder_trim_measurement_accepts_only_verified_edge_slices() {
        let untrimmed = vec![0.0, 1.0, 2.0, 3.0, 4.0];
        let delivered = vec![1.0, 2.0, 3.0];
        assert_eq!(
            measure_decoder_edge_trim(&untrimmed, &delivered, 1, 1, 1).unwrap(),
            (1, 1)
        );
        assert_eq!(
            measure_decoder_edge_trim(&untrimmed, &untrimmed, 1, 1, 1).unwrap(),
            (0, 0)
        );
    }

    #[test]
    fn decoder_trim_measurement_rejects_partial_or_noncontiguous_evidence() {
        let untrimmed = vec![0.0, 1.0, 2.0, 3.0, 4.0];
        let wrong_content = vec![9.0, 2.0, 3.0];
        let partial_length = vec![1.0, 2.0, 3.0, 4.0];
        assert!(measure_decoder_edge_trim(&untrimmed, &wrong_content, 1, 1, 1).is_err());
        assert!(measure_decoder_edge_trim(&untrimmed, &partial_length, 1, 1, 1).is_err());
    }

    #[test]
    fn backend_id_is_ruviform() {
        assert_eq!(RuviformDecoder.id(), "ruviform");
    }
}

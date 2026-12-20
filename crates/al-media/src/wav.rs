//! RIFF/WAVE demuxing and PCM decoding.
//!
//! Only uncompressed PCM (format tag 1) and IEEE float (tag 3) are decoded.
//! Anything else fails explicitly as `decode/input unavailable`.

use std::io::{self, Read, Seek, SeekFrom, Write};

use crate::metadata::{MediaError, SampleFormat};

/// Decoded audio: pre-normalization PCM plus stream metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedAudio {
    /// Interleaved samples in the source's native scale, stored as f64.
    ///
    /// Integer PCM keeps its exact integer value (u8 is offset to signed),
    /// and IEEE float passes through unchanged. No scaling to a [-1, 1]
    /// range and no gain normalization is applied; `sample_format` records
    /// which scale the values are in. All supported integer widths fit
    /// exactly in an f64, so this is lossless.
    pub samples: Vec<f64>,
    /// Channel count.
    pub channels: u16,
    /// Sample rate in Hz.
    pub sample_rate: u32,
    /// Original bit depth.
    pub bits_per_sample: u16,
    /// Source sample format.
    pub sample_format: SampleFormat,
    /// Codec name for provenance (e.g. `pcm_s16le`).
    pub codec: String,
}

impl DecodedAudio {
    /// Number of frames (samples per channel).
    pub fn frames(&self) -> u64 {
        if self.channels == 0 {
            return 0;
        }
        (self.samples.len() / self.channels as usize) as u64
    }

    /// Duration in seconds, when the sample rate is known.
    pub fn duration_secs(&self) -> Option<f64> {
        if self.sample_rate == 0 {
            return None;
        }
        Some(self.frames() as f64 / f64::from(self.sample_rate))
    }
}

#[derive(Debug)]
pub(crate) struct FmtChunk {
    format_tag: u16,
    pub(crate) channels: u16,
    pub(crate) sample_rate: u32,
    byte_rate: u32,
    block_align: u16,
    pub(crate) bits_per_sample: u16,
}

const WAVEFORMATEX_HEADER_LEN: usize = 16;

fn waveformatex_accepts_body_len(body_len: usize) -> bool {
    body_len >= WAVEFORMATEX_HEADER_LEN
}

fn waveformatex_declaration_fields(prefix: &[u8; WAVEFORMATEX_HEADER_LEN]) -> FmtChunk {
    FmtChunk {
        format_tag: u16::from_le_bytes([prefix[0], prefix[1]]),
        channels: u16::from_le_bytes([prefix[2], prefix[3]]),
        sample_rate: u32::from_le_bytes([prefix[4], prefix[5], prefix[6], prefix[7]]),
        byte_rate: u32::from_le_bytes([prefix[8], prefix[9], prefix[10], prefix[11]]),
        block_align: u16::from_le_bytes([prefix[12], prefix[13]]),
        bits_per_sample: u16::from_le_bytes([prefix[14], prefix[15]]),
    }
}

pub(crate) fn read_u16(data: &[u8], at: usize) -> Result<u16, MediaError> {
    data.get(at..at + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or_else(|| MediaError::malformed("truncated u16 field"))
}

pub(crate) fn read_u32(data: &[u8], at: usize) -> Result<u32, MediaError> {
    data.get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| MediaError::malformed("truncated u32 field"))
}

pub(crate) fn parse_fmt(chunk: &[u8]) -> Result<FmtChunk, MediaError> {
    if !waveformatex_accepts_body_len(chunk.len()) {
        return Err(MediaError::malformed("fmt chunk shorter than 16 bytes"));
    }
    let mut prefix = [0u8; WAVEFORMATEX_HEADER_LEN];
    prefix.copy_from_slice(&chunk[..WAVEFORMATEX_HEADER_LEN]);
    Ok(waveformatex_declaration_fields(&prefix))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WavSampleLayoutKind {
    PcmU8,
    PcmS16,
    PcmS24,
    PcmS32,
    Float32,
    Float64,
}

impl WavSampleLayoutKind {
    fn supported(format_tag: u16, bits_per_sample: u16) -> Option<Self> {
        match (format_tag, bits_per_sample) {
            (1, 8) => Some(Self::PcmU8),
            (1, 16) => Some(Self::PcmS16),
            (1, 24) => Some(Self::PcmS24),
            (1, 32) => Some(Self::PcmS32),
            (3, 32) => Some(Self::Float32),
            (3, 64) => Some(Self::Float64),
            _ => None,
        }
    }

    fn sample_format(self) -> SampleFormat {
        match self {
            Self::PcmU8 => SampleFormat::PcmU8,
            Self::PcmS16 => SampleFormat::PcmS16,
            Self::PcmS24 => SampleFormat::PcmS24,
            Self::PcmS32 => SampleFormat::PcmS32,
            Self::Float32 => SampleFormat::Float32,
            Self::Float64 => SampleFormat::Float64,
        }
    }

    fn codec(self) -> &'static str {
        match self {
            Self::PcmU8 => "pcm_u8",
            Self::PcmS16 => "pcm_s16le",
            Self::PcmS24 => "pcm_s24le",
            Self::PcmS32 => "pcm_s32le",
            Self::Float32 => "pcm_f32le",
            Self::Float64 => "pcm_f64le",
        }
    }

    fn bytes_per_sample(self) -> u16 {
        match self {
            Self::PcmU8 => 1,
            Self::PcmS16 => 2,
            Self::PcmS24 => 3,
            Self::PcmS32 | Self::Float32 => 4,
            Self::Float64 => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WavSampleLayoutError {
    UnsupportedEncoding,
    ZeroLayout,
    BlockAlignMismatch { expected_block: u32 },
    ByteRateMismatch,
}

impl WavSampleLayoutError {
    fn into_media_error(self, fmt: &FmtChunk) -> MediaError {
        match self {
            Self::UnsupportedEncoding => MediaError::input_unavailable(format!(
                "unsupported WAV encoding: format_tag={} bits={}",
                fmt.format_tag, fmt.bits_per_sample
            )),
            Self::ZeroLayout => MediaError::malformed(format!(
                "fmt declares channels={} sample_rate={} block_align={}",
                fmt.channels, fmt.sample_rate, fmt.block_align
            )),
            Self::BlockAlignMismatch { expected_block } => MediaError::malformed(format!(
                "block_align {} does not match channels*bytes_per_sample {expected_block}",
                fmt.block_align
            )),
            Self::ByteRateMismatch => MediaError::malformed(format!(
                "byte_rate {} does not match sample_rate*block_align",
                fmt.byte_rate
            )),
        }
    }
}

fn validate_wav_sample_layout(
    format_tag: u16,
    bits_per_sample: u16,
    channels: u16,
    sample_rate: u32,
    byte_rate: u32,
    block_align: u16,
) -> Result<WavSampleLayoutKind, WavSampleLayoutError> {
    let Some(kind) = WavSampleLayoutKind::supported(format_tag, bits_per_sample) else {
        return Err(WavSampleLayoutError::UnsupportedEncoding);
    };

    // A header declaring no channels, no rate, or a zero frame size
    // cannot describe a decodable stream — corrupt, not merely empty.
    if channels == 0 || sample_rate == 0 || block_align == 0 {
        return Err(WavSampleLayoutError::ZeroLayout);
    }
    // Cross-check the declared frame layout: a header that contradicts
    // itself is corrupt, not merely unusual.
    let expected_block = u32::from(channels) * u32::from(kind.bytes_per_sample());
    if u32::from(block_align) != expected_block {
        return Err(WavSampleLayoutError::BlockAlignMismatch { expected_block });
    }
    if u64::from(byte_rate) != u64::from(sample_rate) * u64::from(block_align) {
        return Err(WavSampleLayoutError::ByteRateMismatch);
    }

    Ok(kind)
}

pub(crate) fn sample_layout(fmt: &FmtChunk) -> Result<(SampleFormat, String, usize), MediaError> {
    let kind = validate_wav_sample_layout(
        fmt.format_tag,
        fmt.bits_per_sample,
        fmt.channels,
        fmt.sample_rate,
        fmt.byte_rate,
        fmt.block_align,
    )
    .map_err(|err| err.into_media_error(fmt))?;

    Ok((
        kind.sample_format(),
        kind.codec().to_owned(),
        usize::from(kind.bytes_per_sample()),
    ))
}

fn decode_wav_pcm_u8_sample(byte: u8) -> f64 {
    f64::from(i16::from(byte) - 128)
}

fn decode_wav_pcm_s16_sample(bytes: [u8; 2]) -> f64 {
    f64::from(i16::from_le_bytes(bytes))
}

fn decode_wav_pcm_s24_sample(bytes: [u8; 3]) -> f64 {
    let v = i32::from(bytes[0]) | (i32::from(bytes[1]) << 8) | (i32::from(bytes[2]) << 16);
    let v = if v & 0x80_0000 != 0 {
        v | !0xFF_FFFF
    } else {
        v
    };
    f64::from(v)
}

fn decode_wav_pcm_s32_sample(bytes: [u8; 4]) -> f64 {
    f64::from(i32::from_le_bytes(bytes))
}

fn decode_wav_pcm_f32_sample(bytes: [u8; 4]) -> f64 {
    f64::from(f32::from_le_bytes(bytes))
}

fn decode_wav_pcm_f64_sample(bytes: [u8; 8]) -> f64 {
    f64::from_le_bytes(bytes)
}

pub(crate) fn decode_samples(
    fmt: &FmtChunk,
    data: &[u8],
) -> Result<(SampleFormat, String, Vec<f64>), MediaError> {
    let (sample_format, codec, bytes_per_sample) = sample_layout(fmt)?;
    let frame_bytes = usize::from(fmt.block_align);
    if !data.len().is_multiple_of(frame_bytes) {
        return Err(MediaError::malformed("data chunk ends mid-frame"));
    }
    let mut samples = Vec::with_capacity(data.len() / bytes_per_sample);
    for raw in data.chunks_exact(bytes_per_sample) {
        let v = match bytes_per_sample {
            // 8-bit PCM is unsigned offset binary; keep the decoded value
            // as an exact (signed) integer, unscaled.
            1 if fmt.format_tag == 1 => decode_wav_pcm_u8_sample(raw[0]),
            2 => decode_wav_pcm_s16_sample([raw[0], raw[1]]),
            3 => decode_wav_pcm_s24_sample([raw[0], raw[1], raw[2]]),
            4 if fmt.format_tag == 1 => decode_wav_pcm_s32_sample([raw[0], raw[1], raw[2], raw[3]]),
            4 => decode_wav_pcm_f32_sample([raw[0], raw[1], raw[2], raw[3]]),
            8 => decode_wav_pcm_f64_sample([
                raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
            ]),
            _ => unreachable!("bytes_per_sample is fixed per format"),
        };
        samples.push(v);
    }
    Ok((sample_format, codec.to_owned(), samples))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WavDataLayout {
    data_offset: u64,
    data_len: u64,
    block_align: u16,
    total_frames: u64,
}

impl WavDataLayout {
    const MAX_RIFF_FILE_LEN: u64 = u32::MAX as u64 + 8;

    fn new(data_offset: u64, data_len: u64, block_align: u16) -> Option<Self> {
        let data_end = data_offset.checked_add(data_len)?;
        if block_align == 0 || data_len > u32::MAX as u64 || data_end > Self::MAX_RIFF_FILE_LEN {
            return None;
        }
        let block = u32::from(block_align);
        let data_len32 = data_len as u32;
        if !data_len32.is_multiple_of(block) {
            return None;
        }
        Some(Self {
            data_offset,
            data_len,
            block_align,
            total_frames: u64::from(data_len32 / block),
        })
    }

    fn range_plan(
        &self,
        start_frame: u64,
        end_frame: u64,
    ) -> Result<WavRangePlan, WavRangePlanError> {
        if start_frame >= end_frame || end_frame > self.total_frames {
            return Err(WavRangePlanError {
                total_frames: self.total_frames,
            });
        }
        let start32 = start_frame as u32;
        let end32 = end_frame as u32;
        let frame_count32 = end32 - start32;
        let frame_count = u64::from(frame_count32);
        let block = u64::from(self.block_align);
        let start_bytes = u64::from(start32) * block;
        let byte_len = u64::from(frame_count32) * block;
        let byte_offset = self.data_offset + start_bytes;
        let byte_end = byte_offset + byte_len;
        Ok(WavRangePlan {
            total_frames: self.total_frames,
            frame_count,
            byte_offset,
            byte_len,
            byte_end,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WavRangePlan {
    total_frames: u64,
    frame_count: u64,
    byte_offset: u64,
    byte_len: u64,
    byte_end: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WavRangePlanError {
    total_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WavScanTerminal {
    Complete,
    TrailingBytes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WavScanPosition {
    HeaderAvailable,
    Terminal(WavScanTerminal),
}

fn wav_scan_position(offset: u64, file_len: u64) -> WavScanPosition {
    if offset == file_len {
        return WavScanPosition::Terminal(WavScanTerminal::Complete);
    }
    if offset > file_len || file_len - offset < 8 {
        return WavScanPosition::Terminal(WavScanTerminal::TrailingBytes);
    }
    WavScanPosition::HeaderAvailable
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WavChunkBoundaryError {
    SizeOverflow,
    ExtendsPastEnd,
    MissingPad,
}

impl WavChunkBoundaryError {
    fn message(self) -> &'static str {
        match self {
            Self::SizeOverflow => "chunk size overflow",
            Self::ExtendsPastEnd => "chunk extends past end of file",
            Self::MissingPad => "missing pad byte after odd-sized chunk",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WavChunkAdvance {
    body_start: u64,
    body_end: u64,
    next_offset: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WavChunkStep {
    Advance(WavChunkAdvance),
    Invalid(WavChunkBoundaryError),
    Terminal(WavScanTerminal),
}

fn wav_chunk_step(offset: u64, file_len: u64, size: u32) -> WavChunkStep {
    match wav_scan_position(offset, file_len) {
        WavScanPosition::Terminal(terminal) => return WavChunkStep::Terminal(terminal),
        WavScanPosition::HeaderAvailable => {}
    }

    let body_start = offset + 8;
    let size = u64::from(size);
    let Some(body_end) = body_start.checked_add(size) else {
        return WavChunkStep::Invalid(WavChunkBoundaryError::SizeOverflow);
    };
    if body_end > file_len {
        return WavChunkStep::Invalid(WavChunkBoundaryError::ExtendsPastEnd);
    }
    // An odd-sized chunk must be followed by its word-alignment pad
    // byte — including the last chunk.
    let pad = size & 1;
    let Some(next_offset) = body_end.checked_add(pad) else {
        return WavChunkStep::Invalid(WavChunkBoundaryError::MissingPad);
    };
    if next_offset > file_len {
        return WavChunkStep::Invalid(WavChunkBoundaryError::MissingPad);
    }
    WavChunkStep::Advance(WavChunkAdvance {
        body_start,
        body_end,
        next_offset,
    })
}

/// Located WAV structure: parsed `fmt ` plus the `data` chunk's byte
/// range, so sample decoding can target a sub-range without holding
/// the whole file.
#[derive(Debug)]
pub(crate) struct WavLayout {
    pub(crate) fmt: FmtChunk,
    pub(crate) fmt_body: Vec<u8>,
    pub(crate) bext_locations: Vec<(u64, u64)>,
    data: WavDataLayout,
}

fn riff_size_matches_file_len(riff_size: u32, file_len: u64) -> bool {
    file_len >= 12 && u64::from(riff_size) == file_len - 8
}

#[derive(Debug, PartialEq, Eq)]
enum WavChunkRole {
    Fmt,
    Data,
    Ignore,
}

fn wav_chunk_role(
    tag: [u8; 4],
    has_fmt: bool,
    has_data: bool,
    body_len: u64,
) -> Result<WavChunkRole, &'static str> {
    match &tag {
        b"fmt " if has_fmt => Err("duplicate fmt chunk"),
        b"fmt " if body_len > 4096 => Err("fmt chunk unreasonably large"),
        b"fmt " => Ok(WavChunkRole::Fmt),
        b"data" if has_data => Err("duplicate data chunk"),
        b"data" => Ok(WavChunkRole::Data),
        _ => Ok(WavChunkRole::Ignore),
    }
}

fn wav_required_chunks(
    fmt: Option<FmtChunk>,
    pcm: Option<(u64, u64)>,
) -> Result<(FmtChunk, (u64, u64)), &'static str> {
    let fmt = fmt.ok_or("missing fmt chunk")?;
    if fmt.channels == 0 {
        return Err("fmt declares zero channels");
    }
    if fmt.sample_rate == 0 {
        return Err("fmt declares zero sample rate");
    }
    Ok((fmt, pcm.ok_or("missing data chunk")?))
}

/// Walk RIFF chunk headers from a seekable source. Only the `fmt `
/// body is read; `data` and unknown chunks are skipped by offset.
pub(crate) fn wav_layout<R: Read + Seek>(r: &mut R) -> Result<WavLayout, MediaError> {
    let file_len = r
        .seek(SeekFrom::End(0))
        .map_err(|e| MediaError::malformed(format!("cannot seek WAV source: {e}")))?;
    let read_at = |r: &mut R, at: u64, buf: &mut [u8]| -> Result<(), MediaError> {
        r.seek(SeekFrom::Start(at))
            .and_then(|_| r.read_exact(buf))
            .map_err(|e| MediaError::malformed(format!("cannot read WAV at {at}: {e}")))
    };
    let mut head = [0u8; 12];
    read_at(r, 0, &mut head).map_err(|_| MediaError::input_unavailable("not a RIFF/WAVE file"))?;
    if &head[0..4] != b"RIFF" || &head[8..12] != b"WAVE" {
        return Err(MediaError::input_unavailable("not a RIFF/WAVE file"));
    }
    // The RIFF size field declares the whole file minus its own header.
    let riff_size = u32::from_le_bytes(head[4..8].try_into().unwrap());
    if !riff_size_matches_file_len(riff_size, file_len) {
        return Err(MediaError::malformed(
            "RIFF size does not match file length",
        ));
    }

    let mut fmt: Option<FmtChunk> = None;
    let mut fmt_body: Option<Vec<u8>> = None;
    let mut bext_locations = Vec::new();
    let mut pcm: Option<(u64, u64)> = None;
    let mut offset = 12u64;
    loop {
        match wav_scan_position(offset, file_len) {
            WavScanPosition::Terminal(WavScanTerminal::Complete) => break,
            WavScanPosition::Terminal(WavScanTerminal::TrailingBytes) => {
                return Err(MediaError::malformed(
                    "trailing bytes after last RIFF chunk",
                ));
            }
            WavScanPosition::HeaderAvailable => {}
        }

        let mut h = [0u8; 8];
        read_at(r, offset, &mut h)?;
        let size = u32::from_le_bytes(h[4..8].try_into().unwrap());
        let step = match wav_chunk_step(offset, file_len, size) {
            WavChunkStep::Advance(step) => step,
            WavChunkStep::Invalid(error) => {
                return Err(MediaError::malformed(error.message()));
            }
            WavChunkStep::Terminal(WavScanTerminal::Complete) => break,
            WavChunkStep::Terminal(WavScanTerminal::TrailingBytes) => {
                return Err(MediaError::malformed(
                    "trailing bytes after last RIFF chunk",
                ));
            }
        };
        let body_len = step.body_end - step.body_start;
        if &h[..4] == b"bext" && bext_locations.len() < 2 {
            bext_locations.push((step.body_start, body_len));
        }
        match wav_chunk_role(
            h[..4].try_into().unwrap(),
            fmt.is_some(),
            pcm.is_some(),
            body_len,
        )
        .map_err(MediaError::malformed)?
        {
            // Duplicate fmt/data are rejected rather than silently
            // last-wins: dropping an earlier `data` chunk would discard
            // part of the input, breaking the no-loss decode contract.
            WavChunkRole::Fmt => {
                let mut body = vec![0u8; body_len as usize];
                read_at(r, step.body_start, &mut body)?;
                fmt = Some(parse_fmt(&body)?);
                fmt_body = Some(body);
            }
            WavChunkRole::Data => {
                pcm = Some((step.body_start, body_len));
            }
            WavChunkRole::Ignore => {}
        }
        offset = step.next_offset;
    }

    let (fmt, (data_offset, data_len)) =
        wav_required_chunks(fmt, pcm).map_err(MediaError::malformed)?;
    let fmt_body = fmt_body.ok_or_else(|| MediaError::malformed("missing fmt chunk"))?;
    let data = WavDataLayout::new(data_offset, data_len, fmt.block_align)
        .ok_or_else(|| MediaError::malformed("data chunk ends mid-frame"))?;
    Ok(WavLayout {
        fmt,
        fmt_body,
        bext_locations,
        data,
    })
}

fn decoded(fmt: &FmtChunk, body: &[u8]) -> Result<DecodedAudio, MediaError> {
    let (sample_format, codec, samples) = decode_samples(fmt, body)?;
    Ok(DecodedAudio {
        samples,
        channels: fmt.channels,
        sample_rate: fmt.sample_rate,
        bits_per_sample: fmt.bits_per_sample,
        sample_format,
        codec,
    })
}

/// Decode a WAVEFORMATEX body + raw sample bytes (the layout shared by
/// WAV `fmt `/`data` chunks and AVI audio `strf`/`wb` chunks).
pub(crate) fn decode_waveformatex(
    fmt_bytes: &[u8],
    data: &[u8],
) -> Result<DecodedAudio, MediaError> {
    decoded(&parse_fmt(fmt_bytes)?, data)
}

/// Decode a RIFF/WAVE file into pre-normalization PCM.
pub fn decode_wav(data: &[u8]) -> Result<DecodedAudio, MediaError> {
    let layout = wav_layout(&mut io::Cursor::new(data))?;
    let data_end = layout.data.data_offset + layout.data.data_len;
    let body = &data[layout.data.data_offset as usize..data_end as usize];
    decoded(&layout.fmt, body)
}

/// Number of PCM frames in the file, from the header alone.
pub fn wav_frame_count<R: Read + Seek>(r: &mut R) -> Result<u64, MediaError> {
    let layout = wav_layout(r)?;
    Ok(layout.data.total_frames)
}

/// Decode frames `[start_frame, end_frame)` without loading the whole
/// file. Out-of-range or empty ranges fail explicitly.
pub fn read_wav_range<R: Read + Seek>(
    r: &mut R,
    start_frame: u64,
    end_frame: u64,
) -> Result<DecodedAudio, MediaError> {
    let layout = wav_layout(r)?;
    let plan = layout
        .data
        .range_plan(start_frame, end_frame)
        .map_err(|err| {
            MediaError::malformed(format!(
                "frame range [{start_frame}, {end_frame}) outside {} frames",
                err.total_frames
            ))
        })?;
    r.seek(SeekFrom::Start(plan.byte_offset))
        .map_err(|e| MediaError::malformed(format!("cannot seek WAV data: {e}")))?;
    let mut buf = vec![0u8; plan.byte_len as usize];
    r.read_exact(&mut buf)
        .map_err(|e| MediaError::malformed(format!("cannot read WAV data: {e}")))?;
    decoded(&layout.fmt, &buf)
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn symbolic_data_layout() -> WavDataLayout {
        let data_offset: u64 = kani::any();
        let total_frames32: u32 = kani::any();
        let block_align: u16 = kani::any();
        kani::assume(block_align != 0);
        let data_len = u64::from(total_frames32) * u64::from(block_align);
        kani::assume(data_len <= u32::MAX as u64);
        kani::assume(data_offset <= WavDataLayout::MAX_RIFF_FILE_LEN - data_len);
        WavDataLayout {
            data_offset,
            data_len,
            block_align,
            total_frames: u64::from(total_frames32),
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ScanModelOutcome {
        Complete {
            valid_steps: u8,
            final_offset: u64,
        },
        TrailingBytes {
            valid_steps: u8,
            final_offset: u64,
        },
        Invalid {
            valid_steps: u8,
            error: WavChunkBoundaryError,
        },
        NeedsMore {
            valid_steps: u8,
            next_offset: u64,
        },
    }

    fn scan_model(file_len: u64, sizes: [u32; 4]) -> ScanModelOutcome {
        let mut offset = 12u64;
        let mut valid_steps = 0u8;
        for size in sizes {
            match wav_scan_position(offset, file_len) {
                WavScanPosition::Terminal(WavScanTerminal::Complete) => {
                    return ScanModelOutcome::Complete {
                        valid_steps,
                        final_offset: offset,
                    };
                }
                WavScanPosition::Terminal(WavScanTerminal::TrailingBytes) => {
                    return ScanModelOutcome::TrailingBytes {
                        valid_steps,
                        final_offset: offset,
                    };
                }
                WavScanPosition::HeaderAvailable => {}
            }

            match wav_chunk_step(offset, file_len, size) {
                WavChunkStep::Advance(step) => {
                    assert!(step.next_offset > offset);
                    assert!(step.next_offset - offset >= 8);
                    assert!(step.next_offset <= file_len);
                    assert!(file_len - step.next_offset < file_len - offset);
                    offset = step.next_offset;
                    valid_steps += 1;
                }
                WavChunkStep::Invalid(error) => {
                    return ScanModelOutcome::Invalid { valid_steps, error };
                }
                WavChunkStep::Terminal(WavScanTerminal::Complete) => {
                    return ScanModelOutcome::Complete {
                        valid_steps,
                        final_offset: offset,
                    };
                }
                WavChunkStep::Terminal(WavScanTerminal::TrailingBytes) => {
                    return ScanModelOutcome::TrailingBytes {
                        valid_steps,
                        final_offset: offset,
                    };
                }
            }
        }
        ScanModelOutcome::NeedsMore {
            valid_steps,
            next_offset: offset,
        }
    }

    fn expected_wav_pcm_u8_sample(byte: u8) -> f64 {
        let mut magnitude = 0i16;
        for bit in 0..8 {
            if byte & (1u8 << bit) != 0 {
                magnitude += 1i16 << bit;
            }
        }
        let centered = if magnitude >= 128 {
            magnitude - 128
        } else {
            -(128 - magnitude)
        };
        f64::from(centered)
    }

    fn expected_wav_pcm_signed_le_sample<const WIDTH: usize>(bytes: [u8; WIDTH]) -> f64 {
        let mut raw = 0i64;
        for position in 0..WIDTH {
            let mut byte_magnitude = 0i64;
            for bit in 0..8 {
                if bytes[position] & (1u8 << bit) != 0 {
                    byte_magnitude += 1i64 << bit;
                }
            }
            raw += byte_magnitude << (position * 8);
        }
        let bit_width = WIDTH * 8;
        let sign_bit = 1i64 << (bit_width - 1);
        let modulus = 1i64 << bit_width;
        let value = if raw & sign_bit != 0 {
            raw - modulus
        } else {
            raw
        };
        value as f64
    }

    fn expected_wav_pcm_f32_wire_bits(bytes: [u8; 4]) -> u32 {
        u32::from(bytes[0])
            | (u32::from(bytes[1]) << 8)
            | (u32::from(bytes[2]) << 16)
            | (u32::from(bytes[3]) << 24)
    }

    fn expected_wav_pcm_f64_wire_bits(bytes: [u8; 8]) -> u64 {
        u64::from(bytes[0])
            | (u64::from(bytes[1]) << 8)
            | (u64::from(bytes[2]) << 16)
            | (u64::from(bytes[3]) << 24)
            | (u64::from(bytes[4]) << 32)
            | (u64::from(bytes[5]) << 40)
            | (u64::from(bytes[6]) << 48)
            | (u64::from(bytes[7]) << 56)
    }

    fn expected_wav_pcm_f32_widened_non_nan_bits(bytes: [u8; 4]) -> u64 {
        let wire = expected_wav_pcm_f32_wire_bits(bytes);
        let sign = u64::from(wire >> 31) << 63;
        let exponent = (wire >> 23) & 0xff;
        let fraction = wire & 0x7f_ffff;
        if exponent == 0xff {
            return sign | (0x7ffu64 << 52);
        }
        if exponent == 0 {
            if fraction == 0 {
                return sign;
            }
            let mut highest = 0u32;
            for bit in 1..23 {
                if fraction & (1u32 << bit) != 0 {
                    highest = bit;
                }
            }
            let remainder = fraction - (1u32 << highest);
            let widened_exponent = highest + 874;
            return sign
                | (u64::from(widened_exponent) << 52)
                | (u64::from(remainder) << (52 - highest));
        }
        sign | (u64::from(exponent + 896) << 52) | (u64::from(fraction) << 29)
    }

    pub(super) fn wav_pcm_f64_bits_are_nan(bits: u64) -> bool {
        let exponent = (bits >> 52) & 0x7ff;
        let significand = bits & ((1u64 << 52) - 1);
        exponent == 0x7ff && significand != 0
    }

    #[kani::proof]
    #[kani::unwind(9)]
    fn wav_pcm_integer_sample_width8_exact() {
        let byte: u8 = kani::any();
        assert_eq!(
            decode_wav_pcm_u8_sample(byte),
            expected_wav_pcm_u8_sample(byte)
        );
    }

    #[kani::proof]
    #[kani::unwind(9)]
    fn wav_pcm_integer_sample_width16_exact() {
        let bytes: [u8; 2] = kani::any();
        assert_eq!(
            decode_wav_pcm_s16_sample(bytes),
            expected_wav_pcm_signed_le_sample(bytes)
        );
    }

    #[kani::proof]
    #[kani::unwind(9)]
    fn wav_pcm_integer_sample_width24_exact() {
        let bytes: [u8; 3] = kani::any();
        assert_eq!(
            decode_wav_pcm_s24_sample(bytes),
            expected_wav_pcm_signed_le_sample(bytes)
        );
    }

    #[kani::proof]
    #[kani::unwind(9)]
    fn wav_pcm_integer_sample_width32_exact() {
        let bytes: [u8; 4] = kani::any();
        assert_eq!(
            decode_wav_pcm_s32_sample(bytes),
            expected_wav_pcm_signed_le_sample(bytes)
        );
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_pcm_float32_sample_exact() {
        let bytes: [u8; 4] = kani::any();
        let actual = decode_wav_pcm_f32_sample(bytes);
        let wire = expected_wav_pcm_f32_wire_bits(bytes);
        let input_is_nan = ((wire >> 23) & 0xff) == 0xff && (wire & 0x7f_ffff) != 0;
        if input_is_nan {
            assert!(wav_pcm_f64_bits_are_nan(actual.to_bits()));
        } else {
            assert_eq!(
                actual.to_bits(),
                expected_wav_pcm_f32_widened_non_nan_bits(bytes)
            );
        }
    }

    #[kani::proof]
    fn wav_pcm_float64_sample_exact() {
        let bytes: [u8; 8] = kani::any();
        assert_eq!(
            decode_wav_pcm_f64_sample(bytes).to_bits(),
            expected_wav_pcm_f64_wire_bits(bytes)
        );
    }

    const WAV_STREAM_BYTE_ALPHABET: [u8; 8] = [0x00, 0x01, 0x7f, 0x80, 0xfe, 0xff, 0x55, 0xaa];

    fn wav_stream_byte(selector: u8) -> u8 {
        WAV_STREAM_BYTE_ALPHABET[usize::from(selector & 7)]
    }

    fn symbolic_wav_stream_storage() -> [u8; 32] {
        let selectors: [u8; 32] = kani::any();
        [
            wav_stream_byte(selectors[0]),
            wav_stream_byte(selectors[1]),
            wav_stream_byte(selectors[2]),
            wav_stream_byte(selectors[3]),
            wav_stream_byte(selectors[4]),
            wav_stream_byte(selectors[5]),
            wav_stream_byte(selectors[6]),
            wav_stream_byte(selectors[7]),
            wav_stream_byte(selectors[8]),
            wav_stream_byte(selectors[9]),
            wav_stream_byte(selectors[10]),
            wav_stream_byte(selectors[11]),
            wav_stream_byte(selectors[12]),
            wav_stream_byte(selectors[13]),
            wav_stream_byte(selectors[14]),
            wav_stream_byte(selectors[15]),
            wav_stream_byte(selectors[16]),
            wav_stream_byte(selectors[17]),
            wav_stream_byte(selectors[18]),
            wav_stream_byte(selectors[19]),
            wav_stream_byte(selectors[20]),
            wav_stream_byte(selectors[21]),
            wav_stream_byte(selectors[22]),
            wav_stream_byte(selectors[23]),
            wav_stream_byte(selectors[24]),
            wav_stream_byte(selectors[25]),
            wav_stream_byte(selectors[26]),
            wav_stream_byte(selectors[27]),
            wav_stream_byte(selectors[28]),
            wav_stream_byte(selectors[29]),
            wav_stream_byte(selectors[30]),
            wav_stream_byte(selectors[31]),
        ]
    }

    fn symbolic_wav_stream_storage_wide() -> [u8; 24] {
        let selectors: [u8; 24] = kani::any();
        [
            wav_stream_byte(selectors[0]),
            wav_stream_byte(selectors[1]),
            wav_stream_byte(selectors[2]),
            wav_stream_byte(selectors[3]),
            wav_stream_byte(selectors[4]),
            wav_stream_byte(selectors[5]),
            wav_stream_byte(selectors[6]),
            wav_stream_byte(selectors[7]),
            wav_stream_byte(selectors[8]),
            wav_stream_byte(selectors[9]),
            wav_stream_byte(selectors[10]),
            wav_stream_byte(selectors[11]),
            wav_stream_byte(selectors[12]),
            wav_stream_byte(selectors[13]),
            wav_stream_byte(selectors[14]),
            wav_stream_byte(selectors[15]),
            wav_stream_byte(selectors[16]),
            wav_stream_byte(selectors[17]),
            wav_stream_byte(selectors[18]),
            wav_stream_byte(selectors[19]),
            wav_stream_byte(selectors[20]),
            wav_stream_byte(selectors[21]),
            wav_stream_byte(selectors[22]),
            wav_stream_byte(selectors[23]),
        ]
    }

    fn symbolic_wav_stream_storage_wide_f64() -> [u8; 48] {
        let selectors: [u8; 48] = kani::any();
        [
            wav_stream_byte(selectors[0]),
            wav_stream_byte(selectors[1]),
            wav_stream_byte(selectors[2]),
            wav_stream_byte(selectors[3]),
            wav_stream_byte(selectors[4]),
            wav_stream_byte(selectors[5]),
            wav_stream_byte(selectors[6]),
            wav_stream_byte(selectors[7]),
            wav_stream_byte(selectors[8]),
            wav_stream_byte(selectors[9]),
            wav_stream_byte(selectors[10]),
            wav_stream_byte(selectors[11]),
            wav_stream_byte(selectors[12]),
            wav_stream_byte(selectors[13]),
            wav_stream_byte(selectors[14]),
            wav_stream_byte(selectors[15]),
            wav_stream_byte(selectors[16]),
            wav_stream_byte(selectors[17]),
            wav_stream_byte(selectors[18]),
            wav_stream_byte(selectors[19]),
            wav_stream_byte(selectors[20]),
            wav_stream_byte(selectors[21]),
            wav_stream_byte(selectors[22]),
            wav_stream_byte(selectors[23]),
            wav_stream_byte(selectors[24]),
            wav_stream_byte(selectors[25]),
            wav_stream_byte(selectors[26]),
            wav_stream_byte(selectors[27]),
            wav_stream_byte(selectors[28]),
            wav_stream_byte(selectors[29]),
            wav_stream_byte(selectors[30]),
            wav_stream_byte(selectors[31]),
            wav_stream_byte(selectors[32]),
            wav_stream_byte(selectors[33]),
            wav_stream_byte(selectors[34]),
            wav_stream_byte(selectors[35]),
            wav_stream_byte(selectors[36]),
            wav_stream_byte(selectors[37]),
            wav_stream_byte(selectors[38]),
            wav_stream_byte(selectors[39]),
            wav_stream_byte(selectors[40]),
            wav_stream_byte(selectors[41]),
            wav_stream_byte(selectors[42]),
            wav_stream_byte(selectors[43]),
            wav_stream_byte(selectors[44]),
            wav_stream_byte(selectors[45]),
            wav_stream_byte(selectors[46]),
            wav_stream_byte(selectors[47]),
        ]
    }

    fn symbolic_wav_stream_storage_wider() -> [u8; 32] {
        let selectors: [u8; 32] = kani::any();
        [
            wav_stream_byte(selectors[0]),
            wav_stream_byte(selectors[1]),
            wav_stream_byte(selectors[2]),
            wav_stream_byte(selectors[3]),
            wav_stream_byte(selectors[4]),
            wav_stream_byte(selectors[5]),
            wav_stream_byte(selectors[6]),
            wav_stream_byte(selectors[7]),
            wav_stream_byte(selectors[8]),
            wav_stream_byte(selectors[9]),
            wav_stream_byte(selectors[10]),
            wav_stream_byte(selectors[11]),
            wav_stream_byte(selectors[12]),
            wav_stream_byte(selectors[13]),
            wav_stream_byte(selectors[14]),
            wav_stream_byte(selectors[15]),
            wav_stream_byte(selectors[16]),
            wav_stream_byte(selectors[17]),
            wav_stream_byte(selectors[18]),
            wav_stream_byte(selectors[19]),
            wav_stream_byte(selectors[20]),
            wav_stream_byte(selectors[21]),
            wav_stream_byte(selectors[22]),
            wav_stream_byte(selectors[23]),
            wav_stream_byte(selectors[24]),
            wav_stream_byte(selectors[25]),
            wav_stream_byte(selectors[26]),
            wav_stream_byte(selectors[27]),
            wav_stream_byte(selectors[28]),
            wav_stream_byte(selectors[29]),
            wav_stream_byte(selectors[30]),
            wav_stream_byte(selectors[31]),
        ]
    }

    fn symbolic_wav_stream_storage_wider_f64() -> [u8; 64] {
        let selectors: [u8; 64] = kani::any();
        [
            wav_stream_byte(selectors[0]),
            wav_stream_byte(selectors[1]),
            wav_stream_byte(selectors[2]),
            wav_stream_byte(selectors[3]),
            wav_stream_byte(selectors[4]),
            wav_stream_byte(selectors[5]),
            wav_stream_byte(selectors[6]),
            wav_stream_byte(selectors[7]),
            wav_stream_byte(selectors[8]),
            wav_stream_byte(selectors[9]),
            wav_stream_byte(selectors[10]),
            wav_stream_byte(selectors[11]),
            wav_stream_byte(selectors[12]),
            wav_stream_byte(selectors[13]),
            wav_stream_byte(selectors[14]),
            wav_stream_byte(selectors[15]),
            wav_stream_byte(selectors[16]),
            wav_stream_byte(selectors[17]),
            wav_stream_byte(selectors[18]),
            wav_stream_byte(selectors[19]),
            wav_stream_byte(selectors[20]),
            wav_stream_byte(selectors[21]),
            wav_stream_byte(selectors[22]),
            wav_stream_byte(selectors[23]),
            wav_stream_byte(selectors[24]),
            wav_stream_byte(selectors[25]),
            wav_stream_byte(selectors[26]),
            wav_stream_byte(selectors[27]),
            wav_stream_byte(selectors[28]),
            wav_stream_byte(selectors[29]),
            wav_stream_byte(selectors[30]),
            wav_stream_byte(selectors[31]),
            wav_stream_byte(selectors[32]),
            wav_stream_byte(selectors[33]),
            wav_stream_byte(selectors[34]),
            wav_stream_byte(selectors[35]),
            wav_stream_byte(selectors[36]),
            wav_stream_byte(selectors[37]),
            wav_stream_byte(selectors[38]),
            wav_stream_byte(selectors[39]),
            wav_stream_byte(selectors[40]),
            wav_stream_byte(selectors[41]),
            wav_stream_byte(selectors[42]),
            wav_stream_byte(selectors[43]),
            wav_stream_byte(selectors[44]),
            wav_stream_byte(selectors[45]),
            wav_stream_byte(selectors[46]),
            wav_stream_byte(selectors[47]),
            wav_stream_byte(selectors[48]),
            wav_stream_byte(selectors[49]),
            wav_stream_byte(selectors[50]),
            wav_stream_byte(selectors[51]),
            wav_stream_byte(selectors[52]),
            wav_stream_byte(selectors[53]),
            wav_stream_byte(selectors[54]),
            wav_stream_byte(selectors[55]),
            wav_stream_byte(selectors[56]),
            wav_stream_byte(selectors[57]),
            wav_stream_byte(selectors[58]),
            wav_stream_byte(selectors[59]),
            wav_stream_byte(selectors[60]),
            wav_stream_byte(selectors[61]),
            wav_stream_byte(selectors[62]),
            wav_stream_byte(selectors[63]),
        ]
    }

    const WAV_STREAM_CHANNELS: u16 = 2;
    const WAV_STREAM_FRAMES: usize = 2;
    const WAV_STREAM_SAMPLES: usize = WAV_STREAM_CHANNELS as usize * WAV_STREAM_FRAMES;

    fn wav_stream_fmt<const WIDTH: usize>(format_tag: u16, bits_per_sample: u16) -> FmtChunk {
        let block_align = (WIDTH * WAV_STREAM_CHANNELS as usize) as u16;
        FmtChunk {
            format_tag,
            channels: WAV_STREAM_CHANNELS,
            sample_rate: 48_000,
            byte_rate: 48_000 * u32::from(block_align),
            block_align,
            bits_per_sample,
        }
    }

    fn verify_wav_pcm_stream_order<const WIDTH: usize>(
        format_tag: u16,
        bits_per_sample: u16,
        expected_format: SampleFormat,
        codec: &str,
        data: &[u8],
        expected_sample_bits: impl Fn([u8; WIDTH]) -> Option<u64>,
    ) {
        let fmt = wav_stream_fmt::<WIDTH>(format_tag, bits_per_sample);
        let (format, actual_codec, samples) =
            decode_samples(&fmt, data).expect("valid fixed small WAV PCM stream must decode");
        assert_eq!(format, expected_format);
        assert_eq!(actual_codec, codec);
        assert_eq!(samples.len(), WAV_STREAM_SAMPLES);
        for i in 0..WAV_STREAM_SAMPLES {
            let bytes: [u8; WIDTH] = data[i * WIDTH..(i + 1) * WIDTH].try_into().unwrap();
            match expected_sample_bits(bytes) {
                Some(bits) => assert_eq!(samples[i].to_bits(), bits),
                None => assert!(wav_pcm_f64_bits_are_nan(samples[i].to_bits())),
            }
        }
        assert!(decode_samples(&fmt, &data[..data.len() - 1]).is_err());
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn wav_decode_samples_stream_order_width8_bounded_exact() {
        let storage = symbolic_wav_stream_storage();
        verify_wav_pcm_stream_order::<1>(
            1,
            8,
            SampleFormat::PcmU8,
            "pcm_u8",
            &storage[..WAV_STREAM_SAMPLES],
            |bytes| Some(expected_wav_pcm_u8_sample(bytes[0]).to_bits()),
        );
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn wav_decode_samples_stream_order_width16_bounded_exact() {
        let storage = symbolic_wav_stream_storage();
        verify_wav_pcm_stream_order::<2>(
            1,
            16,
            SampleFormat::PcmS16,
            "pcm_s16le",
            &storage[..WAV_STREAM_SAMPLES * 2],
            |bytes| Some(expected_wav_pcm_signed_le_sample::<2>(bytes).to_bits()),
        );
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn wav_decode_samples_stream_order_width24_bounded_exact() {
        let storage = symbolic_wav_stream_storage();
        verify_wav_pcm_stream_order::<3>(
            1,
            24,
            SampleFormat::PcmS24,
            "pcm_s24le",
            &storage[..WAV_STREAM_SAMPLES * 3],
            |bytes| Some(expected_wav_pcm_signed_le_sample::<3>(bytes).to_bits()),
        );
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn wav_decode_samples_stream_order_width32_bounded_exact() {
        let storage = symbolic_wav_stream_storage();
        verify_wav_pcm_stream_order::<4>(
            1,
            32,
            SampleFormat::PcmS32,
            "pcm_s32le",
            &storage[..WAV_STREAM_SAMPLES * 4],
            |bytes| Some(expected_wav_pcm_signed_le_sample::<4>(bytes).to_bits()),
        );
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_stream_order_float32_bounded_exact() {
        let storage = symbolic_wav_stream_storage();
        verify_wav_pcm_stream_order::<4>(
            3,
            32,
            SampleFormat::Float32,
            "pcm_f32le",
            &storage[..WAV_STREAM_SAMPLES * 4],
            |bytes| {
                let wire = expected_wav_pcm_f32_wire_bits(bytes);
                let input_is_nan = ((wire >> 23) & 0xff) == 0xff && (wire & 0x7f_ffff) != 0;
                if input_is_nan {
                    None
                } else {
                    Some(expected_wav_pcm_f32_widened_non_nan_bits(bytes))
                }
            },
        );
    }

    #[kani::proof]
    #[kani::unwind(10)]
    fn wav_decode_samples_stream_order_float64_bounded_exact() {
        let storage = symbolic_wav_stream_storage();
        verify_wav_pcm_stream_order::<8>(
            3,
            64,
            SampleFormat::Float64,
            "pcm_f64le",
            &storage[..WAV_STREAM_SAMPLES * 8],
            |bytes| Some(expected_wav_pcm_f64_wire_bits(bytes)),
        );
    }

    const SYMBOLIC_SUPPORTED_LAYOUTS: [(u16, u16, usize); 6] = [
        (1, 8, 1),
        (1, 16, 2),
        (1, 24, 3),
        (1, 32, 4),
        (3, 32, 4),
        (3, 64, 8),
    ];

    const SHAPE_LE3: [(usize, usize); 5] = [(1, 1), (1, 2), (2, 1), (1, 3), (3, 1)];
    const SHAPE_EQ4: [(usize, usize); 2] = [(1, 4), (4, 1)];
    const SHAPE_WIDE: [(usize, usize); 6] = [(1, 5), (5, 1), (1, 6), (6, 1), (2, 3), (3, 2)];
    const SHAPE_WIDER: [(usize, usize); 6] = [(1, 7), (7, 1), (1, 8), (8, 1), (2, 4), (4, 2)];

    fn assert_decode_samples_layout_shapes(layout_idx: usize, shapes: &[(usize, usize)]) {
        let storage = symbolic_wav_stream_storage();
        assert_decode_samples_layout_shapes_in_storage(layout_idx, shapes, &storage);
    }

    fn assert_decode_samples_layout_shapes_in_storage(
        layout_idx: usize,
        shapes: &[(usize, usize)],
        storage: &[u8],
    ) {
        let (format_tag, bits_per_sample, width) = SYMBOLIC_SUPPORTED_LAYOUTS[layout_idx];
        for &(channels, frames) in shapes {
            let block_align = (channels * width) as u16;
            let fmt = FmtChunk {
                format_tag,
                channels: channels as u16,
                sample_rate: 48_000,
                byte_rate: 48_000 * u32::from(block_align),
                block_align,
                bits_per_sample,
            };
            let data_len = channels * frames * width;
            assert!(data_len <= storage.len());
            let data = &storage[..data_len];
            let decoded = decode_samples(&fmt, data).expect("consistent supported fmt must decode");
            assert_shape_layout_decode(
                layout_idx,
                format_tag,
                width,
                data,
                decoded,
                channels * frames,
            );
        }
    }

    fn shape_layout_expectation(layout_idx: usize) -> (SampleFormat, &'static str) {
        match layout_idx {
            0 => (SampleFormat::PcmU8, "pcm_u8"),
            1 => (SampleFormat::PcmS16, "pcm_s16le"),
            2 => (SampleFormat::PcmS24, "pcm_s24le"),
            3 => (SampleFormat::PcmS32, "pcm_s32le"),
            4 => (SampleFormat::Float32, "pcm_f32le"),
            5 => (SampleFormat::Float64, "pcm_f64le"),
            _ => unreachable!("unsupported layout has no decode expectation"),
        }
    }

    fn expected_shape_layout_sample_bits(width: usize, pcm_tag: bool, bytes: &[u8]) -> Option<u64> {
        match (width, pcm_tag) {
            (1, true) => Some(expected_wav_pcm_u8_sample(bytes[0]).to_bits()),
            (2, _) => Some(
                expected_wav_pcm_signed_le_sample::<2>(bytes[..2].try_into().unwrap()).to_bits(),
            ),
            (3, _) => Some(
                expected_wav_pcm_signed_le_sample::<3>(bytes[..3].try_into().unwrap()).to_bits(),
            ),
            (4, true) => Some(
                expected_wav_pcm_signed_le_sample::<4>(bytes[..4].try_into().unwrap()).to_bits(),
            ),
            (4, false) => {
                let wire_bytes: [u8; 4] = bytes[..4].try_into().unwrap();
                let wire = expected_wav_pcm_f32_wire_bits(wire_bytes);
                let input_is_nan = ((wire >> 23) & 0xff) == 0xff && (wire & 0x7f_ffff) != 0;
                if input_is_nan {
                    None
                } else {
                    Some(expected_wav_pcm_f32_widened_non_nan_bits(wire_bytes))
                }
            }
            (8, _) => Some(expected_wav_pcm_f64_wire_bits(
                bytes[..8].try_into().unwrap(),
            )),
            _ => unreachable!("width/tag outside the supported layout matrix"),
        }
    }

    fn assert_shape_layout_decode(
        layout_idx: usize,
        fmt_tag: u16,
        width: usize,
        data: &[u8],
        decoded: (SampleFormat, String, Vec<f64>),
        expected_samples: usize,
    ) {
        let (format, codec, samples) = decoded;
        let (expected_format, expected_codec) = shape_layout_expectation(layout_idx);
        assert_eq!(format, expected_format);
        assert_eq!(codec, expected_codec);
        assert_eq!(samples.len(), expected_samples);
        for i in 0..expected_samples {
            let bytes = &data[i * width..(i + 1) * width];
            match expected_shape_layout_sample_bits(width, fmt_tag == 1, bytes) {
                Some(bits) => assert_eq!(samples[i].to_bits(), bits),
                None => assert!(wav_pcm_f64_bits_are_nan(samples[i].to_bits())),
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_width8_le3_bounded_exact() {
        assert_decode_samples_layout_shapes(0, &SHAPE_LE3);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_width8_eq4_bounded_exact() {
        assert_decode_samples_layout_shapes(0, &SHAPE_EQ4);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_width16_le3_bounded_exact() {
        assert_decode_samples_layout_shapes(1, &SHAPE_LE3);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_width16_eq4_bounded_exact() {
        assert_decode_samples_layout_shapes(1, &SHAPE_EQ4);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_width24_le3_bounded_exact() {
        assert_decode_samples_layout_shapes(2, &SHAPE_LE3);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_width24_eq4_bounded_exact() {
        assert_decode_samples_layout_shapes(2, &SHAPE_EQ4);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_width32_le3_bounded_exact() {
        assert_decode_samples_layout_shapes(3, &SHAPE_LE3);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_width32_eq4_bounded_exact() {
        assert_decode_samples_layout_shapes(3, &SHAPE_EQ4);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_float32_le3_bounded_exact() {
        assert_decode_samples_layout_shapes(4, &SHAPE_LE3);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_float32_eq4_bounded_exact() {
        assert_decode_samples_layout_shapes(4, &SHAPE_EQ4);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_float64_le3_bounded_exact() {
        assert_decode_samples_layout_shapes(5, &SHAPE_LE3);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_float64_eq4_bounded_exact() {
        assert_decode_samples_layout_shapes(5, &SHAPE_EQ4);
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn wav_decode_samples_shape_fault_bounded_exact() {
        let storage = symbolic_wav_stream_storage();
        for &(format_tag, bits_per_sample, width) in SYMBOLIC_SUPPORTED_LAYOUTS.iter() {
            let channels = 3usize;
            let block_align = (channels * width) as u16;
            let fmt = FmtChunk {
                format_tag,
                channels: channels as u16,
                sample_rate: 48_000,
                byte_rate: 48_000 * u32::from(block_align),
                block_align,
                bits_per_sample,
            };
            let truncated = &storage[..channels * width - 1];
            let err = decode_samples(&fmt, truncated)
                .expect_err("truncated data must fail frame alignment");
            match err {
                MediaError::Malformed { reason } => {
                    assert_eq!(reason, "data chunk ends mid-frame");
                }
                other => panic!("expected mid-frame Malformed, got {other:?}"),
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_wide_width8_bounded_exact() {
        let storage = symbolic_wav_stream_storage_wide();
        assert_decode_samples_layout_shapes_in_storage(0, &SHAPE_WIDE, &storage);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_wide_width16_bounded_exact() {
        let storage = symbolic_wav_stream_storage_wide();
        assert_decode_samples_layout_shapes_in_storage(1, &SHAPE_WIDE, &storage);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_wide_width24_bounded_exact() {
        let storage = symbolic_wav_stream_storage_wide();
        assert_decode_samples_layout_shapes_in_storage(2, &SHAPE_WIDE, &storage);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_wide_width32_bounded_exact() {
        let storage = symbolic_wav_stream_storage_wide();
        assert_decode_samples_layout_shapes_in_storage(3, &SHAPE_WIDE, &storage);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_wide_float32_bounded_exact() {
        let storage = symbolic_wav_stream_storage_wide();
        assert_decode_samples_layout_shapes_in_storage(4, &SHAPE_WIDE, &storage);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_wide_float64_bounded_exact() {
        let storage = symbolic_wav_stream_storage_wide_f64();
        assert_decode_samples_layout_shapes_in_storage(5, &SHAPE_WIDE, &storage);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_wider_width8_bounded_exact() {
        let storage = symbolic_wav_stream_storage_wider();
        assert_decode_samples_layout_shapes_in_storage(0, &SHAPE_WIDER, &storage);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_wider_width16_bounded_exact() {
        let storage = symbolic_wav_stream_storage_wider();
        assert_decode_samples_layout_shapes_in_storage(1, &SHAPE_WIDER, &storage);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_wider_width24_bounded_exact() {
        let storage = symbolic_wav_stream_storage_wider();
        assert_decode_samples_layout_shapes_in_storage(2, &SHAPE_WIDER, &storage);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_wider_width32_bounded_exact() {
        let storage = symbolic_wav_stream_storage_wider();
        assert_decode_samples_layout_shapes_in_storage(3, &SHAPE_WIDER, &storage);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_wider_float32_bounded_exact() {
        let storage = symbolic_wav_stream_storage_wider();
        assert_decode_samples_layout_shapes_in_storage(4, &SHAPE_WIDER, &storage);
    }

    #[kani::proof]
    #[kani::unwind(24)]
    fn wav_decode_samples_shape_wider_float64_bounded_exact() {
        let storage = symbolic_wav_stream_storage_wider_f64();
        assert_decode_samples_layout_shapes_in_storage(5, &SHAPE_WIDER, &storage);
    }

    // Bounded reject check for one (layout, channels) pair. The reject path
    // returns before any payload byte is read, so backing content stays
    // concrete and only the slice length varies. len = frame_bytes + 1 is the
    // smallest non-aligned length past a frame boundary.
    fn check_decode_samples_len_reject_bounded(
        channels: usize,
        format_tag: u16,
        bits_per_sample: u16,
        width: usize,
        data_storage: &[u8],
    ) {
        let frame_bytes = channels * width;
        // frame_bytes == 1 admits no misaligned length: every length is a
        // multiple of 1, so the non-alignment assume below would be false and
        // kill the whole sequential path, leaving later cases unreachable.
        if frame_bytes == 1 {
            return;
        }
        let block_align = frame_bytes as u16;
        let fmt = FmtChunk {
            format_tag,
            channels: channels as u16,
            sample_rate: 48_000,
            byte_rate: 48_000 * u32::from(block_align),
            block_align,
            bits_per_sample,
        };
        let len = frame_bytes + 1;
        kani::assume(len % frame_bytes != 0);
        let data = &data_storage[..len];
        let err =
            decode_samples(&fmt, data).expect_err("misaligned data must fail frame alignment");
        match err {
            MediaError::Malformed { reason } => {
                assert_eq!(reason, "data chunk ends mid-frame");
            }
            other => panic!("expected mid-frame Malformed, got {other:?}"),
        }
    }

    #[kani::proof]
    #[kani::unwind(40)]
    fn wav_decode_samples_len_reject_bounded_exact() {
        let storage = [0u8; 48];
        let storage_f64 = [0u8; 96];
        for channels in 1..=3usize {
            for &(format_tag, bits_per_sample, width) in SYMBOLIC_SUPPORTED_LAYOUTS.iter() {
                let data_storage: &[u8] = if width > 4 {
                    storage_f64.as_slice()
                } else {
                    storage.as_slice()
                };
                check_decode_samples_len_reject_bounded(
                    channels,
                    format_tag,
                    bits_per_sample,
                    width,
                    data_storage,
                );
            }
        }
    }

    #[kani::proof]
    fn wav_riff_size_file_len_exact() {
        let riff_size: u32 = kani::any();
        let file_len: u64 = kani::any();

        let actual = riff_size_matches_file_len(riff_size, file_len);
        let expected = match file_len.checked_sub(8) {
            Some(payload_len) if file_len >= 12 => u64::from(riff_size) == payload_len,
            _ => false,
        };

        assert_eq!(actual, expected);
        if actual {
            assert!(file_len >= 12);
            let payload_len = file_len - 8;
            assert_eq!(u64::from(riff_size), payload_len);
            assert!(payload_len <= u64::from(u32::MAX));
        } else if file_len >= 12 {
            assert_ne!(u64::from(riff_size), file_len - 8);
        } else {
            assert!(file_len < 12);
        }
    }

    #[kani::proof]
    fn wav_chunk_boundary_step_exact() {
        let offset: u64 = kani::any();
        let file_len: u64 = kani::any();
        let size: u32 = kani::any();
        let step = wav_chunk_step(offset, file_len, size);

        let size64 = u64::from(size);
        let header_available = offset < file_len && file_len - offset >= 8;
        let body_end = if header_available {
            (offset + 8).checked_add(size64)
        } else {
            None
        };
        let valid_expected = header_available
            && match body_end {
                Some(end) if end <= file_len => match end.checked_add(size64 & 1) {
                    Some(next) => next <= file_len,
                    None => false,
                },
                _ => false,
            };

        assert_eq!(matches!(step, WavChunkStep::Advance(_)), valid_expected);
        assert_eq!(
            matches!(step, WavChunkStep::Invalid(_)),
            header_available && !valid_expected
        );
        assert_eq!(matches!(step, WavChunkStep::Terminal(_)), !header_available);

        match step {
            WavChunkStep::Advance(plan) => {
                assert!(header_available);
                assert_eq!(plan.body_start, offset + 8);
                assert_eq!(plan.body_end, plan.body_start + size64);
                assert_eq!(plan.next_offset, plan.body_end + (size64 & 1));
                assert!(plan.body_end <= file_len);
                assert!(plan.next_offset <= file_len);
                assert!(plan.next_offset > offset);
                assert!(plan.next_offset - offset >= 8);
                assert!(file_len - plan.next_offset < file_len - offset);
            }
            WavChunkStep::Invalid(error) => {
                assert!(header_available);
                let extends = match body_end {
                    Some(end) => end > file_len,
                    None => false,
                };
                let missing_pad = match body_end {
                    Some(end) if end <= file_len => match end.checked_add(size64 & 1) {
                        Some(next) => next > file_len,
                        None => true,
                    },
                    _ => false,
                };
                assert_eq!(
                    error == WavChunkBoundaryError::SizeOverflow,
                    body_end.is_none()
                );
                assert_eq!(error == WavChunkBoundaryError::ExtendsPastEnd, extends);
                assert_eq!(error == WavChunkBoundaryError::MissingPad, missing_pad);
            }
            WavChunkStep::Terminal(WavScanTerminal::Complete) => {
                assert_eq!(offset, file_len);
            }
            WavChunkStep::Terminal(WavScanTerminal::TrailingBytes) => {
                assert!(offset != file_len);
                assert!(offset > file_len || file_len - offset < 8);
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(6)]
    fn wav_chunk_scan_progress_bounded_exact() {
        let file_len: u64 = kani::any();
        kani::assume(file_len >= 12);
        let sizes = [kani::any(), kani::any(), kani::any(), kani::any()];
        let outcome = scan_model(file_len, sizes);
        let valid_steps = match outcome {
            ScanModelOutcome::Complete { valid_steps, .. }
            | ScanModelOutcome::TrailingBytes { valid_steps, .. }
            | ScanModelOutcome::Invalid { valid_steps, .. }
            | ScanModelOutcome::NeedsMore { valid_steps, .. } => valid_steps,
        };
        kani::assume(valid_steps <= 3);

        match outcome {
            ScanModelOutcome::Complete {
                valid_steps,
                final_offset,
            } => {
                assert!(valid_steps <= 3);
                assert_eq!(final_offset, file_len);
            }
            ScanModelOutcome::TrailingBytes {
                valid_steps,
                final_offset,
            } => {
                assert!(valid_steps <= 3);
                assert!(final_offset < file_len);
                let remaining = file_len - final_offset;
                assert!(remaining > 0 && remaining < 8);
            }
            ScanModelOutcome::Invalid { valid_steps, error } => {
                assert!(valid_steps <= 3);
                assert!(matches!(
                    error,
                    WavChunkBoundaryError::SizeOverflow
                        | WavChunkBoundaryError::ExtendsPastEnd
                        | WavChunkBoundaryError::MissingPad
                ));
            }
            ScanModelOutcome::NeedsMore { .. } => {
                unreachable!("small scan bound excludes scans with four valid chunks")
            }
        }
    }

    #[kani::proof]
    fn wav_range_plan_valid_ranges_exact() {
        let data_offset: u64 = kani::any();
        let start32: u32 = kani::any();
        let frame_count32: u32 = kani::any();
        let tail_frames32: u32 = kani::any();
        let block_align: u16 = kani::any();
        kani::assume(block_align != 0);
        kani::assume(frame_count32 != 0);

        let end64 = u64::from(start32) + u64::from(frame_count32);
        kani::assume(end64 <= u32::MAX as u64);
        let total64 = end64 + u64::from(tail_frames32);
        kani::assume(total64 <= u32::MAX as u64);
        let end32 = end64 as u32;
        let total32 = total64 as u32;

        let block = u64::from(block_align);
        let start_bytes = u64::from(start32) * block;
        let frame_bytes = u64::from(frame_count32) * block;
        let tail_bytes = u64::from(tail_frames32) * block;
        let data_len = start_bytes + frame_bytes + tail_bytes;
        kani::assume(data_len <= u32::MAX as u64);
        kani::assume(data_offset <= WavDataLayout::MAX_RIFF_FILE_LEN - data_len);
        let data = WavDataLayout {
            data_offset,
            data_len,
            block_align,
            total_frames: u64::from(total32),
        };

        let start_frame = u64::from(start32);
        let end_frame = u64::from(end32);
        let plan = match data.range_plan(start_frame, end_frame) {
            Ok(plan) => plan,
            Err(_) => unreachable!("valid ranges must be accepted"),
        };

        assert!(plan.total_frames == data.total_frames);
        assert!(plan.frame_count == u64::from(frame_count32));
        assert!(plan.byte_len == frame_bytes);
        assert!(plan.byte_offset == data.data_offset + start_bytes);
        assert!(plan.byte_end == plan.byte_offset + plan.byte_len);
        assert!(plan.byte_end + tail_bytes == data.data_offset + data.data_len);
        assert!(plan.byte_end <= data.data_offset + data.data_len);
    }

    #[kani::proof]
    fn wav_range_plan_invalid_ranges_error() {
        let data = symbolic_data_layout();
        let start_frame: u64 = kani::any();
        let end_frame: u64 = kani::any();
        kani::assume(start_frame >= end_frame || end_frame > data.total_frames);

        let err = match data.range_plan(start_frame, end_frame) {
            Err(err) => err,
            Ok(_) => unreachable!("invalid ranges must be rejected"),
        };
        assert!(err.total_frames == data.total_frames);
    }

    #[kani::proof]
    fn wav_pcm_layout_validation_exact() {
        let format_tag: u16 = kani::any();
        let bits_per_sample: u16 = kani::any();
        let channels: u16 = kani::any();
        let sample_rate: u32 = kani::any();
        let byte_rate: u32 = kani::any();
        let block_align: u16 = kani::any();

        let actual = validate_wav_sample_layout(
            format_tag,
            bits_per_sample,
            channels,
            sample_rate,
            byte_rate,
            block_align,
        );

        let matrix = match (format_tag, bits_per_sample) {
            (1, 8) => Some((WavSampleLayoutKind::PcmU8, 1u16)),
            (1, 16) => Some((WavSampleLayoutKind::PcmS16, 2u16)),
            (1, 24) => Some((WavSampleLayoutKind::PcmS24, 3u16)),
            (1, 32) => Some((WavSampleLayoutKind::PcmS32, 4u16)),
            (3, 32) => Some((WavSampleLayoutKind::Float32, 4u16)),
            (3, 64) => Some((WavSampleLayoutKind::Float64, 8u16)),
            _ => None,
        };
        let expected = match matrix {
            None => Err(WavSampleLayoutError::UnsupportedEncoding),
            Some((kind, bytes_per_sample)) => {
                if channels == 0 || sample_rate == 0 || block_align == 0 {
                    Err(WavSampleLayoutError::ZeroLayout)
                } else {
                    let expected_block = u32::from(channels) * u32::from(bytes_per_sample);
                    if u32::from(block_align) != expected_block {
                        Err(WavSampleLayoutError::BlockAlignMismatch { expected_block })
                    } else if u64::from(byte_rate)
                        != u64::from(sample_rate) * u64::from(block_align)
                    {
                        Err(WavSampleLayoutError::ByteRateMismatch)
                    } else {
                        Ok(kind)
                    }
                }
            }
        };

        assert_eq!(actual, expected);
        let byte_rate_product = u64::from(sample_rate) * u64::from(block_align);
        if byte_rate_product > u64::from(u32::MAX) {
            assert!(!matches!(actual, Ok(_)));
        }

        match (matrix, actual) {
            (None, Err(WavSampleLayoutError::UnsupportedEncoding)) => {}
            (Some((kind, bytes_per_sample)), Ok(actual_kind)) => {
                assert_eq!(actual_kind, kind);
                assert!(channels != 0);
                assert!(sample_rate != 0);
                assert!(block_align != 0);
                assert_eq!(
                    u32::from(block_align),
                    u32::from(channels) * u32::from(bytes_per_sample)
                );
                assert_eq!(u64::from(byte_rate), byte_rate_product);
                assert_eq!(kind.bytes_per_sample(), bytes_per_sample);
                match kind {
                    WavSampleLayoutKind::PcmU8 => {
                        assert_eq!(kind.sample_format(), SampleFormat::PcmU8);
                        assert_eq!(bytes_per_sample, 1);
                    }
                    WavSampleLayoutKind::PcmS16 => {
                        assert_eq!(kind.sample_format(), SampleFormat::PcmS16);
                        assert_eq!(bytes_per_sample, 2);
                    }
                    WavSampleLayoutKind::PcmS24 => {
                        assert_eq!(kind.sample_format(), SampleFormat::PcmS24);
                        assert_eq!(bytes_per_sample, 3);
                    }
                    WavSampleLayoutKind::PcmS32 => {
                        assert_eq!(kind.sample_format(), SampleFormat::PcmS32);
                        assert_eq!(bytes_per_sample, 4);
                    }
                    WavSampleLayoutKind::Float32 => {
                        assert_eq!(kind.sample_format(), SampleFormat::Float32);
                        assert_eq!(bytes_per_sample, 4);
                    }
                    WavSampleLayoutKind::Float64 => {
                        assert_eq!(kind.sample_format(), SampleFormat::Float64);
                        assert_eq!(bytes_per_sample, 8);
                    }
                }
            }
            (Some(_), Err(WavSampleLayoutError::ZeroLayout)) => {
                assert!(channels == 0 || sample_rate == 0 || block_align == 0);
            }
            (
                Some((_, bytes_per_sample)),
                Err(WavSampleLayoutError::BlockAlignMismatch { expected_block }),
            ) => {
                assert!(channels != 0);
                assert!(sample_rate != 0);
                assert!(block_align != 0);
                assert_eq!(
                    expected_block,
                    u32::from(channels) * u32::from(bytes_per_sample)
                );
                assert_ne!(u32::from(block_align), expected_block);
            }
            (Some((_, bytes_per_sample)), Err(WavSampleLayoutError::ByteRateMismatch)) => {
                assert!(channels != 0);
                assert!(sample_rate != 0);
                assert!(block_align != 0);
                assert_eq!(
                    u32::from(block_align),
                    u32::from(channels) * u32::from(bytes_per_sample)
                );
                assert_ne!(u64::from(byte_rate), byte_rate_product);
            }
            _ => unreachable!("actual and exact-complement oracle disagree"),
        }
    }

    #[kani::proof]
    fn avi_audio_strf_declaration_bounded_exact() {
        let body_len: usize = kani::any();
        let prefix: [u8; WAVEFORMATEX_HEADER_LEN] = kani::any();

        let accepted = waveformatex_accepts_body_len(body_len);
        assert_eq!(accepted, body_len >= WAVEFORMATEX_HEADER_LEN);
        assert_eq!(!accepted, body_len < WAVEFORMATEX_HEADER_LEN);

        let fields = waveformatex_declaration_fields(&prefix);
        assert_eq!(
            fields.format_tag,
            u16::from_le_bytes([prefix[0], prefix[1]])
        );
        assert_eq!(fields.channels, u16::from_le_bytes([prefix[2], prefix[3]]));
        assert_eq!(
            fields.sample_rate,
            u32::from_le_bytes([prefix[4], prefix[5], prefix[6], prefix[7]])
        );
        assert_eq!(
            fields.byte_rate,
            u32::from_le_bytes([prefix[8], prefix[9], prefix[10], prefix[11]])
        );
        assert_eq!(
            fields.block_align,
            u16::from_le_bytes([prefix[12], prefix[13]])
        );
        assert_eq!(
            fields.bits_per_sample,
            u16::from_le_bytes([prefix[14], prefix[15]])
        );
    }
}

/// Output encoding for [`WavWriter`].
///
/// Input samples are `f64` in the *native scale* of the chosen encoding
/// — the same convention [`decode_wav`] uses for output. Integer
/// encodings expect integer-scale values (clamped to the target width,
/// rounded to nearest); the float encodings cast directly. Encoding a
/// decoded file in the same format is therefore lossless.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WavEncoding {
    /// Signed 16-bit little-endian PCM.
    PcmS16,
    /// Signed 24-bit little-endian PCM.
    PcmS24,
    /// Signed 32-bit little-endian PCM.
    PcmS32,
    /// IEEE 754 32-bit float.
    Float32,
    /// IEEE 754 64-bit float.
    Float64,
}

impl WavEncoding {
    fn format_tag(self) -> u16 {
        match self {
            Self::Float32 | Self::Float64 => 3,
            _ => 1,
        }
    }

    fn bits_per_sample(self) -> u16 {
        match self {
            Self::PcmS16 => 16,
            Self::PcmS24 => 24,
            Self::PcmS32 | Self::Float32 => 32,
            Self::Float64 => 64,
        }
    }

    fn encode_sample(self, v: f64, out: &mut Vec<u8>) {
        match self {
            Self::PcmS16 => out.extend_from_slice(&encode_pcm_s16(v)),
            Self::PcmS24 => out.extend_from_slice(&encode_pcm_s24(v)),
            Self::PcmS32 => out.extend_from_slice(&encode_pcm_s32(v)),
            Self::Float32 => out.extend_from_slice(&encode_pcm_f32(v)),
            Self::Float64 => out.extend_from_slice(&encode_pcm_f64(v)),
        }
    }
}

fn encode_pcm_s16(v: f64) -> [u8; 2] {
    let s = v.round().clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
    s.to_le_bytes()
}

fn encode_pcm_s24(v: f64) -> [u8; 3] {
    let s = v.round().clamp(-8_388_608.0, 8_388_607.0) as i32;
    let [lo, mid, hi, _] = s.to_le_bytes();
    [lo, mid, hi]
}

fn encode_pcm_s32(v: f64) -> [u8; 4] {
    let s = v.round().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
    s.to_le_bytes()
}

fn encode_pcm_f32(v: f64) -> [u8; 4] {
    (v as f32).to_le_bytes()
}

fn encode_pcm_f64(v: f64) -> [u8; 8] {
    v.to_le_bytes()
}

#[cfg(kani)]
mod writer_float_proofs {
    use super::{encode_pcm_f32, encode_pcm_f64};

    fn round_ties_to_even(significand: u64, shift: u32) -> u32 {
        let quotient = significand >> shift;
        let half = 1_u64 << (shift - 1);
        let remainder = significand & ((half << 1) - 1);
        quotient as u32 + u32::from(remainder > half || (remainder == half && quotient & 1 != 0))
    }

    fn expected_binary32_magnitude(exponent: u32, fraction: u64) -> u32 {
        let significand = (1_u64 << 52) | fraction;
        match exponent {
            0..=872 => 0,
            873..=896 => round_ties_to_even(significand, 926 - exponent),
            // 暗黙の先頭 1 を含むため、指数を 1 小さくして加算する。
            897..=1150 => ((exponent - 897) << 23) + round_ties_to_even(significand, 29),
            _ => 0x7f80_0000,
        }
    }

    /// Independent oracle for one native-scale f64 bit pattern -> binary32
    /// wire bits. `None` marks NaN inputs, whose payload/sign the `as`
    /// cast does not pin down; callers assert the NaN classification.
    pub(super) fn expected_f32_wire(bits: u64) -> Option<u32> {
        let exponent = ((bits >> 52) & 0x7ff) as u32;
        let fraction = bits & ((1_u64 << 52) - 1);
        if exponent == 0x7ff && fraction != 0 {
            None
        } else {
            let sign = ((bits >> 63) as u32) << 31;
            Some(sign | expected_binary32_magnitude(exponent, fraction))
        }
    }

    #[kani::proof]
    fn wav_writer_float32_sample_exact() {
        let bits: u64 = kani::any();
        let [a, b, c, d] = encode_pcm_f32(f64::from_bits(bits));
        let wire = u32::from(a) | (u32::from(b) << 8) | (u32::from(c) << 16) | (u32::from(d) << 24);
        match expected_f32_wire(bits) {
            Some(expected) => assert_eq!(wire, expected),
            None => {
                assert_eq!(wire & 0x7f80_0000, 0x7f80_0000);
                assert_ne!(wire & 0x007f_ffff, 0);
            }
        }
    }

    #[kani::proof]
    fn wav_writer_float64_sample_exact() {
        let bits: u64 = kani::any();
        let [a, b, c, d, e, f, g, h] = encode_pcm_f64(f64::from_bits(bits));
        let wire = u64::from(a)
            | (u64::from(b) << 8)
            | (u64::from(c) << 16)
            | (u64::from(d) << 24)
            | (u64::from(e) << 32)
            | (u64::from(f) << 40)
            | (u64::from(g) << 48)
            | (u64::from(h) << 56);
        assert_eq!(wire, bits);
    }
}

#[cfg(kani)]
mod writer_integer_proofs {
    use super::{encode_pcm_s16, encode_pcm_s24, encode_pcm_s32};

    pub(super) fn expected_sample<const WIDTH: u32>(bits: u64) -> i64 {
        let exponent = ((bits >> 52) & 0x7ff) as u32;
        let fraction = bits & ((1_u64 << 52) - 1);
        if (exponent == 0x7ff && fraction != 0) || exponent < 1022 {
            return 0;
        }

        let negative = bits >> 63 != 0;
        let limit = 1_i64 << (WIDTH - 1);
        let cap = if negative { limit } else { limit - 1 };
        let magnitude = if exponent >= 1023 + WIDTH - 1 {
            cap
        } else {
            // Shift the half-unit bit to bit zero before separating it.
            let half_units = ((1_u64 << 52) | fraction) >> (1074 - exponent);
            let rounded = ((half_units >> 1) + (half_units & 1)) as i64;
            rounded.min(cap)
        };
        if negative { -magnitude } else { magnitude }
    }

    #[kani::proof]
    fn wav_writer_integer_sample_width16_exact() {
        let bits = kani::any();
        let [lo, hi] = encode_pcm_s16(f64::from_bits(bits));
        let actual = i64::from(lo) + 256 * i64::from(hi as i8);
        assert_eq!(actual, expected_sample::<16>(bits));
    }

    #[kani::proof]
    fn wav_writer_integer_sample_width24_exact() {
        let bits = kani::any();
        let [lo, mid, hi] = encode_pcm_s24(f64::from_bits(bits));
        let actual = i64::from(lo) + 256 * i64::from(mid) + 65_536 * i64::from(hi as i8);
        assert_eq!(actual, expected_sample::<24>(bits));
    }

    #[kani::proof]
    fn wav_writer_integer_sample_width32_exact() {
        let bits = kani::any();
        let [lo, mid, hi, top] = encode_pcm_s32(f64::from_bits(bits));
        let actual = i64::from(lo)
            + 256 * i64::from(mid)
            + 65_536 * i64::from(hi)
            + 16_777_216 * i64::from(top as i8);
        assert_eq!(actual, expected_sample::<32>(bits));
    }
}

#[cfg(kani)]
mod writer_stream_order_proofs {
    use std::io;

    use super::writer_float_proofs::expected_f32_wire;
    use super::writer_integer_proofs::expected_sample;
    use super::{WavEncoding, WavWriter};

    const WRITER_STREAM_SAMPLES: usize = 4;
    const WRITER_STREAM_CHANNELS: u16 = 2;
    const WRITER_STREAM_RATE: u32 = 48_000;

    fn le_low<const WIDTH: usize>(value: i64) -> [u8; WIDTH] {
        let bytes = value.to_le_bytes();
        let mut out = [0u8; WIDTH];
        out.copy_from_slice(&bytes[..WIDTH]);
        out
    }

    fn expected_s16_wire(bits: u64) -> [u8; 2] {
        le_low::<2>(expected_sample::<16>(bits))
    }

    fn expected_s24_wire(bits: u64) -> [u8; 3] {
        le_low::<3>(expected_sample::<24>(bits))
    }

    fn expected_s32_wire(bits: u64) -> [u8; 4] {
        le_low::<4>(expected_sample::<32>(bits))
    }

    fn symbolic_writer_sample_bits() -> [u64; WRITER_STREAM_SAMPLES] {
        [kani::any(), kani::any(), kani::any(), kani::any()]
    }

    fn verify_wav_writer_stream_order<const WIDTH: usize>(
        encoding: WavEncoding,
        format_tag: u16,
        bits_per_sample: u16,
        expected_sample_wire: impl Fn(u64) -> Option<[u8; WIDTH]>,
    ) {
        let bits = symbolic_writer_sample_bits();
        let samples = [
            f64::from_bits(bits[0]),
            f64::from_bits(bits[1]),
            f64::from_bits(bits[2]),
            f64::from_bits(bits[3]),
        ];
        let mut writer = WavWriter::new(
            io::Cursor::new(Vec::new()),
            encoding,
            WRITER_STREAM_CHANNELS,
            WRITER_STREAM_RATE,
        )
        .unwrap();
        writer.write_samples(&samples[..2]).unwrap();
        writer.write_samples(&samples[2..]).unwrap();
        let out = writer.finish().unwrap().into_inner();

        let data_len = (WRITER_STREAM_SAMPLES * WIDTH) as u64;
        let data_len32 = data_len as u32;
        let block_align = (WRITER_STREAM_CHANNELS as usize * WIDTH) as u16;
        let byte_rate = WRITER_STREAM_RATE * u32::from(block_align);
        assert_eq!(out.len(), 44 + WRITER_STREAM_SAMPLES * WIDTH);
        assert_eq!(&out[0..4], b"RIFF");
        assert_eq!(&out[4..8], &(36 + data_len32).to_le_bytes());
        assert_eq!(&out[8..12], b"WAVE");
        assert_eq!(&out[12..16], b"fmt ");
        assert_eq!(&out[16..20], &16u32.to_le_bytes());
        assert_eq!(&out[20..22], &format_tag.to_le_bytes());
        assert_eq!(&out[22..24], &WRITER_STREAM_CHANNELS.to_le_bytes());
        assert_eq!(&out[24..28], &WRITER_STREAM_RATE.to_le_bytes());
        assert_eq!(&out[28..32], &byte_rate.to_le_bytes());
        assert_eq!(&out[32..34], &block_align.to_le_bytes());
        assert_eq!(&out[34..36], &bits_per_sample.to_le_bytes());
        assert_eq!(&out[36..40], b"data");
        assert_eq!(&out[40..44], &data_len32.to_le_bytes());
        for i in 0..WRITER_STREAM_SAMPLES {
            let start = 44 + i * WIDTH;
            match expected_sample_wire(bits[i]) {
                Some(expected) => assert_eq!(&out[start..start + WIDTH], expected.as_slice()),
                // NaN 分類のみを断言する f32 専用経路。WIDTH は 4。
                None => {
                    let wire: [u8; 4] = out[start..start + WIDTH].try_into().unwrap();
                    let wire32 = u32::from_le_bytes(wire);
                    assert_eq!(wire32 & 0x7f80_0000, 0x7f80_0000);
                    assert_ne!(wire32 & 0x007f_ffff, 0);
                }
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn wav_writer_stream_order_s16_bounded_exact() {
        verify_wav_writer_stream_order::<2>(WavEncoding::PcmS16, 1, 16, |bits| {
            Some(expected_s16_wire(bits))
        });
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn wav_writer_stream_order_s24_bounded_exact() {
        verify_wav_writer_stream_order::<3>(WavEncoding::PcmS24, 1, 24, |bits| {
            Some(expected_s24_wire(bits))
        });
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn wav_writer_stream_order_s32_bounded_exact() {
        verify_wav_writer_stream_order::<4>(WavEncoding::PcmS32, 1, 32, |bits| {
            Some(expected_s32_wire(bits))
        });
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn wav_writer_stream_order_float32_bounded_exact() {
        verify_wav_writer_stream_order::<4>(WavEncoding::Float32, 3, 32, |bits| {
            expected_f32_wire(bits).map(u32::to_le_bytes)
        });
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn wav_writer_stream_order_float64_bounded_exact() {
        verify_wav_writer_stream_order::<8>(WavEncoding::Float64, 3, 64, |bits| {
            Some(bits.to_le_bytes())
        });
    }
}

#[cfg(kani)]
mod roundtrip_proofs {
    use std::io;

    use super::proofs::wav_pcm_f64_bits_are_nan;
    use super::writer_float_proofs::expected_f32_wire;
    use super::writer_integer_proofs::expected_sample;
    use super::{SampleFormat, WavEncoding, WavWriter, decode_wav};

    const ROUNDTRIP_CHANNELS: u16 = 2;
    const ROUNDTRIP_RATE: u32 = 48_000;

    fn expected_roundtrip_s16_bits(bits: u64) -> Option<u64> {
        Some((expected_sample::<16>(bits) as f64).to_bits())
    }

    fn expected_roundtrip_s24_bits(bits: u64) -> Option<u64> {
        Some((expected_sample::<24>(bits) as f64).to_bits())
    }

    fn expected_roundtrip_s32_bits(bits: u64) -> Option<u64> {
        Some((expected_sample::<32>(bits) as f64).to_bits())
    }

    // f32 → f64 widening は IEEE-754 で一意に定まる変換であり、bit 算術 oracle に
    // よる独立性は wav_pcm_float32_sample_exact が所有する。ここでは encode 側の
    // 独立 oracle expected_f32_wire が出す wire bits を仕様どおり f64 へ広げた
    // 期待値と照合し、decode_wav plumbing の合成だけを証明する。
    fn expected_roundtrip_f32_bits(bits: u64) -> Option<u64> {
        expected_f32_wire(bits).map(|wire| f64::from(f32::from_bits(wire)).to_bits())
    }

    // Float64 は 4 samples（256 bit）だと 600 秒 budget を超えるため、
    // 2 samples（128 bit、stereo 1 frame）へ bound を下げる。他 4 encoding
    // は lossy 変換で実効 bit 数が小さいため 4 samples を維持する。
    // f64 wire format は bit 同一だが、NaN payload の bit 保存は CBMC の
    // float mode が所有する solver 限界であり、f32 proof・WAV-PCM-CONV-007
    // float boundary と同じく NaN は分類のみを断言する。非 NaN は全 bit 同一。
    fn expected_roundtrip_f64_bits(bits: u64) -> Option<u64> {
        if wav_pcm_f64_bits_are_nan(bits) {
            None
        } else {
            Some(bits)
        }
    }

    fn verify_wav_roundtrip(
        encoding: WavEncoding,
        bits_per_sample: u16,
        expected_format: SampleFormat,
        codec: &str,
        sample_bits: &[u64],
        expected_sample_bits: impl Fn(u64) -> Option<u64>,
    ) {
        let samples: Vec<f64> = sample_bits
            .iter()
            .map(|&bits| f64::from_bits(bits))
            .collect();
        let mut writer = WavWriter::new(
            io::Cursor::new(Vec::new()),
            encoding,
            ROUNDTRIP_CHANNELS,
            ROUNDTRIP_RATE,
        )
        .unwrap();
        for chunk in samples.chunks(usize::from(ROUNDTRIP_CHANNELS)) {
            writer.write_samples(chunk).unwrap();
        }
        let bytes = writer.finish().unwrap().into_inner();

        let decoded = decode_wav(&bytes).expect("writer output must decode through decode_wav");
        assert_eq!(decoded.channels, ROUNDTRIP_CHANNELS);
        assert_eq!(decoded.sample_rate, ROUNDTRIP_RATE);
        assert_eq!(decoded.bits_per_sample, bits_per_sample);
        assert_eq!(decoded.sample_format, expected_format);
        assert_eq!(decoded.codec.as_str(), codec);
        assert_eq!(
            decoded.frames(),
            (sample_bits.len() / usize::from(ROUNDTRIP_CHANNELS)) as u64
        );
        assert_eq!(decoded.samples.len(), sample_bits.len());
        for i in 0..sample_bits.len() {
            match expected_sample_bits(sample_bits[i]) {
                Some(expected) => assert_eq!(decoded.samples[i].to_bits(), expected),
                None => assert!(wav_pcm_f64_bits_are_nan(decoded.samples[i].to_bits())),
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn wav_roundtrip_pcm_s16_bounded_exact() {
        verify_wav_roundtrip(
            WavEncoding::PcmS16,
            16,
            SampleFormat::PcmS16,
            "pcm_s16le",
            &[
                kani::any::<u64>(),
                kani::any::<u64>(),
                kani::any::<u64>(),
                kani::any::<u64>(),
            ],
            expected_roundtrip_s16_bits,
        );
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn wav_roundtrip_pcm_s24_bounded_exact() {
        verify_wav_roundtrip(
            WavEncoding::PcmS24,
            24,
            SampleFormat::PcmS24,
            "pcm_s24le",
            &[
                kani::any::<u64>(),
                kani::any::<u64>(),
                kani::any::<u64>(),
                kani::any::<u64>(),
            ],
            expected_roundtrip_s24_bits,
        );
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn wav_roundtrip_pcm_s32_bounded_exact() {
        verify_wav_roundtrip(
            WavEncoding::PcmS32,
            32,
            SampleFormat::PcmS32,
            "pcm_s32le",
            &[
                kani::any::<u64>(),
                kani::any::<u64>(),
                kani::any::<u64>(),
                kani::any::<u64>(),
            ],
            expected_roundtrip_s32_bits,
        );
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn wav_roundtrip_float32_bounded_exact() {
        verify_wav_roundtrip(
            WavEncoding::Float32,
            32,
            SampleFormat::Float32,
            "pcm_f32le",
            &[
                kani::any::<u64>(),
                kani::any::<u64>(),
                kani::any::<u64>(),
                kani::any::<u64>(),
            ],
            expected_roundtrip_f32_bits,
        );
    }

    #[kani::proof]
    #[kani::unwind(16)]
    fn wav_roundtrip_float64_bounded_exact() {
        verify_wav_roundtrip(
            WavEncoding::Float64,
            64,
            SampleFormat::Float64,
            "pcm_f64le",
            &[kani::any::<u64>(), kani::any::<u64>()],
            expected_roundtrip_f64_bits,
        );
    }
}

#[derive(Debug, PartialEq, Eq)]
enum WavWriterParamError {
    Channels,
    SampleRate,
    BlockAlign,
    ByteRate,
}

struct WavWriterHeader {
    bits: u16,
    block_align: u16,
    byte_rate: u32,
    format_tag: u16,
    channels: u16,
    sample_rate: u32,
}

impl WavWriterHeader {
    fn new(
        encoding: WavEncoding,
        channels: u16,
        sample_rate: u32,
    ) -> Result<Self, WavWriterParamError> {
        if channels == 0 {
            return Err(WavWriterParamError::Channels);
        }
        if sample_rate == 0 {
            return Err(WavWriterParamError::SampleRate);
        }
        let bits = encoding.bits_per_sample();
        let block_align = u32::from(channels) * u32::from(bits / 8);
        if block_align > u32::from(u16::MAX) {
            return Err(WavWriterParamError::BlockAlign);
        }
        let byte_rate = sample_rate
            .checked_mul(block_align)
            .ok_or(WavWriterParamError::ByteRate)?;
        Ok(Self {
            bits,
            block_align: block_align as u16,
            byte_rate,
            format_tag: encoding.format_tag(),
            channels,
            sample_rate,
        })
    }

    fn bytes(&self) -> [u8; 44] {
        let mut bytes = [0; 44];
        bytes[..4].copy_from_slice(b"RIFF");
        bytes[8..16].copy_from_slice(b"WAVEfmt ");
        bytes[16..20].copy_from_slice(&16u32.to_le_bytes());
        bytes[20..22].copy_from_slice(&self.format_tag.to_le_bytes());
        bytes[22..24].copy_from_slice(&self.channels.to_le_bytes());
        bytes[24..28].copy_from_slice(&self.sample_rate.to_le_bytes());
        bytes[28..32].copy_from_slice(&self.byte_rate.to_le_bytes());
        bytes[32..34].copy_from_slice(&self.block_align.to_le_bytes());
        bytes[34..36].copy_from_slice(&self.bits.to_le_bytes());
        bytes[36..40].copy_from_slice(b"data");
        bytes
    }
}

struct WavWriterFinish {
    pad: u64,
    riff_size: u32,
    data_size: u32,
}

impl WavWriterFinish {
    fn new(data_len: u64) -> Option<Self> {
        if data_len > u64::from(u32::MAX - 37) {
            return None;
        }
        let pad = data_len % 2;
        Some(Self {
            pad,
            riff_size: (36 + data_len + pad) as u32,
            data_size: data_len as u32,
        })
    }
}

/// Streams `f64` samples into a RIFF/WAVE file.
///
/// The header is written up front with placeholder sizes and patched
/// on [`WavWriter::finish`], so arbitrarily long streams never need a
/// full-size output buffer in memory. Durability is the caller's job —
/// stage and publish through `al_job::fsutil` (`stage_file` writes into
/// `StagedFile`, `publish_sealed` applies the chosen `Durability`).
pub struct WavWriter<W: Write + Seek> {
    out: W,
    encoding: WavEncoding,
    channels: u16,
    data_len: u64,
}

impl<W: Write + Seek> WavWriter<W> {
    /// Write the RIFF/`fmt `/`data` headers and get ready for samples.
    pub fn new(
        mut out: W,
        encoding: WavEncoding,
        channels: u16,
        sample_rate: u32,
    ) -> io::Result<Self> {
        let header = WavWriterHeader::new(encoding, channels, sample_rate).map_err(|error| {
            let bits = encoding.bits_per_sample();
            let block_align = u32::from(channels) * u32::from(bits / 8);
            match error {
                WavWriterParamError::Channels => {
                    io::Error::new(io::ErrorKind::InvalidInput, "channels must be > 0")
                }
                WavWriterParamError::SampleRate => {
                    io::Error::new(io::ErrorKind::InvalidInput, "sample_rate must be > 0")
                }
                WavWriterParamError::BlockAlign => io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("channels {channels} x {}-bit exceeds WAV block_align", bits),
                ),
                WavWriterParamError::ByteRate => io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("sample_rate {sample_rate} x block_align {block_align} overflows u32"),
                ),
            }
        })?;
        let bytes = header.bytes();
        // Placeholder sizes; patched on finish.
        out.write_all(&bytes[..4])?;
        out.write_all(&bytes[4..8])?;
        out.write_all(&bytes[8..12])?;
        out.write_all(&bytes[12..16])?;
        out.write_all(&bytes[16..20])?;
        out.write_all(&bytes[20..22])?;
        out.write_all(&bytes[22..24])?;
        out.write_all(&bytes[24..28])?;
        out.write_all(&bytes[28..32])?;
        out.write_all(&bytes[32..34])?;
        out.write_all(&bytes[34..36])?;
        out.write_all(&bytes[36..40])?;
        out.write_all(&bytes[40..44])?;
        Ok(Self {
            out,
            encoding,
            channels,
            data_len: 0,
        })
    }

    /// Encode and append `samples` (interleaved f64 in the encoding's
    /// native scale). Length must be a multiple of `channels`.
    pub fn write_samples(&mut self, samples: &[f64]) -> io::Result<()> {
        if !samples.len().is_multiple_of(usize::from(self.channels)) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "sample count is not a multiple of channels",
            ));
        }
        let mut buf = Vec::with_capacity(samples.len() * 3);
        for &v in samples {
            self.encoding.encode_sample(v, &mut buf);
        }
        self.out.write_all(&buf)?;
        self.data_len += buf.len() as u64;
        Ok(())
    }

    /// Patch the RIFF and `data` size fields and return the writer.
    /// Chunks are word-aligned, so an odd `data` size is followed by a
    /// pad byte that counts toward the RIFF size. The stream is *not*
    /// synced beyond what `out` does; the caller must still seal and
    /// publish with the desired `Durability` for the bytes to reach
    /// the destination.
    pub fn finish(mut self) -> io::Result<W> {
        let plan = WavWriterFinish::new(self.data_len).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "data chunk exceeds RIFF 32-bit size limit",
            )
        })?;
        if plan.pad == 1 {
            self.out.seek(SeekFrom::End(0))?;
            self.out.write_all(&[0u8])?;
        }
        self.out.seek(SeekFrom::Start(4))?;
        self.out.write_all(&plan.riff_size.to_le_bytes())?;
        self.out.seek(SeekFrom::Start(40))?;
        self.out.write_all(&plan.data_size.to_le_bytes())?;
        Ok(self.out)
    }
}

#[cfg(kani)]
mod selective_structure_proofs {
    use super::*;

    #[kani::proof]
    #[kani::unwind(45)]
    fn wav_fmt_chunk_role_exact() {
        let tag: [u8; 4] = kani::any();
        let has_fmt: bool = kani::any();
        let has_data: bool = kani::any();
        let len: u64 = kani::any();
        let actual = wav_chunk_role(tag, has_fmt, has_data, len);
        let is_fmt = tag[0] == 102 && tag[1] == 109 && tag[2] == 116 && tag[3] == 32;
        let is_data = tag[0] == 100 && tag[1] == 97 && tag[2] == 116 && tag[3] == 97;
        let expected = if is_fmt && has_fmt {
            Err("duplicate fmt chunk")
        } else if is_fmt && len >= 4097 {
            Err("fmt chunk unreasonably large")
        } else if is_fmt {
            Ok(WavChunkRole::Fmt)
        } else if is_data && has_data {
            Err("duplicate data chunk")
        } else if is_data {
            Ok(WavChunkRole::Data)
        } else {
            Ok(WavChunkRole::Ignore)
        };
        assert_eq!(actual, expected);
    }

    #[kani::proof]
    #[kani::unwind(45)]
    fn wav_fmt_required_chunks_exact() {
        let body_len: usize = kani::any();
        assert_eq!(waveformatex_accepts_body_len(body_len), body_len >= 16);
        let prefix: [u8; 16] = kani::any();
        let has_fmt: bool = kani::any();
        let has_data: bool = kani::any();
        let offset: u64 = kani::any();
        let len: u64 = kani::any();
        let fmt = waveformatex_declaration_fields(&prefix);
        let channels = u16::from_le_bytes([prefix[2], prefix[3]]);
        let rate = u32::from_le_bytes([prefix[4], prefix[5], prefix[6], prefix[7]]);
        let expected_error = if !has_fmt {
            Some("missing fmt chunk")
        } else if channels == 0 {
            Some("fmt declares zero channels")
        } else if rate == 0 {
            Some("fmt declares zero sample rate")
        } else if !has_data {
            Some("missing data chunk")
        } else {
            None
        };
        let actual = wav_required_chunks(has_fmt.then_some(fmt), has_data.then_some((offset, len)));
        match (actual, expected_error) {
            (Err(error), Some(expected)) => assert_eq!(error, expected),
            (Ok((fmt, pcm)), None) => {
                assert_eq!(pcm, (offset, len));
                assert_eq!(fmt.channels, channels);
                assert_eq!(fmt.sample_rate, rate);
                assert_eq!(fmt.format_tag, u16::from_le_bytes([prefix[0], prefix[1]]));
                assert_eq!(
                    fmt.byte_rate,
                    u32::from_le_bytes([prefix[8], prefix[9], prefix[10], prefix[11]])
                );
                assert_eq!(
                    fmt.block_align,
                    u16::from_le_bytes([prefix[12], prefix[13]])
                );
                assert_eq!(
                    fmt.bits_per_sample,
                    u16::from_le_bytes([prefix[14], prefix[15]])
                );
            }
            _ => panic!("completion classification mismatch"),
        }
    }

    fn encoding(selector: u8) -> WavEncoding {
        match selector {
            0 => WavEncoding::PcmS16,
            1 => WavEncoding::PcmS24,
            2 => WavEncoding::PcmS32,
            3 => WavEncoding::Float32,
            _ => WavEncoding::Float64,
        }
    }

    #[kani::proof]
    #[kani::unwind(45)]
    fn wav_writer_parameters_header_exact() {
        let selector: u8 = kani::any();
        kani::assume(selector < 5);
        let channels: u16 = kani::any();
        let rate: u32 = kani::any();
        let bits: u16 = match selector {
            0 => 16,
            1 => 24,
            2 | 3 => 32,
            _ => 64,
        };
        let block = u64::from(channels) * u64::from(bits / 8);
        let bytes_per_second = u64::from(rate) * block;
        let expected_error = if channels == 0 {
            Some(WavWriterParamError::Channels)
        } else if rate == 0 {
            Some(WavWriterParamError::SampleRate)
        } else if block > 65535 {
            Some(WavWriterParamError::BlockAlign)
        } else if bytes_per_second > 4294967295 {
            Some(WavWriterParamError::ByteRate)
        } else {
            None
        };
        match (
            WavWriterHeader::new(encoding(selector), channels, rate),
            expected_error,
        ) {
            (Err(actual), Some(expected)) => assert_eq!(actual, expected),
            (Ok(header), None) => {
                let b = header.bytes();
                assert_eq!(&b[..4], b"RIFF");
                assert_eq!(&b[4..8], &[0; 4]);
                assert_eq!(&b[8..16], b"WAVEfmt ");
                assert_eq!(&b[16..20], &[16, 0, 0, 0]);
                assert_eq!(
                    u16::from_le_bytes([b[20], b[21]]),
                    if selector >= 3 { 3 } else { 1 }
                );
                assert_eq!(u16::from_le_bytes([b[22], b[23]]), channels);
                assert_eq!(u32::from_le_bytes([b[24], b[25], b[26], b[27]]), rate);
                assert_eq!(
                    u64::from(u32::from_le_bytes([b[28], b[29], b[30], b[31]])),
                    bytes_per_second
                );
                assert_eq!(u64::from(u16::from_le_bytes([b[32], b[33]])), block);
                assert_eq!(u16::from_le_bytes([b[34], b[35]]), bits);
                assert_eq!(&b[36..40], b"data");
                assert_eq!(&b[40..44], &[0; 4]);
            }
            _ => panic!("writer parameter classification mismatch"),
        }
    }

    #[kani::proof]
    fn wav_writer_finish_sizes_exact() {
        let len: u64 = kani::any();
        match WavWriterFinish::new(len) {
            None => assert!(len > 4294967258),
            Some(plan) => {
                assert!(len <= 4294967258);
                assert_eq!(plan.pad, len & 1);
                assert_eq!(u64::from(plan.data_size), len);
                assert_eq!(u64::from(plan.riff_size) + 8, 44 + len + (len & 1));
                assert_eq!(plan.riff_size % 2, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_completion_accepts_non_power_of_two_frame_alignment() {
        let prefix = [0, 0, 8, 0, 0, 0, 0, 128, 0, 0, 0, 0, 25, 0, 0, 0];
        let (fmt, (offset, len)) = wav_required_chunks(
            Some(waveformatex_declaration_fields(&prefix)),
            Some((0, 25)),
        )
        .unwrap();
        let data = WavDataLayout::new(offset, len, fmt.block_align).unwrap();
        assert_eq!(data.total_frames, 1);
        assert_eq!(data.block_align, 25);
    }

    fn make_wav(channels: u16, rate: u32, bits: u16, frames: &[i16]) -> Vec<u8> {
        let block_align = channels * (bits / 8);
        let data_len = frames.len() as u32 * (bits as u32 / 8);
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data_len).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * u32::from(block_align)).to_le_bytes());
        out.extend_from_slice(&block_align.to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for s in frames {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

    #[test]
    fn waveformatex_declaration_rejects_short_bodies() {
        for len in [0usize, 1, WAVEFORMATEX_HEADER_LEN - 1] {
            let body = vec![0xaa; len];
            let err = parse_fmt(&body).unwrap_err();
            match err {
                MediaError::Malformed { reason } => {
                    assert_eq!(reason, "fmt chunk shorter than 16 bytes");
                }
                _ => panic!("short WAVEFORMATEX body must be malformed"),
            }
        }
        assert!(!waveformatex_accepts_body_len(WAVEFORMATEX_HEADER_LEN - 1));
        assert!(waveformatex_accepts_body_len(WAVEFORMATEX_HEADER_LEN));
    }

    #[test]
    fn waveformatex_declaration_extracts_le_fields_and_ignores_trailing_bytes() {
        let mut body = Vec::new();
        body.extend_from_slice(&0xbeef_u16.to_le_bytes());
        body.extend_from_slice(&0x0102_u16.to_le_bytes());
        body.extend_from_slice(&0x0102_0304_u32.to_le_bytes());
        body.extend_from_slice(&0xa0b0_c0d0_u32.to_le_bytes());
        body.extend_from_slice(&0x1122_u16.to_le_bytes());
        body.extend_from_slice(&0x3344_u16.to_le_bytes());
        body.extend_from_slice(&[0xaa, 0x55, 0xff]);

        let fmt = parse_fmt(&body).unwrap();
        assert_eq!(fmt.format_tag, 0xbeef);
        assert_eq!(fmt.channels, 0x0102);
        assert_eq!(fmt.sample_rate, 0x0102_0304);
        assert_eq!(fmt.byte_rate, 0xa0b0_c0d0);
        assert_eq!(fmt.block_align, 0x1122);
        assert_eq!(fmt.bits_per_sample, 0x3344);

        let exact = parse_fmt(&body[..WAVEFORMATEX_HEADER_LEN]).unwrap();
        assert_eq!(exact.format_tag, fmt.format_tag);
        assert_eq!(exact.channels, fmt.channels);
        assert_eq!(exact.sample_rate, fmt.sample_rate);
        assert_eq!(exact.byte_rate, fmt.byte_rate);
        assert_eq!(exact.block_align, fmt.block_align);
        assert_eq!(exact.bits_per_sample, fmt.bits_per_sample);
    }

    #[test]
    fn waveformatex_structural_extraction_does_not_apply_codec_layout_validation() {
        let mut body = Vec::new();
        body.extend_from_slice(&0xffff_u16.to_le_bytes());
        body.extend_from_slice(&0u16.to_le_bytes());
        body.extend_from_slice(&0u32.to_le_bytes());
        body.extend_from_slice(&1u32.to_le_bytes());
        body.extend_from_slice(&0u16.to_le_bytes());
        body.extend_from_slice(&99u16.to_le_bytes());

        let fmt = parse_fmt(&body).unwrap();
        assert_eq!(fmt.format_tag, 0xffff);
        assert_eq!(fmt.channels, 0);
        assert_eq!(fmt.sample_rate, 0);
        assert_eq!(fmt.byte_rate, 1);
        assert_eq!(fmt.block_align, 0);
        assert_eq!(fmt.bits_per_sample, 99);
    }

    fn scalar_fmt(
        format_tag: u16,
        bits_per_sample: u16,
        channels: u16,
        sample_rate: u32,
        byte_rate: u32,
        block_align: u16,
    ) -> FmtChunk {
        FmtChunk {
            format_tag,
            channels,
            sample_rate,
            byte_rate,
            block_align,
            bits_per_sample,
        }
    }

    #[test]
    fn sample_layout_accepts_exact_supported_matrix() {
        for (format_tag, bits, sample_format, codec, bytes) in [
            (1, 8, SampleFormat::PcmU8, "pcm_u8", 1u16),
            (1, 16, SampleFormat::PcmS16, "pcm_s16le", 2u16),
            (1, 24, SampleFormat::PcmS24, "pcm_s24le", 3u16),
            (1, 32, SampleFormat::PcmS32, "pcm_s32le", 4u16),
            (3, 32, SampleFormat::Float32, "pcm_f32le", 4u16),
            (3, 64, SampleFormat::Float64, "pcm_f64le", 8u16),
        ] {
            let channels = 2;
            let block_align = channels * bytes;
            let sample_rate = 48_000;
            let byte_rate = sample_rate * u32::from(block_align);
            let fmt = scalar_fmt(
                format_tag,
                bits,
                channels,
                sample_rate,
                byte_rate,
                block_align,
            );
            let (actual_format, actual_codec, actual_bytes) = sample_layout(&fmt).unwrap();
            assert_eq!(actual_format, sample_format);
            assert_eq!(actual_codec, codec);
            assert_eq!(actual_bytes, usize::from(bytes));
        }
    }

    #[test]
    fn sample_layout_preserves_error_precedence_and_text() {
        let unsupported = scalar_fmt(99, 0, 0, 0, 0, 0);
        assert!(matches!(
            sample_layout(&unsupported),
            Err(MediaError::InputUnavailable { ref reason })
                if reason == "unsupported WAV encoding: format_tag=99 bits=0"
        ));

        let zero = scalar_fmt(1, 16, 0, 0, 0, 0);
        assert!(matches!(
            sample_layout(&zero),
            Err(MediaError::Malformed { ref reason })
                if reason == "fmt declares channels=0 sample_rate=0 block_align=0"
        ));

        let block_mismatch = scalar_fmt(1, 16, 2, 48_000, 144_000, 3);
        assert!(matches!(
            sample_layout(&block_mismatch),
            Err(MediaError::Malformed { ref reason })
                if reason == "block_align 3 does not match channels*bytes_per_sample 4"
        ));

        let rate_mismatch = scalar_fmt(1, 16, 2, 48_000, 192_001, 4);
        assert!(matches!(
            sample_layout(&rate_mismatch),
            Err(MediaError::Malformed { ref reason })
                if reason == "byte_rate 192001 does not match sample_rate*block_align"
        ));
    }

    #[test]
    fn sample_layout_rejects_byte_rate_products_that_do_not_fit_u32() {
        let fmt = scalar_fmt(1, 16, 1, u32::MAX, u32::MAX, 2);
        assert_eq!(
            validate_wav_sample_layout(
                fmt.format_tag,
                fmt.bits_per_sample,
                fmt.channels,
                fmt.sample_rate,
                fmt.byte_rate,
                fmt.block_align,
            ),
            Err(WavSampleLayoutError::ByteRateMismatch)
        );
    }

    #[test]
    fn riff_size_matches_file_len_exact_boundaries() {
        assert!(!riff_size_matches_file_len(0, 0));
        assert!(!riff_size_matches_file_len(3, 11));
        assert!(riff_size_matches_file_len(4, 12));
        assert!(!riff_size_matches_file_len(3, 12));
        assert!(riff_size_matches_file_len(36, 44));
        assert!(!riff_size_matches_file_len(35, 44));
        assert!(riff_size_matches_file_len(
            u32::MAX,
            u64::from(u32::MAX) + 8
        ));
        assert!(!riff_size_matches_file_len(
            u32::MAX,
            u64::from(u32::MAX) + 9
        ));
    }

    #[test]
    fn wav_range_plan_valid_tail_range_is_exact() {
        let data = WavDataLayout::new(44, 16, 4).unwrap();
        let plan = data.range_plan(2, 4).unwrap();
        assert_eq!(plan.total_frames, 4);
        assert_eq!(plan.frame_count, 2);
        assert_eq!(plan.byte_offset, 52);
        assert_eq!(plan.byte_len, 8);
        assert_eq!(plan.byte_end, 60);
    }

    #[test]
    fn wav_range_plan_rejects_empty_and_out_of_range() {
        let data = WavDataLayout::new(44, 16, 4).unwrap();
        assert!(data.range_plan(2, 2).is_err());
        assert!(data.range_plan(2, 5).is_err());
        assert!(data.range_plan(u64::MAX - 1, u64::MAX).is_err());
    }

    #[test]
    fn wav_data_layout_rejects_unaligned_or_unrepresentable_extents() {
        assert!(WavDataLayout::new(44, 5, 4).is_none());
        assert!(WavDataLayout::new(44, 4, 0).is_none());
        assert!(WavDataLayout::new(u64::MAX, 1, 1).is_none());
    }

    #[test]
    fn wav_range_plan_handles_riff_extent_boundary_without_overflow() {
        let data = WavDataLayout::new(WavDataLayout::MAX_RIFF_FILE_LEN - 16, 16, 8).unwrap();
        let plan = data.range_plan(1, 2).unwrap();
        assert_eq!(plan.frame_count, 1);
        assert_eq!(plan.byte_offset, WavDataLayout::MAX_RIFF_FILE_LEN - 8);
        assert_eq!(plan.byte_len, 8);
        assert_eq!(plan.byte_end, WavDataLayout::MAX_RIFF_FILE_LEN);
    }

    fn chunk_advance(offset: u64, file_len: u64, size: u32) -> WavChunkAdvance {
        match wav_chunk_step(offset, file_len, size) {
            WavChunkStep::Advance(step) => step,
            step => panic!("expected chunk advance, got {step:?}"),
        }
    }

    #[test]
    fn wav_chunk_step_accepts_zero_even_and_odd_sizes() {
        let zero = chunk_advance(12, 20, 0);
        assert_eq!(zero.body_start, 20);
        assert_eq!(zero.body_end, 20);
        assert_eq!(zero.next_offset, 20);

        let even = chunk_advance(12, 22, 2);
        assert_eq!(even.body_start, 20);
        assert_eq!(even.body_end, 22);
        assert_eq!(even.next_offset, 22);

        let odd = chunk_advance(12, 24, 3);
        assert_eq!(odd.body_start, 20);
        assert_eq!(odd.body_end, 23);
        assert_eq!(odd.next_offset, 24);
    }

    #[test]
    fn wav_chunk_step_classifies_terminal_and_invalid_boundaries() {
        assert_eq!(
            wav_chunk_step(20, 20, 0),
            WavChunkStep::Terminal(WavScanTerminal::Complete)
        );
        assert_eq!(
            wav_chunk_step(13, 20, 0),
            WavChunkStep::Terminal(WavScanTerminal::TrailingBytes)
        );
        assert_eq!(
            wav_chunk_step(21, 20, 0),
            WavChunkStep::Terminal(WavScanTerminal::TrailingBytes)
        );
        assert_eq!(
            wav_chunk_step(12, 23, 4),
            WavChunkStep::Invalid(WavChunkBoundaryError::ExtendsPastEnd)
        );
        assert_eq!(
            wav_chunk_step(12, 23, 3),
            WavChunkStep::Invalid(WavChunkBoundaryError::MissingPad)
        );
        assert_eq!(
            wav_chunk_step(u64::MAX - 8, u64::MAX, 2),
            WavChunkStep::Invalid(WavChunkBoundaryError::SizeOverflow)
        );
    }

    #[test]
    fn wav_chunk_step_handles_u32_size_and_large_offsets() {
        let max_size_end = 20 + u64::from(u32::MAX) + 1;
        let max_size = chunk_advance(12, max_size_end, u32::MAX);
        assert_eq!(max_size.body_start, 20);
        assert_eq!(max_size.body_end, max_size_end - 1);
        assert_eq!(max_size.next_offset, max_size_end);

        let large = chunk_advance(u64::MAX - 16, u64::MAX, 4);
        assert_eq!(large.body_start, u64::MAX - 8);
        assert_eq!(large.body_end, u64::MAX - 4);
        assert_eq!(large.next_offset, u64::MAX - 4);
        assert!(large.next_offset > u64::MAX - 16);
    }

    #[test]
    fn decode_skips_multiple_unknown_chunks_with_padding() {
        let wav = make_wav(1, 48000, 16, &[1, 2]);
        let mut with_unknown = Vec::new();
        with_unknown.extend_from_slice(&wav[..36]);
        with_unknown.extend_from_slice(b"junk");
        with_unknown.extend_from_slice(&0u32.to_le_bytes());
        with_unknown.extend_from_slice(b"test");
        with_unknown.extend_from_slice(&3u32.to_le_bytes());
        with_unknown.extend_from_slice(b"abc");
        with_unknown.push(0);
        with_unknown.extend_from_slice(&wav[36..]);
        let riff = (with_unknown.len() - 8) as u32;
        with_unknown[4..8].copy_from_slice(&riff.to_le_bytes());

        let audio = decode_wav(&with_unknown).unwrap();
        assert_eq!(audio.channels, 1);
        assert_eq!(audio.samples, vec![1.0, 2.0]);
    }

    #[test]
    fn missing_pad_and_trailing_errors_keep_their_public_text() {
        let mut missing_pad = Vec::new();
        missing_pad.extend_from_slice(b"RIFF");
        missing_pad.extend_from_slice(&39u32.to_le_bytes());
        missing_pad.extend_from_slice(b"WAVE");
        missing_pad.extend_from_slice(b"fmt ");
        missing_pad.extend_from_slice(&16u32.to_le_bytes());
        missing_pad.extend_from_slice(&1u16.to_le_bytes());
        missing_pad.extend_from_slice(&1u16.to_le_bytes());
        missing_pad.extend_from_slice(&8000u32.to_le_bytes());
        missing_pad.extend_from_slice(&8000u32.to_le_bytes());
        missing_pad.extend_from_slice(&1u16.to_le_bytes());
        missing_pad.extend_from_slice(&8u16.to_le_bytes());
        missing_pad.extend_from_slice(b"data");
        missing_pad.extend_from_slice(&3u32.to_le_bytes());
        missing_pad.extend_from_slice(&[0u8, 128, 255]);
        let err = decode_wav(&missing_pad).unwrap_err();
        assert!(matches!(
            err,
            MediaError::Malformed { ref reason } if reason == "missing pad byte after odd-sized chunk"
        ));

        let mut trailing = make_wav(1, 48000, 16, &[1, 2]);
        trailing.extend_from_slice(&[0xAA; 5]);
        let riff = (trailing.len() - 8) as u32;
        trailing[4..8].copy_from_slice(&riff.to_le_bytes());
        let err = decode_wav(&trailing).unwrap_err();
        assert!(matches!(
            err,
            MediaError::Malformed { ref reason } if reason == "trailing bytes after last RIFF chunk"
        ));
    }

    #[test]
    fn decodes_16bit_stereo() {
        let wav = make_wav(2, 48000, 16, &[16384, -16384, 0, 32767]);
        let audio = decode_wav(&wav).unwrap();
        assert_eq!(audio.channels, 2);
        assert_eq!(audio.sample_rate, 48000);
        assert_eq!(audio.frames(), 2);
        // Pre-normalization: raw integer values are kept exactly.
        assert_eq!(audio.samples[0], 16384.0);
        assert_eq!(audio.samples[1], -16384.0);
        assert_eq!(audio.samples[3], 32767.0);
    }

    #[test]
    fn range_read_matches_full_decode() {
        let frames: Vec<i16> = vec![100, -200, 300, -400, 500, -600, 700, -800];
        let wav = make_wav(2, 48000, 16, &frames); // 4 stereo frames
        let mut c = io::Cursor::new(&wav);
        assert_eq!(wav_frame_count(&mut c).unwrap(), 4);
        let part = read_wav_range(&mut c, 1, 3).unwrap();
        assert_eq!(part.channels, 2);
        assert_eq!(part.frames(), 2);
        assert_eq!(part.samples, vec![300.0, -400.0, 500.0, -600.0]);
    }

    #[test]
    fn range_read_rejects_out_of_range() {
        let wav = make_wav(1, 48000, 16, &[1, 2, 3]);
        let mut c = io::Cursor::new(&wav);
        assert!(read_wav_range(&mut c, 2, 9).is_err());
        assert!(read_wav_range(&mut c, 2, 2).is_err());
        assert!(read_wav_range(&mut c, 0, 0).is_err());
        // The tail range is still allowed.
        let tail = read_wav_range(&mut c, 1, 3).unwrap();
        assert_eq!(tail.samples, vec![2.0, 3.0]);
    }

    #[test]
    fn wav_pcm_integer_sample_helpers_decode_edge_patterns() {
        assert_eq!(decode_wav_pcm_u8_sample(0x00), -128.0);
        assert_eq!(decode_wav_pcm_u8_sample(0x80), 0.0);
        assert_eq!(decode_wav_pcm_u8_sample(0xff), 127.0);

        assert_eq!(decode_wav_pcm_s16_sample([0x00, 0x80]), -32768.0);
        assert_eq!(decode_wav_pcm_s16_sample([0xff, 0xff]), -1.0);
        assert_eq!(decode_wav_pcm_s16_sample([0x00, 0x00]), 0.0);
        assert_eq!(decode_wav_pcm_s16_sample([0xff, 0x7f]), 32767.0);

        assert_eq!(decode_wav_pcm_s24_sample([0x00, 0x00, 0x80]), -8_388_608.0);
        assert_eq!(decode_wav_pcm_s24_sample([0xff, 0xff, 0xff]), -1.0);
        assert_eq!(decode_wav_pcm_s24_sample([0x00, 0x00, 0x00]), 0.0);
        assert_eq!(decode_wav_pcm_s24_sample([0xff, 0xff, 0x7f]), 8_388_607.0);

        assert_eq!(
            decode_wav_pcm_s32_sample([0x00, 0x00, 0x00, 0x80]),
            -2_147_483_648.0
        );
        assert_eq!(decode_wav_pcm_s32_sample([0xff, 0xff, 0xff, 0xff]), -1.0);
        assert_eq!(decode_wav_pcm_s32_sample([0x00, 0x00, 0x00, 0x00]), 0.0);
        assert_eq!(
            decode_wav_pcm_s32_sample([0xff, 0xff, 0xff, 0x7f]),
            2_147_483_647.0
        );
    }

    #[test]
    fn wav_pcm_float_sample_helpers_decode_edge_patterns() {
        assert_eq!(
            decode_wav_pcm_f32_sample([0x00, 0x00, 0x00, 0x00]).to_bits(),
            0
        );
        assert_eq!(
            decode_wav_pcm_f32_sample([0x00, 0x00, 0x00, 0x80]).to_bits(),
            0x8000_0000_0000_0000
        );
        assert_eq!(
            decode_wav_pcm_f32_sample([0x00, 0x00, 0x80, 0x3f]).to_bits(),
            0x3ff0_0000_0000_0000
        );
        assert_eq!(
            decode_wav_pcm_f32_sample([0x01, 0x00, 0x00, 0x00]).to_bits(),
            0x36a0_0000_0000_0000
        );
        assert_eq!(
            decode_wav_pcm_f32_sample([0x00, 0x00, 0x80, 0x7f]).to_bits(),
            0x7ff0_0000_0000_0000
        );
        assert!(decode_wav_pcm_f32_sample([0x00, 0x00, 0xc0, 0x7f]).is_nan());

        assert_eq!(
            decode_wav_pcm_f64_sample([0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80]).to_bits(),
            0x8000_0000_0000_0001
        );
        assert_eq!(
            decode_wav_pcm_f64_sample([0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xf0, 0x3f]).to_bits(),
            0x3ff0_0000_0000_0000
        );
    }

    #[test]
    fn decode_samples_uses_integer_conversion_helpers_without_contract_change() {
        for (bits, codec, format, bytes_per_sample, data, expected) in [
            (
                8,
                "pcm_u8",
                SampleFormat::PcmU8,
                1u16,
                vec![0x00, 0x80, 0xff],
                vec![-128.0, 0.0, 127.0],
            ),
            (
                16,
                "pcm_s16le",
                SampleFormat::PcmS16,
                2u16,
                vec![0x00, 0x80, 0xff, 0x7f],
                vec![-32768.0, 32767.0],
            ),
            (
                24,
                "pcm_s24le",
                SampleFormat::PcmS24,
                3u16,
                vec![0x00, 0x00, 0x80, 0xff, 0xff, 0x7f],
                vec![-8_388_608.0, 8_388_607.0],
            ),
            (
                32,
                "pcm_s32le",
                SampleFormat::PcmS32,
                4u16,
                vec![0x00, 0x00, 0x00, 0x80, 0xff, 0xff, 0xff, 0x7f],
                vec![-2_147_483_648.0, 2_147_483_647.0],
            ),
        ] {
            let sample_rate = 48_000;
            let fmt = scalar_fmt(
                1,
                bits,
                1,
                sample_rate,
                sample_rate * u32::from(bytes_per_sample),
                bytes_per_sample,
            );
            let (actual_format, actual_codec, samples) = decode_samples(&fmt, &data).unwrap();
            assert_eq!(actual_format, format);
            assert_eq!(actual_codec, codec);
            assert_eq!(samples, expected);
        }
    }

    #[test]
    fn decode_samples_uses_float_conversion_helpers_without_contract_change() {
        for (bits, codec, format, bytes_per_sample, data, expected_bits) in [
            (
                32,
                "pcm_f32le",
                SampleFormat::Float32,
                4u16,
                vec![0x00, 0x00, 0x80, 0x3f],
                0x3ff0_0000_0000_0000,
            ),
            (
                64,
                "pcm_f64le",
                SampleFormat::Float64,
                8u16,
                vec![0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xf0, 0x3f],
                0x3ff0_0000_0000_0000,
            ),
        ] {
            let sample_rate = 48_000;
            let fmt = scalar_fmt(
                3,
                bits,
                1,
                sample_rate,
                sample_rate * u32::from(bytes_per_sample),
                bytes_per_sample,
            );
            let (actual_format, actual_codec, samples) = decode_samples(&fmt, &data).unwrap();
            assert_eq!(actual_format, format);
            assert_eq!(actual_codec, codec);
            assert_eq!(samples.len(), 1);
            assert_eq!(samples[0].to_bits(), expected_bits);
        }
    }

    #[test]
    fn decodes_8bit_unsigned_offset_binary() {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&40u32.to_le_bytes()); // file len 48 minus 8
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // mono
        wav.extend_from_slice(&8000u32.to_le_bytes());
        wav.extend_from_slice(&8000u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&8u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&3u32.to_le_bytes());
        wav.extend_from_slice(&[0u8, 128, 255]);
        wav.push(0); // word-align pad
        let audio = decode_wav(&wav).unwrap();
        assert_eq!(audio.sample_format, SampleFormat::PcmU8);
        assert_eq!(audio.samples, vec![-128.0, 0.0, 127.0]);
    }

    #[test]
    fn rejects_data_chunk_ending_mid_frame() {
        let mut wav = make_wav(1, 48000, 16, &[1, 2, 3]);
        // Corrupt the data chunk size to an odd length (1.5 frames).
        let data_len_at = wav.len() - 10;
        wav[data_len_at] = 5;
        wav.truncate(wav.len() - 1);
        assert!(matches!(
            decode_wav(&wav),
            Err(MediaError::Malformed { .. })
        ));
    }

    #[test]
    fn rejects_missing_pad_byte_at_eof() {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&39u32.to_le_bytes()); // len 47 minus 8
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&8000u32.to_le_bytes());
        wav.extend_from_slice(&8000u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&8u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&3u32.to_le_bytes());
        wav.extend_from_slice(&[0u8, 128, 255]);
        // No pad byte; the file ends mid-chunk-padding.
        assert!(matches!(
            decode_wav(&wav),
            Err(MediaError::Malformed { .. })
        ));
    }

    #[test]
    fn rejects_trailing_bytes_after_last_chunk() {
        let mut wav = make_wav(1, 48000, 16, &[1, 2]);
        wav.extend_from_slice(&[0xAA; 5]); // 5 bytes too short for a header
        // Keep RIFF size consistent so only the trailing bytes are wrong.
        let riff = (wav.len() - 8) as u32;
        wav[4..8].copy_from_slice(&riff.to_le_bytes());
        assert!(matches!(
            decode_wav(&wav),
            Err(MediaError::Malformed { .. })
        ));
    }

    #[test]
    fn rejects_inconsistent_riff_size() {
        let mut wav = make_wav(1, 48000, 16, &[1, 2]);
        wav[4] = 0; // declared RIFF size far too small
        assert!(matches!(
            decode_wav(&wav),
            Err(MediaError::Malformed { .. })
        ));
    }

    #[test]
    fn rejects_inconsistent_block_align() {
        let mut wav = make_wav(2, 48000, 16, &[1, 2]);
        // block_align field inside the fmt chunk (offset 12 within body,
        // body starts at byte 28).
        wav[28 + 12] = 99;
        assert!(matches!(
            decode_wav(&wav),
            Err(MediaError::Malformed { .. })
        ));
    }

    #[test]
    fn rejects_duplicate_data_chunk() {
        let mut wav = make_wav(1, 48000, 16, &[1, 2]);
        // A second data chunk would silently override the first; that
        // discards input bytes and must be rejected.
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&2u32.to_le_bytes());
        wav.extend_from_slice(&3i16.to_le_bytes());
        let riff = (wav.len() - 8) as u32;
        wav[4..8].copy_from_slice(&riff.to_le_bytes());
        assert!(matches!(
            decode_wav(&wav),
            Err(MediaError::Malformed { .. })
        ));
    }

    #[test]
    fn rejects_duplicate_fmt_chunk() {
        let wav = make_wav(1, 48000, 16, &[1, 2]);
        let mut with_dup = Vec::new();
        with_dup.extend_from_slice(&wav[..36]); // RIFF header + first fmt
        with_dup.extend_from_slice(&wav[12..36]); // duplicate fmt
        with_dup.extend_from_slice(&wav[36..]); // data chunk
        let riff = (with_dup.len() - 8) as u32;
        with_dup[4..8].copy_from_slice(&riff.to_le_bytes());
        assert!(matches!(
            decode_wav(&with_dup),
            Err(MediaError::Malformed { .. })
        ));
    }

    #[test]
    fn rejects_zero_sample_rate() {
        let mut wav = make_wav(1, 48000, 16, &[1, 2]);
        // fmt body starts at byte 20; sample_rate at +4, byte_rate at +8.
        wav[24..28].copy_from_slice(&0u32.to_le_bytes());
        wav[28..32].copy_from_slice(&0u32.to_le_bytes());
        assert!(matches!(
            decode_wav(&wav),
            Err(MediaError::Malformed { .. })
        ));
    }

    #[test]
    fn rejects_non_riff() {
        assert!(decode_wav(b"NOPE........").is_err());
        assert!(decode_wav(b"").is_err());
    }

    #[test]
    fn rejects_missing_fmt() {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&12u32.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&0u32.to_le_bytes());
        assert!(matches!(
            decode_wav(&wav),
            Err(MediaError::Malformed { .. })
        ));
    }

    #[test]
    fn rejects_truncated_chunk() {
        let mut wav = make_wav(1, 48000, 16, &[1, 2]);
        wav.truncate(wav.len() - 3);
        assert!(decode_wav(&wav).is_err());
    }

    fn encode(encoding: WavEncoding, channels: u16, rate: u32, samples: &[f64]) -> Vec<u8> {
        let cursor = io::Cursor::new(Vec::new());
        let mut w = WavWriter::new(cursor, encoding, channels, rate).unwrap();
        w.write_samples(samples).unwrap();
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn s16_encode_decodes_back_exactly() {
        let samples = [16384.0, -16384.0, 0.0, 32767.0];
        let wav = encode(WavEncoding::PcmS16, 2, 48000, &samples);
        let audio = decode_wav(&wav).unwrap();
        assert_eq!(audio.sample_format, SampleFormat::PcmS16);
        assert_eq!(audio.channels, 2);
        assert_eq!(audio.samples, samples);
    }

    #[test]
    fn s24_and_s32_round_trip() {
        for (enc, expected) in [
            (WavEncoding::PcmS24, SampleFormat::PcmS24),
            (WavEncoding::PcmS32, SampleFormat::PcmS32),
        ] {
            let samples = [8_388_000.0, -8_388_000.0, 1.0];
            let wav = encode(enc, 1, 44100, &samples);
            let audio = decode_wav(&wav).unwrap();
            assert_eq!(audio.sample_format, expected);
            assert_eq!(audio.samples, samples);
        }
    }

    #[test]
    fn float32_round_trip_keeps_native_scale() {
        let samples = [0.5_f64, -0.25, 1.0];
        let wav = encode(WavEncoding::Float32, 1, 48000, &samples);
        let audio = decode_wav(&wav).unwrap();
        assert_eq!(audio.sample_format, SampleFormat::Float32);
        assert_eq!(audio.samples, samples);
    }

    #[test]
    fn integer_encode_clamps_to_range() {
        let wav = encode(WavEncoding::PcmS16, 1, 48000, &[40_000.0, -40_000.0]);
        let audio = decode_wav(&wav).unwrap();
        assert_eq!(audio.samples, vec![32767.0, -32768.0]);
    }

    #[test]
    fn integer_writer_emits_native_scale_pcm_bytes() {
        let samples = [
            4660.5,
            -1.5,
            f64::from_bits(0.5_f64.to_bits() - 1),
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];
        let cases: [(WavEncoding, &[u8]); 3] = [
            (
                WavEncoding::PcmS16,
                &[0x35, 0x12, 0xfe, 0xff, 0, 0, 0, 0, 0xff, 0x7f, 0, 0x80],
            ),
            (
                WavEncoding::PcmS24,
                &[
                    0x35, 0x12, 0, 0xfe, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 0x7f, 0, 0, 0x80,
                ],
            ),
            (
                WavEncoding::PcmS32,
                &[
                    0x35, 0x12, 0, 0, 0xfe, 0xff, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff,
                    0xff, 0x7f, 0, 0, 0, 0x80,
                ],
            ),
        ];
        for (encoding, expected) in cases {
            let wav = encode(encoding, 1, 48000, &samples);
            let data = wav_layout(&mut io::Cursor::new(&wav)).unwrap().data;
            let end = data.data_offset + data.data_len;
            assert_eq!(&wav[data.data_offset as usize..end as usize], expected);
        }
    }

    #[test]
    fn rejects_misaligned_sample_count_and_bad_params() {
        let cursor = io::Cursor::new(Vec::new());
        assert!(WavWriter::new(cursor, WavEncoding::PcmS16, 0, 48000).is_err());
        let cursor = io::Cursor::new(Vec::new());
        assert!(WavWriter::new(cursor, WavEncoding::PcmS16, 1, 0).is_err());
        let cursor = io::Cursor::new(Vec::new());
        let mut w = WavWriter::new(cursor, WavEncoding::PcmS16, 2, 48000).unwrap();
        assert!(w.write_samples(&[1.0]).is_err());
    }
}

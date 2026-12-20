//! ISO-BMFF / MP4 demuxing: track metadata, sample-table timing
//! observation, and uncompressed-PCM sample extraction.
//!
//! Scope: demux and observation only — no codec decoding. Per the MP4
//! ADR, compressed tracks are identified and recorded but their samples
//! are never decoded; uncompressed PCM sample entries (`sowt`, `twos`,
//! `lpcm`, `raw `, ISO 23003-5 `ipcm`/`fpcm`) are extracted as part of
//! demuxing and returned under the same pre-normalization contract as
//! WAV: integer-scale `f64` + the matching `SampleFormat` (the
//! downstream `decode_input` divides by `format_scale`, so scaling here
//! would double-normalize).
//!
//! Timing: `observe_timing` requires a monotonic non-decreasing
//! sequence, so only the decode-order DTS series (cumulative `stts`
//! deltas, monotonic by construction) is observed under
//! `sample_table`. `ctts`-derived PTS is recorded separately under
//! `sample_table_pts`, sorted into presentation order so it stays
//! monotonic — a B-frame reorder must not surface as a false
//! discontinuity on the DTS series.
//!
//! Fragmented MP4 (`moof`) is detected and fails explicitly as
//! `decode/input unavailable`. Boxes we do not interpret are skipped
//! and their paths recorded in `skipped_boxes`; structurally required
//! boxes (`moov`, per-`trak` `mdia`/`mdhd`/`hdlr`, `stbl`/`stsd`) are
//! validated strictly and their absence is `Malformed`.

use crate::avi::{StreamTiming, TimestampOrigin};
use crate::metadata::{IntegrityObservation, MediaError, SampleFormat};
use crate::timing::{ClockKind, observe_timing};
use crate::wav::DecodedAudio;

fn be_u16(data: &[u8], at: usize) -> Result<u16, MediaError> {
    data.get(at..at + 2)
        .map(|b| u16::from_be_bytes([b[0], b[1]]))
        .ok_or_else(|| MediaError::malformed("truncated be u16 field"))
}

fn be_u32(data: &[u8], at: usize) -> Result<u32, MediaError> {
    data.get(at..at + 4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| MediaError::malformed("truncated be u32 field"))
}

fn be_u64(data: &[u8], at: usize) -> Result<u64, MediaError> {
    data.get(at..at + 8)
        .map(|b| u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
        .ok_or_else(|| MediaError::malformed("truncated be u64 field"))
}

fn be_i32(data: &[u8], at: usize) -> Result<i32, MediaError> {
    data.get(at..at + 4)
        .map(|b| i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| MediaError::malformed("truncated be i32 field"))
}

fn be_i64(data: &[u8], at: usize) -> Result<i64, MediaError> {
    data.get(at..at + 8)
        .map(|b| i64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
        .ok_or_else(|| MediaError::malformed("truncated be i64 field"))
}

fn be_f64(data: &[u8], at: usize) -> Result<f64, MediaError> {
    data.get(at..at + 8)
        .map(|b| f64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
        .ok_or_else(|| MediaError::malformed("truncated be f64 field"))
}

fn fourcc_text(tag: &[u8; 4]) -> String {
    String::from_utf8_lossy(tag)
        .trim_end_matches(['\0', ' '])
        .to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mp4BoxBoundaryError {
    TruncatedHeader,
    TruncatedLargeSizeHeader,
    LargeSizeSmallerThanHeader,
    SizeSmallerThanHeader,
    SizeOverflow,
    ExtendsPastEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Mp4BoxBoundaryAdvance {
    header_len: u64,
    body_start: u64,
    body_end: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mp4BoxBoundaryStep {
    Advance(Mp4BoxBoundaryAdvance),
    Invalid(Mp4BoxBoundaryError),
}

fn mp4_box_base_header_available(at: u64, limit: u64) -> bool {
    at.checked_add(8).is_some_and(|end| end <= limit)
}

fn mp4_box_large_header_available(at: u64, limit: u64) -> bool {
    at.checked_add(16).is_some_and(|end| end <= limit)
}

fn mp4_box_boundary_valid(
    at: u64,
    limit: u64,
    header_len: u64,
    body_len: u64,
) -> Mp4BoxBoundaryStep {
    let body_start = at + header_len;
    let Some(body_end) = body_start.checked_add(body_len) else {
        return Mp4BoxBoundaryStep::Invalid(Mp4BoxBoundaryError::SizeOverflow);
    };
    if body_end > limit {
        return Mp4BoxBoundaryStep::Invalid(Mp4BoxBoundaryError::ExtendsPastEnd);
    }
    Mp4BoxBoundaryStep::Advance(Mp4BoxBoundaryAdvance {
        header_len,
        body_start,
        body_end,
    })
}

fn mp4_box_boundary_step(at: u64, limit: u64, size32: u32, largesize: u64) -> Mp4BoxBoundaryStep {
    if !mp4_box_base_header_available(at, limit) {
        return Mp4BoxBoundaryStep::Invalid(Mp4BoxBoundaryError::TruncatedHeader);
    }
    match size32 {
        0 => mp4_box_boundary_valid(at, limit, 8, (limit - at) - 8),
        1 => {
            if !mp4_box_large_header_available(at, limit) {
                return Mp4BoxBoundaryStep::Invalid(Mp4BoxBoundaryError::TruncatedLargeSizeHeader);
            }
            if largesize < 16 {
                return Mp4BoxBoundaryStep::Invalid(
                    Mp4BoxBoundaryError::LargeSizeSmallerThanHeader,
                );
            }
            mp4_box_boundary_valid(at, limit, 16, largesize - 16)
        }
        s if s < 8 => Mp4BoxBoundaryStep::Invalid(Mp4BoxBoundaryError::SizeSmallerThanHeader),
        s => mp4_box_boundary_valid(at, limit, 8, u64::from(s) - 8),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mp4ScanTerminal {
    Complete,
    TrailingBytes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mp4ScanPosition {
    HeaderAvailable,
    Terminal(Mp4ScanTerminal),
}

fn mp4_scan_position(at: u64, end: u64) -> Mp4ScanPosition {
    if at == end {
        return Mp4ScanPosition::Terminal(Mp4ScanTerminal::Complete);
    }
    if at > end || end - at < 8 {
        return Mp4ScanPosition::Terminal(Mp4ScanTerminal::TrailingBytes);
    }
    Mp4ScanPosition::HeaderAvailable
}

fn mp4_box_scan_next_offset(advance: Mp4BoxBoundaryAdvance) -> u64 {
    advance.body_end
}

fn mp4_truncated_box_header_error(context: &str) -> MediaError {
    MediaError::malformed(format!("{context}: truncated box header"))
}

/// A box header within `data[at..limit]`.
struct BoxHeader {
    tag: [u8; 4],
    body_start: usize,
    body_end: usize,
    next_offset: usize,
}

/// Read one box header. `size == 1` selects the 64-bit largesize form;
/// `size == 0` means the box runs to the end of its enclosing region.
/// A box that overruns `limit`, a truncated header, or a size smaller
/// than the header itself is `Malformed`.
fn box_header(
    data: &[u8],
    at: usize,
    limit: usize,
    context: &str,
) -> Result<BoxHeader, MediaError> {
    let at64 = at as u64;
    let limit64 = limit as u64;
    if !mp4_box_base_header_available(at64, limit64) {
        return Err(mp4_truncated_box_header_error(context));
    }
    let size32 = be_u32(data, at)?;
    let tag: [u8; 4] = data[at + 4..at + 8].try_into().unwrap();
    let largesize = if size32 == 1 && mp4_box_large_header_available(at64, limit64) {
        be_u64(data, at + 8)?
    } else {
        0
    };
    let step = mp4_box_boundary_step(at64, limit64, size32, largesize);
    let advance = match step {
        Mp4BoxBoundaryStep::Advance(advance) => advance,
        Mp4BoxBoundaryStep::Invalid(error) => {
            let message = match error {
                Mp4BoxBoundaryError::TruncatedHeader => {
                    format!("{context}: truncated box header")
                }
                Mp4BoxBoundaryError::TruncatedLargeSizeHeader => {
                    format!("{context}: truncated largesize box header")
                }
                Mp4BoxBoundaryError::LargeSizeSmallerThanHeader => format!(
                    "{context}: box {} largesize smaller than header",
                    fourcc_text(&tag)
                ),
                Mp4BoxBoundaryError::SizeSmallerThanHeader => format!(
                    "{context}: box {} size smaller than header",
                    fourcc_text(&tag)
                ),
                Mp4BoxBoundaryError::SizeOverflow => {
                    format!("{context}: box size overflows")
                }
                Mp4BoxBoundaryError::ExtendsPastEnd => format!(
                    "{context}: box {} extends past end of region",
                    fourcc_text(&tag)
                ),
            };
            return Err(MediaError::malformed(message));
        }
    };
    Ok(BoxHeader {
        tag,
        body_start: advance.body_start as usize,
        body_end: advance.body_end as usize,
        next_offset: mp4_box_scan_next_offset(advance) as usize,
    })
}

/// List the immediate child boxes of `data[start..end]`.
fn child_boxes(
    data: &[u8],
    start: usize,
    end: usize,
    context: &str,
) -> Result<Vec<BoxHeader>, MediaError> {
    let mut out = Vec::new();
    let mut at = start;
    loop {
        match mp4_scan_position(at as u64, end as u64) {
            Mp4ScanPosition::Terminal(Mp4ScanTerminal::Complete) => break,
            Mp4ScanPosition::Terminal(Mp4ScanTerminal::TrailingBytes) => {
                return Err(mp4_truncated_box_header_error(context));
            }
            Mp4ScanPosition::HeaderAvailable => {}
        }
        let h = box_header(data, at, end, context)?;
        at = h.next_offset;
        out.push(h);
    }
    Ok(out)
}

/// `ftyp` brand information recorded at ingest.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Mp4Brands {
    /// `ftyp` major brand (e.g. `isom`, `mp42`).
    pub major_brand: String,
    /// `ftyp` minor version field.
    pub minor_version: u32,
    /// `ftyp` compatible-brands list.
    pub compatible_brands: Vec<String>,
}

/// One `elst` entry in declaration order. Durations use the movie
/// timescale; signed media times use the track media timescale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Mp4EditEntry {
    /// Segment duration in movie-timescale ticks.
    pub segment_duration_movie_ticks: u64,
    /// Media start time in media-timescale ticks; `-1` is an empty edit.
    pub media_time_ticks: i64,
    /// Integer part of the media rate.
    pub media_rate_integer: i16,
    /// Fractional part of the media rate.
    pub media_rate_fraction: u16,
}

/// Lossless edit-list facts plus the two clocks needed to interpret them.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Mp4EditList {
    /// `elst` version (0 or 1).
    pub version: u8,
    /// Movie timescale in ticks per second, when `mvhd` is present.
    pub movie_timescale: Option<u32>,
    /// Media timescale in ticks per second.
    pub media_timescale: u32,
    /// Entries in presentation order. Empty means an explicitly empty list.
    pub entries: Vec<Mp4EditEntry>,
}

/// Per-track facts declared in `moov` (no sample data decoded).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Mp4Track {
    /// `trak` order index within `moov`.
    pub track_index: u32,
    /// `tkhd` track id, when the box is present.
    pub track_id: Option<u32>,
    /// `hdlr` handler type (`vide`, `soun`, ...).
    pub handler: String,
    /// First `stsd` sample-entry format (codec fourcc, e.g. `mp4a`),
    /// `None` for an empty description.
    pub codec: Option<String>,
    /// `mdhd` media timescale (ticks per second).
    pub timescale: u32,
    /// `mdhd` media duration in timescale ticks.
    pub duration_ticks: u64,
    /// `mdhd` language (ISO-639-2/T packed 15-bit, decoded; `und` when
    /// undeclared).
    pub language: String,
    /// `tkhd` duration on the movie timescale, when present.
    pub movie_duration_ticks: Option<u64>,
    /// Number of samples declared by the sample table.
    pub sample_count: u64,
    /// `stss` sync-sample indices; absent `stss` means all samples are
    /// sync points, recorded as `None`.
    pub sync_samples: Option<Vec<u32>>,
    /// `elst` presence. Edit lists are recorded, not interpreted.
    pub has_edit_list: bool,
    /// First non-empty `elst` entry's `media_time` in media timescale
    /// ticks (e.g. the AAC encoder-delay offset). `None` when there is
    /// no edit list or every leading entry is an empty edit
    /// (`media_time == -1`). The value is recorded, not applied here —
    /// consumers that need the media start offset read it directly.
    pub edit_media_time_ticks: Option<u64>,
    /// Ordered edit-list entries. `None` means no `elst`; `Some` with an
    /// empty `entries` vector means an explicitly empty list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit_list: Option<Mp4EditList>,
    /// Sound sample entry fields for `soun` tracks.
    pub audio: Option<Mp4SoundInfo>,
    /// Visual sample entry dimensions for `vide` tracks.
    pub video: Option<Mp4VideoInfo>,
}

/// Declared audio facts from a `soun` sample entry.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Mp4SoundInfo {
    /// Declared channel count.
    pub channels: u16,
    /// Declared bits per sample.
    pub bits_per_sample: u16,
    /// Declared sample rate in Hz.
    pub sample_rate: u32,
}

/// Declared video facts from a `vide` sample entry.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Mp4VideoInfo {
    /// Declared frame width in pixels.
    pub width: u16,
    /// Declared frame height in pixels.
    pub height: u16,
}

/// Container-level MP4 facts persisted into `metadata.json`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Mp4Facts {
    /// `ftyp` brands.
    pub brands: Mp4Brands,
    /// `mvhd` movie timescale, when present.
    pub movie_timescale: Option<u32>,
    /// `mvhd` movie duration in movie-timescale ticks, when present.
    pub movie_duration_ticks: Option<u64>,
    /// Per-track declared facts, in `trak` order.
    pub tracks: Vec<Mp4Track>,
    /// Boxes skipped without interpretation, recorded as
    /// `parent/child` fourcc paths (e.g. `moov/trak/edts/elst` is
    /// *not* here — `elst` presence is a declared fact).
    pub skipped_boxes: Vec<String>,
}

/// Demuxed MP4: optional decoded PCM plus declared container facts and
/// per-track sample timing.
#[derive(Debug, Clone)]
pub struct Mp4Media {
    /// Persisted container facts (`mp4` section of `metadata.json`).
    pub facts: Mp4Facts,
    /// Probe で取得した既存 PCM 抽出能力（track order index）。
    pub pcm_tracks: Vec<u32>,
    /// 実際に PCM を抽出できた track。
    pub audio_stream: Option<u32>,
    /// 元 sample table の packet 長。
    pub packet_lengths: Vec<Vec<u32>>,
    /// PCM extracted from the first PCM-decodable `soun` sample entry,
    /// `None` when every audio track is compressed or there is no
    /// audio track at all. `None` is not an error — it is the partial
    /// ingest case and is paired with `integrity` observations.
    pub audio: Option<DecodedAudio>,
    /// Sample-table timing for each `soun`/`vide` track: decode-order
    /// DTS (`sample_table`) plus presentation-order PTS
    /// (`sample_table_pts`) when a `ctts` exists.
    pub timing: Vec<StreamTiming>,
    /// `decode/input unavailable` observations for tracks whose codec
    /// we cannot decode. These are facts, not stage failures.
    pub integrity: Vec<IntegrityObservation>,
}

/// Parsed sound sample entry.
struct SoundEntry {
    format: [u8; 4],
    channels: u16,
    bits: u16,
    sample_rate: u32,
    /// CoreAudio-style format flags for `lpcm` (v2 entries).
    lpcm_flags: Option<u32>,
    /// `pcmC` (ISO 23003-5) declared flags + sample size.
    pcmc: Option<(u8, u8)>,
}

/// Parsed sample table for one track.
#[derive(Default)]
struct SampleTable {
    /// Decode-order DTS series in timescale ticks (from `stts`).
    dts: Vec<i64>,
    /// Composition offsets in decode order (from `ctts`).
    cts_offsets: Option<Vec<i64>>,
    /// Per-sample sizes in bytes (from `stsz`).
    sizes: Vec<u32>,
    /// Chunk file offsets (from `stco`/`co64`).
    chunk_offsets: Vec<u64>,
    /// `stsc` runs: (first_chunk, samples_per_chunk, sd_index).
    stsc: Vec<(u32, u32, u32)>,
}

/// Decode the mdhd packed 15-bit language field (three 5-bit letters
/// biased by 0x60). `0` maps to `und`.
fn mdhd_language(value: u16) -> String {
    if value == 0 {
        return "und".into();
    }
    let chars: Vec<u8> = [
        (((value >> 10) & 0x1F) + 0x60) as u8,
        (((value >> 5) & 0x1F) + 0x60) as u8,
        ((value & 0x1F) + 0x60) as u8,
    ]
    .into_iter()
    .filter(|c| c.is_ascii_lowercase())
    .collect();
    if chars.len() == 3 {
        String::from_utf8(chars).unwrap_or_else(|_| "und".into())
    } else {
        "und".into()
    }
}

fn parse_ftyp(body: &[u8]) -> Result<Mp4Brands, MediaError> {
    if body.len() < 8 || !body.len().is_multiple_of(4) {
        return Err(MediaError::malformed("ftyp body is not brand-aligned"));
    }
    let major = fourcc_text(&body[0..4].try_into().unwrap());
    let minor_version = be_u32(body, 4)?;
    let compatible_brands = body[8..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(fourcc_text)
        .collect();
    Ok(Mp4Brands {
        major_brand: major,
        minor_version,
        compatible_brands,
    })
}

/// Parse `mdhd` (v0/v1): timescale, duration, language.
fn parse_mdhd(body: &[u8]) -> Result<(u32, u64, String), MediaError> {
    if body.len() < 24 {
        return Err(MediaError::malformed("mdhd shorter than version-0 body"));
    }
    let version = body[0];
    let (timescale, duration, lang_at) = match version {
        0 => (be_u32(body, 12)?, u64::from(be_u32(body, 16)?), 20),
        1 => {
            if body.len() < 34 {
                return Err(MediaError::malformed("mdhd shorter than version-1 body"));
            }
            (be_u32(body, 20)?, be_u64(body, 24)?, 32)
        }
        v => {
            return Err(MediaError::malformed(format!(
                "unsupported mdhd version {v}"
            )));
        }
    };
    if timescale == 0 {
        return Err(MediaError::malformed("mdhd declares timescale 0"));
    }
    Ok((timescale, duration, mdhd_language(be_u16(body, lang_at)?)))
}

/// Parse `hdlr`: handler type fourcc.
fn parse_hdlr(body: &[u8]) -> Result<[u8; 4], MediaError> {
    if body.len() < 12 {
        return Err(MediaError::malformed("hdlr shorter than handler type"));
    }
    Ok(body[8..12].try_into().unwrap())
}

/// Parse `tkhd` (v0/v1): track id + movie-timescale duration.
fn parse_tkhd(body: &[u8]) -> Result<(u32, u64), MediaError> {
    if body.len() < 24 {
        return Err(MediaError::malformed("tkhd shorter than version-0 body"));
    }
    match body[0] {
        0 => Ok((be_u32(body, 12)?, u64::from(be_u32(body, 20)?))),
        1 => {
            if body.len() < 36 {
                return Err(MediaError::malformed("tkhd shorter than version-1 body"));
            }
            Ok((be_u32(body, 20)?, be_u64(body, 28)?))
        }
        v => Err(MediaError::malformed(format!(
            "unsupported tkhd version {v}"
        ))),
    }
}

/// Parse `elst` (v0/v1) without dropping gaps, repetitions, rates, or
/// signed media times. Interpretation belongs to the decode-time
/// projection boundary, not the container-fact parser.
fn parse_elst(body: &[u8]) -> Result<(u8, Vec<Mp4EditEntry>), MediaError> {
    if body.len() < 8 {
        return Err(MediaError::malformed("elst shorter than header"));
    }
    let version = body[0];
    let count = be_u32(body, 4)? as usize;
    let entry_len = match version {
        0 => 12,
        1 => 20,
        v => {
            return Err(MediaError::malformed(format!(
                "unsupported elst version {v}"
            )));
        }
    };
    let entries_len = count
        .checked_mul(entry_len)
        .ok_or_else(|| MediaError::malformed("elst entry count overflows"))?;
    if body.len()
        < 8usize
            .checked_add(entries_len)
            .ok_or_else(|| MediaError::malformed("elst entry byte length overflows"))?
    {
        return Err(MediaError::malformed("elst shorter than declared entries"));
    }
    let mut entries = Vec::with_capacity(count);
    let mut at = 8;
    for _ in 0..count {
        let (segment_duration, media_time, rate_at) = match version {
            0 => (
                u64::from(be_u32(body, at)?),
                i64::from(be_i32(body, at + 4)?),
                at + 8,
            ),
            _ => (be_u64(body, at)?, be_i64(body, at + 8)?, at + 16),
        };
        entries.push(Mp4EditEntry {
            segment_duration_movie_ticks: segment_duration,
            media_time_ticks: media_time,
            media_rate_integer: i16::from_be_bytes(body[rate_at..rate_at + 2].try_into().unwrap()),
            media_rate_fraction: u16::from_be_bytes(
                body[rate_at + 2..rate_at + 4].try_into().unwrap(),
            ),
        });
        at += entry_len;
    }
    Ok((version, entries))
}

/// Parse `mvhd` (v0/v1): movie timescale + duration.
fn parse_mvhd(body: &[u8]) -> Result<(u32, u64), MediaError> {
    if body.len() < 20 {
        return Err(MediaError::malformed("mvhd shorter than version-0 body"));
    }
    match body[0] {
        0 => Ok((be_u32(body, 12)?, u64::from(be_u32(body, 16)?))),
        1 => {
            if body.len() < 32 {
                return Err(MediaError::malformed("mvhd shorter than version-1 body"));
            }
            Ok((be_u32(body, 20)?, be_u64(body, 24)?))
        }
        v => Err(MediaError::malformed(format!(
            "unsupported mvhd version {v}"
        ))),
    }
}

/// `stts`/`ctts` run table: `entry_count` pairs of (count, value).
fn parse_run_table(body: &[u8], signed: bool, name: &str) -> Result<Vec<(u32, i64)>, MediaError> {
    if body.len() < 8 {
        return Err(MediaError::malformed(format!(
            "{name} shorter than entry count"
        )));
    }
    let count = be_u32(body, 4)? as usize;
    if body.len() < 8 + count * 8 {
        return Err(MediaError::malformed(format!(
            "{name} entry list truncated"
        )));
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let at = 8 + i * 8;
        let n = be_u32(body, at)?;
        let v = if signed {
            i64::from(be_i32(body, at + 4)?)
        } else {
            i64::from(be_u32(body, at + 4)?)
        };
        out.push((n, v));
    }
    Ok(out)
}

/// Expand `stts` runs into the per-sample DTS series.
fn dts_series(stts: &[(u32, i64)]) -> Result<Vec<i64>, MediaError> {
    let total: usize = stts.iter().map(|e| e.0 as usize).sum();
    let mut dts = Vec::with_capacity(total);
    let mut t = 0i64;
    for &(count, delta) in stts {
        for _ in 0..count {
            dts.push(t);
            t = t
                .checked_add(delta)
                .ok_or_else(|| MediaError::malformed("stts dts overflows i64"))?;
        }
    }
    Ok(dts)
}

/// Expand `ctts` runs into per-sample composition offsets.
fn cts_series(ctts: &[(u32, i64)]) -> Vec<i64> {
    let total: usize = ctts.iter().map(|e| e.0 as usize).sum();
    let mut out = Vec::with_capacity(total);
    for &(count, v) in ctts {
        for _ in 0..count {
            out.push(v);
        }
    }
    out
}

/// Combine decode-order DTS and composition offsets into presentation timestamps.
fn pts_series(dts: &[i64], cts_offsets: &[i64]) -> Result<Vec<i64>, MediaError> {
    let len = dts.len().min(cts_offsets.len());
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        out.push(
            dts[i]
                .checked_add(cts_offsets[i])
                .ok_or_else(|| MediaError::malformed("ctts pts overflows i64"))?,
        );
    }
    Ok(out)
}

/// Parse `stsz`: uniform sample size or per-sample sizes.
/// `file_len` bounds the declared count: every real sample needs at
/// least one payload byte, so a table cannot name more samples than
/// the file holds.
fn parse_stsz(body: &[u8], file_len: usize) -> Result<Vec<u32>, MediaError> {
    if body.len() < 12 {
        return Err(MediaError::malformed("stsz shorter than header"));
    }
    let uniform = be_u32(body, 4)?;
    let count = be_u32(body, 8)? as usize;
    if count > file_len {
        return Err(MediaError::malformed(
            "stsz declares more samples than bytes in file",
        ));
    }
    if uniform != 0 {
        return Ok(vec![uniform; count]);
    }
    if body.len() < 12 + count * 4 {
        return Err(MediaError::malformed("stsz sample size list truncated"));
    }
    (0..count).map(|i| be_u32(body, 12 + i * 4)).collect()
}

/// Parse `stsc`: (first_chunk, samples_per_chunk, sample_description_index).
fn parse_stsc(body: &[u8]) -> Result<Vec<(u32, u32, u32)>, MediaError> {
    if body.len() < 8 {
        return Err(MediaError::malformed("stsc shorter than entry count"));
    }
    let count = be_u32(body, 4)? as usize;
    if body.len() < 8 + count * 12 {
        return Err(MediaError::malformed("stsc entry list truncated"));
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let at = 8 + i * 12;
        out.push((
            be_u32(body, at)?,
            be_u32(body, at + 4)?,
            be_u32(body, at + 8)?,
        ));
    }
    Ok(out)
}

/// Parse `stss`: sync sample indices.
fn parse_stss(body: &[u8]) -> Result<Vec<u32>, MediaError> {
    if body.len() < 8 {
        return Err(MediaError::malformed("stss shorter than entry count"));
    }
    let count = be_u32(body, 4)? as usize;
    if body.len() < 8 + count * 4 {
        return Err(MediaError::malformed("stss entry list truncated"));
    }
    (0..count).map(|i| be_u32(body, 8 + i * 4)).collect()
}

/// Parse `stco` (u32) / `co64` (u64) chunk offset tables.
fn parse_chunk_offsets(body: &[u8], wide: bool) -> Result<Vec<u64>, MediaError> {
    if body.len() < 8 {
        return Err(MediaError::malformed("stco/co64 shorter than entry count"));
    }
    let count = be_u32(body, 4)? as usize;
    let width = if wide { 8 } else { 4 };
    if body.len() < 8 + count * width {
        return Err(MediaError::malformed("stco/co64 offset list truncated"));
    }
    (0..count)
        .map(|i| {
            if wide {
                be_u64(body, 8 + i * 8)
            } else {
                Ok(u64::from(be_u32(body, 8 + i * 4)?))
            }
        })
        .collect()
}

/// Per-chunk sample layout: for each chunk, its sample-description
/// index and the byte ranges of its samples (as offsets into the file).
struct ChunkMap {
    /// `(file_offset, len, sd_index)` per sample in decode order.
    samples: Vec<(u64, u32, u32)>,
}

/// Expand `stsc` into a per-chunk (samples_per_chunk, sd_index) vector.
fn chunk_samples(stsc: &[(u32, u32, u32)], chunks: usize) -> Result<Vec<(u32, u32)>, MediaError> {
    if chunks == 0 && stsc.is_empty() {
        return Ok(Vec::new());
    }
    if stsc.is_empty() {
        return Err(MediaError::malformed("stsc has no entries"));
    }
    if stsc[0].0 != 1 {
        return Err(MediaError::malformed(
            "stsc first entry must start at chunk 1",
        ));
    }
    let mut out = Vec::with_capacity(chunks);
    for (i, &(first, spc, sd)) in stsc.iter().enumerate() {
        let next_first = stsc.get(i + 1).map(|e| e.0).unwrap_or(chunks as u32 + 1);
        if first == 0 || first as usize > chunks || next_first <= first || spc == 0 || sd == 0 {
            return Err(MediaError::malformed(
                "stsc first_chunk values are not ascending",
            ));
        }
        for _ in first..next_first.min(chunks as u32 + 1) {
            out.push((spc, sd));
        }
    }
    if out.len() != chunks {
        return Err(MediaError::malformed(
            "stsc does not cover all chunk offsets",
        ));
    }
    Ok(out)
}

/// Build the sample → file-offset map from the sample table.
fn append_chunk_samples(
    samples: &mut Vec<(u64, u32, u32)>,
    sizes: &[u32],
    idx: &mut usize,
    chunk_offset: u64,
    spc: u32,
    sd: u32,
) -> Result<(), MediaError> {
    let mut offset = chunk_offset;
    for _ in 0..spc {
        let Some(&size) = sizes.get(*idx) else {
            return Err(MediaError::malformed(
                "stsc declares more samples than stsz",
            ));
        };
        samples.push((offset, size, sd));
        offset = offset
            .checked_add(u64::from(size))
            .ok_or_else(|| MediaError::malformed("chunk offset overflows"))?;
        *idx += 1;
    }
    Ok(())
}

fn append_chunk_map_entry(
    samples: &mut Vec<(u64, u32, u32)>,
    sizes: &[u32],
    idx: &mut usize,
    chunk_offsets: &[u64],
    per_chunk: &[(u32, u32)],
    chunk_i: usize,
) -> Result<(), MediaError> {
    let &(spc, sd) = &per_chunk[chunk_i];
    append_chunk_samples(samples, sizes, idx, chunk_offsets[chunk_i], spc, sd)
}

fn finish_chunk_map(
    samples: Vec<(u64, u32, u32)>,
    idx: usize,
    sizes_len: usize,
) -> Result<ChunkMap, MediaError> {
    if idx != sizes_len {
        return Err(MediaError::malformed(
            "stsz declares more samples than stsc maps",
        ));
    }
    Ok(ChunkMap { samples })
}

fn build_chunk_map(table: &SampleTable) -> Result<ChunkMap, MediaError> {
    let per_chunk = chunk_samples(&table.stsc, table.chunk_offsets.len())?;
    let mut samples = Vec::with_capacity(table.sizes.len());
    let mut idx = 0usize;
    for chunk_i in 0..per_chunk.len() {
        append_chunk_map_entry(
            &mut samples,
            &table.sizes,
            &mut idx,
            &table.chunk_offsets,
            &per_chunk,
            chunk_i,
        )?;
    }
    finish_chunk_map(samples, idx, table.sizes.len())
}

fn audio_unavailable(
    kind: crate::decoder::UnavailableKind,
    detail: serde_json::Value,
) -> IntegrityObservation {
    let failure = crate::decoder::Unavailable {
        kind,
        reason: detail["reason"]
            .as_str()
            .expect("parser supplies reason")
            .into(),
    };
    IntegrityObservation::decode_unavailable("audio", &failure, detail)
}

/// Parse a sound sample entry body (fields after the 8-byte
/// size/format header): reserved(6)+dref(2)+version(2)+rev(2)+
/// vendor(4)+channels(2)+samplesize(2)+compressionid(2)+packetsize(2)+
/// samplerate(4). v1 adds 16 bytes, v2 a 36-byte structure carrying the
/// lpcm format flags. `ipcm`/`fpcm` entries carry a `pcmC` child box.
fn parse_sound_entry(body: &[u8], format: [u8; 4]) -> Result<SoundEntry, MediaError> {
    if body.len() < 28 {
        return Err(MediaError::malformed(
            "sound sample entry shorter than base fields",
        ));
    }
    let version = be_u16(body, 8)?;
    let mut entry = SoundEntry {
        format,
        channels: be_u16(body, 16)?,
        bits: be_u16(body, 18)?,
        sample_rate: be_u32(body, 24)? >> 16,
        lpcm_flags: None,
        pcmc: None,
    };
    let children_at = match version {
        0 => 28,
        1 => 44,
        2 => {
            if body.len() < 64 {
                return Err(MediaError::malformed(
                    "version-2 sound sample entry truncated",
                ));
            }
            let rate = be_f64(body, 32)?;
            if rate.is_finite() && rate >= 0.0 {
                entry.sample_rate = rate as u32;
            }
            entry.channels = be_u32(body, 40)? as u16; // numAudioChannels
            entry.bits = be_u32(body, 48)? as u16; // bitsPerChannel
            entry.lpcm_flags = Some(be_u32(body, 52)?);
            64
        }
        v => {
            return Err(MediaError::malformed(format!(
                "unsupported sound sample entry version {v}"
            )));
        }
    };
    // Child boxes (pcmC for ISO 23003-5 ipcm/fpcm, esds, wave, ...).
    if body.len() > children_at {
        for h in child_boxes(body, children_at, body.len(), "sound sample entry")? {
            if &h.tag == b"pcmC" {
                let b = &body[h.body_start..h.body_end];
                // ISO/IEC 23003-5 pcmC: FullBox header (4) +
                // format_flags (1) + PCM_sample_size (1) = 6 bytes.
                if b.len() >= 6 {
                    entry.pcmc = Some((b[4], b[5]));
                }
            }
        }
    }
    Ok(entry)
}

/// PCM byte layout derived from a sound sample entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PcmLayout {
    float: bool,
    signed: bool,
    big_endian: bool,
    bits: u16,
    channels: u16,
    sample_rate: u32,
}

/// CoreAudio lpcm flag bits (QT sound sample description v2
/// `formatSpecificFlags`, also used by `pcmC`-style layouts).
const LPCM_FLOAT: u32 = 1;
const LPCM_BIG_ENDIAN: u32 = 2;
const LPCM_SIGNED: u32 = 4;
const LPCM_PACKED: u32 = 8;
const LPCM_NON_INTERLEAVED: u32 = 32;

/// Classify a sound sample entry as decodable PCM. Returns `None` for
/// compressed or undecodable layouts — an observation, not an error.
fn pcm_layout(entry: &SoundEntry) -> Option<PcmLayout> {
    let base = |float, signed, big_endian, bits| {
        Some(PcmLayout {
            float,
            signed,
            big_endian,
            bits,
            channels: entry.channels,
            sample_rate: entry.sample_rate,
        })
    };
    match &entry.format {
        // QuickTime legacy PCM fourccs.
        b"sowt" => base(false, true, false, entry.bits),
        b"twos" => base(false, true, true, entry.bits),
        b"in24" => base(false, true, true, 24),
        b"in32" => base(false, true, true, 32),
        b"fl32" => base(true, true, true, 32),
        b"fl64" => base(true, true, true, 64),
        b"raw " => base(false, false, false, 8),
        // ISO/IEC 23003-5 uncompressed audio: pcmC carries layout.
        b"ipcm" => {
            // pcmC format_flags bit0: 1 = little-endian, 0 = big-endian.
            let (flags, size) = entry.pcmc?;
            base(false, true, flags & 1 == 0, u16::from(size))
        }
        b"fpcm" => {
            let (flags, size) = entry.pcmc?;
            base(true, true, flags & 1 == 0, u16::from(size))
        }
        b"lpcm" => {
            // Flags from a v2 entry; classic lpcm defaults to
            // big-endian signed packed integer.
            let f = entry
                .lpcm_flags
                .unwrap_or(LPCM_BIG_ENDIAN | LPCM_SIGNED | LPCM_PACKED);
            // Unpacked or non-interleaved lpcm needs repacking we do
            // not implement — record as undecodable, not malformed.
            if f & LPCM_PACKED == 0 || f & LPCM_NON_INTERLEAVED != 0 {
                return None;
            }
            base(
                f & LPCM_FLOAT != 0,
                f & LPCM_SIGNED != 0,
                f & LPCM_BIG_ENDIAN != 0,
                entry.bits,
            )
        }
        _ => None,
    }
}

fn pcm_sample_width_value(float: bool, bits: u16) -> Option<usize> {
    match (float, bits) {
        (true, 32) => Some(4),
        (true, 64) => Some(8),
        (false, 8) => Some(1),
        (false, 16) => Some(2),
        (false, 24) => Some(3),
        (false, 32) => Some(4),
        _ => None,
    }
}

fn pcm_supported_width(layout: &PcmLayout) -> Option<usize> {
    if layout.channels == 0 || layout.sample_rate == 0 {
        return None;
    }
    pcm_sample_width_value(layout.float, layout.bits)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PcmDecodeValidation {
    Accept { width: usize },
    UnsupportedWidth,
    MidSample,
    MidFrame,
}

fn pcm_decode_validation(
    float: bool,
    bits: u16,
    channels: u16,
    data_len: usize,
) -> PcmDecodeValidation {
    let Some(width) = pcm_sample_width_value(float, bits) else {
        return PcmDecodeValidation::UnsupportedWidth;
    };
    if !data_len.is_multiple_of(width) {
        return PcmDecodeValidation::MidSample;
    }
    if !data_len.is_multiple_of(width * usize::from(channels)) {
        return PcmDecodeValidation::MidFrame;
    }
    PcmDecodeValidation::Accept { width }
}

fn first_pcm_declaration(sound: &[SoundEntry]) -> Option<(usize, &SoundEntry, PcmLayout)> {
    sound
        .iter()
        .enumerate()
        .find_map(|(index, entry)| pcm_layout(entry).map(|layout| (index, entry, layout)))
}

/// Decode one fixed-width integer PCM sample to the same integer scale
/// that `decode_pcm_bytes` returns as `f64`.
fn decode_pcm_integer_sample(bytes: &[u8], signed: bool, big_endian: bool, bits: u16) -> f64 {
    let raw = if big_endian {
        bytes.iter().fold(0u64, |v, &b| (v << 8) | u64::from(b))
    } else {
        bytes
            .iter()
            .rev()
            .fold(0u64, |v, &b| (v << 8) | u64::from(b))
    };
    if signed {
        let shift = 64 - bits;
        ((raw << shift) as i64 >> shift) as f64
    } else {
        raw as f64 - (1u64 << (bits - 1)) as f64
    }
}

fn decode_pcm_f32_sample(bytes: [u8; 4], big_endian: bool) -> f64 {
    f64::from(if big_endian {
        f32::from_be_bytes(bytes)
    } else {
        f32::from_le_bytes(bytes)
    })
}

fn decode_pcm_f64_sample(bytes: [u8; 8], big_endian: bool) -> f64 {
    if big_endian {
        f64::from_be_bytes(bytes)
    } else {
        f64::from_le_bytes(bytes)
    }
}

/// Decode the sample at `sample_index` from an already validated PCM
/// stream. The caller guarantees that `sample_index` is inside the
/// `chunks_exact(width)` iteration of `data`.
fn decode_pcm_sample_at(layout: &PcmLayout, data: &[u8], sample_index: usize, width: usize) -> f64 {
    let start = sample_index * width;
    let sample = &data[start..start + width];
    if layout.float {
        if width == 4 {
            decode_pcm_f32_sample(sample.try_into().unwrap(), layout.big_endian)
        } else {
            decode_pcm_f64_sample(sample.try_into().unwrap(), layout.big_endian)
        }
    } else {
        decode_pcm_integer_sample(sample, layout.signed, layout.big_endian, layout.bits)
    }
}

/// Append one decoded stream sample while preserving the already
/// decoded prefix. The output length is the stream index of the new
/// sample.
fn append_decoded_pcm_sample(
    layout: &PcmLayout,
    data: &[u8],
    sample_index: usize,
    width: usize,
    samples: &mut Vec<f64>,
) {
    debug_assert_eq!(samples.len(), sample_index);
    let value = decode_pcm_sample_at(layout, data, sample_index, width);
    samples.push(value);
}

/// Decode raw PCM bytes to `f64` under `layout`, keeping
/// the WAV pre-normalization contract: unsigned input is offset to a
/// signed integer scale (u8 → −128..127 like WAV `PcmU8`; wider
/// unsigned input maps onto the signed format of the same width so
/// `format_scale` still normalizes correctly).
fn decode_pcm_bytes(
    layout: &PcmLayout,
    data: &[u8],
) -> Result<(Vec<f64>, SampleFormat), MediaError> {
    let width = match pcm_decode_validation(layout.float, layout.bits, layout.channels, data.len())
    {
        PcmDecodeValidation::Accept { width } => width,
        PcmDecodeValidation::UnsupportedWidth => {
            return Err(MediaError::input_unavailable(format!(
                "unsupported PCM width {}-bit float={}",
                layout.bits, layout.float
            )));
        }
        PcmDecodeValidation::MidSample => {
            return Err(MediaError::malformed("PCM sample data ends mid-sample"));
        }
        PcmDecodeValidation::MidFrame => {
            return Err(MediaError::malformed("PCM sample data ends mid-frame"));
        }
    };
    let sample_count = data.len() / width;
    let mut samples = Vec::with_capacity(sample_count);
    for sample_index in 0..sample_count {
        append_decoded_pcm_sample(layout, data, sample_index, width, &mut samples);
    }
    let format = match (layout.float, layout.signed, layout.bits) {
        (true, _, 32) => SampleFormat::Float32,
        (true, _, 64) => SampleFormat::Float64,
        // 8-bit unsigned keeps the WAV PcmU8 label; wider unsigned was
        // offset onto the signed scale above and reports as signed.
        (false, false, 8) => SampleFormat::PcmU8,
        (false, true, 8) => SampleFormat::PcmS8,
        (false, _, 16) => SampleFormat::PcmS16,
        (false, _, 24) => SampleFormat::PcmS24,
        (false, _, 32) => SampleFormat::PcmS32,
        _ => SampleFormat::Other,
    };
    Ok((samples, format))
}

/// Codec name for provenance, matching the WAV `pcm_*` convention.
fn pcm_codec_name(layout: &PcmLayout, format: SampleFormat) -> String {
    let endian = if layout.big_endian { "be" } else { "le" };
    match format {
        SampleFormat::PcmU8 => "pcm_u8".into(),
        SampleFormat::PcmS8 => "pcm_s8".into(),
        SampleFormat::Float32 => format!("pcm_f32{endian}"),
        SampleFormat::Float64 => format!("pcm_f64{endian}"),
        SampleFormat::PcmS16 => format!("pcm_s16{endian}"),
        SampleFormat::PcmS24 => format!("pcm_s24{endian}"),
        SampleFormat::PcmS32 => format!("pcm_s32{endian}"),
        SampleFormat::Other => format!("pcm_{}", layout.bits),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mp4SampleRangeError {
    OffsetOverflow,
    ExtendsPastEnd,
}

/// Validate one sample's byte range and map it to `usize` slice indices.
fn mp4_sample_byte_range(
    offset: u64,
    size: u32,
    data_len: usize,
) -> Result<std::ops::Range<usize>, Mp4SampleRangeError> {
    let end = offset
        .checked_add(u64::from(size))
        .ok_or(Mp4SampleRangeError::OffsetOverflow)?;
    let end = usize::try_from(end).map_err(|_| Mp4SampleRangeError::ExtendsPastEnd)?;
    if end > data_len {
        return Err(Mp4SampleRangeError::ExtendsPastEnd);
    }
    let start = usize::try_from(offset).map_err(|_| Mp4SampleRangeError::ExtendsPastEnd)?;
    Ok(start..end)
}

/// Apply one chunk-map entry to the extracted PCM byte stream.
/// Returns whether the entry belonged to the selected sample
/// description. Unselected entries are not range-checked or read.
fn append_mp4_sample_bytes(
    data: &[u8],
    out: &mut Vec<u8>,
    offset: u64,
    size: u32,
    sd: u32,
    sd_index: u32,
) -> Result<bool, MediaError> {
    if sd != sd_index {
        return Ok(false);
    }
    let range = mp4_sample_byte_range(offset, size, data.len()).map_err(|error| {
        MediaError::malformed(match error {
            Mp4SampleRangeError::OffsetOverflow => "sample offset overflows",
            Mp4SampleRangeError::ExtendsPastEnd => "sample extends past end of file",
        })
    })?;
    out.extend_from_slice(&data[range]);
    Ok(true)
}

/// Extract the bytes of every sample mapped to `sd_index`, in decode
/// order, concatenated — the PCM sample stream.
fn extract_sample_bytes(data: &[u8], map: &ChunkMap, sd_index: u32) -> Result<Vec<u8>, MediaError> {
    let mut out = Vec::new();
    for &(offset, size, sd) in &map.samples {
        append_mp4_sample_bytes(data, &mut out, offset, size, sd, sd_index)?;
    }
    Ok(out)
}

/// Parse one `trak`'s children into track facts + sample table.
struct ParsedTrak {
    track: Mp4Track,
    handler: [u8; 4],
    sound: Vec<SoundEntry>,
    /// `stsd` entry fourccs in declaration order.
    entry_formats: Vec<[u8; 4]>,
    table: SampleTable,
    has_table: bool,
}

fn parse_stsd(body: &[u8], trak: &mut ParsedTrak) -> Result<(), MediaError> {
    if body.len() < 8 {
        return Err(MediaError::malformed("stsd shorter than entry count"));
    }
    let count = be_u32(body, 4)? as usize;
    for h in child_boxes(body, 8, body.len(), "stsd")? {
        let ebody = &body[h.body_start..h.body_end];
        trak.entry_formats.push(h.tag);
        match &trak.handler {
            b"soun" => trak.sound.push(parse_sound_entry(ebody, h.tag)?),
            b"vide" if ebody.len() >= 28 => {
                // VisualSampleEntry: width/height at body offset 24/26.
                trak.track.video = Some(Mp4VideoInfo {
                    width: be_u16(ebody, 24)?,
                    height: be_u16(ebody, 26)?,
                });
            }
            _ => {}
        }
    }
    if trak.entry_formats.len() != count {
        return Err(MediaError::malformed(
            "stsd entry count does not match its boxes",
        ));
    }
    trak.track.codec = trak.entry_formats.first().map(fourcc_text);
    Ok(())
}

fn parse_stbl(
    data: &[u8],
    body_start: usize,
    body_end: usize,
    trak: &mut ParsedTrak,
    skipped: &mut Vec<String>,
) -> Result<(), MediaError> {
    let mut stsd_found = false;
    let mut stts = None;
    let mut ctts = None;
    let mut stss = None;
    let mut stsz = None;
    let mut stsc = None;
    let mut offsets = None;
    for h in child_boxes(data, body_start, body_end, "stbl")? {
        let b = &data[h.body_start..h.body_end];
        match &h.tag {
            b"stsd" => {
                stsd_found = true;
                parse_stsd(b, trak)?;
            }
            b"stts" => stts = Some(parse_run_table(b, false, "stts")?),
            b"ctts" => {
                let signed = b.first().copied() == Some(1);
                ctts = Some(parse_run_table(b, signed, "ctts")?);
            }
            b"stss" => stss = Some(parse_stss(b)?),
            b"stsz" => stsz = Some(parse_stsz(b, data.len())?),
            b"stsc" => stsc = Some(parse_stsc(b)?),
            b"stco" => offsets = Some(parse_chunk_offsets(b, false)?),
            b"co64" => offsets = Some(parse_chunk_offsets(b, true)?),
            other => skipped.push(format!("moov/trak/mdia/minf/stbl/{}", fourcc_text(other))),
        }
    }
    if !stsd_found {
        return Err(MediaError::malformed("stbl is missing stsd"));
    }
    trak.track.sync_samples = stss;
    // The locating tables are all-or-nothing: any one without the
    // others means samples cannot be addressed — structural corruption.
    let have = [
        stts.is_some(),
        stsz.is_some(),
        stsc.is_some(),
        offsets.is_some(),
    ];
    if have.iter().any(|h| *h) && have.iter().any(|h| !*h) {
        return Err(MediaError::malformed(
            "incomplete sample table (stts/stsz/stsc/stco must appear together)",
        ));
    }
    if let (Some(stts), Some(stsz), Some(stsc), Some(offsets)) = (stts, stsz, stsc, offsets) {
        // Run tables expand before use; a declared total above the
        // file length can only come from a corrupt box.
        let declared: u64 = stts.iter().map(|e| u64::from(e.0)).sum();
        let declared_cts: u64 = ctts
            .as_ref()
            .map_or(0, |c| c.iter().map(|e| u64::from(e.0)).sum());
        if declared > data.len() as u64 || declared_cts > data.len() as u64 {
            return Err(MediaError::malformed(
                "stts/ctts declares more samples than bytes in file",
            ));
        }
        let table = SampleTable {
            dts: dts_series(&stts)?,
            cts_offsets: ctts.map(|c| cts_series(&c)),
            sizes: stsz,
            chunk_offsets: offsets,
            stsc,
        };
        if table.dts.len() != table.sizes.len() {
            return Err(MediaError::malformed(
                "stts sample count does not match stsz",
            ));
        }
        if table
            .cts_offsets
            .as_ref()
            .is_some_and(|cts| cts.len() != table.sizes.len())
        {
            return Err(MediaError::malformed(
                "ctts sample count does not match stsz",
            ));
        }
        if let Some(sync) = &trak.track.sync_samples {
            let n = table.sizes.len() as u32;
            if sync.iter().any(|&i| i == 0 || i > n) {
                return Err(MediaError::malformed("stss index outside sample range"));
            }
        }
        // サンプル参照は codec 能力と無関係なコンテナ構造の責務。
        // probe/direct decode とも同じ境界で拒否する。
        let map = build_chunk_map(&table)?;
        let mut total = 0u64;
        for &(offset, size, sd) in &map.samples {
            // codec 能力に依らず、破損テーブルによる過大な出力を拒否する。
            total = total
                .checked_add(u64::from(size))
                .ok_or_else(|| MediaError::malformed("sample byte total overflows"))?;
            if total > data.len() as u64 {
                return Err(MediaError::malformed(
                    "declared sample bytes exceed file length",
                ));
            }
            if sd as usize > trak.entry_formats.len() {
                return Err(MediaError::malformed(
                    "stsc sample description index outside stsd",
                ));
            }
            if offset
                .checked_add(u64::from(size))
                .is_none_or(|end| end > data.len() as u64)
            {
                return Err(MediaError::malformed("sample extends past end of file"));
            }
        }
        trak.track.sample_count = table.sizes.len() as u64;
        trak.table = table;
        trak.has_table = true;
    }
    Ok(())
}

fn parse_trak(
    data: &[u8],
    body_start: usize,
    body_end: usize,
    track_index: u32,
    skipped: &mut Vec<String>,
) -> Result<ParsedTrak, MediaError> {
    let mut trak = ParsedTrak {
        track: Mp4Track {
            track_index,
            track_id: None,
            handler: String::new(),
            codec: None,
            timescale: 0,
            duration_ticks: 0,
            language: "und".into(),
            movie_duration_ticks: None,
            sample_count: 0,
            sync_samples: None,
            has_edit_list: false,
            edit_media_time_ticks: None,
            edit_list: None,
            audio: None,
            video: None,
        },
        handler: [0; 4],
        sound: Vec::new(),
        entry_formats: Vec::new(),
        table: SampleTable::default(),
        has_table: false,
    };
    let mut mdhd_seen = false;
    let mut hdlr_seen = false;
    let mut stbl_seen = false;
    for h in child_boxes(data, body_start, body_end, "trak")? {
        match &h.tag {
            b"tkhd" => {
                let (id, dur) = parse_tkhd(&data[h.body_start..h.body_end])?;
                trak.track.track_id = Some(id);
                trak.track.movie_duration_ticks = Some(dur);
            }
            b"edts" => {
                // Edit lists are recorded, not interpreted.
                for c in child_boxes(data, h.body_start, h.body_end, "edts")? {
                    if &c.tag == b"elst" {
                        let (version, entries) = parse_elst(&data[c.body_start..c.body_end])?;
                        trak.track.has_edit_list = true;
                        trak.track.edit_media_time_ticks = entries
                            .iter()
                            .map(|entry| entry.media_time_ticks)
                            .find(|media_time| *media_time >= 0)
                            .map(|media_time| media_time as u64);
                        trak.track.edit_list = Some(Mp4EditList {
                            version,
                            movie_timescale: None,
                            media_timescale: 0,
                            entries,
                        });
                    } else {
                        skipped.push(format!("moov/trak/edts/{}", fourcc_text(&c.tag)));
                    }
                }
            }
            b"mdia" => {
                // Two passes: hdlr may legally follow minf, and stsd
                // parsing needs the handler type.
                let mdia_boxes = child_boxes(data, h.body_start, h.body_end, "mdia")?;
                for m in &mdia_boxes {
                    match &m.tag {
                        b"mdhd" => {
                            let (ts, dur, lang) = parse_mdhd(&data[m.body_start..m.body_end])?;
                            trak.track.timescale = ts;
                            trak.track.duration_ticks = dur;
                            trak.track.language = lang;
                            mdhd_seen = true;
                        }
                        b"hdlr" => {
                            trak.handler = parse_hdlr(&data[m.body_start..m.body_end])?;
                            trak.track.handler = fourcc_text(&trak.handler);
                            hdlr_seen = true;
                        }
                        _ => {}
                    }
                }
                for m in &mdia_boxes {
                    match &m.tag {
                        b"mdhd" | b"hdlr" => {}
                        b"minf" => {
                            for f in child_boxes(data, m.body_start, m.body_end, "minf")? {
                                if &f.tag == b"stbl" {
                                    stbl_seen = true;
                                    parse_stbl(data, f.body_start, f.body_end, &mut trak, skipped)?;
                                } else {
                                    skipped.push(format!(
                                        "moov/trak/mdia/minf/{}",
                                        fourcc_text(&f.tag)
                                    ));
                                }
                            }
                        }
                        other => skipped.push(format!("moov/trak/mdia/{}", fourcc_text(other))),
                    }
                }
            }
            other => skipped.push(format!("moov/trak/{}", fourcc_text(other))),
        }
    }
    if !mdhd_seen {
        return Err(MediaError::malformed("trak mdia is missing mdhd"));
    }
    if !hdlr_seen {
        return Err(MediaError::malformed("trak mdia is missing hdlr"));
    }
    if !stbl_seen {
        return Err(MediaError::malformed("trak minf is missing stbl"));
    }
    if let Some(edit_list) = &mut trak.track.edit_list {
        edit_list.media_timescale = trak.track.timescale;
    }
    if let Some(sound) = trak.sound.first() {
        trak.track.audio = Some(Mp4SoundInfo {
            channels: sound.channels,
            bits_per_sample: sound.bits,
            sample_rate: sound.sample_rate,
        });
    }
    Ok(trak)
}

/// Decode an ISO-BMFF / MP4 input: container facts, per-track sample
/// timing, and PCM from the first PCM-decodable `soun` entry.
///
/// Compressed audio is not a failure: `audio` is `None` and each
/// undecodable `soun` track contributes a `decode/input unavailable`
/// integrity observation. Structural corruption stays `Malformed`;
/// fragmented MP4 is `InputUnavailable` (explicitly unsupported).
pub fn decode_mp4(data: &[u8]) -> Result<Mp4Media, MediaError> {
    parse_mp4(data, true)
}

pub(crate) fn probe_mp4(data: &[u8]) -> Result<Mp4Media, MediaError> {
    parse_mp4(data, false)
}

fn parse_mp4(data: &[u8], extract_pcm: bool) -> Result<Mp4Media, MediaError> {
    if data.len() < 8 || &data[4..8] != b"ftyp" {
        return Err(MediaError::input_unavailable(
            "not an ISO-BMFF file (no leading ftyp box)",
        ));
    }
    let mut brands = None;
    let mut movie = None;
    let mut traks = Vec::new();
    let mut skipped = Vec::new();
    let mut moov_seen = false;
    let mut at = 0usize;
    loop {
        match mp4_scan_position(at as u64, data.len() as u64) {
            Mp4ScanPosition::Terminal(Mp4ScanTerminal::Complete) => break,
            Mp4ScanPosition::Terminal(Mp4ScanTerminal::TrailingBytes) => {
                return Err(mp4_truncated_box_header_error("file"));
            }
            Mp4ScanPosition::HeaderAvailable => {}
        }
        let h = box_header(data, at, data.len(), "file")?;
        at = h.next_offset;
        match &h.tag {
            b"ftyp" => {
                if brands.is_some() {
                    return Err(MediaError::malformed("duplicate ftyp box"));
                }
                brands = Some(parse_ftyp(&data[h.body_start..h.body_end])?);
            }
            b"moof" | b"mfra" | b"styp" => {
                return Err(MediaError::input_unavailable(
                    "fragmented MP4 is not supported",
                ));
            }
            b"moov" => {
                if moov_seen {
                    return Err(MediaError::malformed("duplicate moov box"));
                }
                moov_seen = true;
                for c in child_boxes(data, h.body_start, h.body_end, "moov")? {
                    match &c.tag {
                        b"mvhd" => {
                            let (ts, dur) = parse_mvhd(&data[c.body_start..c.body_end])?;
                            movie = Some((ts, dur));
                        }
                        b"trak" => traks.push(parse_trak(
                            data,
                            c.body_start,
                            c.body_end,
                            traks.len() as u32,
                            &mut skipped,
                        )?),
                        other => skipped.push(format!("moov/{}", fourcc_text(other))),
                    }
                }
            }
            // Media data, padding, and anything else: not interpreted.
            other => skipped.push(fourcc_text(other)),
        }
    }
    if !moov_seen {
        return Err(MediaError::malformed("missing moov box"));
    }
    if traks.is_empty() {
        return Err(MediaError::malformed("moov has no trak boxes"));
    }
    let brands = brands.ok_or_else(|| MediaError::malformed("missing ftyp box"))?;

    // Timing: decode-order DTS is the observed series; ctts-derived
    // PTS is sorted into presentation order under its own label so a
    // B-frame reorder never reaches observe_timing's monotonicity
    // contract.
    let mut timing = Vec::new();
    for trak in &traks {
        let clock = match &trak.handler {
            b"soun" => ClockKind::Audio,
            b"vide" => ClockKind::Video,
            _ => continue,
        };
        if !trak.has_table {
            continue;
        }
        let dts = &trak.table.dts;
        timing.push(StreamTiming {
            stream: trak.track.track_index,
            stream_type: trak.track.handler.clone(),
            timestamp_origin: TimestampOrigin::SampleTable,
            start_tick: 0,
            stream_timestamps: dts.clone(),
            observation: observe_timing(clock, u64::from(trak.track.timescale), dts, None),
        });
        if let Some(offsets) = &trak.table.cts_offsets {
            let mut pts = pts_series(dts, offsets)?;
            pts.sort_unstable();
            timing.push(StreamTiming {
                stream: trak.track.track_index,
                stream_type: trak.track.handler.clone(),
                timestamp_origin: TimestampOrigin::SampleTablePts,
                start_tick: 0,
                stream_timestamps: pts.clone(),
                observation: observe_timing(clock, u64::from(trak.track.timescale), &pts, None),
            });
        }
    }

    // PCM extraction: the first PCM-decodable soun sample entry wins
    // (matching AVI's first-auds rule). Undecodable soun entries are
    // integrity observations, never stage failures.
    let pcm_tracks = traks
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            first_pcm_declaration(&t.sound)
                .is_some_and(|(_, _, layout)| pcm_supported_width(&layout).is_some())
        })
        .map(|(i, _)| i as u32)
        .collect();
    let packet_lengths = traks.iter().map(|t| t.table.sizes.clone()).collect();
    let mut audio_stream = None;
    let mut audio = None;
    let mut integrity = Vec::new();
    for (ti, trak) in traks.iter().enumerate() {
        if &trak.handler != b"soun" || !extract_pcm {
            continue;
        }
        if audio.is_some() {
            // Later soun tracks stay metadata+timing only, but the
            // fact they were not decoded is still an observation so
            // every undecoded entry leaves a record.
            if !trak.sound.is_empty() {
                integrity.push(audio_unavailable(crate::decoder::UnavailableKind::Capability, serde_json::json!({
                        "track_index": ti as u32,
                        "handler": "soun",
                        "reason": "secondary soun track; first PCM-decodable track already selected",
                    })));
            }
            continue;
        }
        let chosen = first_pcm_declaration(&trak.sound)
            .map(|(index, entry, layout)| (index as u32 + 1, entry, layout));
        let Some((sd_index, entry, layout)) = chosen else {
            let codec = trak
                .entry_formats
                .first()
                .map(fourcc_text)
                .unwrap_or_default();
            integrity.push(audio_unavailable(
                crate::decoder::UnavailableKind::Capability,
                serde_json::json!({
                    "track_index": ti as u32,
                    "handler": "soun",
                    "codec": codec,
                    "reason": "compressed or unsupported audio codec is not decoded",
                }),
            ));
            continue;
        };
        if !trak.has_table {
            // PCM entry but nothing to extract — an observation, not
            // corruption (an empty track is legal).
            integrity.push(audio_unavailable(
                crate::decoder::UnavailableKind::Capability,
                serde_json::json!({
                    "track_index": ti as u32,
                    "handler": "soun",
                    "codec": fourcc_text(&entry.format),
                    "reason": "PCM sample entry has no sample table",
                }),
            ));
            continue;
        }
        if layout.channels == 0 || layout.sample_rate == 0 {
            integrity.push(audio_unavailable(
                crate::decoder::UnavailableKind::Malformed,
                serde_json::json!({
                    "track_index": ti as u32,
                    "handler": "soun",
                    "codec": fourcc_text(&entry.format),
                    "reason": "PCM entry declares zero channels or sample rate",
                }),
            ));
            continue;
        }
        // A decodable layout can still fail at the data layer
        // (unsupported width, mid-sample truncation): that is a
        // decode/input observation, while structural table corruption
        // stays Malformed — the same boundary as compressed tracks.
        let map = build_chunk_map(&trak.table)?;
        let bytes = extract_sample_bytes(data, &map, sd_index)?;
        let extracted = decode_pcm_bytes(&layout, &bytes);
        match extracted {
            Ok((samples, sample_format)) => {
                audio_stream = Some(ti as u32);
                audio = Some(DecodedAudio {
                    samples,
                    channels: layout.channels,
                    sample_rate: layout.sample_rate,
                    bits_per_sample: layout.bits.max(entry.bits),
                    sample_format,
                    codec: pcm_codec_name(&layout, sample_format),
                });
            }
            Err(error) => {
                integrity.push(IntegrityObservation::decode_unavailable(
                    "audio",
                    &crate::decoder::Unavailable::from_error(&error),
                    serde_json::json!({
                        "track_index": ti as u32,
                        "handler": "soun",
                        "codec": fourcc_text(&entry.format),
                    }),
                ));
            }
        }
    }

    let movie_timescale = movie.map(|m| m.0);
    let tracks: Vec<Mp4Track> = traks
        .into_iter()
        .map(|t| {
            let mut track = t.track;
            if let Some(edit_list) = &mut track.edit_list {
                edit_list.movie_timescale = movie_timescale;
            }
            track
        })
        .collect();
    Ok(Mp4Media {
        pcm_tracks,
        audio_stream,
        packet_lengths,
        facts: Mp4Facts {
            brands,
            movie_timescale: movie.map(|m| m.0),
            movie_duration_ticks: movie.map(|m| m.1),
            tracks,
            skipped_boxes: skipped,
        },
        audio,
        timing,
        integrity,
    })
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn expected_total_size(at: u64, limit: u64, size32: u32, largesize: u64) -> Option<u64> {
        if !mp4_box_base_header_available(at, limit) {
            return None;
        }
        match size32 {
            0 => Some(limit - at),
            1 => {
                if !mp4_box_large_header_available(at, limit) || largesize < 16 {
                    None
                } else {
                    Some(largesize)
                }
            }
            s if s < 8 => None,
            s => Some(u64::from(s)),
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
            error: Mp4BoxBoundaryError,
        },
        NeedsMore {
            valid_steps: u8,
            next_offset: u64,
        },
    }

    fn expected_scan_position(offset: u64, end: u64) -> Mp4ScanPosition {
        if offset == end {
            return Mp4ScanPosition::Terminal(Mp4ScanTerminal::Complete);
        }
        if offset > end || end - offset < 8 {
            return Mp4ScanPosition::Terminal(Mp4ScanTerminal::TrailingBytes);
        }
        Mp4ScanPosition::HeaderAvailable
    }

    fn scan_model(
        start: u64,
        end: u64,
        sizes32: [u32; 4],
        largesizes: [u64; 4],
    ) -> ScanModelOutcome {
        let mut offset = start;
        let mut valid_steps = 0u8;
        for index in 0..4 {
            assert!(offset <= end);
            let position = mp4_scan_position(offset, end);
            assert_eq!(position, expected_scan_position(offset, end));
            match position {
                Mp4ScanPosition::Terminal(Mp4ScanTerminal::Complete) => {
                    return ScanModelOutcome::Complete {
                        valid_steps,
                        final_offset: offset,
                    };
                }
                Mp4ScanPosition::Terminal(Mp4ScanTerminal::TrailingBytes) => {
                    return ScanModelOutcome::TrailingBytes {
                        valid_steps,
                        final_offset: offset,
                    };
                }
                Mp4ScanPosition::HeaderAvailable => {}
            }

            match mp4_box_boundary_step(offset, end, sizes32[index], largesizes[index]) {
                Mp4BoxBoundaryStep::Advance(advance) => {
                    let next_offset = mp4_box_scan_next_offset(advance);
                    assert_eq!(next_offset, advance.body_end);
                    assert!(advance.body_start <= advance.body_end);
                    assert!(advance.body_end <= end);
                    assert!(next_offset > offset);
                    assert!(
                        next_offset
                            .checked_sub(offset)
                            .is_some_and(|progress| progress >= 8)
                    );
                    assert!(next_offset <= end);
                    let remaining_before = end - offset;
                    assert!(
                        end.checked_sub(next_offset)
                            .is_some_and(|remaining| remaining < remaining_before)
                    );
                    offset = next_offset;
                    valid_steps += 1;
                }
                Mp4BoxBoundaryStep::Invalid(error) => {
                    return ScanModelOutcome::Invalid { valid_steps, error };
                }
            }
        }
        ScanModelOutcome::NeedsMore {
            valid_steps,
            next_offset: offset,
        }
    }

    #[kani::proof]
    fn mp4_box_header_step_exact() {
        let at: u64 = kani::any();
        let limit: u64 = kani::any();
        let size32: u32 = kani::any();
        let largesize: u64 = kani::any();
        let step = mp4_box_boundary_step(at, limit, size32, largesize);

        let base_available = mp4_box_base_header_available(at, limit);
        let large_available =
            base_available && size32 == 1 && mp4_box_large_header_available(at, limit);
        let truncated_large = base_available && size32 == 1 && !large_available;
        let large_too_small = large_available && largesize < 16;
        let size_too_small = base_available && size32 != 0 && size32 != 1 && size32 < 8;
        let form_valid = base_available && !truncated_large && !large_too_small && !size_too_small;
        let total_size = expected_total_size(at, limit, size32, largesize);
        let end_expected = if form_valid {
            total_size.and_then(|total| at.checked_add(total))
        } else {
            None
        };
        let valid_expected = form_valid && end_expected.is_some_and(|end| end <= limit);

        assert_eq!(
            matches!(step, Mp4BoxBoundaryStep::Advance(_)),
            valid_expected
        );
        assert_eq!(
            matches!(step, Mp4BoxBoundaryStep::Invalid(_)),
            !valid_expected
        );

        match step {
            Mp4BoxBoundaryStep::Advance(plan) => {
                let header_len = u64::from(size32 == 1) * 8 + 8;
                assert!(form_valid);
                assert_eq!(plan.header_len, header_len);
                assert_eq!(plan.body_start, at + header_len);
                assert_eq!(plan.body_end, end_expected.unwrap());
                assert_eq!(
                    plan.body_end - plan.body_start,
                    total_size.unwrap() - header_len
                );
                assert!(plan.body_start <= plan.body_end);
                assert!(plan.body_end <= limit);
                assert!(plan.body_end > at);
                assert!(plan.body_end - at >= header_len);
                assert!(limit - plan.body_end < limit - at);
                if size32 == 0 {
                    assert_eq!(plan.body_end, limit);
                }
                if size32 == 1 {
                    assert_eq!(plan.body_end, at + largesize);
                }
                if size32 >= 8 {
                    assert_eq!(plan.body_end, at + u64::from(size32));
                }
            }
            Mp4BoxBoundaryStep::Invalid(error) => {
                let size_overflow = form_valid && end_expected.is_none();
                let extends_past_end = form_valid && end_expected.is_some_and(|end| end > limit);
                assert_eq!(
                    error == Mp4BoxBoundaryError::TruncatedHeader,
                    !base_available
                );
                assert_eq!(
                    error == Mp4BoxBoundaryError::TruncatedLargeSizeHeader,
                    truncated_large
                );
                assert_eq!(
                    error == Mp4BoxBoundaryError::LargeSizeSmallerThanHeader,
                    large_too_small
                );
                assert_eq!(
                    error == Mp4BoxBoundaryError::SizeSmallerThanHeader,
                    size_too_small
                );
                assert_eq!(error == Mp4BoxBoundaryError::SizeOverflow, size_overflow);
                assert_eq!(
                    error == Mp4BoxBoundaryError::ExtendsPastEnd,
                    extends_past_end
                );
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(6)]
    fn mp4_box_scan_progress_bounded_exact() {
        let start: u64 = kani::any();
        let end: u64 = kani::any();
        kani::assume(start <= end);
        let sizes32: [u32; 4] = [kani::any(), kani::any(), kani::any(), kani::any()];
        let largesizes: [u64; 4] = [kani::any(), kani::any(), kani::any(), kani::any()];
        let outcome = scan_model(start, end, sizes32, largesizes);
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
                assert_eq!(final_offset, end);
                if start == end {
                    assert_eq!(valid_steps, 0);
                    assert_eq!(final_offset, start);
                }
            }
            ScanModelOutcome::TrailingBytes {
                valid_steps,
                final_offset,
            } => {
                assert!(valid_steps <= 3);
                assert!(final_offset < end);
                let remaining = end - final_offset;
                assert!(remaining > 0 && remaining < 8);
            }
            ScanModelOutcome::Invalid { valid_steps, error } => {
                assert!(valid_steps <= 3);
                assert!(matches!(
                    error,
                    Mp4BoxBoundaryError::TruncatedHeader
                        | Mp4BoxBoundaryError::TruncatedLargeSizeHeader
                        | Mp4BoxBoundaryError::LargeSizeSmallerThanHeader
                        | Mp4BoxBoundaryError::SizeSmallerThanHeader
                        | Mp4BoxBoundaryError::SizeOverflow
                        | Mp4BoxBoundaryError::ExtendsPastEnd
                ));
            }
            ScanModelOutcome::NeedsMore { .. } => {
                unreachable!("small scan bound excludes scans with four valid boxes")
            }
        }
    }

    fn wide_sum_fits_i64(x: i128) -> bool {
        x >= i128::from(i64::MIN) && x <= i128::from(i64::MAX)
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn mp4_stts_dts_series_finite_shape_exact() {
        let deltas: [i64; 4] = kani::any();
        let stts = vec![
            (0, deltas[0]),
            (2, deltas[1]),
            (1, deltas[2]),
            (3, deltas[3]),
        ];
        let actual = dts_series(&stts);

        let c1 = i128::from(deltas[1]);
        let c2 = c1 + i128::from(deltas[1]);
        let c3 = c2 + i128::from(deltas[2]);
        let c4 = c3 + i128::from(deltas[3]);
        let c5 = c4 + i128::from(deltas[3]);
        let c6 = c5 + i128::from(deltas[3]);
        let checkpoints = [c1, c2, c3, c4, c5, c6];
        let accept = checkpoints.iter().all(|&c| wide_sum_fits_i64(c));
        assert_eq!(actual.is_ok(), accept);
        assert_eq!(actual.is_err(), !accept);
        if let Ok(series) = actual {
            let expected = [0, c1 as i64, c2 as i64, c3 as i64, c4 as i64, c5 as i64];
            assert_eq!(series.len(), expected.len());
            for i in 0..expected.len() {
                assert_eq!(series[i], expected[i]);
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn mp4_ctts_cts_series_finite_shape_exact() {
        let values: [i64; 4] = kani::any();
        let ctts = vec![
            (0, values[0]),
            (2, values[1]),
            (1, values[2]),
            (3, values[3]),
        ];
        let actual = cts_series(&ctts);
        let expected = [
            values[1], values[1], values[2], values[3], values[3], values[3],
        ];
        assert_eq!(actual.len(), expected.len());
        for i in 0..expected.len() {
            assert_eq!(actual[i], expected[i]);
        }
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn mp4_sample_table_pts_series_finite_shape_exact() {
        let dts: [i64; 3] = kani::any();
        let cts: [i64; 3] = kani::any();
        let actual = pts_series(&dts, &cts);

        let sums = [
            i128::from(dts[0]) + i128::from(cts[0]),
            i128::from(dts[1]) + i128::from(cts[1]),
            i128::from(dts[2]) + i128::from(cts[2]),
        ];
        let accept = sums.iter().all(|&s| wide_sum_fits_i64(s));
        assert_eq!(actual.is_ok(), accept);
        assert_eq!(actual.is_err(), !accept);
        if let Ok(series) = actual {
            assert_eq!(series.len(), sums.len());
            for i in 0..sums.len() {
                assert_eq!(series[i], sums[i] as i64);
            }
        }
    }

    const CHUNK_MAP_MAX_CHUNKS: usize = 3;
    const CHUNK_MAP_MAX_SAMPLES: usize = 4;
    const CHUNK_MAP_MAX_SAMPLES_PER_CHUNK_PROOF: usize = 2;

    fn symbolic_stsc_entry() -> (u32, u32, u32) {
        (
            u32::from(kani::any::<u8>() % 6),
            u32::from(kani::any::<u8>() % 5),
            u32::from(kani::any::<u8>() % 3),
        )
    }

    fn expected_stsc_valid_len1(chunks: usize, entry: (u32, u32, u32)) -> bool {
        chunks > 0 && entry.0 == 1 && entry.1 != 0 && entry.2 != 0
    }

    fn expected_stsc_valid_len2(
        chunks: usize,
        first: (u32, u32, u32),
        second: (u32, u32, u32),
    ) -> bool {
        chunks > 0
            && first.0 == 1
            && first.1 != 0
            && first.2 != 0
            && second.0 > first.0
            && second.0 as usize <= chunks
            && second.1 != 0
            && second.2 != 0
    }

    fn expected_len2_assignment(
        first: (u32, u32, u32),
        second: (u32, u32, u32),
        first_chunk: usize,
    ) -> (u32, u32) {
        if first_chunk >= second.0 as usize {
            (second.1, second.2)
        } else {
            (first.1, first.2)
        }
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn mp4_stsc_chunk_samples_len0_bounded_exact() {
        for chunks in 0..=CHUNK_MAP_MAX_CHUNKS {
            let actual = chunk_samples(&[], chunks);
            assert_eq!(actual.is_ok(), chunks == 0);
            assert_eq!(actual.is_err(), chunks != 0);
            if let Ok(per_chunk) = actual {
                assert!(per_chunk.is_empty());
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn mp4_stsc_chunk_samples_len1_bounded_exact() {
        let entry = symbolic_stsc_entry();
        let stsc = vec![entry];
        for chunks in 0..=CHUNK_MAP_MAX_CHUNKS {
            let actual = chunk_samples(&stsc, chunks);
            let valid = expected_stsc_valid_len1(chunks, entry);
            assert_eq!(actual.is_ok(), valid);
            assert_eq!(actual.is_err(), !valid);
            if let Ok(per_chunk) = actual {
                assert_eq!(per_chunk.len(), chunks);
                for chunk_i in 0..chunks {
                    assert_eq!(per_chunk[chunk_i], (entry.1, entry.2));
                }
            }
        }
    }

    fn verify_len2_chunks<const CHUNKS: usize>() {
        let first = symbolic_stsc_entry();
        let second = symbolic_stsc_entry();
        let stsc = vec![first, second];
        let actual = chunk_samples(&stsc, CHUNKS);
        let valid = expected_stsc_valid_len2(CHUNKS, first, second);
        assert_eq!(actual.is_ok(), valid);
        assert_eq!(actual.is_err(), !valid);
        if let Ok(per_chunk) = actual {
            assert_eq!(per_chunk.len(), CHUNKS);
            for chunk_i in 0..CHUNKS {
                assert_eq!(
                    per_chunk[chunk_i],
                    expected_len2_assignment(first, second, chunk_i + 1)
                );
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(3)]
    fn mp4_stsc_chunk_samples_len2_chunks0_bounded_exact() {
        verify_len2_chunks::<0>();
    }

    #[kani::proof]
    #[kani::unwind(3)]
    fn mp4_stsc_chunk_samples_len2_chunks1_bounded_exact() {
        verify_len2_chunks::<1>();
    }

    #[kani::proof]
    #[kani::unwind(3)]
    fn mp4_stsc_chunk_samples_len2_chunks2_bounded_exact() {
        verify_len2_chunks::<2>();
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn mp4_stsc_chunk_samples_len2_chunks3_bounded_exact() {
        verify_len2_chunks::<3>();
    }

    #[kani::proof]
    #[kani::unwind(6)]
    fn mp4_stsc_chunk_samples_len3_fixed_shape_exact() {
        let sd: [u32; 3] = kani::any();
        let stsc = vec![(1, 1, sd[0]), (2, 2, sd[1]), (3, 1, sd[2])];
        let actual = chunk_samples(&stsc, 4);
        let valid = sd.iter().all(|&sd_index| sd_index != 0);
        assert_eq!(actual.is_ok(), valid);
        assert_eq!(actual.is_err(), !valid);
        if let Ok(per_chunk) = actual {
            let expected = [(1, sd[0]), (2, sd[1]), (1, sd[2]), (1, sd[2])];
            assert_eq!(per_chunk.len(), expected.len());
            for i in 0..expected.len() {
                assert_eq!(per_chunk[i], expected[i]);
            }
        }
    }

    fn append_test_sizes<const LEN: usize>(storage: [u32; 2]) -> Vec<u32> {
        let mut sizes = Vec::new();
        if LEN >= 1 {
            sizes.push(storage[0]);
        }
        if LEN >= 2 {
            sizes.push(storage[1]);
        }
        sizes
    }

    fn symbolic_append_input() -> (u64, [u32; 2], u32) {
        (
            kani::any(),
            kani::any(),
            1 + u32::from(kani::any::<u8>() % 2),
        )
    }

    #[kani::proof]
    #[kani::unwind(2)]
    fn mp4_chunk_map_helper_spc1_len0_reject_bounded_exact() {
        let (offset, storage, sd) = symbolic_append_input();
        let sizes = append_test_sizes::<0>(storage);
        let mut samples = Vec::new();
        let mut idx = 0usize;
        let actual = append_chunk_samples(&mut samples, &sizes, &mut idx, offset, 1, sd);
        assert!(actual.is_err());
        assert_eq!(idx, 0);
        assert!(samples.is_empty());
    }

    #[kani::proof]
    #[kani::unwind(2)]
    fn mp4_chunk_map_helper_spc1_len1_bounded_exact() {
        let (offset, storage, sd) = symbolic_append_input();
        let sizes = append_test_sizes::<1>(storage);
        let mut samples = Vec::new();
        let mut idx = 0usize;
        let actual = append_chunk_samples(&mut samples, &sizes, &mut idx, offset, 1, sd);
        let after = u128::from(offset) + u128::from(storage[0]);
        let overflow = after > u128::from(u64::MAX);
        assert_eq!(actual.is_ok(), !overflow);
        assert_eq!(actual.is_err(), overflow);
        assert_eq!(samples.len(), 1);
        assert_eq!(samples[0], (offset, storage[0], sd));
        assert_eq!(idx, if overflow { 0 } else { 1 });
    }

    #[kani::proof]
    #[kani::unwind(3)]
    fn mp4_chunk_map_helper_spc2_len1_reject_bounded_exact() {
        let (offset, storage, sd) = symbolic_append_input();
        let sizes = append_test_sizes::<1>(storage);
        let mut samples = Vec::new();
        let mut idx = 0usize;
        let actual = append_chunk_samples(&mut samples, &sizes, &mut idx, offset, 2, sd);
        let after = u128::from(offset) + u128::from(storage[0]);
        let overflow = after > u128::from(u64::MAX);
        assert!(actual.is_err());
        assert_eq!(samples.len(), 1);
        assert_eq!(samples[0], (offset, storage[0], sd));
        assert_eq!(idx, if overflow { 0 } else { 1 });
    }

    #[kani::proof]
    #[kani::unwind(3)]
    fn mp4_chunk_map_helper_spc2_len2_bounded_exact() {
        let (offset, storage, sd) = symbolic_append_input();
        let sizes = append_test_sizes::<2>(storage);
        let mut samples = Vec::new();
        let mut idx = 0usize;
        let actual = append_chunk_samples(&mut samples, &sizes, &mut idx, offset, 2, sd);
        let after1 = u128::from(offset) + u128::from(storage[0]);
        let overflow1 = after1 > u128::from(u64::MAX);
        let midpoint = after1 as u64;
        let after2 = u128::from(midpoint) + u128::from(storage[1]);
        let overflow2 = after2 > u128::from(u64::MAX);
        let accept = !overflow1 && !overflow2;
        assert_eq!(actual.is_ok(), accept);
        assert_eq!(actual.is_err(), !accept);
        assert_eq!(samples.len(), if overflow1 { 1 } else { 2 });
        assert_eq!(samples[0], (offset, storage[0], sd));
        if !overflow1 {
            assert_eq!(samples[1], (midpoint, storage[1], sd));
        }
        assert_eq!(
            idx,
            if overflow1 {
                0
            } else if overflow2 {
                1
            } else {
                2
            }
        );
    }

    fn append_test_sizes_up_to4<const LEN: usize>(storage: [u32; 4]) -> Vec<u32> {
        let mut sizes = Vec::new();
        if LEN >= 1 {
            sizes.push(storage[0]);
        }
        if LEN >= 2 {
            sizes.push(storage[1]);
        }
        if LEN >= 3 {
            sizes.push(storage[2]);
        }
        if LEN >= 4 {
            sizes.push(storage[3]);
        }
        sizes
    }

    fn verify_append_shape<const SPC: u32, const LEN: usize>() {
        let offset: u64 = kani::any();
        let storage: [u32; 4] = kani::any();
        let sd: u32 = kani::any();
        let sizes = append_test_sizes_up_to4::<LEN>(storage);
        let mut samples = Vec::new();
        let mut idx = 0usize;
        let actual = append_chunk_samples(&mut samples, &sizes, &mut idx, offset, SPC, sd);

        let mut expected = [(0, 0, 0); 4];
        let mut expected_len = 0usize;
        let mut expected_idx = 0usize;
        let mut cursor = u128::from(offset);
        let mut accept = true;
        let mut active = true;
        for i in 0..4 {
            if active && i < SPC as usize {
                if i < LEN {
                    let size = storage[i];
                    expected[expected_len] = (cursor as u64, size, sd);
                    expected_len += 1;
                    let next = cursor + u128::from(size);
                    if next <= u128::from(u64::MAX) {
                        cursor = next;
                        expected_idx += 1;
                    } else {
                        accept = false;
                        active = false;
                    }
                } else {
                    accept = false;
                    active = false;
                }
            }
        }

        assert_eq!(actual.is_ok(), accept);
        assert_eq!(actual.is_err(), !accept);
        assert_eq!(samples.len(), expected_len);
        assert_eq!(idx, expected_idx);
        for i in 0..4 {
            if i < expected_len {
                assert_eq!(samples[i], expected[i]);
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(6)]
    fn mp4_chunk_map_helper_spc3_len3_bounded_exact() {
        verify_append_shape::<3, 3>();
    }

    #[kani::proof]
    #[kani::unwind(6)]
    fn mp4_chunk_map_helper_spc3_len4_bounded_exact() {
        verify_append_shape::<3, 4>();
    }

    #[kani::proof]
    #[kani::unwind(6)]
    fn mp4_chunk_map_helper_spc4_len3_reject_bounded_exact() {
        verify_append_shape::<4, 3>();
    }

    #[kani::proof]
    #[kani::unwind(6)]
    fn mp4_chunk_map_helper_spc4_len4_bounded_exact() {
        verify_append_shape::<4, 4>();
    }

    fn sample_table(
        sizes: Vec<u32>,
        chunk_offsets: Vec<u64>,
        stsc: Vec<(u32, u32, u32)>,
    ) -> SampleTable {
        SampleTable {
            dts: Vec::new(),
            cts_offsets: None,
            sizes,
            chunk_offsets,
            stsc,
        }
    }

    #[kani::proof]
    #[kani::unwind(2)]
    fn mp4_chunk_map_end_to_end_empty_bounded_exact() {
        let table = sample_table(Vec::new(), Vec::new(), Vec::new());
        let actual = build_chunk_map(&table).expect("empty tables have an empty chunk map");
        assert!(actual.samples.is_empty());
    }

    #[kani::proof]
    #[kani::unwind(2)]
    fn mp4_chunk_map_end_to_end_single_sample_bounded_exact() {
        let offset: u64 = kani::any();
        let size: u32 = kani::any();
        let sd = 1 + u32::from(kani::any::<u8>() % 2);
        let table = sample_table(vec![size], vec![offset], vec![(1, 1, sd)]);
        let actual = build_chunk_map(&table);
        let overflow = u128::from(offset) + u128::from(size) > u128::from(u64::MAX);
        assert_eq!(actual.is_ok(), !overflow);
        assert_eq!(actual.is_err(), overflow);
        if let Ok(map) = actual {
            assert_eq!(map.samples.len(), 1);
            assert_eq!(map.samples[0], (offset, size, sd));
        }
    }

    #[kani::proof]
    #[kani::unwind(2)]
    fn mp4_chunk_map_end_to_end_short_sizes_reject_bounded_exact() {
        let offset: u64 = kani::any();
        let sd = 1 + u32::from(kani::any::<u8>() % 2);
        let table = sample_table(Vec::new(), vec![offset], vec![(1, 1, sd)]);
        assert!(build_chunk_map(&table).is_err());
    }

    #[kani::proof]
    #[kani::unwind(2)]
    fn mp4_chunk_map_end_to_end_overlong_sizes_reject_bounded_exact() {
        let offset: u64 = kani::any();
        let sizes: [u32; 2] = kani::any();
        let sd = 1 + u32::from(kani::any::<u8>() % 2);
        let table = sample_table(sizes.to_vec(), vec![offset], vec![(1, 1, sd)]);
        assert!(build_chunk_map(&table).is_err());
    }

    #[kani::proof]
    #[kani::unwind(7)]
    fn mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact() {
        let size_values: [u8; 5] = kani::any();
        let offset_values: [u8; 4] = kani::any();
        let sizes = [
            u32::from(size_values[0]),
            u32::from(size_values[1]),
            u32::from(size_values[2]),
            u32::from(size_values[3]),
            u32::from(size_values[4]),
        ];
        let offsets = [
            u64::from(offset_values[0]),
            u64::from(offset_values[1]),
            u64::from(offset_values[2]),
            u64::from(offset_values[3]),
        ];
        let table = sample_table(
            sizes.to_vec(),
            offsets.to_vec(),
            vec![(1, 1, 1), (2, 2, 2), (3, 1, 1)],
        );
        let actual = build_chunk_map(&table);

        let end0 = u128::from(offsets[0]) + u128::from(sizes[0]);
        let middle1 = u128::from(offsets[1]) + u128::from(sizes[1]);
        let end1 = middle1 + u128::from(sizes[2]);
        let end2 = u128::from(offsets[2]) + u128::from(sizes[3]);
        let end3 = u128::from(offsets[3]) + u128::from(sizes[4]);
        let ends = [end0, middle1, end1, end2, end3];
        let accept = ends.iter().all(|&end| end <= u128::from(u64::MAX));
        assert_eq!(actual.is_ok(), accept);
        assert_eq!(actual.is_err(), !accept);
        if let Ok(map) = actual {
            let expected = [
                (offsets[0], sizes[0], 1),
                (offsets[1], sizes[1], 2),
                (middle1 as u64, sizes[2], 2),
                (offsets[2], sizes[3], 1),
                (offsets[3], sizes[4], 1),
            ];
            assert_eq!(map.samples.len(), expected.len());
            for i in 0..expected.len() {
                assert_eq!(map.samples[i], expected[i]);
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn mp4_chunk_map_prefix_step_bounded_exact() {
        let prefix: [(u64, u32, u32); 2] = kani::any();
        let size_storage: [u32; 4] = kani::any();
        let chunk_offset: u64 = kani::any();
        let sd: u32 = kani::any();
        let sizes = size_storage.to_vec();
        let mut samples = prefix.to_vec();
        let mut idx = 2usize;

        let actual = append_chunk_samples(&mut samples, &sizes, &mut idx, chunk_offset, 2, sd);

        let first_size = size_storage[2];
        let second_size = size_storage[3];
        let first_end = u128::from(chunk_offset) + u128::from(first_size);
        let first_overflow = first_end > u128::from(u64::MAX);
        let second_offset = first_end as u64;
        let second_end = u128::from(second_offset) + u128::from(second_size);
        let second_overflow = second_end > u128::from(u64::MAX);
        let accept = !first_overflow && !second_overflow;
        let expected_len = if first_overflow { 3 } else { 4 };
        let expected_idx = if first_overflow {
            2
        } else if second_overflow {
            3
        } else {
            4
        };

        assert_eq!(actual.is_ok(), accept);
        assert_eq!(actual.is_err(), !accept);
        assert_eq!(idx, expected_idx);
        assert_eq!(samples.len(), expected_len);
        assert_eq!(samples[0], prefix[0]);
        assert_eq!(samples[1], prefix[1]);
        assert_eq!(samples[2], (chunk_offset, first_size, sd));
        if !first_overflow {
            assert_eq!(samples[3], (second_offset, second_size, sd));
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum C1AppendModelStatus {
        Success,
        MissingSize,
        OffsetOverflow,
    }

    fn c1_append_finite_prefix_model(
        prefix: [(u64, u32, u32); 2],
        current_sizes: [u32; 2],
        sizes_len: usize,
        chunk_offset: u64,
        sd: u32,
    ) -> (C1AppendModelStatus, usize, usize, [(u64, u32, u32); 4]) {
        let mut expected = [(0, 0, 0); 4];
        expected[0] = prefix[0];
        expected[1] = prefix[1];
        let mut expected_len = 2usize;
        let mut expected_idx = 2usize;
        let mut consumed = 0u128;
        let mut status = C1AppendModelStatus::Success;

        for _ in 0..2 {
            if status != C1AppendModelStatus::Success {
                break;
            }
            if expected_idx >= sizes_len {
                status = C1AppendModelStatus::MissingSize;
                break;
            }
            let size = current_sizes[expected_idx - 2];
            let sample_offset_wide = u128::from(chunk_offset) + consumed;
            let sample_offset = sample_offset_wide as u64;
            expected[expected_len] = (sample_offset, size, sd);
            expected_len += 1;
            let sample_end = sample_offset_wide + u128::from(size);
            if sample_end > u128::from(u64::MAX) {
                status = C1AppendModelStatus::OffsetOverflow;
            } else {
                consumed += u128::from(size);
                expected_idx += 1;
            }
        }

        (status, expected_idx, expected_len, expected)
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn mp4_c1_append_chunk_model_refinement_bounded_exact() {
        let prefix: [(u64, u32, u32); 2] = kani::any();
        let current_sizes: [u32; 2] = kani::any();
        let chunk_offset: u64 = kani::any();
        let sd: u32 = kani::any();
        let exact_sizes: bool = kani::any();
        let mut sizes = Vec::new();
        sizes.push(0);
        sizes.push(0);
        sizes.push(current_sizes[0]);
        if exact_sizes {
            sizes.push(current_sizes[1]);
        }
        let mut samples = prefix.to_vec();
        let mut idx = 2usize;

        let actual = append_chunk_samples(&mut samples, &sizes, &mut idx, chunk_offset, 2, sd);
        let (status, expected_idx, expected_len, expected) =
            c1_append_finite_prefix_model(prefix, current_sizes, sizes.len(), chunk_offset, sd);

        assert_eq!(actual.is_ok(), status == C1AppendModelStatus::Success);
        assert_eq!(actual.is_err(), status != C1AppendModelStatus::Success);
        assert_eq!(idx, expected_idx);
        assert_eq!(samples.len(), expected_len);
        for i in 0..4 {
            if i < expected_len {
                assert_eq!(samples[i], expected[i]);
            }
        }
    }

    fn c1_two_chunk_append_composition_shell(
        samples: &mut Vec<(u64, u32, u32)>,
        sizes: &[u32],
        idx: &mut usize,
        chunk_offsets: [u64; 2],
        sds: [u32; 2],
    ) -> Result<(), MediaError> {
        append_chunk_samples(samples, sizes, idx, chunk_offsets[0], 1, sds[0])?;
        append_chunk_samples(samples, sizes, idx, chunk_offsets[1], 1, sds[1])?;
        Ok(())
    }

    fn c1_append_composition_step_model(
        expected: &mut [(u64, u32, u32); 2],
        expected_len: &mut usize,
        expected_idx: &mut usize,
        size_storage: [u32; 2],
        sizes_len: usize,
        chunk_offset: u64,
        spc: u32,
        sd: u32,
    ) -> C1AppendModelStatus {
        let mut consumed = 0u128;
        let mut status = C1AppendModelStatus::Success;
        for _ in 0..spc {
            if status != C1AppendModelStatus::Success {
                break;
            }
            if *expected_idx >= sizes_len {
                status = C1AppendModelStatus::MissingSize;
                break;
            }
            let size = size_storage[*expected_idx];
            let sample_offset_wide = u128::from(chunk_offset) + consumed;
            expected[*expected_len] = (sample_offset_wide as u64, size, sd);
            *expected_len += 1;
            let sample_end = sample_offset_wide + u128::from(size);
            if sample_end > u128::from(u64::MAX) {
                status = C1AppendModelStatus::OffsetOverflow;
            } else {
                consumed += u128::from(size);
                *expected_idx += 1;
            }
        }
        status
    }

    fn c1_two_chunk_composition_model(
        size_storage: [u32; 2],
        sizes_len: usize,
        chunk_offsets: [u64; 2],
        sds: [u32; 2],
    ) -> (bool, usize, usize, [(u64, u32, u32); 2]) {
        let mut expected = [(0, 0, 0); 2];
        let mut expected_len = 0usize;
        let mut expected_idx = 0usize;
        let first_status = c1_append_composition_step_model(
            &mut expected,
            &mut expected_len,
            &mut expected_idx,
            size_storage,
            sizes_len,
            chunk_offsets[0],
            1,
            sds[0],
        );
        if first_status != C1AppendModelStatus::Success {
            return (false, expected_idx, expected_len, expected);
        }
        let second_status = c1_append_composition_step_model(
            &mut expected,
            &mut expected_len,
            &mut expected_idx,
            size_storage,
            sizes_len,
            chunk_offsets[1],
            1,
            sds[1],
        );
        (
            second_status == C1AppendModelStatus::Success,
            expected_idx,
            expected_len,
            expected,
        )
    }

    #[kani::proof]
    #[kani::unwind(9)]
    fn mp4_c1_two_chunk_append_composition_bounded_exact() {
        let size_storage: [u32; 2] = kani::any();
        let chunk_offsets: [u64; 2] = kani::any();
        let sds = [1u32, 2u32];
        let sizes = size_storage.to_vec();
        let mut samples = Vec::with_capacity(sizes.len());
        let mut idx = 0usize;

        let actual = c1_two_chunk_append_composition_shell(
            &mut samples,
            &sizes,
            &mut idx,
            chunk_offsets,
            sds,
        );
        let (accept, expected_idx, expected_len, expected) =
            c1_two_chunk_composition_model(size_storage, sizes.len(), chunk_offsets, sds);

        assert_eq!(actual.is_ok(), accept);
        assert_eq!(actual.is_err(), !accept);
        assert_eq!(idx, expected_idx);
        assert_eq!(samples.len(), expected_len);
        for i in 0..2 {
            if i < expected_len {
                assert_eq!(samples.get(i).copied(), Some(expected[i]));
            }
        }
        if accept {
            assert_eq!(idx, sizes.len());
            assert_eq!(samples.len(), idx);
        }
    }

    #[kani::proof]
    #[kani::unwind(9)]
    fn mp4_c1_second_chunk_missing_size_first_error_bounded_exact() {
        let first_size: u32 = kani::any();
        let chunk_offsets: [u64; 2] = kani::any();
        let sds = [1u32, 2u32];
        let sizes = vec![first_size];
        let mut samples = Vec::with_capacity(sizes.len());
        let mut idx = 0usize;

        let actual = c1_two_chunk_append_composition_shell(
            &mut samples,
            &sizes,
            &mut idx,
            chunk_offsets,
            sds,
        );

        let first_end = u128::from(chunk_offsets[0]) + u128::from(first_size);
        let first_overflow = first_end > u128::from(u64::MAX);
        let expected_idx = if first_overflow { 0 } else { 1 };

        assert!(actual.is_err());
        assert_eq!(idx, expected_idx);
        assert_eq!(samples.len(), 1);
        assert_eq!(samples[0], (chunk_offsets[0], first_size, sds[0]));
    }

    #[kani::proof]
    #[kani::unwind(7)]
    fn mp4_c1_build_chunk_map_first_error_stop_bounded_exact() {
        let size = 1 + u32::from(kani::any::<u8>());
        let second_offset = u64::from(kani::any::<u8>());
        let table = sample_table(
            vec![size],
            vec![u64::MAX, second_offset],
            vec![(1, 1, 1), (2, 1, 2)],
        );

        let actual = build_chunk_map(&table);

        assert!(u128::from(u64::MAX) + u128::from(size) > u128::from(u64::MAX));
        assert!(u128::from(second_offset) + u128::from(size) <= u128::from(u64::MAX));
        assert!(actual.is_err());
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn mp4_c1_build_chunk_map_trailing_overlong_bounded_exact() {
        let size_values: [u8; 2] = kani::any();
        let chunk_offset: u8 = kani::any();
        let sizes = vec![u32::from(size_values[0]), u32::from(size_values[1])];
        let table = sample_table(sizes, vec![u64::from(chunk_offset)], vec![(1, 1, 1)]);

        let actual = build_chunk_map(&table);

        assert!(u128::from(chunk_offset) + u128::from(size_values[0]) <= u128::from(u64::MAX));
        assert!(actual.is_err());
    }

    fn c1_accepted_ordered_concat_model(
        sizes: [u32; 3],
        chunk_offsets: [u64; 2],
    ) -> [(u64, u32, u32); 3] {
        [
            (chunk_offsets[0], sizes[0], 1),
            (chunk_offsets[0] + u64::from(sizes[0]), sizes[1], 1),
            (chunk_offsets[1], sizes[2], 2),
        ]
    }

    const C1_ARBITRARY_PREFIX_ALLOC_LIMIT: usize = 1usize << 40;

    fn any_vec_with_spare<T>() -> Vec<T> {
        let len: usize = kani::any();
        let elem = std::mem::size_of::<T>();
        kani::assume(len <= C1_ARBITRARY_PREFIX_ALLOC_LIMIT);
        kani::assume(len + 1 <= (isize::MAX as usize) / elem);
        let layout = std::alloc::Layout::array::<T>(len + 1).unwrap();
        let ptr = unsafe { std::alloc::alloc(layout) };
        kani::assume(!ptr.is_null());
        kani::arbitrary::slice_validity_assume::<T>(ptr, len);
        unsafe { Vec::from_raw_parts(ptr as *mut T, len, len + 1) }
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn mp4_c1_append_unit_step_arbitrary_prefix_exact() {
        let mut samples = any_vec_with_spare::<(u64, u32, u32)>();
        let sizes = kani::arbitrary::any_vec_unbounded::<u32>();
        kani::assume(sizes.len() <= C1_ARBITRARY_PREFIX_ALLOC_LIMIT);
        let mut idx: usize = kani::any();
        kani::assume(idx <= sizes.len());
        let chunk_offset: u64 = kani::any();
        let sd: u32 = kani::any();
        let old_len = samples.len();
        let old_idx = idx;
        let witness_pos: usize = kani::any();
        let witness_live = witness_pos < old_len;
        let witness_value = if witness_live {
            samples[witness_pos]
        } else {
            (0, 0, 0)
        };
        let size_at_idx = sizes.get(idx).copied();

        let actual = append_chunk_samples(&mut samples, &sizes, &mut idx, chunk_offset, 1, sd);

        if let Some(size) = size_at_idx {
            let end = u128::from(chunk_offset) + u128::from(size);
            let overflows = end > u128::from(u64::MAX);
            assert_eq!(actual.is_ok(), !overflows);
            assert_eq!(actual.is_err(), overflows);
            assert_eq!(samples.len(), old_len + 1);
            assert_eq!(samples[old_len], (chunk_offset, size, sd));
            if overflows {
                assert_eq!(idx, old_idx);
            } else {
                assert_eq!(idx, old_idx + 1);
            }
        } else {
            assert!(actual.is_err());
            assert_eq!(samples.len(), old_len);
            assert_eq!(idx, old_idx);
        }
        if witness_live {
            assert_eq!(samples[witness_pos], witness_value);
        }
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn mp4_c1_caller_adapter_step_arbitrary_prefix_exact() {
        let mut samples = any_vec_with_spare::<(u64, u32, u32)>();
        let sizes = kani::arbitrary::any_vec_unbounded::<u32>();
        kani::assume(sizes.len() <= C1_ARBITRARY_PREFIX_ALLOC_LIMIT);
        let mut idx = samples.len();
        kani::assume(idx <= sizes.len());
        let chunk_offset: u64 = kani::any();
        let sd: u32 = kani::any();
        let old_len = samples.len();
        let old_idx = idx;
        let witness_pos: usize = kani::any();
        let witness_live = witness_pos < old_len;
        let witness_value = if witness_live {
            samples[witness_pos]
        } else {
            (0, 0, 0)
        };
        let size_at_idx = sizes.get(idx).copied();
        let overflows = size_at_idx
            .map(|size| u128::from(chunk_offset) + u128::from(size) > u128::from(u64::MAX))
            .unwrap_or(false);
        let expected_advance = size_at_idx.is_some() && !overflows;
        let per_chunk = [(1, sd)];
        let chunk_offsets = [chunk_offset];

        let actual = append_chunk_map_entry(
            &mut samples,
            &sizes,
            &mut idx,
            &chunk_offsets,
            &per_chunk,
            0,
        );

        assert_eq!(actual.is_ok(), expected_advance);
        assert_eq!(actual.is_err(), !expected_advance);
        if let Some(size) = size_at_idx {
            assert_eq!(samples.len(), old_len + 1);
            assert_eq!(samples[old_len], (chunk_offset, size, sd));
            if overflows {
                assert_eq!(idx, old_idx);
            } else {
                assert_eq!(idx, old_idx + 1);
            }
        } else {
            assert_eq!(samples.len(), old_len);
            assert_eq!(idx, old_idx);
        }
        if witness_live {
            assert_eq!(samples[witness_pos], witness_value);
        }
    }

    #[kani::proof]
    #[kani::unwind(50)]
    fn mp4_c1_caller_adapter_terminal_contract_bounded_exact() {
        let size: u8 = kani::any();
        let sd: u32 = kani::any();
        let size = u32::from(size) + 1;
        let sizes = [size];

        let chunk_i = 2usize;
        let per_chunk = [
            (1, sd.wrapping_add(1)),
            (1, sd.wrapping_add(2)),
            (1, sd),
            (1, sd.wrapping_add(3)),
        ];
        let chunk_offsets = [1, 2, u64::MAX, 3];
        let mut overflowing_samples = Vec::with_capacity(sizes.len());
        let mut overflowing_idx = 0usize;
        let overflow = append_chunk_map_entry(
            &mut overflowing_samples,
            &sizes,
            &mut overflowing_idx,
            &chunk_offsets,
            &per_chunk,
            chunk_i,
        );
        assert!(matches!(
            overflow,
            Err(MediaError::Malformed { ref reason }) if reason == "chunk offset overflows"
        ));
        assert_eq!(overflowing_samples.len(), 1);
        assert_eq!(overflowing_samples[0], (u64::MAX, size, sd));
        assert_eq!(overflowing_idx, 0);

        macro_rules! check_symbolic_index_case {
            ($len:literal, $per_chunk:expr, $chunk_offsets:expr) => {{
                let chunk_i: usize = kani::any();
                kani::assume(chunk_i < $len);
                let per_chunk: [(u32, u32); $len] = $per_chunk;
                let chunk_offsets: [u64; $len] = $chunk_offsets;
                let mut samples = Vec::with_capacity(sizes.len());
                let mut idx = 0usize;
                let appended = append_chunk_map_entry(
                    &mut samples,
                    &sizes,
                    &mut idx,
                    &chunk_offsets,
                    &per_chunk,
                    chunk_i,
                );
                assert!(appended.is_ok());
                let expected = (chunk_offsets[chunk_i], size, per_chunk[chunk_i].1);
                let finished = finish_chunk_map(samples, idx, sizes.len());
                assert!(matches!(
                    finished,
                    Ok(ChunkMap { ref samples }) if samples.as_slice() == [expected]
                ));
            }};
        }

        check_symbolic_index_case!(1, [(1, sd)], [0]);
        check_symbolic_index_case!(2, [(1, sd), (1, sd.wrapping_add(1))], [0, 16]);
        check_symbolic_index_case!(
            3,
            [(1, sd), (1, sd.wrapping_add(1)), (1, sd.wrapping_add(2))],
            [0, 16, 32]
        );
        check_symbolic_index_case!(
            4,
            [
                (1, sd),
                (1, sd.wrapping_add(1)),
                (1, sd.wrapping_add(2)),
                (1, sd.wrapping_add(3)),
            ],
            [0, 16, 32, 48]
        );

        let mut accepted_samples = Vec::with_capacity(sizes.len());
        let mut accepted_idx = 0usize;
        let accepted_append = append_chunk_map_entry(
            &mut accepted_samples,
            &sizes,
            &mut accepted_idx,
            &[0],
            &[(1, sd)],
            0,
        );
        assert!(accepted_append.is_ok());
        let accepted = finish_chunk_map(accepted_samples, accepted_idx, sizes.len());
        assert!(matches!(
            accepted,
            Ok(ChunkMap { ref samples }) if samples.as_slice() == [(0, size, sd)]
        ));

        let trailing = finish_chunk_map(Vec::with_capacity(sizes.len()), 0, sizes.len());
        assert!(matches!(
            trailing,
            Err(MediaError::Malformed { ref reason })
                if reason == "stsz declares more samples than stsc maps"
        ));

        let empty = finish_chunk_map(Vec::new(), 0, 0);
        assert!(matches!(
            empty,
            Ok(ChunkMap { ref samples }) if samples.is_empty()
        ));
    }

    macro_rules! verify_spc2_outer_seam_case {
        ($pos:literal) => {{
            let size0: u32 = kani::any();
            let size1: u32 = kani::any();
            let sd: u32 = kani::any();
            let target_base: u64 = kani::any();
            let sizes = [size0, size1];
            let mut per_chunk = [
                (1, sd.wrapping_add(1)),
                (1, sd.wrapping_add(2)),
                (1, sd.wrapping_add(3)),
                (1, sd.wrapping_add(4)),
            ];
            let mut chunk_offsets = [16, 32, 48, 64];
            per_chunk[$pos] = (2, sd);
            chunk_offsets[$pos] = target_base;

            let first_end = u128::from(target_base) + u128::from(size0);
            let second_end = first_end + u128::from(size1);
            let accept = first_end <= u128::from(u64::MAX)
                && second_end <= u128::from(u64::MAX);

            let mut samples = Vec::with_capacity(sizes.len());
            let mut idx = 0usize;
            let actual = append_chunk_map_entry(
                &mut samples,
                &sizes,
                &mut idx,
                &chunk_offsets,
                &per_chunk,
                $pos,
            );

            assert_eq!(actual.is_ok(), accept);
            assert_eq!(actual.is_err(), !accept);
            if accept {
                assert_eq!(idx, sizes.len());
                let finished = finish_chunk_map(samples, idx, sizes.len());
                match finished {
                    Ok(map) => {
                        let midpoint = first_end as u64;
                        assert_eq!(map.samples.len(), 2);
                        assert_eq!(map.samples[0], (target_base, size0, sd));
                        assert_eq!(map.samples[1], (midpoint, size1, sd));
                    }
                    Err(_) => unreachable!("accepted exact shape finishes"),
                }
            } else {
                assert!(matches!(
                    actual,
                    Err(MediaError::Malformed { ref reason })
                        if reason == "chunk offset overflows"
                ));
            }
        }};
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn mp4_c1_spc2_outer_seam_pos0_bounded_exact() {
        verify_spc2_outer_seam_case!(0);
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn mp4_c1_spc2_outer_seam_pos1_bounded_exact() {
        verify_spc2_outer_seam_case!(1);
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn mp4_c1_spc2_outer_seam_pos2_bounded_exact() {
        verify_spc2_outer_seam_case!(2);
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn mp4_c1_spc2_outer_seam_pos3_bounded_exact() {
        verify_spc2_outer_seam_case!(3);
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn mp4_c1_build_chunk_map_accepted_ordered_concat_bounded_exact() {
        let size_values: [u8; 3] = kani::any();
        let offset_values: [u8; 2] = kani::any();
        let sizes = [
            u32::from(size_values[0]),
            u32::from(size_values[1]),
            u32::from(size_values[2]),
        ];
        let chunk_offsets = [u64::from(offset_values[0]), u64::from(offset_values[1])];
        let table = sample_table(
            sizes.to_vec(),
            chunk_offsets.to_vec(),
            vec![(1, 2, 1), (2, 1, 2)],
        );

        let actual = build_chunk_map(&table);

        assert!(actual.is_ok());
        if let Ok(map) = actual {
            let expected = c1_accepted_ordered_concat_model(sizes, chunk_offsets);
            assert_eq!(map.samples.len(), sizes.len());
            assert_eq!(map.samples.len(), expected.len());
            for i in 0..expected.len() {
                assert_eq!(map.samples[i], expected[i]);
            }
        }
    }

    fn symbolic_sound_entry() -> SoundEntry {
        let format: [u8; 4] = kani::any();
        let channels: u16 = kani::any();
        let bits: u16 = kani::any();
        let sample_rate: u32 = kani::any();
        let lpcm_flags: Option<u32> = if kani::any() { Some(kani::any()) } else { None };
        let pcmc: Option<(u8, u8)> = if kani::any() {
            Some((kani::any(), kani::any()))
        } else {
            None
        };
        SoundEntry {
            format,
            channels,
            bits,
            sample_rate,
            lpcm_flags,
            pcmc,
        }
    }

    fn expected_pcm_layout(entry: &SoundEntry) -> Option<PcmLayout> {
        let base = |float, signed, big_endian, bits| {
            Some(PcmLayout {
                float,
                signed,
                big_endian,
                bits,
                channels: entry.channels,
                sample_rate: entry.sample_rate,
            })
        };
        if entry.format == *b"sowt" {
            base(false, true, false, entry.bits)
        } else if entry.format == *b"twos" {
            base(false, true, true, entry.bits)
        } else if entry.format == *b"in24" {
            base(false, true, true, 24)
        } else if entry.format == *b"in32" {
            base(false, true, true, 32)
        } else if entry.format == *b"fl32" {
            base(true, true, true, 32)
        } else if entry.format == *b"fl64" {
            base(true, true, true, 64)
        } else if entry.format == *b"raw " {
            base(false, false, false, 8)
        } else if entry.format == *b"ipcm" {
            let (flags, size) = entry.pcmc?;
            base(false, true, flags & 1 == 0, u16::from(size))
        } else if entry.format == *b"fpcm" {
            let (flags, size) = entry.pcmc?;
            base(true, true, flags & 1 == 0, u16::from(size))
        } else if entry.format == *b"lpcm" {
            let flags = entry.lpcm_flags.unwrap_or(2 | 4 | 8);
            if flags & 8 == 0 || flags & 32 != 0 {
                return None;
            }
            base(flags & 1 != 0, flags & 4 != 0, flags & 2 != 0, entry.bits)
        } else {
            None
        }
    }

    fn expected_pcm_width(float: bool, bits: u16) -> Option<usize> {
        match (float, bits) {
            (true, 32) => Some(4),
            (true, 64) => Some(8),
            (false, 8) => Some(1),
            (false, 16) => Some(2),
            (false, 24) => Some(3),
            (false, 32) => Some(4),
            _ => None,
        }
    }

    fn expected_capability_width(layout: &PcmLayout) -> Option<usize> {
        if layout.channels == 0 || layout.sample_rate == 0 {
            None
        } else {
            expected_pcm_width(layout.float, layout.bits)
        }
    }

    fn assert_same_sound_entry(actual: &SoundEntry, expected: &SoundEntry) {
        assert_eq!(actual.format[0], expected.format[0]);
        assert_eq!(actual.format[1], expected.format[1]);
        assert_eq!(actual.format[2], expected.format[2]);
        assert_eq!(actual.format[3], expected.format[3]);
        assert_eq!(actual.channels, expected.channels);
        assert_eq!(actual.bits, expected.bits);
        assert_eq!(actual.sample_rate, expected.sample_rate);
        assert_eq!(actual.lpcm_flags, expected.lpcm_flags);
        assert_eq!(actual.pcmc, expected.pcmc);
    }

    #[kani::proof]
    fn mp4_pcm_declaration_classification_exact() {
        let entry = symbolic_sound_entry();
        let actual = pcm_layout(&entry);
        let expected = expected_pcm_layout(&entry);
        assert_eq!(actual, expected);
    }

    #[kani::proof]
    fn mp4_pcm_capability_width_exact() {
        let float: bool = kani::any();
        let bits: u16 = kani::any();
        let signed: bool = kani::any();
        let big_endian: bool = kani::any();
        let channels: u16 = kani::any();
        let sample_rate: u32 = kani::any();
        let width = expected_pcm_width(float, bits);
        assert_eq!(pcm_sample_width_value(float, bits), width);
        let layout = PcmLayout {
            float,
            signed,
            big_endian,
            bits,
            channels,
            sample_rate,
        };
        let expected_supported = if channels == 0 || sample_rate == 0 {
            None
        } else {
            width
        };
        assert_eq!(pcm_supported_width(&layout), expected_supported);

        let entry = symbolic_sound_entry();
        let actual = pcm_layout(&entry).as_ref().and_then(pcm_supported_width);
        let expected = expected_pcm_layout(&entry)
            .as_ref()
            .and_then(expected_capability_width);
        assert_eq!(actual, expected);
    }

    /// MP4-PCM-EXTRACT-007 C6 track-inclusion predicate: for every prefix
    /// length 0..=4 of the fixed symbolic declaration domain, the production
    /// `pcm_tracks` filter condition — first PCM declaration present AND its
    /// layout capability-supported — agrees with the independent oracle.
    /// An unsupported-width first PCM declaration excludes the track even
    /// when a later declaration is supported; a supported first PCM
    /// declaration includes it regardless of later entries. Track
    /// enumeration beyond the per-track predicate, prefix lengths >= 5, and
    /// arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(10)]
    fn mp4_pcm_track_inclusion_bounded_exact() {
        let entries = [
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact reparameterization of the declared bound: every prefix
        // length in 0..=4 is reachable; no input narrowing assume.
        let len = usize::from(kani::any::<u8>() % 5);
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
        ];

        let included = first_pcm_declaration(&entries[..len])
            .is_some_and(|(_, _, layout)| pcm_supported_width(&layout).is_some());

        let mut oracle = false;
        for j in 0..len {
            if let Some(layout) = &expected[j] {
                oracle = expected_capability_width(layout).is_some();
                break;
            }
        }
        assert_eq!(included, oracle);
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn mp4_first_pcm_selection_len2_bounded_exact() {
        let entries = [symbolic_sound_entry(), symbolic_sound_entry()];
        let expected0 = expected_pcm_layout(&entries[0]);
        let expected1 = expected_pcm_layout(&entries[1]);
        let actual = first_pcm_declaration(&entries);

        match (expected0, expected1) {
            (Some(layout0), _) => {
                let (index, entry, layout) = actual.expect("first PCM declaration wins");
                assert_eq!(index, 0);
                assert_same_sound_entry(entry, &entries[0]);
                assert_eq!(layout, layout0);
            }
            (None, Some(layout1)) => {
                let (index, entry, layout) = actual.expect("second PCM declaration is selected");
                assert_eq!(index, 1);
                assert_same_sound_entry(entry, &entries[1]);
                assert_eq!(layout, layout1);
            }
            (None, None) => assert!(actual.is_none()),
        }

        if let Some(layout0) = expected0 {
            if expected_capability_width(&layout0).is_none() {
                let (index, _, layout) =
                    actual.expect("unsupported capability does not skip first PCM");
                assert_eq!(index, 0);
                assert_eq!(layout, layout0);
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(6)]
    fn mp4_first_pcm_selection_len3_bounded_exact() {
        let entries = [
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
        ];
        let expected0 = expected_pcm_layout(&entries[0]);
        let expected1 = expected_pcm_layout(&entries[1]);
        let expected2 = expected_pcm_layout(&entries[2]);
        let actual = first_pcm_declaration(&entries);

        match (expected0, expected1, expected2) {
            (Some(layout0), _, _) => {
                let (index, entry, layout) = actual.expect("first PCM declaration wins");
                assert_eq!(index, 0);
                assert_same_sound_entry(entry, &entries[0]);
                assert_eq!(layout, layout0);
            }
            (None, Some(layout1), _) => {
                let (index, entry, layout) = actual.expect("second PCM declaration is selected");
                assert_eq!(index, 1);
                assert_same_sound_entry(entry, &entries[1]);
                assert_eq!(layout, layout1);
            }
            (None, None, Some(layout2)) => {
                let (index, entry, layout) = actual.expect("third PCM declaration is selected");
                assert_eq!(index, 2);
                assert_same_sound_entry(entry, &entries[2]);
                assert_eq!(layout, layout2);
            }
            (None, None, None) => assert!(actual.is_none()),
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length first PCM selection: for every
    /// prefix length 0..=4 of the fixed symbolic declaration domain, the
    /// production scan returns the first PCM declaration in declaration
    /// order — index, entry, and layout — or `None` on the exact no-match
    /// complement. Covers the previously unproven empty/singleton prefixes
    /// and the len4 frontier; lengths >= 5 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(10)]
    fn mp4_first_pcm_selection_bounded_len_exact() {
        let entries = [
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact reparameterization of the declared bound: every prefix
        // length in 0..=4 is reachable; no input narrowing assume.
        let len = usize::from(kani::any::<u8>() % 5);
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-6 first PCM selection: for every
    /// prefix length 0..=6 of the fixed symbolic declaration domain, the
    /// production scan returns the first PCM declaration in declaration
    /// order — index, entry, and layout — or `None` on the exact no-match
    /// complement. Extends the bounded-length proof (prefix 0..=4) across the
    /// len5/len6 frontier; lengths >= 7 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(14)]
    fn mp4_first_pcm_selection_bounded_len6_exact() {
        let entries = [
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact reparameterization of the declared bound: every prefix
        // length in 0..=6 is reachable; no input narrowing assume.
        let len = usize::from(kani::any::<u8>() % 7);
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-8 first PCM selection: for every
    /// prefix length 0..=8 of the fixed symbolic declaration domain, the
    /// production scan returns the first PCM declaration in declaration
    /// order — index, entry, and layout — or `None` on the exact no-match
    /// complement. Extends the bounded-length-6 proof (prefix 0..=6) across
    /// the len7/len8 frontier; lengths >= 9 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(18)]
    fn mp4_first_pcm_selection_bounded_len8_exact() {
        let entries = [
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact reparameterization of the declared bound: every prefix
        // length in 0..=8 is reachable; no input narrowing assume.
        let len = usize::from(kani::any::<u8>() % 9);
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// Concrete filler entry for the length-12 tail window proof: a
    /// declaration whose fourcc matches none of the PCM layouts, so both
    /// `pcm_layout` and the independent oracle classify it as non-PCM.
    fn non_pcm_sound_entry() -> SoundEntry {
        SoundEntry {
            format: *b"zzzz",
            channels: 0,
            bits: 0,
            sample_rate: 0,
            lpcm_flags: None,
            pcmc: None,
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-12 tail-window first PCM
    /// selection: for every prefix length 9..=12 of the fixed 12-entry
    /// declaration domain where positions 0..=7 are concrete non-PCM
    /// fillers and positions 8..=11 are fully symbolic, the production
    /// scan returns the first PCM declaration in declaration order —
    /// index, entry, and layout — or `None` on the exact no-match
    /// complement. The scan result is a function of the entries up to and
    /// including the first PCM position, so prefix lengths 0..=8 and
    /// first-match positions 0..=7 are witnessed by the bounded-length-8
    /// proof; this proof owns lengths 9..=12, first-match positions
    /// 8..=11, and scan iterations 9..=12 frontier. Lengths >= 13 and
    /// arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(15)]
    fn mp4_first_pcm_selection_bounded_len12_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact reparameterization of the deep-scan length domain: every
        // prefix length in 9..=12 is reachable; no input narrowing assume.
        // Lengths 0..=8 scan at most positions 0..=7 and are witnessed by
        // the bounded-length-8 proof, so this proof owns lengths 9..=12.
        let len = 9 + usize::from(kani::any::<u8>() % 4);
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-16 tail-window first PCM
    /// selection: for every prefix length 13..=16 of the fixed 16-entry
    /// declaration domain where positions 0..=11 are concrete non-PCM
    /// fillers and positions 12..=15 are fully symbolic, the production
    /// scan returns the first PCM declaration in declaration order —
    /// index, entry, and layout — or `None` on the exact no-match
    /// complement. The scan result is a function of the entries up to and
    /// including the first PCM position, so prefix lengths 0..=12 and
    /// first-match positions 0..=11 are witnessed by the bounded-length-8
    /// and bounded-length-12 tail-window proofs; this proof owns lengths
    /// 13..=16, first-match positions 12..=15, and scan iterations
    /// 13..=16 frontier. Lengths >= 17 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(19)]
    fn mp4_first_pcm_selection_bounded_len16_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact reparameterization of the deep-scan length domain: every
        // prefix length in 13..=16 is reachable; no input narrowing assume.
        // Lengths 0..=12 scan at most positions 0..=11 and are witnessed by
        // the bounded-length-8 and bounded-length-12 tail-window proofs, so
        // this proof owns lengths 13..=16.
        let len = 13 + usize::from(kani::any::<u8>() % 4);
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-18 tail-window first PCM
    /// selection: for every prefix length 17..=18 of the fixed 18-entry
    /// declaration domain where positions 0..=15 are concrete non-PCM
    /// fillers and positions 16..=17 are fully symbolic, the production
    /// scan returns the first PCM declaration in declaration order —
    /// index, entry, and layout — or `None` on the exact no-match
    /// complement. The scan result is a function of the entries up to and
    /// including the first PCM position, so prefix lengths 0..=16 and
    /// first-match positions 0..=15 are witnessed by the bounded-length-8,
    /// bounded-length-12 tail-window, and bounded-length-16 tail-window
    /// proofs; this proof owns lengths 17..=18, first-match positions
    /// 16..=17, and scan iterations 17..=18 frontier. Lengths >= 19 and
    /// arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(21)]
    fn mp4_first_pcm_selection_bounded_len18_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact reparameterization of the deep-scan length domain: every
        // prefix length in 17..=18 is reachable; no input narrowing assume.
        // Lengths 0..=16 scan at most positions 0..=15 and are witnessed by
        // the bounded-length-8, bounded-length-12 tail-window, and
        // bounded-length-16 tail-window proofs, so this proof owns lengths
        // 17..=18.
        let len = 17 + usize::from(kani::any::<u8>() % 2);
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-19 tail-window first PCM
    /// selection: for the fixed prefix length 19 of the fixed 19-entry
    /// declaration domain where positions 0..=17 are concrete non-PCM
    /// fillers and position 18 is fully symbolic, the production scan
    /// returns the first PCM declaration in declaration order — index,
    /// entry, and layout — or `None` on the exact no-match complement.
    /// The scan result is a function of the entries up to and including
    /// the first PCM position, so prefix lengths 0..=18 and first-match
    /// positions 0..=17 are witnessed by the bounded-length-8,
    /// bounded-length-12 tail-window, bounded-length-16 tail-window, and
    /// bounded-length-18 tail-window proofs; this proof owns length 19,
    /// first-match position 18, and scan iterations 19 frontier. A
    /// length-20 input whose first PCM position is 18 produces the same
    /// scan output as the length-19 witness because the scan stops at
    /// position 18 before reaching position 19; length 20 with first-match
    /// position 19 and length >= 21 remain owned by the
    /// bounded-length-20 tail-window proof and unproven respectively.
    /// Lengths >= 21 and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(22)]
    fn mp4_first_pcm_selection_bounded_len19_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact singleton length domain: this proof owns prefix length 19
        // only; no input narrowing assume. Lengths 0..=18 scan at most
        // positions 0..=17 and are witnessed by the bounded-length-8,
        // bounded-length-12 tail-window, bounded-length-16 tail-window,
        // and bounded-length-18 tail-window proofs, so this proof owns
        // length 19.
        let len = 19;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-20 tail-window first PCM
    /// selection: for the fixed prefix length 20 of the fixed 20-entry
    /// declaration domain where positions 0..=18 are concrete non-PCM
    /// fillers and position 19 is fully symbolic, the production scan
    /// returns the first PCM declaration in declaration order — index,
    /// entry, and layout — or `None` on the exact no-match complement.
    /// The scan result is a function of the entries up to and including
    /// the first PCM position, so prefix lengths 0..=19 and first-match
    /// positions 0..=18 are witnessed by the bounded-length-8,
    /// bounded-length-12 tail-window, bounded-length-16 tail-window,
    /// bounded-length-18 tail-window, and bounded-length-19 tail-window
    /// proofs; a length-20 input whose first PCM position is 18 produces
    /// the same scan output as the length-19 witness because the scan
    /// stops at position 18 before reaching position 19. This proof owns
    /// length 20, first-match position 19, and scan iterations 20
    /// frontier. Lengths >= 21 and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(23)]
    fn mp4_first_pcm_selection_bounded_len20_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact singleton length domain: this proof owns prefix length 20
        // only; no input narrowing assume. Lengths 0..=19 scan at most
        // positions 0..=18 and are witnessed by the bounded-length-8,
        // bounded-length-12 tail-window, bounded-length-16 tail-window,
        // bounded-length-18 tail-window, and bounded-length-19
        // tail-window proofs, so this proof owns length 20.
        let len = 20;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-21 tail-window first PCM
    /// selection: for the fixed prefix length 21 of the fixed 21-entry
    /// declaration domain where positions 0..=19 are concrete non-PCM
    /// fillers and position 20 is fully symbolic, the production scan
    /// returns the first PCM declaration in declaration order — index,
    /// entry, and layout — or `None` on the exact no-match complement.
    /// The scan result is a function of the entries up to and including
    /// the first PCM position, so prefix lengths 0..=20 and first-match
    /// positions 0..=19 are witnessed by the bounded-length-8,
    /// bounded-length-12 tail-window, bounded-length-16 tail-window,
    /// bounded-length-18 tail-window, bounded-length-19 tail-window, and
    /// bounded-length-20 tail-window proofs; a length-21 input whose
    /// first PCM position is 19 or earlier produces the same scan output
    /// as the shorter witness because the scan stops before reaching
    /// position 20. This proof owns length 21, first-match position 20,
    /// and scan iterations 21 frontier. Lengths >= 22 and arbitrary-length
    /// Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(24)]
    fn mp4_first_pcm_selection_bounded_len21_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact singleton length domain: this proof owns prefix length 21
        // only; no input narrowing assume. Lengths 0..=20 scan at most
        // positions 0..=19 and are witnessed by the bounded-length-8,
        // bounded-length-12 tail-window, bounded-length-16 tail-window,
        // bounded-length-18 tail-window, bounded-length-19 tail-window, and
        // bounded-length-20 tail-window proofs, so this proof owns length
        // 21.
        let len = 21;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-22 tail-window first PCM
    /// selection: for the fixed prefix length 22 of the fixed 22-entry
    /// declaration domain where positions 0..=20 are concrete non-PCM
    /// fillers and position 21 is fully symbolic, the production scan
    /// returns the first PCM declaration in declaration order — index,
    /// entry, and layout — or `None` on the exact no-match complement.
    /// The scan result is a function of the entries up to and including
    /// the first PCM position, so prefix lengths 0..=21 and first-match
    /// positions 0..=20 are witnessed by the bounded-length-8,
    /// bounded-length-12 tail-window, bounded-length-16 tail-window,
    /// bounded-length-18 tail-window, bounded-length-19 tail-window,
    /// bounded-length-20 tail-window, and bounded-length-21 tail-window
    /// proofs; a length-22 input whose first PCM position is 20 or
    /// earlier produces the same scan output as the shorter witness
    /// because the scan stops before reaching position 21. This proof
    /// owns length 22, first-match position 21, and scan iterations 22
    /// frontier. Lengths >= 23 and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(25)]
    fn mp4_first_pcm_selection_bounded_len22_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact singleton length domain: this proof owns prefix length 22
        // only; no input narrowing assume. Lengths 0..=21 scan at most
        // positions 0..=20 and are witnessed by the bounded-length-8,
        // bounded-length-12 tail-window, bounded-length-16 tail-window,
        // bounded-length-18 tail-window, bounded-length-19 tail-window,
        // bounded-length-20 tail-window, and bounded-length-21
        // tail-window proofs, so this proof owns length 22.
        let len = 22;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-23 tail-window first PCM
    /// selection: for the fixed prefix length 23 of the fixed 23-entry
    /// declaration domain where positions 0..=21 are concrete non-PCM
    /// fillers and position 22 is fully symbolic, the production scan
    /// returns the first PCM declaration in declaration order — index,
    /// entry, and layout — or `None` on the exact no-match complement.
    /// The scan result is a function of the entries up to and including
    /// the first PCM position, so prefix lengths 0..=22 and first-match
    /// positions 0..=21 are witnessed by the bounded-length-8,
    /// bounded-length-12 tail-window, bounded-length-16 tail-window,
    /// bounded-length-18 tail-window, bounded-length-19 tail-window,
    /// bounded-length-20 tail-window, bounded-length-21 tail-window, and
    /// bounded-length-22 tail-window proofs; a length-23 input whose
    /// first PCM position is 21 or earlier produces the same scan output
    /// as the shorter witness because the scan stops before reaching
    /// position 22. This proof owns length 23, first-match position 22,
    /// and scan iterations 23 frontier. Lengths >= 24 and arbitrary-length
    /// Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(26)]
    fn mp4_first_pcm_selection_bounded_len23_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact singleton length domain: this proof owns prefix length 23
        // only; no input narrowing assume. Lengths 0..=22 scan at most
        // positions 0..=21 and are witnessed by the bounded-length-8,
        // bounded-length-12 tail-window, bounded-length-16 tail-window,
        // bounded-length-18 tail-window, bounded-length-19 tail-window,
        // bounded-length-20 tail-window, bounded-length-21 tail-window, and
        // bounded-length-22 tail-window proofs, so this proof owns length
        // 23.
        let len = 23;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-24 tail-window first PCM
    /// selection: for the fixed prefix length 24 of the fixed 24-entry
    /// declaration domain where positions 0..=22 are concrete non-PCM
    /// fillers and position 23 is fully symbolic, the production scan
    /// returns the first PCM declaration in declaration order — index,
    /// entry, and layout — or `None` on the exact no-match complement.
    /// The scan result is a function of the entries up to and including
    /// the first PCM position, so prefix lengths 0..=23 and first-match
    /// positions 0..=22 are witnessed by the bounded-length-8,
    /// bounded-length-12 tail-window, bounded-length-16 tail-window,
    /// bounded-length-18 tail-window, bounded-length-19 tail-window,
    /// bounded-length-20 tail-window, bounded-length-21 tail-window,
    /// bounded-length-22 tail-window, and bounded-length-23 tail-window
    /// proofs; a length-24 input whose first PCM position is 22 or
    /// earlier produces the same scan output as the shorter witness
    /// because the scan stops before reaching position 23. This proof
    /// owns length 24, first-match position 23, and scan iterations 24
    /// frontier. Lengths >= 25 and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(27)]
    fn mp4_first_pcm_selection_bounded_len24_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact singleton length domain: this proof owns prefix length 24
        // only; no input narrowing assume. Lengths 0..=23 scan at most
        // positions 0..=22 and are witnessed by the bounded-length-8,
        // bounded-length-12 tail-window, bounded-length-16 tail-window,
        // bounded-length-18 tail-window, bounded-length-19 tail-window,
        // bounded-length-20 tail-window, bounded-length-21 tail-window,
        // bounded-length-22 tail-window, and bounded-length-23
        // tail-window proofs, so this proof owns length 24.
        let len = 24;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-25 tail-window first PCM
    /// selection: for the fixed prefix length 25 of the fixed 25-entry
    /// declaration domain where positions 0..=23 are concrete non-PCM fillers
    /// and position 24 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=24 and first-match positions 0..=23 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, and bounded-length-24 tail-window proofs; a length-25 input
    /// whose first PCM position is 23 or earlier produces the same scan output
    /// as the shorter witness because the scan stops before reaching position
    /// 24. This proof owns length 25, first-match position 24, and scan
    /// iterations 25 frontier. Lengths >= 26 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(28)]
    fn mp4_first_pcm_selection_bounded_len25_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact singleton length domain: this proof owns prefix length 25 only; no
        // input narrowing assume. Lengths 0..=24 scan at most positions 0..=23 and
        // are witnessed by the bounded-length-8, bounded-length-12 tail-window,
        // bounded-length-16 tail-window, bounded-length-18 tail-window,
        // bounded-length-19 tail-window, bounded-length-20 tail-window,
        // bounded-length-21 tail-window, bounded-length-22 tail-window,
        // bounded-length-23 tail-window, and bounded-length-24 tail-window proofs,
        // so this proof owns length 25.
        let len = 25;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-26 tail-window first PCM
    /// selection: for the fixed prefix length 26 of the fixed 26-entry
    /// declaration domain where positions 0..=24 are concrete non-PCM fillers
    /// and position 25 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=25 and first-match positions 0..=24 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, and bounded-length-25
    /// tail-window proofs; a length-26 input whose first PCM position is 24 or
    /// earlier produces the same scan output as the shorter witness because the
    /// scan stops before reaching position 25. This proof owns length 26,
    /// first-match position 25, and scan iterations 26 frontier. Lengths >= 27
    /// and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(29)]
    fn mp4_first_pcm_selection_bounded_len26_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact singleton length domain: this proof owns prefix length 26 only; no
        // input narrowing assume. Lengths 0..=25 scan at most positions 0..=24 and
        // are witnessed by the bounded-length-8, bounded-length-12 tail-window,
        // bounded-length-16 tail-window, bounded-length-18 tail-window,
        // bounded-length-19 tail-window, bounded-length-20 tail-window,
        // bounded-length-21 tail-window, bounded-length-22 tail-window,
        // bounded-length-23 tail-window, bounded-length-24 tail-window, and
        // bounded-length-25 tail-window proofs, so this proof owns length 26.
        let len = 26;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-27 tail-window first PCM
    /// selection: for the fixed prefix length 27 of the fixed 27-entry
    /// declaration domain where positions 0..=25 are concrete non-PCM fillers
    /// and position 26 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=26 and first-match positions 0..=25 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, and bounded-length-26 tail-window proofs; a length-27 input
    /// whose first PCM position is 25 or earlier produces the same scan output
    /// as the shorter witness because the scan stops before reaching position
    /// 26. This proof owns length 27, first-match position 26, and scan
    /// iterations 27 frontier. Lengths >= 28 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(30)]
    fn mp4_first_pcm_selection_bounded_len27_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact singleton length domain: this proof owns prefix length 27 only; no
        // input narrowing assume. Lengths 0..=26 scan at most positions 0..=25 and
        // are witnessed by the bounded-length-8, bounded-length-12 tail-window,
        // bounded-length-16 tail-window, bounded-length-18 tail-window,
        // bounded-length-19 tail-window, bounded-length-20 tail-window,
        // bounded-length-21 tail-window, bounded-length-22 tail-window,
        // bounded-length-23 tail-window, bounded-length-24 tail-window,
        // bounded-length-25 tail-window, and bounded-length-26 tail-window proofs,
        // so this proof owns length 27.
        let len = 27;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-28 tail-window first PCM
    /// selection: for the fixed prefix length 28 of the fixed 28-entry
    /// declaration domain where positions 0..=26 are concrete non-PCM fillers
    /// and position 27 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=27 and first-match positions 0..=26 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, and bounded-length-27
    /// tail-window proofs; a length-28 input whose first PCM position is 26 or
    /// earlier produces the same scan output as the shorter witness because the
    /// scan stops before reaching position 27. This proof owns length 28,
    /// first-match position 27, and scan iterations 28 frontier. Lengths >= 29
    /// and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(31)]
    fn mp4_first_pcm_selection_bounded_len28_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact singleton length domain: this proof owns prefix length 28 only; no
        // input narrowing assume. Lengths 0..=27 scan at most positions 0..=26 and
        // are witnessed by the bounded-length-8, bounded-length-12 tail-window,
        // bounded-length-16 tail-window, bounded-length-18 tail-window,
        // bounded-length-19 tail-window, bounded-length-20 tail-window,
        // bounded-length-21 tail-window, bounded-length-22 tail-window,
        // bounded-length-23 tail-window, bounded-length-24 tail-window,
        // bounded-length-25 tail-window, bounded-length-26 tail-window, and
        // bounded-length-27 tail-window proofs, so this proof owns length 28.
        let len = 28;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-29 tail-window first PCM
    /// selection: for the fixed prefix length 29 of the fixed 29-entry
    /// declaration domain where positions 0..=27 are concrete non-PCM fillers
    /// and position 28 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=28 and first-match positions 0..=27 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, and bounded-length-28 tail-window proofs; a length-29 input
    /// whose first PCM position is 27 or earlier produces the same scan output
    /// as the shorter witness because the scan stops before reaching position
    /// 28. This proof owns length 29, first-match position 28, and scan
    /// iterations 29 frontier. Lengths >= 30 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(32)]
    fn mp4_first_pcm_selection_bounded_len29_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact singleton length domain: this proof owns prefix length 29 only; no
        // input narrowing assume. Lengths 0..=28 scan at most positions 0..=27 and
        // are witnessed by the bounded-length-8, bounded-length-12 tail-window,
        // bounded-length-16 tail-window, bounded-length-18 tail-window,
        // bounded-length-19 tail-window, bounded-length-20 tail-window,
        // bounded-length-21 tail-window, bounded-length-22 tail-window,
        // bounded-length-23 tail-window, bounded-length-24 tail-window,
        // bounded-length-25 tail-window, bounded-length-26 tail-window,
        // bounded-length-27 tail-window, and bounded-length-28 tail-window proofs,
        // so this proof owns length 29.
        let len = 29;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-30 tail-window first PCM
    /// selection: for the fixed prefix length 30 of the fixed 30-entry
    /// declaration domain where positions 0..=28 are concrete non-PCM fillers
    /// and position 29 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=29 and first-match positions 0..=28 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, and bounded-length-29
    /// tail-window proofs; a length-30 input whose first PCM position is 28 or
    /// earlier produces the same scan output as the shorter witness because the
    /// scan stops before reaching position 29. This proof owns length 30,
    /// first-match position 29, and scan iterations 30 frontier. Lengths >= 31
    /// and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(33)]
    fn mp4_first_pcm_selection_bounded_len30_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact singleton length domain: this proof owns prefix length 30 only; no
        // input narrowing assume. Lengths 0..=29 scan at most positions 0..=28 and
        // are witnessed by the bounded-length-8, bounded-length-12 tail-window,
        // bounded-length-16 tail-window, bounded-length-18 tail-window,
        // bounded-length-19 tail-window, bounded-length-20 tail-window,
        // bounded-length-21 tail-window, bounded-length-22 tail-window,
        // bounded-length-23 tail-window, bounded-length-24 tail-window,
        // bounded-length-25 tail-window, bounded-length-26 tail-window,
        // bounded-length-27 tail-window, bounded-length-28 tail-window, and
        // bounded-length-29 tail-window proofs, so this proof owns length 30.
        let len = 30;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-31 tail-window first PCM
    /// selection: for the fixed prefix length 31 of the fixed 31-entry
    /// declaration domain where positions 0..=29 are concrete non-PCM fillers
    /// and position 30 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=30 and first-match positions 0..=29 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, and bounded-length-30 tail-window proofs; a length-31 input
    /// whose first PCM position is 29 or earlier produces the same scan output
    /// as the shorter witness because the scan stops before reaching position
    /// 30. This proof owns length 31, first-match position 30, and scan
    /// iterations 31 frontier. Lengths >= 32 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(34)]
    fn mp4_first_pcm_selection_bounded_len31_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact singleton length domain: this proof owns prefix length 31 only; no
        // input narrowing assume. Lengths 0..=30 scan at most positions 0..=29 and
        // are witnessed by the bounded-length-8, bounded-length-12 tail-window,
        // bounded-length-16 tail-window, bounded-length-18 tail-window,
        // bounded-length-19 tail-window, bounded-length-20 tail-window,
        // bounded-length-21 tail-window, bounded-length-22 tail-window,
        // bounded-length-23 tail-window, bounded-length-24 tail-window,
        // bounded-length-25 tail-window, bounded-length-26 tail-window,
        // bounded-length-27 tail-window, bounded-length-28 tail-window,
        // bounded-length-29 tail-window, and bounded-length-30 tail-window proofs,
        // so this proof owns length 31.
        let len = 31;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-32 tail-window first PCM
    /// selection: for the fixed prefix length 32 of the fixed 32-entry
    /// declaration domain where positions 0..=30 are concrete non-PCM fillers
    /// and position 31 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=31 and first-match positions 0..=30 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, and bounded-length-31
    /// tail-window proofs; a length-32 input whose first PCM position is 30 or
    /// earlier produces the same scan output as the shorter witness because the
    /// scan stops before reaching position 31. This proof owns length 32,
    /// first-match position 31, and scan iterations 32 frontier. Lengths >= 33
    /// and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(35)]
    fn mp4_first_pcm_selection_bounded_len32_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        // Exact singleton length domain: this proof owns prefix length 32 only; no
        // input narrowing assume. Lengths 0..=31 scan at most positions 0..=30 and
        // are witnessed by the bounded-length-8, bounded-length-12 tail-window,
        // bounded-length-16 tail-window, bounded-length-18 tail-window,
        // bounded-length-19 tail-window, bounded-length-20 tail-window,
        // bounded-length-21 tail-window, bounded-length-22 tail-window,
        // bounded-length-23 tail-window, bounded-length-24 tail-window,
        // bounded-length-25 tail-window, bounded-length-26 tail-window,
        // bounded-length-27 tail-window, bounded-length-28 tail-window,
        // bounded-length-29 tail-window, bounded-length-30 tail-window, and
        // bounded-length-31 tail-window proofs, so this proof owns length 32.
        let len = 32;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-33 tail-window first PCM
    /// selection: for the fixed prefix length 33 of the fixed 33-entry
    /// declaration domain where positions 0..=31 are concrete non-PCM fillers
    /// and position 32 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=32 and first-match positions 0..=31 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window proofs; a length-33 input
    /// whose first PCM position is 31 or earlier produces the same scan
    /// output as the shorter witness because the scan stops before reaching
    /// position 32. This proof owns length 33, first-match position 32, and
    /// scan iterations 33 frontier. Lengths >= 34 and arbitrary-length Vec
    /// remain unproven.
    #[kani::proof]
    #[kani::unwind(36)]
    fn mp4_first_pcm_selection_bounded_len33_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 33;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-34 tail-window first PCM
    /// selection: for the fixed prefix length 34 of the fixed 34-entry
    /// declaration domain where positions 0..=32 are concrete non-PCM fillers
    /// and position 33 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=33 and first-match positions 0..=32 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window proofs; a length-34 input whose first PCM position is 32
    /// or earlier produces the same scan output as the shorter witness
    /// because the scan stops before reaching position 33. This proof owns
    /// length 34, first-match position 33, and scan iterations 34 frontier.
    /// Lengths >= 35 and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(37)]
    fn mp4_first_pcm_selection_bounded_len34_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 34;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-35 tail-window first PCM
    /// selection: for the fixed prefix length 35 of the fixed 35-entry
    /// declaration domain where positions 0..=33 are concrete non-PCM fillers
    /// and position 34 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=34 and first-match positions 0..=33 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window proofs; a length-35 input
    /// whose first PCM position is 33 or earlier produces the same scan
    /// output as the shorter witness because the scan stops before reaching
    /// position 34. This proof owns length 35, first-match position 34, and
    /// scan iterations 35 frontier. Lengths >= 36 and arbitrary-length Vec
    /// remain unproven.
    #[kani::proof]
    #[kani::unwind(38)]
    fn mp4_first_pcm_selection_bounded_len35_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 35;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-36 tail-window first PCM
    /// selection: for the fixed prefix length 36 of the fixed 36-entry
    /// declaration domain where positions 0..=34 are concrete non-PCM fillers
    /// and position 35 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=35 and first-match positions 0..=34 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window proofs; a length-36 input whose first PCM position is 34
    /// or earlier produces the same scan output as the shorter witness
    /// because the scan stops before reaching position 35. This proof owns
    /// length 36, first-match position 35, and scan iterations 36 frontier.
    /// Lengths >= 37 and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(39)]
    fn mp4_first_pcm_selection_bounded_len36_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 36;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-37 tail-window first PCM
    /// selection: for the fixed prefix length 37 of the fixed 37-entry
    /// declaration domain where positions 0..=35 are concrete non-PCM fillers
    /// and position 36 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=36 and first-match positions 0..=35 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window proofs; a length-37 input
    /// whose first PCM position is 35 or earlier produces the same scan
    /// output as the shorter witness because the scan stops before reaching
    /// position 36. This proof owns length 37, first-match position 36, and
    /// scan iterations 37 frontier. Lengths >= 38 and arbitrary-length Vec
    /// remain unproven.
    #[kani::proof]
    #[kani::unwind(40)]
    fn mp4_first_pcm_selection_bounded_len37_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 37;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-38 tail-window first PCM
    /// selection: for the fixed prefix length 38 of the fixed 38-entry
    /// declaration domain where positions 0..=36 are concrete non-PCM fillers
    /// and position 37 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=37 and first-match positions 0..=36 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window proofs; a length-38 input whose first PCM position is 36
    /// or earlier produces the same scan output as the shorter witness
    /// because the scan stops before reaching position 37. This proof owns
    /// length 38, first-match position 37, and scan iterations 38 frontier.
    /// Lengths >= 39 and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(41)]
    fn mp4_first_pcm_selection_bounded_len38_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 38;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-39 tail-window first PCM
    /// selection: for the fixed prefix length 39 of the fixed 39-entry
    /// declaration domain where positions 0..=37 are concrete non-PCM fillers
    /// and position 38 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=38 and first-match positions 0..=37 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window proofs; a length-39 input
    /// whose first PCM position is 37 or earlier produces the same scan
    /// output as the shorter witness because the scan stops before reaching
    /// position 38. This proof owns length 39, first-match position 38, and
    /// scan iterations 39 frontier. Lengths >= 40 and arbitrary-length Vec
    /// remain unproven.
    #[kani::proof]
    #[kani::unwind(42)]
    fn mp4_first_pcm_selection_bounded_len39_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 39;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-40 tail-window first PCM
    /// selection: for the fixed prefix length 40 of the fixed 40-entry
    /// declaration domain where positions 0..=38 are concrete non-PCM fillers
    /// and position 39 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=39 and first-match positions 0..=38 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window proofs; a length-40 input whose first PCM position is 38
    /// or earlier produces the same scan output as the shorter witness
    /// because the scan stops before reaching position 39. This proof owns
    /// length 40, first-match position 39, and scan iterations 40 frontier.
    /// Lengths >= 41 and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(43)]
    fn mp4_first_pcm_selection_bounded_len40_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 40;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }
    /// MP4-PCM-EXTRACT-007 C6 bounded-length-41 tail-window first PCM
    /// selection: for the fixed prefix length 41 of the fixed 41-entry
    /// declaration domain where positions 0..=39 are concrete non-PCM fillers
    /// and position 40 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=40 and first-match positions 0..=39 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window proofs; a length-41 input
    /// whose first PCM position is 39 or earlier produces the same scan output
    /// as the shorter witness because the scan stops before reaching position
    /// 40. This proof owns length 41, first-match position 40, and scan
    /// iterations 41 frontier. Lengths >= 42 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(44)]
    fn mp4_first_pcm_selection_bounded_len41_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 41;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-42 tail-window first PCM
    /// selection: for the fixed prefix length 42 of the fixed 42-entry
    /// declaration domain where positions 0..=40 are concrete non-PCM fillers
    /// and position 41 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=41 and first-match positions 0..=40 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window proofs; a length-42 input whose first PCM position is 40 or
    /// earlier produces the same scan output as the shorter witness because the
    /// scan stops before reaching position 41. This proof owns length 42,
    /// first-match position 41, and scan iterations 42 frontier. Lengths >= 43
    /// and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(45)]
    fn mp4_first_pcm_selection_bounded_len42_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 42;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-43 tail-window first PCM
    /// selection: for the fixed prefix length 43 of the fixed 43-entry
    /// declaration domain where positions 0..=41 are concrete non-PCM fillers
    /// and position 42 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=42 and first-match positions 0..=41 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window proofs; a length-43 input
    /// whose first PCM position is 41 or earlier produces the same scan output
    /// as the shorter witness because the scan stops before reaching position
    /// 42. This proof owns length 43, first-match position 42, and scan
    /// iterations 43 frontier. Lengths >= 44 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(46)]
    fn mp4_first_pcm_selection_bounded_len43_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 43;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-44 tail-window first PCM
    /// selection: for the fixed prefix length 44 of the fixed 44-entry
    /// declaration domain where positions 0..=42 are concrete non-PCM fillers
    /// and position 43 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=43 and first-match positions 0..=42 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window proofs; a length-44 input whose first PCM position is 42 or
    /// earlier produces the same scan output as the shorter witness because the
    /// scan stops before reaching position 43. This proof owns length 44,
    /// first-match position 43, and scan iterations 44 frontier. Lengths >= 45
    /// and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(47)]
    fn mp4_first_pcm_selection_bounded_len44_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 44;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-45 tail-window first PCM
    /// selection: for the fixed prefix length 45 of the fixed 45-entry
    /// declaration domain where positions 0..=43 are concrete non-PCM fillers
    /// and position 44 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=44 and first-match positions 0..=43 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window proofs; a length-45 input
    /// whose first PCM position is 43 or earlier produces the same scan output
    /// as the shorter witness because the scan stops before reaching position
    /// 44. This proof owns length 45, first-match position 44, and scan
    /// iterations 45 frontier. Lengths >= 46 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(48)]
    fn mp4_first_pcm_selection_bounded_len45_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 45;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-46 tail-window first PCM
    /// selection: for the fixed prefix length 46 of the fixed 46-entry
    /// declaration domain where positions 0..=44 are concrete non-PCM fillers
    /// and position 45 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=45 and first-match positions 0..=44 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window proofs; a length-46 input whose first PCM position is 44 or
    /// earlier produces the same scan output as the shorter witness because the
    /// scan stops before reaching position 45. This proof owns length 46,
    /// first-match position 45, and scan iterations 46 frontier. Lengths >= 47
    /// and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(49)]
    fn mp4_first_pcm_selection_bounded_len46_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 46;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-47 tail-window first PCM
    /// selection: for the fixed prefix length 47 of the fixed 47-entry
    /// declaration domain where positions 0..=45 are concrete non-PCM fillers
    /// and position 46 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=46 and first-match positions 0..=45 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window proofs; a length-47 input
    /// whose first PCM position is 45 or earlier produces the same scan output
    /// as the shorter witness because the scan stops before reaching position
    /// 46. This proof owns length 47, first-match position 46, and scan
    /// iterations 47 frontier. Lengths >= 48 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(50)]
    fn mp4_first_pcm_selection_bounded_len47_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 47;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-48 tail-window first PCM
    /// selection: for the fixed prefix length 48 of the fixed 48-entry
    /// declaration domain where positions 0..=46 are concrete non-PCM fillers
    /// and position 47 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=47 and first-match positions 0..=46 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window proofs; a length-48 input whose first PCM position is 46 or
    /// earlier produces the same scan output as the shorter witness because the
    /// scan stops before reaching position 47. This proof owns length 48,
    /// first-match position 47, and scan iterations 48 frontier. Lengths >= 49
    /// and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(51)]
    fn mp4_first_pcm_selection_bounded_len48_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 48;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-49 tail-window first PCM
    /// selection: for the fixed prefix length 49 of the fixed 49-entry
    /// declaration domain where positions 0..=47 are concrete non-PCM fillers
    /// and position 48 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=48 and first-match positions 0..=47 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window proofs; a length-49 input
    /// whose first PCM position is 47 or earlier produces the same scan output
    /// as the shorter witness because the scan stops before reaching position
    /// 48. This proof owns length 49, first-match position 48, and scan
    /// iterations 49 frontier. Lengths >= 50 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(52)]
    fn mp4_first_pcm_selection_bounded_len49_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 49;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-50 tail-window first PCM
    /// selection: for the fixed prefix length 50 of the fixed 50-entry
    /// declaration domain where positions 0..=48 are concrete non-PCM fillers
    /// and position 49 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=49 and first-match positions 0..=48 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window, bounded-length-49
    /// tail-window proofs; a length-50 input whose first PCM position is 48 or
    /// earlier produces the same scan output as the shorter witness because the
    /// scan stops before reaching position 49. This proof owns length 50,
    /// first-match position 49, and scan iterations 50 frontier. Lengths >= 51
    /// and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(53)]
    fn mp4_first_pcm_selection_bounded_len50_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 50;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
            expected_pcm_layout(&entries[49]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-51 tail-window first PCM
    /// selection: for the fixed prefix length 51 of the fixed 51-entry
    /// declaration domain where positions 0..=49 are concrete non-PCM fillers
    /// and position 50 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=50 and first-match positions 0..=49 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window, bounded-length-49
    /// tail-window, bounded-length-50 tail-window proofs; a length-51 input
    /// whose first PCM position is 49 or earlier produces the same scan output
    /// as the shorter witness because the scan stops before reaching position
    /// 50. This proof owns length 51, first-match position 50, and scan
    /// iterations 51 frontier. Lengths >= 52 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(54)]
    fn mp4_first_pcm_selection_bounded_len51_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 51;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
            expected_pcm_layout(&entries[49]),
            expected_pcm_layout(&entries[50]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-52 tail-window first PCM
    /// selection: for the fixed prefix length 52 of the fixed 52-entry
    /// declaration domain where positions 0..=50 are concrete non-PCM fillers
    /// and position 51 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=51 and first-match positions 0..=50 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window, bounded-length-49
    /// tail-window, bounded-length-50 tail-window, bounded-length-51
    /// tail-window proofs; a length-52 input whose first PCM position is 50 or
    /// earlier produces the same scan output as the shorter witness because the
    /// scan stops before reaching position 51. This proof owns length 52,
    /// first-match position 51, and scan iterations 52 frontier. Lengths >= 53
    /// and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(55)]
    fn mp4_first_pcm_selection_bounded_len52_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 52;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
            expected_pcm_layout(&entries[49]),
            expected_pcm_layout(&entries[50]),
            expected_pcm_layout(&entries[51]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-53 tail-window first PCM
    /// selection: for the fixed prefix length 53 of the fixed 53-entry
    /// declaration domain where positions 0..=51 are concrete non-PCM fillers
    /// and position 52 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=52 and first-match positions 0..=51 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window, bounded-length-49
    /// tail-window, bounded-length-50 tail-window, bounded-length-51
    /// tail-window, bounded-length-52 tail-window proofs; a length-53 input
    /// whose first PCM position is 51 or earlier produces the same scan output
    /// as the shorter witness because the scan stops before reaching position
    /// 52. This proof owns length 53, first-match position 52, and scan
    /// iterations 53 frontier. Lengths >= 54 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(56)]
    fn mp4_first_pcm_selection_bounded_len53_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 53;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
            expected_pcm_layout(&entries[49]),
            expected_pcm_layout(&entries[50]),
            expected_pcm_layout(&entries[51]),
            expected_pcm_layout(&entries[52]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-54 tail-window first PCM
    /// selection: for the fixed prefix length 54 of the fixed 54-entry
    /// declaration domain where positions 0..=52 are concrete non-PCM fillers
    /// and position 53 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=53 and first-match positions 0..=52 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window, bounded-length-49
    /// tail-window, bounded-length-50 tail-window, bounded-length-51
    /// tail-window, bounded-length-52 tail-window, bounded-length-53
    /// tail-window proofs; a length-54 input whose first PCM position is 52 or
    /// earlier produces the same scan output as the shorter witness because the
    /// scan stops before reaching position 53. This proof owns length 54,
    /// first-match position 53, and scan iterations 54 frontier. Lengths >= 55
    /// and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(57)]
    fn mp4_first_pcm_selection_bounded_len54_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 54;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
            expected_pcm_layout(&entries[49]),
            expected_pcm_layout(&entries[50]),
            expected_pcm_layout(&entries[51]),
            expected_pcm_layout(&entries[52]),
            expected_pcm_layout(&entries[53]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-55 tail-window first PCM
    /// selection: for the fixed prefix length 55 of the fixed 55-entry
    /// declaration domain where positions 0..=53 are concrete non-PCM fillers
    /// and position 54 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=54 and first-match positions 0..=53 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window, bounded-length-49
    /// tail-window, bounded-length-50 tail-window, bounded-length-51
    /// tail-window, bounded-length-52 tail-window, bounded-length-53
    /// tail-window, bounded-length-54 tail-window proofs; a length-55 input
    /// whose first PCM position is 53 or earlier produces the same scan output
    /// as the shorter witness because the scan stops before reaching position
    /// 54. This proof owns length 55, first-match position 54, and scan
    /// iterations 55 frontier. Lengths >= 56 and arbitrary-length Vec remain
    /// unproven.
    #[kani::proof]
    #[kani::unwind(58)]
    fn mp4_first_pcm_selection_bounded_len55_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 55;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
            expected_pcm_layout(&entries[49]),
            expected_pcm_layout(&entries[50]),
            expected_pcm_layout(&entries[51]),
            expected_pcm_layout(&entries[52]),
            expected_pcm_layout(&entries[53]),
            expected_pcm_layout(&entries[54]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-56 tail-window first PCM
    /// selection: for the fixed prefix length 56 of the fixed 56-entry
    /// declaration domain where positions 0..=54 are concrete non-PCM fillers
    /// and position 55 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=55 and first-match positions 0..=54 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window, bounded-length-49
    /// tail-window, bounded-length-50 tail-window, bounded-length-51
    /// tail-window, bounded-length-52 tail-window, bounded-length-53
    /// tail-window, bounded-length-54 tail-window, bounded-length-55
    /// tail-window proofs; a length-56 input whose first PCM position is 54 or
    /// earlier produces the same scan output as the shorter witness because the
    /// scan stops before reaching position 55. This proof owns length 56,
    /// first-match position 55, and scan iterations 56 frontier. Lengths >= 57
    /// and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(59)]
    fn mp4_first_pcm_selection_bounded_len56_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 56;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
            expected_pcm_layout(&entries[49]),
            expected_pcm_layout(&entries[50]),
            expected_pcm_layout(&entries[51]),
            expected_pcm_layout(&entries[52]),
            expected_pcm_layout(&entries[53]),
            expected_pcm_layout(&entries[54]),
            expected_pcm_layout(&entries[55]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-57 tail-window first PCM
    /// selection: for the fixed prefix length 57 of the fixed 57-entry
    /// declaration domain where positions 0..=55 are concrete non-PCM fillers
    /// and position 56 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=56 and first-match positions 0..=55 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window, bounded-length-49
    /// tail-window, bounded-length-50 tail-window, bounded-length-51
    /// tail-window, bounded-length-52 tail-window, bounded-length-53
    /// tail-window, bounded-length-54 tail-window, bounded-length-55
    /// tail-window, bounded-length-56 tail-window proofs; a length-57 input
    /// whose first PCM position is 55 or earlier produces the same scan
    /// output as the shorter witness because the scan stops before reaching
    /// position 56. This proof owns length 57, first-match position 56, and
    /// scan iterations 57 frontier. Lengths >= 58 and arbitrary-length Vec
    /// remain unproven.
    #[kani::proof]
    #[kani::unwind(60)]
    fn mp4_first_pcm_selection_bounded_len57_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 57;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
            expected_pcm_layout(&entries[49]),
            expected_pcm_layout(&entries[50]),
            expected_pcm_layout(&entries[51]),
            expected_pcm_layout(&entries[52]),
            expected_pcm_layout(&entries[53]),
            expected_pcm_layout(&entries[54]),
            expected_pcm_layout(&entries[55]),
            expected_pcm_layout(&entries[56]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-58 tail-window first PCM
    /// selection: for the fixed prefix length 58 of the fixed 58-entry
    /// declaration domain where positions 0..=56 are concrete non-PCM fillers
    /// and position 57 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=57 and first-match positions 0..=56 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window, bounded-length-49
    /// tail-window, bounded-length-50 tail-window, bounded-length-51
    /// tail-window, bounded-length-52 tail-window, bounded-length-53
    /// tail-window, bounded-length-54 tail-window, bounded-length-55
    /// tail-window, bounded-length-56 tail-window, bounded-length-57
    /// tail-window proofs; a length-58 input whose first PCM position is 56
    /// or earlier produces the same scan output as the shorter witness
    /// because the scan stops before reaching position 57. This proof owns
    /// length 58, first-match position 57, and scan iterations 58 frontier.
    /// Lengths >= 59 and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(61)]
    fn mp4_first_pcm_selection_bounded_len58_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 58;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
            expected_pcm_layout(&entries[49]),
            expected_pcm_layout(&entries[50]),
            expected_pcm_layout(&entries[51]),
            expected_pcm_layout(&entries[52]),
            expected_pcm_layout(&entries[53]),
            expected_pcm_layout(&entries[54]),
            expected_pcm_layout(&entries[55]),
            expected_pcm_layout(&entries[56]),
            expected_pcm_layout(&entries[57]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-59 tail-window first PCM
    /// selection: for the fixed prefix length 59 of the fixed 59-entry
    /// declaration domain where positions 0..=57 are concrete non-PCM fillers
    /// and position 58 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=58 and first-match positions 0..=57 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window, bounded-length-49
    /// tail-window, bounded-length-50 tail-window, bounded-length-51
    /// tail-window, bounded-length-52 tail-window, bounded-length-53
    /// tail-window, bounded-length-54 tail-window, bounded-length-55
    /// tail-window, bounded-length-56 tail-window, bounded-length-57
    /// tail-window, bounded-length-58 tail-window proofs; a length-59 input
    /// whose first PCM position is 57 or earlier produces the same scan
    /// output as the shorter witness because the scan stops before reaching
    /// position 58. This proof owns length 59, first-match position 58, and
    /// scan iterations 59 frontier. Lengths >= 60 and arbitrary-length Vec
    /// remain unproven.
    #[kani::proof]
    #[kani::unwind(62)]
    fn mp4_first_pcm_selection_bounded_len59_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 59;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
            expected_pcm_layout(&entries[49]),
            expected_pcm_layout(&entries[50]),
            expected_pcm_layout(&entries[51]),
            expected_pcm_layout(&entries[52]),
            expected_pcm_layout(&entries[53]),
            expected_pcm_layout(&entries[54]),
            expected_pcm_layout(&entries[55]),
            expected_pcm_layout(&entries[56]),
            expected_pcm_layout(&entries[57]),
            expected_pcm_layout(&entries[58]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-60 tail-window first PCM
    /// selection: for the fixed prefix length 60 of the fixed 60-entry
    /// declaration domain where positions 0..=58 are concrete non-PCM fillers
    /// and position 59 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=59 and first-match positions 0..=58 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window, bounded-length-49
    /// tail-window, bounded-length-50 tail-window, bounded-length-51
    /// tail-window, bounded-length-52 tail-window, bounded-length-53
    /// tail-window, bounded-length-54 tail-window, bounded-length-55
    /// tail-window, bounded-length-56 tail-window, bounded-length-57
    /// tail-window, bounded-length-58 tail-window, bounded-length-59
    /// tail-window proofs; a length-60 input whose first PCM position is 58
    /// or earlier produces the same scan output as the shorter witness
    /// because the scan stops before reaching position 59. This proof owns
    /// length 60, first-match position 59, and scan iterations 60 frontier.
    /// Lengths >= 61 and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(63)]
    fn mp4_first_pcm_selection_bounded_len60_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 60;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
            expected_pcm_layout(&entries[49]),
            expected_pcm_layout(&entries[50]),
            expected_pcm_layout(&entries[51]),
            expected_pcm_layout(&entries[52]),
            expected_pcm_layout(&entries[53]),
            expected_pcm_layout(&entries[54]),
            expected_pcm_layout(&entries[55]),
            expected_pcm_layout(&entries[56]),
            expected_pcm_layout(&entries[57]),
            expected_pcm_layout(&entries[58]),
            expected_pcm_layout(&entries[59]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-61 tail-window first PCM
    /// selection: for the fixed prefix length 61 of the fixed 61-entry
    /// declaration domain where positions 0..=59 are concrete non-PCM fillers
    /// and position 60 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=60 and first-match positions 0..=59 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window, bounded-length-49
    /// tail-window, bounded-length-50 tail-window, bounded-length-51
    /// tail-window, bounded-length-52 tail-window, bounded-length-53
    /// tail-window, bounded-length-54 tail-window, bounded-length-55
    /// tail-window, bounded-length-56 tail-window, bounded-length-57
    /// tail-window, bounded-length-58 tail-window, bounded-length-59
    /// tail-window, bounded-length-60 tail-window proofs; a length-61 input
    /// whose first PCM position is 59 or earlier produces the same scan
    /// output as the shorter witness because the scan stops before reaching
    /// position 60. This proof owns length 61, first-match position 60, and
    /// scan iterations 61 frontier. Lengths >= 62 and arbitrary-length Vec
    /// remain unproven.
    #[kani::proof]
    #[kani::unwind(64)]
    fn mp4_first_pcm_selection_bounded_len61_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 61;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
            expected_pcm_layout(&entries[49]),
            expected_pcm_layout(&entries[50]),
            expected_pcm_layout(&entries[51]),
            expected_pcm_layout(&entries[52]),
            expected_pcm_layout(&entries[53]),
            expected_pcm_layout(&entries[54]),
            expected_pcm_layout(&entries[55]),
            expected_pcm_layout(&entries[56]),
            expected_pcm_layout(&entries[57]),
            expected_pcm_layout(&entries[58]),
            expected_pcm_layout(&entries[59]),
            expected_pcm_layout(&entries[60]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-62 tail-window first PCM
    /// selection: for the fixed prefix length 62 of the fixed 62-entry
    /// declaration domain where positions 0..=60 are concrete non-PCM fillers
    /// and position 61 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=61 and first-match positions 0..=60 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window, bounded-length-49
    /// tail-window, bounded-length-50 tail-window, bounded-length-51
    /// tail-window, bounded-length-52 tail-window, bounded-length-53
    /// tail-window, bounded-length-54 tail-window, bounded-length-55
    /// tail-window, bounded-length-56 tail-window, bounded-length-57
    /// tail-window, bounded-length-58 tail-window, bounded-length-59
    /// tail-window, bounded-length-60 tail-window, bounded-length-61
    /// tail-window proofs; a length-62 input whose first PCM position is 60
    /// or earlier produces the same scan output as the shorter witness
    /// because the scan stops before reaching position 61. This proof owns
    /// length 62, first-match position 61, and scan iterations 62 frontier.
    /// Lengths >= 63 and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(65)]
    fn mp4_first_pcm_selection_bounded_len62_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 62;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
            expected_pcm_layout(&entries[49]),
            expected_pcm_layout(&entries[50]),
            expected_pcm_layout(&entries[51]),
            expected_pcm_layout(&entries[52]),
            expected_pcm_layout(&entries[53]),
            expected_pcm_layout(&entries[54]),
            expected_pcm_layout(&entries[55]),
            expected_pcm_layout(&entries[56]),
            expected_pcm_layout(&entries[57]),
            expected_pcm_layout(&entries[58]),
            expected_pcm_layout(&entries[59]),
            expected_pcm_layout(&entries[60]),
            expected_pcm_layout(&entries[61]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-63 tail-window first PCM
    /// selection: for the fixed prefix length 63 of the fixed 63-entry
    /// declaration domain where positions 0..=61 are concrete non-PCM fillers
    /// and position 62 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=62 and first-match positions 0..=61 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window, bounded-length-49
    /// tail-window, bounded-length-50 tail-window, bounded-length-51
    /// tail-window, bounded-length-52 tail-window, bounded-length-53
    /// tail-window, bounded-length-54 tail-window, bounded-length-55
    /// tail-window, bounded-length-56 tail-window, bounded-length-57
    /// tail-window, bounded-length-58 tail-window, bounded-length-59
    /// tail-window, bounded-length-60 tail-window, bounded-length-61
    /// tail-window, bounded-length-62 tail-window proofs; a length-63 input
    /// whose first PCM position is 61 or earlier produces the same scan
    /// output as the shorter witness because the scan stops before reaching
    /// position 62. This proof owns length 63, first-match position 62, and
    /// scan iterations 63 frontier. Lengths >= 64 and arbitrary-length Vec
    /// remain unproven.
    #[kani::proof]
    #[kani::unwind(66)]
    fn mp4_first_pcm_selection_bounded_len63_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 63;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
            expected_pcm_layout(&entries[49]),
            expected_pcm_layout(&entries[50]),
            expected_pcm_layout(&entries[51]),
            expected_pcm_layout(&entries[52]),
            expected_pcm_layout(&entries[53]),
            expected_pcm_layout(&entries[54]),
            expected_pcm_layout(&entries[55]),
            expected_pcm_layout(&entries[56]),
            expected_pcm_layout(&entries[57]),
            expected_pcm_layout(&entries[58]),
            expected_pcm_layout(&entries[59]),
            expected_pcm_layout(&entries[60]),
            expected_pcm_layout(&entries[61]),
            expected_pcm_layout(&entries[62]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    /// MP4-PCM-EXTRACT-007 C6 bounded-length-64 tail-window first PCM
    /// selection: for the fixed prefix length 64 of the fixed 64-entry
    /// declaration domain where positions 0..=62 are concrete non-PCM fillers
    /// and position 63 is fully symbolic, the production scan returns the first
    /// PCM declaration in declaration order — index, entry, and layout — or
    /// `None` on the exact no-match complement. The scan result is a function
    /// of the entries up to and including the first PCM position, so prefix
    /// lengths 0..=63 and first-match positions 0..=62 are witnessed by the
    /// bounded-length-8, bounded-length-12 tail-window, bounded-length-16
    /// tail-window, bounded-length-18 tail-window, bounded-length-19
    /// tail-window, bounded-length-20 tail-window, bounded-length-21
    /// tail-window, bounded-length-22 tail-window, bounded-length-23
    /// tail-window, bounded-length-24 tail-window, bounded-length-25
    /// tail-window, bounded-length-26 tail-window, bounded-length-27
    /// tail-window, bounded-length-28 tail-window, bounded-length-29
    /// tail-window, bounded-length-30 tail-window, bounded-length-31
    /// tail-window, bounded-length-32 tail-window, bounded-length-33
    /// tail-window, bounded-length-34 tail-window, bounded-length-35
    /// tail-window, bounded-length-36 tail-window, bounded-length-37
    /// tail-window, bounded-length-38 tail-window, bounded-length-39
    /// tail-window, bounded-length-40 tail-window, bounded-length-41
    /// tail-window, bounded-length-42 tail-window, bounded-length-43
    /// tail-window, bounded-length-44 tail-window, bounded-length-45
    /// tail-window, bounded-length-46 tail-window, bounded-length-47
    /// tail-window, bounded-length-48 tail-window, bounded-length-49
    /// tail-window, bounded-length-50 tail-window, bounded-length-51
    /// tail-window, bounded-length-52 tail-window, bounded-length-53
    /// tail-window, bounded-length-54 tail-window, bounded-length-55
    /// tail-window, bounded-length-56 tail-window, bounded-length-57
    /// tail-window, bounded-length-58 tail-window, bounded-length-59
    /// tail-window, bounded-length-60 tail-window, bounded-length-61
    /// tail-window, bounded-length-62 tail-window, bounded-length-63
    /// tail-window proofs; a length-64 input whose first PCM position is 62
    /// or earlier produces the same scan output as the shorter witness
    /// because the scan stops before reaching position 63. This proof owns
    /// length 64, first-match position 63, and scan iterations 64 frontier.
    /// Lengths >= 65 and arbitrary-length Vec remain unproven.
    #[kani::proof]
    #[kani::unwind(67)]
    fn mp4_first_pcm_selection_bounded_len64_tail_exact() {
        let entries = [
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            non_pcm_sound_entry(),
            symbolic_sound_entry(),
        ];
        let len = 64;
        let expected = [
            expected_pcm_layout(&entries[0]),
            expected_pcm_layout(&entries[1]),
            expected_pcm_layout(&entries[2]),
            expected_pcm_layout(&entries[3]),
            expected_pcm_layout(&entries[4]),
            expected_pcm_layout(&entries[5]),
            expected_pcm_layout(&entries[6]),
            expected_pcm_layout(&entries[7]),
            expected_pcm_layout(&entries[8]),
            expected_pcm_layout(&entries[9]),
            expected_pcm_layout(&entries[10]),
            expected_pcm_layout(&entries[11]),
            expected_pcm_layout(&entries[12]),
            expected_pcm_layout(&entries[13]),
            expected_pcm_layout(&entries[14]),
            expected_pcm_layout(&entries[15]),
            expected_pcm_layout(&entries[16]),
            expected_pcm_layout(&entries[17]),
            expected_pcm_layout(&entries[18]),
            expected_pcm_layout(&entries[19]),
            expected_pcm_layout(&entries[20]),
            expected_pcm_layout(&entries[21]),
            expected_pcm_layout(&entries[22]),
            expected_pcm_layout(&entries[23]),
            expected_pcm_layout(&entries[24]),
            expected_pcm_layout(&entries[25]),
            expected_pcm_layout(&entries[26]),
            expected_pcm_layout(&entries[27]),
            expected_pcm_layout(&entries[28]),
            expected_pcm_layout(&entries[29]),
            expected_pcm_layout(&entries[30]),
            expected_pcm_layout(&entries[31]),
            expected_pcm_layout(&entries[32]),
            expected_pcm_layout(&entries[33]),
            expected_pcm_layout(&entries[34]),
            expected_pcm_layout(&entries[35]),
            expected_pcm_layout(&entries[36]),
            expected_pcm_layout(&entries[37]),
            expected_pcm_layout(&entries[38]),
            expected_pcm_layout(&entries[39]),
            expected_pcm_layout(&entries[40]),
            expected_pcm_layout(&entries[41]),
            expected_pcm_layout(&entries[42]),
            expected_pcm_layout(&entries[43]),
            expected_pcm_layout(&entries[44]),
            expected_pcm_layout(&entries[45]),
            expected_pcm_layout(&entries[46]),
            expected_pcm_layout(&entries[47]),
            expected_pcm_layout(&entries[48]),
            expected_pcm_layout(&entries[49]),
            expected_pcm_layout(&entries[50]),
            expected_pcm_layout(&entries[51]),
            expected_pcm_layout(&entries[52]),
            expected_pcm_layout(&entries[53]),
            expected_pcm_layout(&entries[54]),
            expected_pcm_layout(&entries[55]),
            expected_pcm_layout(&entries[56]),
            expected_pcm_layout(&entries[57]),
            expected_pcm_layout(&entries[58]),
            expected_pcm_layout(&entries[59]),
            expected_pcm_layout(&entries[60]),
            expected_pcm_layout(&entries[61]),
            expected_pcm_layout(&entries[62]),
            expected_pcm_layout(&entries[63]),
        ];
        let actual = first_pcm_declaration(&entries[..len]);

        match actual {
            Some((index, entry, layout)) => {
                assert!(index < len);
                assert_eq!(
                    layout,
                    expected[index].expect("selected index is a PCM declaration")
                );
                assert_same_sound_entry(entry, &entries[index]);
                for prior in 0..index {
                    assert!(expected[prior].is_none());
                }
            }
            None => {
                for j in 0..len {
                    assert!(expected[j].is_none());
                }
            }
        }
    }

    #[kani::proof]
    fn mp4_sample_byte_range_exact() {
        let offset: u64 = kani::any();
        let size: u32 = kani::any();
        let data_len: usize = kani::any();
        let actual = mp4_sample_byte_range(offset, size, data_len);

        let end_wide = u128::from(offset) + u128::from(size);
        let overflows_u64 = end_wide > u128::from(u64::MAX);
        let fits_usize = end_wide <= usize::MAX as u128;
        let end_in_len = end_wide <= data_len as u128;
        let accept = !overflows_u64 && fits_usize && end_in_len;

        assert_eq!(actual.is_ok(), accept);
        assert_eq!(actual.is_err(), !accept);
        match actual {
            Ok(range) => {
                assert_eq!(range.start as u128, u128::from(offset));
                assert_eq!(range.end as u128, end_wide);
                assert!(range.start <= range.end);
                assert!(range.end <= data_len);
            }
            Err(error) => {
                assert_eq!(error == Mp4SampleRangeError::OffsetOverflow, overflows_u64);
                assert_eq!(error == Mp4SampleRangeError::ExtendsPastEnd, !overflows_u64);
            }
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum StreamCopyRangeStatus {
        Valid,
        Overflow,
        ExtendsPastEnd,
    }

    #[derive(Debug, Clone, Copy)]
    struct StreamCopyInputEntry {
        offset: u64,
        size: u32,
        sd: u32,
        status: StreamCopyRangeStatus,
    }

    const STREAM_COPY_DATA_LEN: usize = 10;
    const STREAM_COPY_OUTPUT_CAPACITY: usize = 6;
    const STREAM_COPY_BYTE_ALPHABET: [u8; 4] = [0, 1, 2, 255];
    const STREAM_COPY_VALID_RANGES: [(u64, u32, StreamCopyRangeStatus); 8] = [
        (0, 2, StreamCopyRangeStatus::Valid),
        (1, 1, StreamCopyRangeStatus::Valid),
        (2, 0, StreamCopyRangeStatus::Valid),
        (4, 2, StreamCopyRangeStatus::Valid),
        (5, 1, StreamCopyRangeStatus::Valid),
        (8, 2, StreamCopyRangeStatus::Valid),
        (10, 0, StreamCopyRangeStatus::Valid),
        (6, 1, StreamCopyRangeStatus::Valid),
    ];
    const STREAM_COPY_FIRST_ERROR_RANGES: [(u64, u32, StreamCopyRangeStatus); 8] = [
        (0, 2, StreamCopyRangeStatus::Valid),
        (2, 0, StreamCopyRangeStatus::Valid),
        (5, 1, StreamCopyRangeStatus::Valid),
        (8, 2, StreamCopyRangeStatus::Valid),
        (9, 2, StreamCopyRangeStatus::ExtendsPastEnd),
        (10, 1, StreamCopyRangeStatus::ExtendsPastEnd),
        (11, 0, StreamCopyRangeStatus::ExtendsPastEnd),
        (u64::MAX, 1, StreamCopyRangeStatus::Overflow),
    ];

    fn stream_copy_byte(selector: u8) -> u8 {
        STREAM_COPY_BYTE_ALPHABET[usize::from(selector & 3)]
    }

    fn symbolic_stream_copy_data() -> [u8; STREAM_COPY_DATA_LEN] {
        let selectors: [u8; STREAM_COPY_DATA_LEN] = kani::any();
        [
            stream_copy_byte(selectors[0]),
            stream_copy_byte(selectors[1]),
            stream_copy_byte(selectors[2]),
            stream_copy_byte(selectors[3]),
            stream_copy_byte(selectors[4]),
            stream_copy_byte(selectors[5]),
            stream_copy_byte(selectors[6]),
            stream_copy_byte(selectors[7]),
            stream_copy_byte(selectors[8]),
            stream_copy_byte(selectors[9]),
        ]
    }

    fn stream_copy_entry(
        table: &[(u64, u32, StreamCopyRangeStatus); 8],
        range_selector: u8,
        sd_selector: u8,
    ) -> StreamCopyInputEntry {
        let (offset, size, status) = table[usize::from(range_selector & 7)];
        StreamCopyInputEntry {
            offset,
            size,
            sd: u32::from(sd_selector % 3),
            status,
        }
    }

    fn symbolic_stream_copy_entries(
        table: &[(u64, u32, StreamCopyRangeStatus); 8],
    ) -> [StreamCopyInputEntry; 3] {
        [
            stream_copy_entry(table, kani::any(), kani::any()),
            stream_copy_entry(table, kani::any(), kani::any()),
            stream_copy_entry(table, kani::any(), kani::any()),
        ]
    }

    fn stream_copy_tuple_entries(entries: [StreamCopyInputEntry; 3]) -> [(u64, u32, u32); 3] {
        entries.map(|entry| (entry.offset, entry.size, entry.sd))
    }

    fn stream_copy_order(mask: u8) -> ([usize; 3], usize) {
        match mask {
            0 => ([3, 3, 3], 0),
            1 => ([0, 3, 3], 1),
            2 => ([1, 3, 3], 1),
            3 => ([0, 1, 3], 2),
            4 => ([2, 3, 3], 1),
            5 => ([0, 2, 3], 2),
            6 => ([1, 2, 3], 2),
            7 => ([0, 1, 2], 3),
            _ => ([3, 3, 3], 0),
        }
    }

    fn write_stream_copy_entry(
        expected: &mut [u8; STREAM_COPY_OUTPUT_CAPACITY],
        written: usize,
        data: &[u8; STREAM_COPY_DATA_LEN],
        entry: StreamCopyInputEntry,
    ) -> usize {
        let start = entry.offset as usize;
        if entry.size >= 1 {
            expected[written] = data[start];
        }
        if entry.size == 2 {
            expected[written + 1] = data[start + 1];
        }
        written + entry.size as usize
    }

    fn expected_stream_copy(
        data: &[u8; STREAM_COPY_DATA_LEN],
        entries: [StreamCopyInputEntry; 3],
        target_sd: u32,
    ) -> ([u8; STREAM_COPY_OUTPUT_CAPACITY], usize) {
        let mask = u8::from(entries[0].sd == target_sd)
            | (u8::from(entries[1].sd == target_sd) << 1)
            | (u8::from(entries[2].sd == target_sd) << 2);
        let (order, count) = stream_copy_order(mask);
        let mut expected = [0u8; STREAM_COPY_OUTPUT_CAPACITY];
        let mut written = 0usize;
        if count > 0 {
            written = write_stream_copy_entry(&mut expected, written, data, entries[order[0]]);
        }
        if count > 1 {
            written = write_stream_copy_entry(&mut expected, written, data, entries[order[1]]);
        }
        if count > 2 {
            written = write_stream_copy_entry(&mut expected, written, data, entries[order[2]]);
        }
        (expected, written)
    }

    fn stream_copy_output_exact(
        actual: &[u8],
        expected: &[u8; STREAM_COPY_OUTPUT_CAPACITY],
        expected_len: usize,
    ) -> bool {
        actual.len() == expected_len
            && (expected_len < 1 || actual[0] == expected[0])
            && (expected_len < 2 || actual[1] == expected[1])
            && (expected_len < 3 || actual[2] == expected[2])
            && (expected_len < 4 || actual[3] == expected[3])
            && (expected_len < 5 || actual[4] == expected[4])
            && (expected_len < 6 || actual[5] == expected[5])
    }

    fn assert_expected_stream_copy(
        actual: &[u8],
        data: &[u8; STREAM_COPY_DATA_LEN],
        entries: [StreamCopyInputEntry; 3],
        target_sd: u32,
    ) {
        let (expected, expected_len) = expected_stream_copy(data, entries, target_sd);
        assert!(stream_copy_output_exact(actual, &expected, expected_len));
    }

    macro_rules! exact_reason_bytes {
        ($reason:expr, $expected:expr, [$($index:literal),+ $(,)?]) => {{
            let reason = $reason.as_bytes();
            let expected: &[u8] = $expected;
            reason.len() == expected.len() $(&& reason[$index] == expected[$index])+
        }};
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum StreamCopyErrorKind {
        OffsetOverflow,
        ExtendsPastEnd,
        Unexpected,
    }

    fn stream_copy_error_kind(reason: &str) -> StreamCopyErrorKind {
        if exact_reason_bytes!(
            reason,
            b"sample offset overflows",
            [
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22
            ]
        ) {
            StreamCopyErrorKind::OffsetOverflow
        } else if exact_reason_bytes!(
            reason,
            b"sample extends past end of file",
            [
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22,
                23, 24, 25, 26, 27, 28, 29, 30
            ]
        ) {
            StreamCopyErrorKind::ExtendsPastEnd
        } else {
            StreamCopyErrorKind::Unexpected
        }
    }

    fn stream_copy_error_message(status: StreamCopyRangeStatus) -> Option<&'static str> {
        match status {
            StreamCopyRangeStatus::Valid => None,
            StreamCopyRangeStatus::Overflow => Some("sample offset overflows"),
            StreamCopyRangeStatus::ExtendsPastEnd => Some("sample extends past end of file"),
        }
    }

    fn expected_stream_copy_first_error(
        entries: [StreamCopyInputEntry; 3],
        target_sd: u32,
    ) -> Option<&'static str> {
        let first = stream_copy_error_message(entries[0].status);
        if entries[0].sd == target_sd && first.is_some() {
            return first;
        }
        let second = stream_copy_error_message(entries[1].status);
        if entries[1].sd == target_sd && second.is_some() {
            return second;
        }
        let third = stream_copy_error_message(entries[2].status);
        if entries[2].sd == target_sd && third.is_some() {
            return third;
        }
        None
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn mp4_extract_sample_bytes_copy_order_bounded_exact() {
        let data = symbolic_stream_copy_data();
        let entries = symbolic_stream_copy_entries(&STREAM_COPY_VALID_RANGES);
        let target_sd = u32::from(kani::any::<u8>() % 3);
        let samples = stream_copy_tuple_entries(entries);
        let map = ChunkMap {
            samples: samples.to_vec(),
        };

        let actual = extract_sample_bytes(&data, &map, target_sd);
        let Ok(bytes) = actual else {
            panic!("valid representative ranges must be accepted")
        };
        assert_expected_stream_copy(&bytes, &data, entries, target_sd);
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn mp4_extract_sample_bytes_first_error_bounded_exact() {
        let data = symbolic_stream_copy_data();
        let entries = symbolic_stream_copy_entries(&STREAM_COPY_FIRST_ERROR_RANGES);
        let target_sd = u32::from(kani::any::<u8>() % 3);
        let samples = stream_copy_tuple_entries(entries);
        let map = ChunkMap {
            samples: samples.to_vec(),
        };

        let actual = extract_sample_bytes(&data, &map, target_sd);
        let expected_error = expected_stream_copy_first_error(entries, target_sd);
        match (actual, expected_error) {
            (Ok(bytes), None) => {
                assert_expected_stream_copy(&bytes, &data, entries, target_sd);
            }
            (Err(MediaError::Malformed { reason }), Some(expected)) => {
                assert_eq!(
                    stream_copy_error_kind(&reason),
                    stream_copy_error_kind(expected)
                );
                assert_ne!(
                    stream_copy_error_kind(&reason),
                    StreamCopyErrorKind::Unexpected
                );
            }
            (Ok(_), Some(_)) => panic!("first selected invalid sample must be reported"),
            (Err(MediaError::Malformed { .. }), None) => {
                panic!("unselected invalid samples must be ignored")
            }
            (Err(_), _) => panic!("sample range failures must remain malformed errors"),
        }
    }

    const CONNECTION_COPY_DATA_LEN: usize = 8;
    const CONNECTION_COPY_ALPHABET: [u8; 4] = [0, 1, 2, 255];
    const CONNECTION_COPY_RANGES: [(u64, u32, StreamCopyRangeStatus); 8] = [
        (0, 0, StreamCopyRangeStatus::Valid),
        (0, 1, StreamCopyRangeStatus::Valid),
        (1, 2, StreamCopyRangeStatus::Valid),
        (6, 2, StreamCopyRangeStatus::Valid),
        (8, 0, StreamCopyRangeStatus::Valid),
        (8, 1, StreamCopyRangeStatus::ExtendsPastEnd),
        (7, 2, StreamCopyRangeStatus::ExtendsPastEnd),
        (u64::MAX, 1, StreamCopyRangeStatus::Overflow),
    ];

    fn connection_copy_byte(selector: u8) -> u8 {
        CONNECTION_COPY_ALPHABET[usize::from(selector & 3)]
    }

    fn symbolic_connection_copy_data() -> [u8; CONNECTION_COPY_DATA_LEN] {
        let selectors: [u8; CONNECTION_COPY_DATA_LEN] = kani::any();
        [
            connection_copy_byte(selectors[0]),
            connection_copy_byte(selectors[1]),
            connection_copy_byte(selectors[2]),
            connection_copy_byte(selectors[3]),
            connection_copy_byte(selectors[4]),
            connection_copy_byte(selectors[5]),
            connection_copy_byte(selectors[6]),
            connection_copy_byte(selectors[7]),
        ]
    }

    fn connection_copy_prefix_exact(out: &[u8], prefix: [u8; 2], prefix_len: usize) -> bool {
        out.len() >= prefix_len
            && (prefix_len < 1 || out[0] == prefix[0])
            && (prefix_len < 2 || out[1] == prefix[1])
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn mp4_extract_sample_bytes_prefix_step_bounded_exact() {
        let data = symbolic_connection_copy_data();
        let prefix_selectors: [u8; 2] = kani::any();
        let prefix = [
            connection_copy_byte(prefix_selectors[0]),
            connection_copy_byte(prefix_selectors[1]),
        ];
        let prefix_len = usize::from(kani::any::<u8>() % 3);
        let mut out = Vec::new();
        if prefix_len >= 1 {
            out.push(prefix[0]);
        }
        if prefix_len >= 2 {
            out.push(prefix[1]);
        }
        let (offset, size, status) = CONNECTION_COPY_RANGES[usize::from(kani::any::<u8>() & 7)];
        let entry_sd = u32::from(kani::any::<u8>() % 3);
        let target_sd = u32::from(kani::any::<u8>() % 3);

        let actual = append_mp4_sample_bytes(&data, &mut out, offset, size, entry_sd, target_sd);

        assert!(connection_copy_prefix_exact(&out, prefix, prefix_len));
        if entry_sd != target_sd {
            let Ok(selected) = actual else {
                panic!("unselected entries must be skipped before range validation")
            };
            assert!(!selected);
            assert_eq!(out.len(), prefix_len);
            return;
        }

        if status != StreamCopyRangeStatus::Valid {
            let Err(MediaError::Malformed { reason }) = actual else {
                panic!("selected invalid range must be reported")
            };
            let expected_kind = if status == StreamCopyRangeStatus::Overflow {
                StreamCopyErrorKind::OffsetOverflow
            } else {
                StreamCopyErrorKind::ExtendsPastEnd
            };
            assert_eq!(stream_copy_error_kind(&reason), expected_kind);
            assert_eq!(out.len(), prefix_len);
            return;
        }

        let Ok(selected) = actual else {
            panic!("selected valid range must be copied")
        };
        assert!(selected);
        assert_eq!(out.len(), prefix_len + size as usize);
        let start = offset as usize;
        if size >= 1 {
            assert_eq!(out[prefix_len], data[start]);
        }
        if size == 2 {
            assert_eq!(out[prefix_len + 1], data[start + 1]);
        }
    }

    fn expected_pcm_integer_sample<const WIDTH: usize>(
        storage: [u8; 4],
        signed: bool,
        big_endian: bool,
    ) -> f64 {
        let mut raw = 0u128;
        let mut weight = 1u128;
        for position in 0..WIDTH {
            let index = if big_endian {
                WIDTH - 1 - position
            } else {
                position
            };
            raw += u128::from(storage[index]) * weight;
            weight *= 256;
        }
        let bits = (WIDTH * 8) as u32;
        if signed {
            let sign_bit = 1u128 << (bits - 1);
            let modulus = 1i128 << bits;
            let raw = raw as i128;
            let value = if raw as u128 & sign_bit != 0 {
                raw - modulus
            } else {
                raw
            };
            value as f64
        } else {
            raw as f64 - (1u128 << (bits - 1)) as f64
        }
    }

    fn verify_pcm_integer_sample_width<const WIDTH: usize>() {
        let storage: [u8; 4] = kani::any();
        let signed: bool = kani::any();
        let big_endian: bool = kani::any();
        let actual =
            decode_pcm_integer_sample(&storage[..WIDTH], signed, big_endian, (WIDTH * 8) as u16);
        let expected = expected_pcm_integer_sample::<WIDTH>(storage, signed, big_endian);
        assert_eq!(actual, expected);
    }

    #[kani::proof]
    #[kani::unwind(2)]
    fn mp4_pcm_integer_sample_width8_exact() {
        verify_pcm_integer_sample_width::<1>();
    }

    #[kani::proof]
    #[kani::unwind(3)]
    fn mp4_pcm_integer_sample_width16_exact() {
        verify_pcm_integer_sample_width::<2>();
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn mp4_pcm_integer_sample_width24_exact() {
        verify_pcm_integer_sample_width::<3>();
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn mp4_pcm_integer_sample_width32_exact() {
        verify_pcm_integer_sample_width::<4>();
    }

    fn expected_float_wire_bits<const WIDTH: usize>(bytes: [u8; WIDTH], big_endian: bool) -> u64 {
        let mut bits = 0;
        for digit in 0..WIDTH {
            let index = if big_endian { WIDTH - 1 - digit } else { digit };
            bits |= u64::from(bytes[index]) << (8 * digit);
        }
        bits
    }

    fn expected_widened_non_nan_bits(sign: u64, exponent: u32, fraction: u32) -> u64 {
        match (exponent, fraction) {
            (0xff, _) => sign | (0x7ffu64 << 52),
            (0, 0) => sign,
            (0, _) => {
                let highest = 31 - fraction.leading_zeros();
                let remainder = fraction ^ (1 << highest);
                sign | (u64::from(highest + 874) << 52) | (u64::from(remainder) << (52 - highest))
            }
            _ => sign | (u64::from(exponent + 896) << 52) | (u64::from(fraction) << 29),
        }
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn mp4_pcm_float32_sample_exact() {
        let bytes: [u8; 4] = kani::any();
        let big_endian: bool = kani::any();
        let actual = decode_pcm_f32_sample(bytes, big_endian).to_bits();
        let wire = expected_float_wire_bits(bytes, big_endian) as u32;
        let sign = u64::from(wire >> 31) << 63;
        let exponent = (wire >> 23) & 0xff;
        let fraction = wire & 0x7f_ffff;
        if exponent == 0xff && fraction != 0 {
            assert_eq!((actual >> 52) & 0x7ff, 0x7ff);
            assert_ne!(actual & ((1u64 << 52) - 1), 0);
        } else {
            assert_eq!(
                actual,
                expected_widened_non_nan_bits(sign, exponent, fraction)
            );
        }
    }

    #[kani::proof]
    #[kani::unwind(9)]
    fn mp4_pcm_float64_sample_exact() {
        let bytes: [u8; 8] = kani::any();
        let big_endian: bool = kani::any();
        assert_eq!(
            decode_pcm_f64_sample(bytes, big_endian).to_bits(),
            expected_float_wire_bits(bytes, big_endian)
        );
    }

    fn expected_decode_pcm_validation(
        float: bool,
        bits: u16,
        channels: u16,
        data_len: usize,
    ) -> PcmDecodeValidation {
        let Some(width) = expected_pcm_width(float, bits) else {
            return PcmDecodeValidation::UnsupportedWidth;
        };
        if (data_len as u128) % (width as u128) != 0 {
            return PcmDecodeValidation::MidSample;
        }
        if channels == 0 {
            return if data_len == 0 {
                PcmDecodeValidation::Accept { width }
            } else {
                PcmDecodeValidation::MidFrame
            };
        }
        let frame_width = (width as u128) * u128::from(channels);
        if (data_len as u128) % frame_width != 0 {
            PcmDecodeValidation::MidFrame
        } else {
            PcmDecodeValidation::Accept { width }
        }
    }

    #[kani::proof]
    fn mp4_decode_pcm_validation_bounded_exact() {
        let float: bool = kani::any();
        let bits: u16 = kani::any();
        let channels: u16 = kani::any();
        let shape_selector: u8 = kani::any();
        let shape_width = expected_pcm_width(float, bits).unwrap_or(1);
        let ch = usize::from(channels);
        let data_len = match shape_selector & 7 {
            0 => 0,
            1 => 1,
            2 => shape_width,
            3 => shape_width + 1,
            4 => shape_width * ch,
            5 => shape_width * (ch + 1),
            6 => shape_width * ch * 2,
            _ => shape_width * ch * 2 + 1,
        };

        let actual = pcm_decode_validation(float, bits, channels, data_len);
        let expected = expected_decode_pcm_validation(float, bits, channels, data_len);
        assert_eq!(actual, expected);
    }

    const PCM_STREAM_BYTE_ALPHABET: [u8; 8] = [0x00, 0x01, 0x7f, 0x80, 0xfe, 0xff, 0x55, 0xaa];

    fn pcm_stream_byte(selector: u8) -> u8 {
        PCM_STREAM_BYTE_ALPHABET[usize::from(selector & 7)]
    }

    fn symbolic_pcm_stream_storage() -> [u8; 16] {
        let selectors: [u8; 16] = kani::any();
        [
            pcm_stream_byte(selectors[0]),
            pcm_stream_byte(selectors[1]),
            pcm_stream_byte(selectors[2]),
            pcm_stream_byte(selectors[3]),
            pcm_stream_byte(selectors[4]),
            pcm_stream_byte(selectors[5]),
            pcm_stream_byte(selectors[6]),
            pcm_stream_byte(selectors[7]),
            pcm_stream_byte(selectors[8]),
            pcm_stream_byte(selectors[9]),
            pcm_stream_byte(selectors[10]),
            pcm_stream_byte(selectors[11]),
            pcm_stream_byte(selectors[12]),
            pcm_stream_byte(selectors[13]),
            pcm_stream_byte(selectors[14]),
            pcm_stream_byte(selectors[15]),
        ]
    }

    fn symbolic_pcm_stream_storage_wide() -> [u8; 24] {
        let selectors: [u8; 24] = kani::any();
        [
            pcm_stream_byte(selectors[0]),
            pcm_stream_byte(selectors[1]),
            pcm_stream_byte(selectors[2]),
            pcm_stream_byte(selectors[3]),
            pcm_stream_byte(selectors[4]),
            pcm_stream_byte(selectors[5]),
            pcm_stream_byte(selectors[6]),
            pcm_stream_byte(selectors[7]),
            pcm_stream_byte(selectors[8]),
            pcm_stream_byte(selectors[9]),
            pcm_stream_byte(selectors[10]),
            pcm_stream_byte(selectors[11]),
            pcm_stream_byte(selectors[12]),
            pcm_stream_byte(selectors[13]),
            pcm_stream_byte(selectors[14]),
            pcm_stream_byte(selectors[15]),
            pcm_stream_byte(selectors[16]),
            pcm_stream_byte(selectors[17]),
            pcm_stream_byte(selectors[18]),
            pcm_stream_byte(selectors[19]),
            pcm_stream_byte(selectors[20]),
            pcm_stream_byte(selectors[21]),
            pcm_stream_byte(selectors[22]),
            pcm_stream_byte(selectors[23]),
        ]
    }

    const PCM_STREAM_CHANNELS: u16 = 2;
    const PCM_STREAM_FRAMES: usize = 2;
    const PCM_STREAM_SAMPLES: usize = 4;

    fn expected_pcm_stream_sample<const WIDTH: usize>(
        storage: &[u8],
        sample_index: usize,
        signed: bool,
        big_endian: bool,
    ) -> f64 {
        let mut sample_storage = [0u8; 4];
        for byte_index in 0..WIDTH {
            sample_storage[byte_index] = storage[sample_index * WIDTH + byte_index];
        }
        expected_pcm_integer_sample::<WIDTH>(sample_storage, signed, big_endian)
    }

    fn assert_pcm_stream_position<const WIDTH: usize>(
        samples: &[f64],
        storage: &[u8],
        channels: u16,
        frame: usize,
        channel: usize,
        signed: bool,
        big_endian: bool,
    ) {
        let sample_index = frame * usize::from(channels) + channel;
        assert_eq!(
            samples[sample_index],
            expected_pcm_stream_sample::<WIDTH>(storage, sample_index, signed, big_endian)
        );
    }

    fn verify_pcm_integer_stream_order_width<const WIDTH: usize>() {
        let storage = symbolic_pcm_stream_storage();
        let signed: bool = kani::any();
        let big_endian: bool = kani::any();
        let data_len = WIDTH * usize::from(PCM_STREAM_CHANNELS) * PCM_STREAM_FRAMES;
        let layout = PcmLayout {
            float: false,
            signed,
            big_endian,
            bits: (WIDTH * 8) as u16,
            channels: PCM_STREAM_CHANNELS,
            sample_rate: 48_000,
        };

        let actual = decode_pcm_bytes(&layout, &storage[..data_len]);
        let Ok((samples, _)) = actual else {
            panic!("valid fixed small integer stream must be accepted")
        };
        assert_eq!(samples.len(), PCM_STREAM_SAMPLES);
        assert_pcm_stream_position::<WIDTH>(
            &samples,
            &storage,
            PCM_STREAM_CHANNELS,
            0,
            0,
            signed,
            big_endian,
        );
        assert_pcm_stream_position::<WIDTH>(
            &samples,
            &storage,
            PCM_STREAM_CHANNELS,
            0,
            1,
            signed,
            big_endian,
        );
        assert_pcm_stream_position::<WIDTH>(
            &samples,
            &storage,
            PCM_STREAM_CHANNELS,
            1,
            0,
            signed,
            big_endian,
        );
        assert_pcm_stream_position::<WIDTH>(
            &samples,
            &storage,
            PCM_STREAM_CHANNELS,
            1,
            1,
            signed,
            big_endian,
        );
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn mp4_decode_pcm_integer_stream_order_width8_bounded_exact() {
        verify_pcm_integer_stream_order_width::<1>();
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn mp4_decode_pcm_integer_stream_order_width16_bounded_exact() {
        verify_pcm_integer_stream_order_width::<2>();
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn mp4_decode_pcm_integer_stream_order_width24_bounded_exact() {
        verify_pcm_integer_stream_order_width::<3>();
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn mp4_decode_pcm_integer_stream_order_width32_bounded_exact() {
        verify_pcm_integer_stream_order_width::<4>();
    }

    fn symbolic_float_wire32() -> [u8; 4] {
        let [a, b, c, d]: [u8; 4] = kani::any();
        [
            pcm_stream_byte(a),
            pcm_stream_byte(b),
            pcm_stream_byte(c),
            pcm_stream_byte(d),
        ]
    }

    fn symbolic_float_wire64() -> [u8; 8] {
        let [a, b, c, d] = symbolic_float_wire32();
        let [e, f, g, h] = symbolic_float_wire32();
        [a, b, c, d, e, f, g, h]
    }

    fn verify_pcm_float_stream_order<const WIDTH: usize>(
        storage: [[u8; WIDTH]; PCM_STREAM_SAMPLES],
        format: SampleFormat,
        expected_non_nan_bits: impl Fn(u64) -> Option<u64>,
    ) {
        let big_endian: bool = kani::any();
        let layout = PcmLayout {
            float: true,
            signed: true,
            big_endian,
            bits: (WIDTH * 8) as u16,
            channels: PCM_STREAM_CHANNELS,
            sample_rate: 48_000,
        };
        let wire = storage.as_flattened();
        let Ok((samples, actual_format)) = decode_pcm_bytes(&layout, wire) else {
            panic!("valid fixed small float stream must be accepted")
        };
        assert_eq!(samples.len(), PCM_STREAM_SAMPLES);
        assert_eq!(actual_format, format);
        for (frame, channel) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            let i = frame * usize::from(PCM_STREAM_CHANNELS) + channel;
            let start = i * WIDTH;
            let bytes: [u8; WIDTH] = wire[start..start + WIDTH].try_into().unwrap();
            let expected = expected_non_nan_bits(expected_float_wire_bits(bytes, big_endian));
            match expected {
                Some(bits) => assert_eq!(samples[i].to_bits(), bits, "float stream sample bits"),
                None => assert!(samples[i].is_nan(), "float stream sample NaN class"),
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn mp4_decode_pcm_float_stream_order_width32_bounded_exact() {
        verify_pcm_float_stream_order(
            [
                symbolic_float_wire32(),
                symbolic_float_wire32(),
                symbolic_float_wire32(),
                symbolic_float_wire32(),
            ],
            SampleFormat::Float32,
            |wire| {
                let exponent = ((wire >> 23) & 0xff) as u32;
                let fraction = (wire & 0x7f_ffff) as u32;
                if exponent == 0xff && fraction != 0 {
                    None
                } else {
                    let sign = (wire >> 31) << 63;
                    Some(expected_widened_non_nan_bits(sign, exponent, fraction))
                }
            },
        );
    }

    #[kani::proof]
    #[kani::unwind(9)]
    fn mp4_decode_pcm_float_stream_order_width64_bounded_exact() {
        verify_pcm_float_stream_order(
            [
                symbolic_float_wire64(),
                symbolic_float_wire64(),
                symbolic_float_wire64(),
                symbolic_float_wire64(),
            ],
            SampleFormat::Float64,
            |wire| ((wire & 0x7fff_ffff_ffff_ffff) <= 0x7ff0_0000_0000_0000).then_some(wire),
        );
    }

    const PCM_STREAM_SHAPE_LE3: [(usize, usize); 5] = [(1, 1), (1, 2), (2, 1), (1, 3), (3, 1)];
    const PCM_STREAM_SHAPE_EQ4: [(usize, usize); 2] = [(1, 4), (4, 1)];
    const PCM_STREAM_SHAPE_WIDE: [(usize, usize); 6] =
        [(1, 5), (5, 1), (1, 6), (6, 1), (2, 3), (3, 2)];

    fn verify_pcm_integer_stream_order_shapes<const WIDTH: usize>(
        storage: &[u8],
        shapes: &[(usize, usize)],
    ) {
        let signed: bool = kani::any();
        let big_endian: bool = kani::any();
        for &(channels, frames) in shapes {
            let data_len = WIDTH * channels * frames;
            let layout = PcmLayout {
                float: false,
                signed,
                big_endian,
                bits: (WIDTH * 8) as u16,
                channels: channels as u16,
                sample_rate: 48_000,
            };
            let Ok((samples, actual_format)) = decode_pcm_bytes(&layout, &storage[..data_len])
            else {
                panic!("valid fixed small integer stream must be accepted")
            };
            assert_eq!(samples.len(), channels * frames);
            let expected_format = match (WIDTH, signed) {
                (1, false) => SampleFormat::PcmU8,
                (1, true) => SampleFormat::PcmS8,
                (2, _) => SampleFormat::PcmS16,
                (3, _) => SampleFormat::PcmS24,
                (4, _) => SampleFormat::PcmS32,
                _ => unreachable!("shape proofs only cover widths 1..=4"),
            };
            assert_eq!(actual_format, expected_format);
            for frame in 0..frames {
                for channel in 0..channels {
                    assert_pcm_stream_position::<WIDTH>(
                        &samples,
                        storage,
                        channels as u16,
                        frame,
                        channel,
                        signed,
                        big_endian,
                    );
                }
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_integer_shape_le3_width8_bounded_exact() {
        verify_pcm_integer_stream_order_shapes::<1>(
            &symbolic_pcm_stream_storage(),
            &PCM_STREAM_SHAPE_LE3,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_integer_shape_le3_width16_bounded_exact() {
        verify_pcm_integer_stream_order_shapes::<2>(
            &symbolic_pcm_stream_storage(),
            &PCM_STREAM_SHAPE_LE3,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_integer_shape_le3_width24_bounded_exact() {
        verify_pcm_integer_stream_order_shapes::<3>(
            &symbolic_pcm_stream_storage(),
            &PCM_STREAM_SHAPE_LE3,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_integer_shape_le3_width32_bounded_exact() {
        verify_pcm_integer_stream_order_shapes::<4>(
            &symbolic_pcm_stream_storage(),
            &PCM_STREAM_SHAPE_LE3,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_integer_shape_eq4_width8_bounded_exact() {
        verify_pcm_integer_stream_order_shapes::<1>(
            &symbolic_pcm_stream_storage(),
            &PCM_STREAM_SHAPE_EQ4,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_integer_shape_eq4_width16_bounded_exact() {
        verify_pcm_integer_stream_order_shapes::<2>(
            &symbolic_pcm_stream_storage(),
            &PCM_STREAM_SHAPE_EQ4,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_integer_shape_eq4_width24_bounded_exact() {
        verify_pcm_integer_stream_order_shapes::<3>(
            &symbolic_pcm_stream_storage(),
            &PCM_STREAM_SHAPE_EQ4,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_integer_shape_eq4_width32_bounded_exact() {
        verify_pcm_integer_stream_order_shapes::<4>(
            &symbolic_pcm_stream_storage(),
            &PCM_STREAM_SHAPE_EQ4,
        );
    }

    fn verify_pcm_float_stream_order_shapes<const WIDTH: usize, const SAMPLES: usize>(
        storage: [[u8; WIDTH]; SAMPLES],
        format: SampleFormat,
        expected_non_nan_bits: impl Fn(u64) -> Option<u64>,
        shapes: &[(usize, usize)],
    ) {
        let big_endian: bool = kani::any();
        let wire = storage.as_flattened();
        for &(channels, frames) in shapes {
            let data_len = WIDTH * channels * frames;
            let layout = PcmLayout {
                float: true,
                signed: true,
                big_endian,
                bits: (WIDTH * 8) as u16,
                channels: channels as u16,
                sample_rate: 48_000,
            };
            let Ok((samples, actual_format)) = decode_pcm_bytes(&layout, &wire[..data_len]) else {
                panic!("valid fixed small float stream must be accepted")
            };
            assert_eq!(samples.len(), channels * frames);
            assert_eq!(actual_format, format);
            for frame in 0..frames {
                for channel in 0..channels {
                    let i = frame * channels + channel;
                    let start = i * WIDTH;
                    let bytes: [u8; WIDTH] = wire[start..start + WIDTH].try_into().unwrap();
                    let expected =
                        expected_non_nan_bits(expected_float_wire_bits(bytes, big_endian));
                    match expected {
                        Some(bits) => {
                            assert_eq!(samples[i].to_bits(), bits, "float stream sample bits")
                        }
                        None => assert!(samples[i].is_nan(), "float stream sample NaN class"),
                    }
                }
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_float_shape_le3_width32_bounded_exact() {
        verify_pcm_float_stream_order_shapes::<4, 4>(
            [
                symbolic_float_wire32(),
                symbolic_float_wire32(),
                symbolic_float_wire32(),
                symbolic_float_wire32(),
            ],
            SampleFormat::Float32,
            |wire| {
                let exponent = ((wire >> 23) & 0xff) as u32;
                let fraction = (wire & 0x7f_ffff) as u32;
                if exponent == 0xff && fraction != 0 {
                    None
                } else {
                    let sign = (wire >> 31) << 63;
                    Some(expected_widened_non_nan_bits(sign, exponent, fraction))
                }
            },
            &PCM_STREAM_SHAPE_LE3,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_float_shape_le3_width64_bounded_exact() {
        verify_pcm_float_stream_order_shapes::<8, 4>(
            [
                symbolic_float_wire64(),
                symbolic_float_wire64(),
                symbolic_float_wire64(),
                symbolic_float_wire64(),
            ],
            SampleFormat::Float64,
            |wire| ((wire & 0x7fff_ffff_ffff_ffff) <= 0x7ff0_0000_0000_0000).then_some(wire),
            &PCM_STREAM_SHAPE_LE3,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_float_shape_eq4_width32_bounded_exact() {
        verify_pcm_float_stream_order_shapes::<4, 4>(
            [
                symbolic_float_wire32(),
                symbolic_float_wire32(),
                symbolic_float_wire32(),
                symbolic_float_wire32(),
            ],
            SampleFormat::Float32,
            |wire| {
                let exponent = ((wire >> 23) & 0xff) as u32;
                let fraction = (wire & 0x7f_ffff) as u32;
                if exponent == 0xff && fraction != 0 {
                    None
                } else {
                    let sign = (wire >> 31) << 63;
                    Some(expected_widened_non_nan_bits(sign, exponent, fraction))
                }
            },
            &PCM_STREAM_SHAPE_EQ4,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_float_shape_eq4_width64_bounded_exact() {
        verify_pcm_float_stream_order_shapes::<8, 4>(
            [
                symbolic_float_wire64(),
                symbolic_float_wire64(),
                symbolic_float_wire64(),
                symbolic_float_wire64(),
            ],
            SampleFormat::Float64,
            |wire| ((wire & 0x7fff_ffff_ffff_ffff) <= 0x7ff0_0000_0000_0000).then_some(wire),
            &PCM_STREAM_SHAPE_EQ4,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_integer_shape_wide_width8_bounded_exact() {
        verify_pcm_integer_stream_order_shapes::<1>(
            &symbolic_pcm_stream_storage_wide(),
            &PCM_STREAM_SHAPE_WIDE,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_integer_shape_wide_width16_bounded_exact() {
        verify_pcm_integer_stream_order_shapes::<2>(
            &symbolic_pcm_stream_storage_wide(),
            &PCM_STREAM_SHAPE_WIDE,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_integer_shape_wide_width24_bounded_exact() {
        verify_pcm_integer_stream_order_shapes::<3>(
            &symbolic_pcm_stream_storage_wide(),
            &PCM_STREAM_SHAPE_WIDE,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_integer_shape_wide_width32_bounded_exact() {
        verify_pcm_integer_stream_order_shapes::<4>(
            &symbolic_pcm_stream_storage_wide(),
            &PCM_STREAM_SHAPE_WIDE,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_float_shape_wide_width32_bounded_exact() {
        verify_pcm_float_stream_order_shapes::<4, 6>(
            [
                symbolic_float_wire32(),
                symbolic_float_wire32(),
                symbolic_float_wire32(),
                symbolic_float_wire32(),
                symbolic_float_wire32(),
                symbolic_float_wire32(),
            ],
            SampleFormat::Float32,
            |wire| {
                let exponent = ((wire >> 23) & 0xff) as u32;
                let fraction = (wire & 0x7f_ffff) as u32;
                if exponent == 0xff && fraction != 0 {
                    None
                } else {
                    let sign = (wire >> 31) << 63;
                    Some(expected_widened_non_nan_bits(sign, exponent, fraction))
                }
            },
            &PCM_STREAM_SHAPE_WIDE,
        );
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn mp4_decode_pcm_float_shape_wide_width64_bounded_exact() {
        verify_pcm_float_stream_order_shapes::<8, 6>(
            [
                symbolic_float_wire64(),
                symbolic_float_wire64(),
                symbolic_float_wire64(),
                symbolic_float_wire64(),
                symbolic_float_wire64(),
                symbolic_float_wire64(),
            ],
            SampleFormat::Float64,
            |wire| ((wire & 0x7fff_ffff_ffff_ffff) <= 0x7ff0_0000_0000_0000).then_some(wire),
            &PCM_STREAM_SHAPE_WIDE,
        );
    }

    fn expected_decode_pcm_error_format<const WIDTH: usize>(
        float: bool,
        signed: bool,
    ) -> SampleFormat {
        match (float, WIDTH, signed) {
            (true, 4, _) => SampleFormat::Float32,
            (true, 8, _) => SampleFormat::Float64,
            (false, 1, false) => SampleFormat::PcmU8,
            (false, 1, true) => SampleFormat::PcmS8,
            (false, 2, _) => SampleFormat::PcmS16,
            (false, 3, _) => SampleFormat::PcmS24,
            (false, 4, _) => SampleFormat::PcmS32,
            _ => unreachable!("error proofs only cover supported widths"),
        }
    }

    /// Bounded `(channels, data_len)` sweep of the production
    /// `decode_pcm_bytes` validation-to-result mapping for one supported
    /// sample width. Accept cases assert the returned sample count and
    /// `SampleFormat` label; per-sample wire values stay with the
    /// stream-order/shape-enum proofs.
    fn verify_decode_pcm_error_mapping<const WIDTH: usize>(float: bool) {
        let data = [0u8; 128];
        let signed = if float { true } else { kani::any() };
        let big_endian: bool = kani::any();
        for &channels in &[0u16, 1, 2, 3] {
            let channel_count = usize::from(channels);
            let frame_width = WIDTH * channel_count;
            let lens = [
                0,
                WIDTH.saturating_sub(1),
                WIDTH,
                WIDTH + 1,
                frame_width.saturating_sub(1),
                frame_width,
                frame_width + WIDTH,
                frame_width * 2,
                frame_width * 2 + WIDTH,
                frame_width * 3,
                frame_width * 3 + WIDTH,
                frame_width * 4,
            ];
            for (index, &len) in lens.iter().enumerate() {
                if lens[..index].contains(&len) {
                    continue;
                }
                let layout = PcmLayout {
                    float,
                    signed,
                    big_endian,
                    bits: (WIDTH * 8) as u16,
                    channels,
                    sample_rate: 48_000,
                };
                match expected_decode_pcm_validation(float, layout.bits, channels, len) {
                    PcmDecodeValidation::Accept { width } => {
                        assert_eq!(width, WIDTH);
                        let Ok((samples, format)) = decode_pcm_bytes(&layout, &data[..len]) else {
                            panic!("validation-accepted length must decode")
                        };
                        assert_eq!(samples.len(), len / width);
                        assert_eq!(
                            format,
                            expected_decode_pcm_error_format::<WIDTH>(float, signed)
                        );
                    }
                    PcmDecodeValidation::MidSample => {
                        let Err(MediaError::Malformed { reason }) =
                            decode_pcm_bytes(&layout, &data[..len])
                        else {
                            panic!("expected mid-sample malformed error")
                        };
                        assert_eq!(reason, "PCM sample data ends mid-sample");
                    }
                    PcmDecodeValidation::MidFrame => {
                        let Err(MediaError::Malformed { reason }) =
                            decode_pcm_bytes(&layout, &data[..len])
                        else {
                            panic!("expected mid-frame malformed error")
                        };
                        assert_eq!(reason, "PCM sample data ends mid-frame");
                    }
                    PcmDecodeValidation::UnsupportedWidth => {
                        unreachable!("supported-width proofs never reach unsupported")
                    }
                }
            }
        }
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn mp4_decode_pcm_integer_error_width8_bounded_exact() {
        verify_decode_pcm_error_mapping::<1>(false);
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn mp4_decode_pcm_integer_error_width16_bounded_exact() {
        verify_decode_pcm_error_mapping::<2>(false);
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn mp4_decode_pcm_integer_error_width24_bounded_exact() {
        verify_decode_pcm_error_mapping::<3>(false);
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn mp4_decode_pcm_integer_error_width32_bounded_exact() {
        verify_decode_pcm_error_mapping::<4>(false);
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn mp4_decode_pcm_float_error_width32_bounded_exact() {
        verify_decode_pcm_error_mapping::<4>(true);
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn mp4_decode_pcm_float_error_width64_bounded_exact() {
        verify_decode_pcm_error_mapping::<8>(true);
    }

    const CONNECTION_PREFIX_VALUES: [f64; 6] = [-32768.0, -1.0, 0.5, 1.5, 2.5, 12345.0];

    fn connection_integer_position(selector: u8) -> (usize, usize) {
        match selector % 6 {
            0 => (0, 0),
            1 => (0, 1),
            2 => (0, 2),
            3 => (1, 0),
            4 => (1, 1),
            _ => (1, 2),
        }
    }

    fn connection_float_position(selector: u8) -> (usize, usize) {
        match selector & 3 {
            0 => (0, 0),
            1 => (0, 1),
            2 => (1, 0),
            _ => (1, 1),
        }
    }

    fn assert_connection_prefix(samples: &[f64], len: usize) {
        for i in 0..len {
            assert_eq!(samples[i], CONNECTION_PREFIX_VALUES[i]);
        }
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn mp4_decode_pcm_integer_prefix_step_width16_bounded_exact() {
        let selectors: [u8; 12] = kani::any();
        let data = [
            pcm_stream_byte(selectors[0]),
            pcm_stream_byte(selectors[1]),
            pcm_stream_byte(selectors[2]),
            pcm_stream_byte(selectors[3]),
            pcm_stream_byte(selectors[4]),
            pcm_stream_byte(selectors[5]),
            pcm_stream_byte(selectors[6]),
            pcm_stream_byte(selectors[7]),
            pcm_stream_byte(selectors[8]),
            pcm_stream_byte(selectors[9]),
            pcm_stream_byte(selectors[10]),
            pcm_stream_byte(selectors[11]),
        ];
        let signed: bool = kani::any();
        let big_endian: bool = kani::any();
        let (frame, channel) = connection_integer_position(kani::any());
        let channels = 3usize;
        let sample_index = frame * channels + channel;
        let mut samples = CONNECTION_PREFIX_VALUES[..sample_index].to_vec();
        let layout = PcmLayout {
            float: false,
            signed,
            big_endian,
            bits: 16,
            channels: channels as u16,
            sample_rate: 48_000,
        };

        append_decoded_pcm_sample(&layout, &data, sample_index, 2, &mut samples);

        assert_eq!(samples.len(), sample_index + 1);
        assert_connection_prefix(&samples, sample_index);
        let start = sample_index * 2;
        let expected = expected_pcm_integer_sample::<2>(
            [data[start], data[start + 1], 0, 0],
            signed,
            big_endian,
        );
        assert_eq!(samples[frame * channels + channel], expected);
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn mp4_decode_pcm_float_prefix_step_width32_bounded_exact() {
        let selectors: [u8; 16] = kani::any();
        let data = [
            pcm_stream_byte(selectors[0]),
            pcm_stream_byte(selectors[1]),
            pcm_stream_byte(selectors[2]),
            pcm_stream_byte(selectors[3]),
            pcm_stream_byte(selectors[4]),
            pcm_stream_byte(selectors[5]),
            pcm_stream_byte(selectors[6]),
            pcm_stream_byte(selectors[7]),
            pcm_stream_byte(selectors[8]),
            pcm_stream_byte(selectors[9]),
            pcm_stream_byte(selectors[10]),
            pcm_stream_byte(selectors[11]),
            pcm_stream_byte(selectors[12]),
            pcm_stream_byte(selectors[13]),
            pcm_stream_byte(selectors[14]),
            pcm_stream_byte(selectors[15]),
        ];
        let big_endian: bool = kani::any();
        let (frame, channel) = connection_float_position(kani::any());
        let channels = 2usize;
        let sample_index = frame * channels + channel;
        let mut samples = CONNECTION_PREFIX_VALUES[..sample_index].to_vec();
        let layout = PcmLayout {
            float: true,
            signed: true,
            big_endian,
            bits: 32,
            channels: channels as u16,
            sample_rate: 48_000,
        };

        append_decoded_pcm_sample(&layout, &data, sample_index, 4, &mut samples);

        assert_eq!(samples.len(), sample_index + 1);
        assert_connection_prefix(&samples, sample_index);
        let start = sample_index * 4;
        let bytes = [
            data[start],
            data[start + 1],
            data[start + 2],
            data[start + 3],
        ];
        let wire = expected_float_wire_bits(bytes, big_endian) as u32;
        let exponent = (wire >> 23) & 0xff;
        let fraction = wire & 0x7f_ffff;
        let actual = samples[frame * channels + channel];
        if exponent == 0xff && fraction != 0 {
            assert!(actual.is_nan());
        } else {
            let sign = u64::from(wire >> 31) << 63;
            assert_eq!(
                actual.to_bits(),
                expected_widened_non_nan_bits(sign, exponent, fraction)
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mp4_box_boundary_accepts_size32_size0_and_largesize_exact_end() {
        assert_eq!(
            mp4_box_boundary_step(0, 20, 20, 0),
            Mp4BoxBoundaryStep::Advance(Mp4BoxBoundaryAdvance {
                header_len: 8,
                body_start: 8,
                body_end: 20,
            })
        );
        assert_eq!(
            mp4_box_boundary_step(4, 20, 0, 0),
            Mp4BoxBoundaryStep::Advance(Mp4BoxBoundaryAdvance {
                header_len: 8,
                body_start: 12,
                body_end: 20,
            })
        );
        assert_eq!(
            mp4_box_boundary_step(0, 24, 1, 24),
            Mp4BoxBoundaryStep::Advance(Mp4BoxBoundaryAdvance {
                header_len: 16,
                body_start: 16,
                body_end: 24,
            })
        );
    }

    #[test]
    fn mp4_box_boundary_rejects_exact_invalid_complement() {
        assert_eq!(
            mp4_box_boundary_step(8, 15, 8, 0),
            Mp4BoxBoundaryStep::Invalid(Mp4BoxBoundaryError::TruncatedHeader)
        );
        assert_eq!(
            mp4_box_boundary_step(0, 15, 1, 16),
            Mp4BoxBoundaryStep::Invalid(Mp4BoxBoundaryError::TruncatedLargeSizeHeader)
        );
        assert_eq!(
            mp4_box_boundary_step(0, 24, 7, 0),
            Mp4BoxBoundaryStep::Invalid(Mp4BoxBoundaryError::SizeSmallerThanHeader)
        );
        assert_eq!(
            mp4_box_boundary_step(0, 24, 1, 15),
            Mp4BoxBoundaryStep::Invalid(Mp4BoxBoundaryError::LargeSizeSmallerThanHeader)
        );
        assert_eq!(
            mp4_box_boundary_step(0, 20, 21, 0),
            Mp4BoxBoundaryStep::Invalid(Mp4BoxBoundaryError::ExtendsPastEnd)
        );
        assert_eq!(
            mp4_box_boundary_step(0, 24, 1, 25),
            Mp4BoxBoundaryStep::Invalid(Mp4BoxBoundaryError::ExtendsPastEnd)
        );
    }

    #[test]
    fn mp4_box_boundary_handles_large_offset_arithmetic() {
        assert_eq!(
            mp4_box_boundary_step(u64::MAX - 10, u64::MAX, 20, 0),
            Mp4BoxBoundaryStep::Invalid(Mp4BoxBoundaryError::SizeOverflow)
        );
        assert_eq!(
            mp4_box_boundary_step(u64::MAX - 16, u64::MAX, 1, 18),
            Mp4BoxBoundaryStep::Invalid(Mp4BoxBoundaryError::SizeOverflow)
        );
    }

    #[test]
    fn production_box_header_uses_boundary_layout_and_error_mapping() {
        let mut data = Vec::new();
        data.extend_from_slice(&12u32.to_be_bytes());
        data.extend_from_slice(b"free");
        data.extend_from_slice(&[0u8; 4]);
        let header = box_header(&data, 0, data.len(), "test").unwrap();
        assert_eq!((header.body_start, header.body_end), (8, 12));

        let mut small = Vec::new();
        small.extend_from_slice(&7u32.to_be_bytes());
        small.extend_from_slice(b"free");
        let err = match box_header(&small, 0, small.len(), "test") {
            Ok(_) => panic!("expected malformed error"),
            Err(err) => err,
        };
        let MediaError::Malformed { reason } = err else {
            panic!("expected malformed error")
        };
        assert_eq!(reason, "test: box free size smaller than header");
    }

    fn size32_box(tag: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&((8 + body.len()) as u32).to_be_bytes());
        out.extend_from_slice(tag);
        out.extend_from_slice(body);
        out
    }

    fn largesize_box(tag: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&1u32.to_be_bytes());
        out.extend_from_slice(tag);
        out.extend_from_slice(&((16 + body.len()) as u64).to_be_bytes());
        out.extend_from_slice(body);
        out
    }

    fn child_boxes_error(data: &[u8], start: usize, end: usize) -> String {
        match child_boxes(data, start, end, "test") {
            Ok(_) => panic!("expected malformed error"),
            Err(MediaError::Malformed { reason }) => reason,
            Err(_) => panic!("expected malformed error"),
        }
    }

    #[test]
    fn child_boxes_scan_empty_exact_end_zero_body_and_multiple_boxes() {
        let empty = Vec::new();
        assert!(child_boxes(&empty, 0, 0, "test").unwrap().is_empty());

        let mut data = Vec::new();
        data.extend_from_slice(&size32_box(b"free", &[]));
        data.extend_from_slice(&size32_box(b"skip", &[1, 2, 3, 4]));
        let boxes = child_boxes(&data, 0, data.len(), "test").unwrap();
        assert_eq!(boxes.len(), 2);
        assert_eq!(
            (boxes[0].body_start, boxes[0].body_end, boxes[0].next_offset),
            (8, 8, 8)
        );
        assert_eq!(
            (boxes[1].body_start, boxes[1].body_end, boxes[1].next_offset),
            (16, 20, 20)
        );
    }

    #[test]
    fn child_boxes_scan_size0_terminal_and_largesize_valid_step() {
        let mut size0 = Vec::new();
        size0.extend_from_slice(&0u32.to_be_bytes());
        size0.extend_from_slice(b"free");
        size0.extend_from_slice(&[1, 2, 3, 4]);
        let boxes = child_boxes(&size0, 0, size0.len(), "test").unwrap();
        assert_eq!(boxes.len(), 1);
        assert_eq!((boxes[0].body_start, boxes[0].body_end), (8, 12));
        assert_eq!(boxes[0].next_offset, size0.len());

        let mut data = largesize_box(b"free", &[1, 2, 3, 4]);
        data.extend_from_slice(&size32_box(b"skip", &[]));
        let boxes = child_boxes(&data, 0, data.len(), "test").unwrap();
        assert_eq!(boxes.len(), 2);
        assert_eq!(
            (boxes[0].body_start, boxes[0].body_end, boxes[0].next_offset),
            (16, 20, 20)
        );
        assert_eq!(
            (boxes[1].body_start, boxes[1].body_end, boxes[1].next_offset),
            (28, 28, 28)
        );
    }

    #[test]
    fn child_boxes_scan_rejects_trailing_and_first_invalid_box() {
        for trailing in 1..8 {
            let mut data = size32_box(b"free", &[]);
            data.extend_from_slice(&vec![0u8; trailing]);
            assert_eq!(
                child_boxes_error(&data, 0, data.len()),
                "test: truncated box header"
            );
        }

        let mut invalid_then_valid = Vec::new();
        invalid_then_valid.extend_from_slice(&7u32.to_be_bytes());
        invalid_then_valid.extend_from_slice(b"free");
        invalid_then_valid.extend_from_slice(&size32_box(b"skip", &[]));
        assert_eq!(
            child_boxes_error(&invalid_then_valid, 0, invalid_then_valid.len()),
            "test: box free size smaller than header"
        );

        let mut overrun = Vec::new();
        overrun.extend_from_slice(&20u32.to_be_bytes());
        overrun.extend_from_slice(b"free");
        overrun.extend_from_slice(&[0u8; 4]);
        assert_eq!(
            child_boxes_error(&overrun, 0, overrun.len()),
            "test: box free extends past end of region"
        );
    }

    #[test]
    fn chunk_samples_expand_valid_runs_and_reject_invalid_complement() {
        let valid = vec![(1, 2, 1), (3, 1, 2)];
        assert_eq!(
            chunk_samples(&valid, 3).unwrap(),
            vec![(2, 1), (2, 1), (1, 2)]
        );
        assert!(chunk_samples(&[], 0).unwrap().is_empty());
        for (stsc, chunks) in [
            (vec![], 1),
            (vec![(2, 1, 1)], 3),
            (vec![(1, 0, 1)], 1),
            (vec![(1, 1, 0)], 1),
            (vec![(1, 1, 1), (1, 1, 1)], 2),
            (vec![(1, 1, 1), (3, 1, 1)], 2),
        ] {
            assert!(chunk_samples(&stsc, chunks).is_err());
        }
    }

    #[test]
    fn build_chunk_map_accumulates_offsets_and_rejects_count_or_overflow() {
        let table = || SampleTable {
            dts: Vec::new(),
            cts_offsets: None,
            sizes: vec![2, 3, 4],
            chunk_offsets: vec![100, 200],
            stsc: vec![(1, 2, 1), (2, 1, 2)],
        };
        let map = build_chunk_map(&table()).unwrap();
        assert_eq!(map.samples, vec![(100, 2, 1), (102, 3, 1), (200, 4, 2)]);

        let mut short_sizes = table();
        short_sizes.sizes.pop();
        assert!(build_chunk_map(&short_sizes).is_err());
        let mut long_sizes = table();
        long_sizes.sizes.push(1);
        assert!(build_chunk_map(&long_sizes).is_err());

        let overflow = SampleTable {
            dts: Vec::new(),
            cts_offsets: None,
            sizes: vec![1, 1],
            chunk_offsets: vec![u64::MAX],
            stsc: vec![(1, 2, 1)],
        };
        assert!(build_chunk_map(&overflow).is_err());
    }

    fn sound_entry(format: &[u8; 4], bits: u16, channels: u16, sample_rate: u32) -> SoundEntry {
        SoundEntry {
            format: *format,
            channels,
            bits,
            sample_rate,
            lpcm_flags: None,
            pcmc: None,
        }
    }

    #[test]
    fn pcm_declaration_classifies_iso_pcmc_and_complements() {
        let mut entry = sound_entry(b"ipcm", 16, 2, 48_000);
        assert!(pcm_layout(&entry).is_none());
        entry.pcmc = Some((1, 24));
        let layout = pcm_layout(&entry).unwrap();
        assert_eq!(
            (
                layout.float,
                layout.signed,
                layout.big_endian,
                layout.bits,
                layout.channels,
                layout.sample_rate
            ),
            (false, true, false, 24, 2, 48_000)
        );

        let compressed = sound_entry(b"mp4a", 16, 2, 48_000);
        assert!(pcm_layout(&compressed).is_none());
    }

    #[test]
    fn pcm_capability_width_matrix_and_zero_gate_are_explicit() {
        for (float, bits, width) in [
            (false, 8, 1),
            (false, 16, 2),
            (false, 24, 3),
            (false, 32, 4),
            (true, 32, 4),
            (true, 64, 8),
        ] {
            assert_eq!(pcm_sample_width_value(float, bits), Some(width));
        }
        for (float, bits) in [(false, 0), (false, 12), (false, 64), (true, 8), (true, 24)] {
            assert_eq!(pcm_sample_width_value(float, bits), None);
        }

        let mut entry = sound_entry(b"sowt", 16, 2, 48_000);
        let layout = pcm_layout(&entry).unwrap();
        assert_eq!(pcm_supported_width(&layout), Some(2));
        entry.channels = 0;
        let layout = pcm_layout(&entry).unwrap();
        assert_eq!(pcm_supported_width(&layout), None);
        entry.channels = 2;
        entry.sample_rate = 0;
        let layout = pcm_layout(&entry).unwrap();
        assert_eq!(pcm_supported_width(&layout), None);
    }

    #[test]
    fn first_pcm_declaration_keeps_first_pcm_layout_even_when_unsupported() {
        let compressed = sound_entry(b"mp4a", 16, 2, 48_000);
        let unsupported = sound_entry(b"sowt", 12, 2, 48_000);
        let supported = sound_entry(b"twos", 16, 2, 48_000);
        let entries = [compressed, unsupported, supported];
        let (index, entry, layout) = first_pcm_declaration(&entries).unwrap();
        assert_eq!(index, 1);
        assert_eq!(&entry.format, b"sowt");
        assert_eq!(pcm_supported_width(&layout), None);
    }

    #[test]
    fn sample_byte_range_accepts_exact_end_and_zero_width_at_end() {
        assert_eq!(mp4_sample_byte_range(2, 3, 10), Ok(2..5));
        assert_eq!(mp4_sample_byte_range(10, 0, 10), Ok(10..10));
        assert_eq!(
            mp4_sample_byte_range(u64::MAX - 3, 3, usize::MAX),
            Ok((u64::MAX - 3) as usize..u64::MAX as usize)
        );
    }

    #[test]
    fn sample_byte_range_rejects_overflow_and_past_end_complement() {
        assert_eq!(
            mp4_sample_byte_range(u64::MAX, 1, usize::MAX),
            Err(Mp4SampleRangeError::OffsetOverflow)
        );
        assert_eq!(
            mp4_sample_byte_range(9, 2, 10),
            Err(Mp4SampleRangeError::ExtendsPastEnd)
        );
        assert_eq!(
            mp4_sample_byte_range(11, 0, 10),
            Err(Mp4SampleRangeError::ExtendsPastEnd)
        );
    }

    #[test]
    fn extract_sample_bytes_preserves_decode_order_and_range_error_mapping() {
        let data: Vec<u8> = (0u8..20).collect();
        let map = ChunkMap {
            samples: vec![(2, 3, 1), (8, 2, 2), (5, 4, 1)],
        };
        assert_eq!(
            extract_sample_bytes(&data, &map, 1).unwrap(),
            vec![2, 3, 4, 5, 6, 7, 8]
        );

        let bounded_mix = ChunkMap {
            samples: vec![(8, 2, 1), (u64::MAX, 1, 2), (1, 1, 1), (0, 2, 1), (2, 0, 1)],
        };
        assert_eq!(
            extract_sample_bytes(&data, &bounded_mix, 1).unwrap(),
            vec![8, 9, 1, 0, 1]
        );

        let first_error_precedence = ChunkMap {
            samples: vec![(0, 2, 1), (19, 2, 1), (u64::MAX, 1, 1)],
        };
        let error = extract_sample_bytes(&data, &first_error_precedence, 1).unwrap_err();
        assert!(matches!(
            error,
            MediaError::Malformed { ref reason } if reason == "sample extends past end of file"
        ));

        let overflowing = ChunkMap {
            samples: vec![(u64::MAX, 1, 1)],
        };
        let error = extract_sample_bytes(&data, &overflowing, 1).unwrap_err();
        assert!(matches!(
            error,
            MediaError::Malformed { ref reason } if reason == "sample offset overflows"
        ));

        let past_end = ChunkMap {
            samples: vec![(19, 2, 1)],
        };
        let error = extract_sample_bytes(&data, &past_end, 1).unwrap_err();
        assert!(matches!(
            error,
            MediaError::Malformed { ref reason } if reason == "sample extends past end of file"
        ));
    }

    #[test]
    fn pcm_integer_sample_decodes_signed_width_and_endianness() {
        assert_eq!(decode_pcm_integer_sample(&[0x80], true, true, 8), -128.0);
        assert_eq!(decode_pcm_integer_sample(&[0x7f], true, false, 8), 127.0);
        assert_eq!(
            decode_pcm_integer_sample(&[0x00, 0x80], true, false, 16),
            -32768.0
        );
        assert_eq!(
            decode_pcm_integer_sample(&[0x7f, 0xff], true, true, 16),
            32767.0
        );
        assert_eq!(
            decode_pcm_integer_sample(&[0x80, 0x00, 0x00], true, true, 24),
            -8_388_608.0
        );
        assert_eq!(
            decode_pcm_integer_sample(&[0x00, 0x00, 0x80], true, false, 24),
            -8_388_608.0
        );
        assert_eq!(
            decode_pcm_integer_sample(&[0xff, 0xff, 0x7f], true, false, 24),
            8_388_607.0
        );
        assert_eq!(
            decode_pcm_integer_sample(&[0x80, 0x00, 0x00, 0x00], true, true, 32),
            -2_147_483_648.0
        );
        assert_eq!(
            decode_pcm_integer_sample(&[0xff, 0xff, 0xff, 0x7f], true, false, 32),
            2_147_483_647.0
        );
    }

    #[test]
    fn pcm_integer_sample_decodes_unsigned_offset_widths() {
        assert_eq!(decode_pcm_integer_sample(&[0x00], false, true, 8), -128.0);
        assert_eq!(decode_pcm_integer_sample(&[0x80], false, false, 8), 0.0);
        assert_eq!(decode_pcm_integer_sample(&[0xff], false, true, 8), 127.0);
        assert_eq!(
            decode_pcm_integer_sample(&[0x00, 0x00], false, false, 16),
            -32768.0
        );
        assert_eq!(
            decode_pcm_integer_sample(&[0xff, 0xff], false, true, 16),
            32767.0
        );
        assert_eq!(
            decode_pcm_integer_sample(&[0x00, 0x00, 0x00], false, true, 24),
            -8_388_608.0
        );
        assert_eq!(
            decode_pcm_integer_sample(&[0xff, 0xff, 0xff], false, false, 24),
            8_388_607.0
        );
        assert_eq!(
            decode_pcm_integer_sample(&[0x00, 0x00, 0x00, 0x00], false, true, 32),
            -2_147_483_648.0
        );
        assert_eq!(
            decode_pcm_integer_sample(&[0xff, 0xff, 0xff, 0xff], false, false, 32),
            2_147_483_647.0
        );
    }

    fn pcm_decode_layout(
        float: bool,
        signed: bool,
        big_endian: bool,
        bits: u16,
        channels: u16,
    ) -> PcmLayout {
        PcmLayout {
            float,
            signed,
            big_endian,
            bits,
            channels,
            sample_rate: 48_000,
        }
    }

    #[test]
    fn decode_pcm_validation_preserves_error_precedence_and_zero_channel_behavior() {
        let unsupported = pcm_decode_layout(false, true, false, 12, 2);
        match decode_pcm_bytes(&unsupported, &[0]) {
            Err(MediaError::InputUnavailable { reason }) => {
                assert_eq!(reason, "unsupported PCM width 12-bit float=false")
            }
            other => panic!("expected unsupported width input unavailable, got {other:?}"),
        }

        let s16le2ch = pcm_decode_layout(false, true, false, 16, 2);
        match decode_pcm_bytes(&s16le2ch, &[0, 0, 0]) {
            Err(MediaError::Malformed { reason }) => {
                assert_eq!(reason, "PCM sample data ends mid-sample")
            }
            other => panic!("expected mid-sample malformed error, got {other:?}"),
        }
        match decode_pcm_bytes(&s16le2ch, &[0, 0]) {
            Err(MediaError::Malformed { reason }) => {
                assert_eq!(reason, "PCM sample data ends mid-frame")
            }
            other => panic!("expected mid-frame malformed error, got {other:?}"),
        }
        assert!(decode_pcm_bytes(&s16le2ch, &[0, 0, 0, 0]).is_ok());

        let zero_channels = pcm_decode_layout(false, true, false, 16, 0);
        let (samples, _) = decode_pcm_bytes(&zero_channels, &[]).unwrap();
        assert!(samples.is_empty());
        match decode_pcm_bytes(&zero_channels, &[0, 0]) {
            Err(MediaError::Malformed { reason }) => {
                assert_eq!(reason, "PCM sample data ends mid-frame")
            }
            other => panic!("expected zero-channel positive length mid-frame, got {other:?}"),
        }
    }

    #[test]
    fn decode_pcm_integer_stream_preserves_frame_channel_order() {
        let s16le2ch = pcm_decode_layout(false, true, false, 16, 2);
        let wire = [1, 0, 2, 0, 3, 0, 4, 0];
        let (samples, format) = decode_pcm_bytes(&s16le2ch, &wire).unwrap();
        assert_eq!(format, SampleFormat::PcmS16);
        assert_eq!(samples, vec![1.0, 2.0, 3.0, 4.0]);

        let u8_2ch = pcm_decode_layout(false, false, false, 8, 2);
        let (samples, format) = decode_pcm_bytes(&u8_2ch, &[0, 128, 255, 64]).unwrap();
        assert_eq!(format, SampleFormat::PcmU8);
        assert_eq!(samples, vec![-128.0, 0.0, 127.0, -64.0]);
    }

    #[test]
    fn decode_pcm_float_samples_preserve_endianness_and_precision() {
        for big_endian in [false, true] {
            let f32_layout = pcm_decode_layout(true, true, big_endian, 32, 1);
            let f32_wire = if big_endian {
                [0x80, 0, 0, 1]
            } else {
                [1, 0, 0, 0x80]
            };
            let (samples, format) = decode_pcm_bytes(&f32_layout, &f32_wire).unwrap();
            assert_eq!(format, SampleFormat::Float32);
            assert_eq!(samples[0].to_bits(), 0xb6a0_0000_0000_0000);

            let f64_layout = pcm_decode_layout(true, true, big_endian, 64, 1);
            let f64_wire = if big_endian {
                [0x3f, 0xf0, 0, 0, 0, 0, 0, 1]
            } else {
                [1, 0, 0, 0, 0, 0, 0xf0, 0x3f]
            };
            let (samples, format) = decode_pcm_bytes(&f64_layout, &f64_wire).unwrap();
            assert_eq!(format, SampleFormat::Float64);
            assert_eq!(samples[0].to_bits(), 0x3ff0_0000_0000_0001);
        }
    }
}

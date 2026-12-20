//! Independently versioned BS.1770 program loudness and true-peak records.
//!
//! These records intentionally do not share identity or semantics with the
//! legacy cheap dBFS estimates. Sample positions are reported as integer
//! frame boundaries because incomplete support must not be interpolated.

use al_core::{Confidence, Validity};
use al_dataset::types::{ChannelSelector, FeatureRecord, ResolutionClass, Value};
use al_locate::decode::DecodedInput;
use ruviform_audio_analysis::{
    LoudnessMeter, LoudnessRangeMeter, LoudnessRangeReport, LoudnessState, TruePeak4x,
};
use ruviform_audio_core::{ChannelLayout, SampleRate};

use crate::cheap::NamedTensor;
use crate::records::RecordBuilder;

/// Stable producer id for this record family.
pub const LEVEL_PROGRAM_ALGORITHM_ID: &str = "bs1770.program.v1";
/// Version of the persisted record/parameter contract.
pub const LEVEL_PROGRAM_ALGORITHM_VERSION: &str = "1.0.0";
/// Stable producer id for the gated loudness-range record.
pub const LEVEL_LRA_ALGORITHM_ID: &str = "bs1770.lra.v1";
/// Version of the persisted loudness-range record/parameter contract.
pub const LEVEL_LRA_ALGORITHM_VERSION: &str = "1.0.0";

const RATE_48K: u32 = 48_000;
const HOP: usize = 4_800;
const MOMENTARY_WINDOW: usize = 19_200;
const SHORT_WINDOW: usize = 144_000;
const ABSOLUTE_GATE_LUFS: f64 = -70.0;
const RELATIVE_GATE_LU: f64 = 10.0;
const LRA_RELATIVE_GATE_LU: f64 = 20.0;
const LEVEL_OFFSET_LU: f64 = 0.691;
const LRA_PROFILE: &str =
    "EBU Tech 3342 v4 loudness range; ITU-R BS.1770-5 K-weighted 3 s windows at 10 Hz";
const SPLIT_LRA_REASON: &str = "non-finite or missing samples split complete-window support across multiple spans; pinned ruviform cannot measure a whole-program LRA distribution without bridging gaps (scarecrow173/ruviform#1838)";
const INCOMPLETE_REASON: &str =
    "non-finite or missing samples split program support; whole-program values are incomplete";
const UNSUPPORTED_RATE_REASON: &str =
    "program loudness/true peak metering is defined by this implementation only at 48000 Hz";
const UNSUPPORTED_LAYOUT_REASON: &str =
    "channel layout is not explicit mono, stereo, or 5.1; speaker weights are not inferred";
const INSUFFICIENT_REASON: &str = "insufficient contiguous support for one complete window";
const BELOW_GATE_REASON: &str = "all complete blocks are below the BS.1770 absolute/relative gate";
const ZERO_TP_REASON: &str =
    "measured digital silence has zero linear true peak and no finite dBTP value";
const PROGRAM_FEATURE_IDS: [&str; 3] = [
    "level.program_i_lufs",
    "level.program_m_lufs",
    "level.program_s_lufs",
];

/// `analysis.level_program` configuration.
#[derive(Debug, Clone, Copy, Default)]
pub struct LevelProgramConfig {
    /// Enable the opt-in program loudness/true-peak meter family.
    pub enabled: bool,
    /// Enable the independently gated loudness-range record. This is
    /// effective only when `enabled` is also true.
    pub lra: bool,
}

impl LevelProgramConfig {
    /// Parse `config.analysis.level_program.enabled`; absence is disabled.
    pub fn from_job(config: &serde_json::Value) -> Self {
        Self {
            enabled: config["analysis"]["level_program"]["enabled"]
                .as_bool()
                .unwrap_or(false),
            lra: config["analysis"]["level_program"]["lra"]
                .as_bool()
                .unwrap_or(false),
        }
    }
}

/// Records and trajectory tensors produced for one decoded input.
#[derive(Debug, Default)]
pub struct LevelProgramResult {
    /// Feature records for whole-program and trajectory measurements.
    pub records: Vec<FeatureRecord>,
    /// Dense `(end_frame, value)` trajectory tensors.
    pub tensors: Vec<NamedTensor>,
}

#[derive(Debug, Clone)]
struct Support {
    spans: Vec<(usize, usize)>,
    total_frames: u64,
    valid_frames: u64,
}

impl Support {
    fn incomplete(&self) -> bool {
        self.valid_frames != self.total_frames
    }
}

#[derive(Debug, Clone, Copy)]
struct LoudnessPoint {
    end_frame: u64,
    power: f64,
    lufs: Option<f64>,
}

#[derive(Debug)]
struct ProgramMeasurement {
    momentary: Vec<LoudnessPoint>,
    short_term: Vec<LoudnessPoint>,
    integrated: IntegratedLoudness,
    lra: Option<LraMeasurement>,
    support: Support,
}

#[derive(Debug)]
struct LraMeasurement {
    total_windows: u64,
    complete_windows: u64,
    reports: Vec<LoudnessRangeReport>,
}

#[derive(Debug, Clone, Copy)]
struct IntegratedLoudness {
    state: LoudnessState,
    value: Option<f64>,
    blocks: usize,
    absolute_count: usize,
    relative_count: usize,
    relative_threshold: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
struct TruePeakMeasurement {
    frames: u64,
    sample: f64,
    filtered: f64,
    level: f64,
    dbtp: Option<f64>,
}

fn builder(dec: &DecodedInput, class: ResolutionClass) -> RecordBuilder {
    RecordBuilder::new(&dec.input_id, LEVEL_PROGRAM_ALGORITHM_ID, class)
        .version(LEVEL_PROGRAM_ALGORITHM_VERSION)
        .lineage(dec.artifact_ids.iter().map(|id| id.as_str().to_string()))
}

fn lra_builder(dec: &DecodedInput, class: ResolutionClass) -> RecordBuilder {
    RecordBuilder::new(&dec.input_id, LEVEL_LRA_ALGORITHM_ID, class)
        .version(LEVEL_LRA_ALGORITHM_VERSION)
        .lineage(dec.artifact_ids.iter().map(|id| id.as_str().to_string()))
}

fn support_from_events(events: impl Iterator<Item = (u64, u64)>, total_frames: usize) -> Support {
    let mut invalid: Vec<(usize, usize)> = events
        .filter_map(|(start, end)| {
            let start = usize::try_from(start)
                .unwrap_or(usize::MAX)
                .min(total_frames);
            let end = usize::try_from(end).unwrap_or(usize::MAX).min(total_frames);
            (start < end).then_some((start, end))
        })
        .collect();
    invalid.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(invalid.len());
    for (start, end) in invalid {
        match merged.last_mut() {
            Some((_, last_end)) if start <= *last_end => *last_end = (*last_end).max(end),
            _ => merged.push((start, end)),
        }
    }

    let mut spans = Vec::with_capacity(merged.len() + 1);
    let mut cursor = 0usize;
    let mut valid_frames = 0u64;
    for (start, end) in merged {
        if cursor < start {
            spans.push((cursor, start));
            valid_frames += (start - cursor) as u64;
        }
        cursor = cursor.max(end);
    }
    if cursor < total_frames {
        spans.push((cursor, total_frames));
        valid_frames += (total_frames - cursor) as u64;
    }
    Support {
        spans,
        total_frames: total_frames as u64,
        valid_frames,
    }
}

fn union_support(dec: &DecodedInput, channels: usize, total_frames: usize) -> Support {
    support_from_events(
        dec.nonfinite
            .iter()
            .take(channels)
            .flat_map(|scan| scan.events.iter().map(|event| (event.start, event.end))),
        total_frames,
    )
}

fn channel_support(dec: &DecodedInput, channel: usize, total_frames: usize) -> Support {
    support_from_events(
        dec.nonfinite
            .get(channel)
            .into_iter()
            .flat_map(|scan| scan.events.iter().map(|event| (event.start, event.end))),
        total_frames,
    )
}

fn explicit_layout(channels: u16) -> Option<(ChannelLayout, &'static str, usize)> {
    match channels {
        1 => Some((ChannelLayout::Mono, "mono", 1)),
        2 => Some((ChannelLayout::Stereo, "stereo", 2)),
        6 => Some((ChannelLayout::FivePointOne, "5.1", 6)),
        _ => None,
    }
}

fn meter_error(context: &str, error: impl std::fmt::Display) -> String {
    format!("ruviform {context} rejected decoded input: {error}")
}

fn lufs_to_power(lufs: f64) -> f64 {
    10f64.powf((lufs + LEVEL_OFFSET_LU) / 10.0)
}

fn point_power(lufs: Option<f64>) -> f64 {
    lufs.map_or(0.0, lufs_to_power)
}

fn power_to_lufs(power: f64) -> Option<f64> {
    (power > 0.0).then(|| 10.0 * power.log10() - LEVEL_OFFSET_LU)
}

fn complete_short_windows(len: usize) -> u64 {
    if len < SHORT_WINDOW {
        0
    } else {
        ((len - SHORT_WINDOW) / HOP + 1) as u64
    }
}

fn measure_program(
    dec: &DecodedInput,
    layout: ChannelLayout,
    layout_channels: usize,
    collect_lra: bool,
) -> Result<ProgramMeasurement, String> {
    let total_frames = dec
        .channel_samples
        .iter()
        .take(layout_channels)
        .map(Vec::len)
        .min()
        .unwrap_or(0);
    let support = union_support(dec, layout_channels, total_frames);
    let rate = SampleRate::new(RATE_48K).map_err(|e| meter_error("sample-rate validation", e))?;
    let mut momentary = Vec::new();
    let mut short_term = Vec::new();
    let mut lra_reports = Vec::new();

    for &(span_start, span_end) in &support.spans {
        let span_len = span_end - span_start;
        if span_len == 0 {
            continue;
        }
        let budget = span_len / HOP + 1;
        let mut momentary_meter = LoudnessMeter::prepare(rate, layout, HOP, budget)
            .map_err(|e| meter_error("momentary loudness meter", e))?;
        let mut short_meter = LoudnessRangeMeter::prepare(rate, layout, HOP, budget)
            .map_err(|e| meter_error("short-term loudness meter", e))?;
        let mut momentary_blocks = 0usize;

        for chunk_start in (span_start..span_end).step_by(HOP) {
            let chunk_end = chunk_start.saturating_add(HOP).min(span_end);
            let planes: Vec<&[f64]> = dec
                .channel_samples
                .iter()
                .take(layout_channels)
                .map(|samples| &samples[chunk_start..chunk_end])
                .collect();
            momentary_meter
                .push(&planes)
                .map_err(|e| meter_error("momentary loudness meter", e))?;
            short_meter
                .push(&planes)
                .map_err(|e| meter_error("short-term loudness meter", e))?;

            let report = momentary_meter.report();
            if report.blocks > momentary_blocks {
                debug_assert_eq!(report.blocks, momentary_blocks + 1);
                let lufs = report.last_lkfs;
                momentary.push(LoudnessPoint {
                    end_frame: chunk_end as u64,
                    power: point_power(lufs),
                    lufs,
                });
                momentary_blocks = report.blocks;
            }
        }

        short_term.extend(short_meter.short_term().map(|(end, lufs)| LoudnessPoint {
            end_frame: span_start as u64 + end,
            power: point_power(lufs),
            lufs,
        }));
        if collect_lra {
            lra_reports.push(short_meter.report());
        }
    }

    let integrated = integrate_momentary(&momentary);
    let lra = collect_lra.then(|| LraMeasurement {
        total_windows: complete_short_windows(total_frames),
        complete_windows: lra_reports.iter().map(|report| report.windows as u64).sum(),
        reports: lra_reports,
    });
    Ok(ProgramMeasurement {
        momentary,
        short_term,
        integrated,
        lra,
        support,
    })
}

fn integrate_momentary(points: &[LoudnessPoint]) -> IntegratedLoudness {
    if points.is_empty() {
        return IntegratedLoudness {
            state: LoudnessState::Insufficient,
            value: None,
            blocks: 0,
            absolute_count: 0,
            relative_count: 0,
            relative_threshold: None,
        };
    }

    let mut absolute_power = 0.0;
    let mut absolute_count = 0usize;
    for point in points {
        if point.lufs.is_some_and(|level| level > ABSOLUTE_GATE_LUFS) {
            absolute_power += point.power;
            absolute_count += 1;
        }
    }
    let absolute_mean = (absolute_count > 0).then_some(absolute_power / absolute_count as f64);
    let relative_threshold = absolute_mean
        .and_then(power_to_lufs)
        .map(|level| level - RELATIVE_GATE_LU);
    let mut relative_power = 0.0;
    let mut relative_count = 0usize;
    if let Some(threshold) = relative_threshold {
        for point in points {
            if point
                .lufs
                .is_some_and(|level| level > ABSOLUTE_GATE_LUFS && level > threshold)
            {
                relative_power += point.power;
                relative_count += 1;
            }
        }
    }
    let value = (relative_count > 0)
        .then_some(relative_power / relative_count as f64)
        .and_then(power_to_lufs);
    let state = if absolute_count == 0 {
        LoudnessState::BelowGate
    } else {
        LoudnessState::Measured
    };
    IntegratedLoudness {
        state,
        value,
        blocks: points.len(),
        absolute_count,
        relative_count,
        relative_threshold,
    }
}

fn measure_true_peak_support(
    samples: &[f64],
    support: &Support,
    push_len: usize,
) -> Result<TruePeakMeasurement, String> {
    let rate = SampleRate::new(RATE_48K).map_err(|e| meter_error("sample-rate validation", e))?;
    let mut frames = 0u64;
    let mut sample_peak = 0.0f64;
    let mut filtered_peak = 0.0f64;
    for &(start, end) in &support.spans {
        if start == end {
            continue;
        }
        let mut meter =
            TruePeak4x::prepare(rate, push_len).map_err(|e| meter_error("true-peak meter", e))?;
        for chunk in samples[start..end].chunks(push_len) {
            meter
                .push(chunk)
                .map_err(|e| meter_error("true-peak meter", e))?;
        }
        let report = meter.finish().ok_or_else(|| {
            "true-peak meter produced no report for non-empty support".to_string()
        })?;
        frames += report.frames;
        sample_peak = sample_peak.max(report.sample);
        filtered_peak = filtered_peak.max(report.filtered);
    }
    let level = sample_peak.max(filtered_peak);
    Ok(TruePeakMeasurement {
        frames,
        sample: sample_peak,
        filtered: filtered_peak,
        level,
        dbtp: (level > 0.0).then(|| 20.0 * level.log10()),
    })
}

fn common_params(
    dec: &DecodedInput,
    layout: &str,
    support: &Support,
    raw_artifacts: &[String],
) -> serde_json::Value {
    serde_json::json!({
        "algorithm": LEVEL_PROGRAM_ALGORITHM_ID,
        "algorithm_version": LEVEL_PROGRAM_ALGORITHM_VERSION,
        "K": {
            "weighting": "ITU-R BS.1770-5 Annex 1 Tables 1-3",
            "channel_weights": {
                "mono": [1.0],
                "stereo": [1.0, 1.0],
                "5.1": [1.0, 1.0, 1.0, 0.0, 1.41, 1.41],
            },
        },
        "layout": layout,
        "fs": dec.sample_rate,
        "gate": {
            "absolute_lufs": ABSOLUTE_GATE_LUFS,
            "relative_offset_lu": -RELATIVE_GATE_LU,
            "comparison": "strict",
        },
        "filter": {
            "loudness": "fixed 48 kHz two-stage K weighting",
            "true_peak": "fixed 48 kHz 4x polyphase interpolation, 12 taps per phase",
        },
        "delay": {
            "true_peak_terminal_flush_samples": 11,
        },
        "hop": {
            "window_hop_samples": HOP,
            "momentary_window_samples": MOMENTARY_WINDOW,
            "short_term_window_samples": SHORT_WINDOW,
        },
        "raw_artifact": raw_artifacts,
        "rf_rev": al_core::RUVIFORM_REV,
        "support": {
            "total_frames": support.total_frames,
            "valid_frames": support.valid_frames,
            "incomplete": support.incomplete(),
            "span_count": support.spans.len(),
        },
    })
}

fn incomplete_reason(measured_reason: Option<&str>, support: &Support) -> Option<String> {
    match (measured_reason, support.incomplete()) {
        (Some(reason), true) => Some(format!("{reason}; {INCOMPLETE_REASON}")),
        (Some(reason), false) => Some(reason.to_string()),
        (None, true) => Some(INCOMPLETE_REASON.to_string()),
        (None, false) => None,
    }
}

fn lra_base_params(
    dec: &DecodedInput,
    layout: &str,
    support: &Support,
    raw_artifacts: &[String],
) -> serde_json::Value {
    let mut params = common_params(dec, layout, support, raw_artifacts);
    params["algorithm"] = serde_json::json!(LEVEL_LRA_ALGORITHM_ID);
    params["algorithm_version"] = serde_json::json!(LEVEL_LRA_ALGORITHM_VERSION);
    params["gate"] = serde_json::json!({
        "absolute_lufs": ABSOLUTE_GATE_LUFS,
        "relative_offset_lu": -LRA_RELATIVE_GATE_LU,
        "comparison": "inclusive",
        "state": "lra_independent",
    });
    params["lra"] = serde_json::json!({
        "profile": LRA_PROFILE,
        "window_samples": SHORT_WINDOW,
        "hop_samples": HOP,
        "positions": "integer end_frame; each contiguous valid span restarts at its start frame",
        "terminal_zero_padding": false,
        "percentile_index": "floor(((n - 1) * q + 50) / 100)",
        "distribution_source": "ruviform LoudnessRangeMeter::report",
    });
    params
}

fn emit_lra_unavailable(
    dec: &DecodedInput,
    layout: &str,
    reason: &str,
    validity: Validity,
    raw_artifacts: &[String],
    records: &mut Vec<FeatureRecord>,
) {
    let support = Support {
        spans: Vec::new(),
        total_frames: 0,
        valid_frames: 0,
    };
    let mut record = lra_builder(dec, ResolutionClass::Segment).scalar(
        "level.program_lra_lu",
        f64::NAN,
        "LU",
        None,
        Confidence::Low,
        validity,
        Some(reason.to_string()),
        0,
    );
    let mut params = lra_base_params(dec, layout, &support, raw_artifacts);
    params["lra"]["state"] = serde_json::json!("unavailable");
    params["lra"]["n_total"] = serde_json::json!(0);
    params["lra"]["n_complete"] = serde_json::json!(0);
    params["lra"]["n_abs"] = serde_json::json!(0);
    params["lra"]["n_rel"] = serde_json::json!(0);
    params["lra"]["p10_lufs"] = serde_json::Value::Null;
    params["lra"]["p95_lufs"] = serde_json::Value::Null;
    params["lra"]["absolute_cutoff_lufs"] = serde_json::json!(ABSOLUTE_GATE_LUFS);
    params["lra"]["relative_cutoff_lufs"] = serde_json::Value::Null;
    params["lra"]["complete_window_spans"] = serde_json::json!(0);
    record.params = params;
    records.push(record);
}

fn emit_lra_record(
    dec: &DecodedInput,
    measurement: &ProgramMeasurement,
    layout: &str,
    raw_artifacts: &[String],
    records: &mut Vec<FeatureRecord>,
) {
    let Some(lra) = &measurement.lra else {
        return;
    };
    let productive: Vec<&LoudnessRangeReport> = lra
        .reports
        .iter()
        .filter(|report| report.windows > 0)
        .collect();
    let absolute_count: u64 = lra
        .reports
        .iter()
        .map(|span| span.absolute_count as u64)
        .sum();
    let split_distribution = lra.complete_windows > 0 && measurement.support.spans.len() > 1;
    let report = (!split_distribution && productive.len() == 1).then(|| productive[0]);
    let (state, validity, measured_reason) = if lra.complete_windows == 0 {
        (
            "insufficient",
            Validity::InsufficientSupport,
            Some(INSUFFICIENT_REASON),
        )
    } else if split_distribution {
        (
            "split_support",
            Validity::Unsupported,
            Some(SPLIT_LRA_REASON),
        )
    } else {
        match report.map(|span| span.state) {
            Some(LoudnessState::Measured) => ("measured", Validity::Valid, None),
            Some(LoudnessState::BelowGate) => (
                "below_gate",
                Validity::SilenceInsufficientEnergy,
                Some(BELOW_GATE_REASON),
            ),
            Some(LoudnessState::Insufficient) => (
                "insufficient",
                Validity::InsufficientSupport,
                Some(INSUFFICIENT_REASON),
            ),
            _ => (
                "unknown",
                Validity::ComputationFailed,
                Some("unsupported loudness range meter state"),
            ),
        }
    };
    let reason = if split_distribution {
        Some(SPLIT_LRA_REASON.to_string())
    } else {
        incomplete_reason(measured_reason, &measurement.support)
    };
    let mut record = lra_builder(dec, ResolutionClass::Segment).scalar(
        "level.program_lra_lu",
        report.and_then(|span| span.range_lu).unwrap_or(f64::NAN),
        "LU",
        None,
        if measurement.support.incomplete() {
            Confidence::Medium
        } else {
            Confidence::High
        },
        validity,
        reason,
        lra.complete_windows,
    );
    let relative_count = if split_distribution {
        serde_json::Value::Null
    } else {
        serde_json::json!(report.map_or(0, |span| span.relative_count))
    };
    let mut params = lra_base_params(dec, layout, &measurement.support, raw_artifacts);
    params["lra"]["state"] = serde_json::json!(state);
    params["lra"]["n_total"] = serde_json::json!(lra.total_windows);
    params["lra"]["n_complete"] = serde_json::json!(lra.complete_windows);
    params["lra"]["n_abs"] = serde_json::json!(absolute_count);
    params["lra"]["n_rel"] = relative_count;
    params["lra"]["p10_lufs"] = serde_json::json!(report.and_then(|span| span.p10));
    params["lra"]["p95_lufs"] = serde_json::json!(report.and_then(|span| span.p95));
    params["lra"]["absolute_cutoff_lufs"] = serde_json::json!(ABSOLUTE_GATE_LUFS);
    params["lra"]["relative_cutoff_lufs"] =
        serde_json::json!(report.and_then(|span| span.relative_threshold));
    params["lra"]["complete_window_spans"] = serde_json::json!(productive.len());
    if split_distribution {
        params["lra"]["upstream_issue"] = serde_json::json!("scarecrow173/ruviform#1838");
    }
    record.params = params;
    records.push(record);
}

fn unavailable_scalar(
    dec: &DecodedInput,
    feature_id: &str,
    unit: &str,
    reason: &str,
    channels: Option<ChannelSelector>,
    layout: &str,
    raw_artifacts: &[String],
) -> FeatureRecord {
    let support = Support {
        spans: Vec::new(),
        total_frames: 0,
        valid_frames: 0,
    };
    let mut record = builder(dec, ResolutionClass::Segment).scalar(
        feature_id,
        f64::NAN,
        unit,
        None,
        Confidence::Low,
        Validity::Unsupported,
        Some(reason.to_string()),
        0,
    );
    record.channels = channels;
    record.params = common_params(dec, layout, &support, raw_artifacts);
    record
}

fn emit_unavailable_program_records(
    dec: &DecodedInput,
    layout: &str,
    reason: &str,
    lra_enabled: bool,
    raw_artifacts: &[String],
    records: &mut Vec<FeatureRecord>,
) {
    for feature_id in PROGRAM_FEATURE_IDS {
        records.push(unavailable_scalar(
            dec,
            feature_id,
            "LUFS",
            reason,
            None,
            layout,
            raw_artifacts,
        ));
    }
    if lra_enabled {
        emit_lra_unavailable(
            dec,
            layout,
            reason,
            Validity::Unsupported,
            raw_artifacts,
            records,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_trajectory(
    dec: &DecodedInput,
    feature_id: &str,
    class: ResolutionClass,
    window: usize,
    points: &[LoudnessPoint],
    support: &Support,
    layout: &str,
    raw_artifacts: &[String],
    records: &mut Vec<FeatureRecord>,
    tensors: &mut Vec<NamedTensor>,
) {
    let path = format!(
        "features/cheap/{}/{}",
        dec.input_id,
        feature_id.replace('.', "_")
    );
    let data: Vec<f64> = points
        .iter()
        .flat_map(|point| [point.end_frame as f64, point.lufs.unwrap_or(f64::NAN)])
        .collect();
    let mut record = builder(dec, class)
        .resolution(window as u64, HOP as u64, RATE_48K)
        .scalar(
            feature_id,
            points
                .iter()
                .rev()
                .find_map(|point| point.lufs)
                .unwrap_or(f64::NAN),
            "LUFS",
            None,
            if support.incomplete() {
                Confidence::Medium
            } else {
                Confidence::High
            },
            if points.is_empty() {
                Validity::InsufficientSupport
            } else {
                Validity::Valid
            },
            incomplete_reason(points.is_empty().then_some(INSUFFICIENT_REASON), support),
            points.len() as u64,
        );
    if points.is_empty() {
        record.value = Value::Scalar(f64::NAN);
    } else {
        tensors.push(NamedTensor {
            path: path.clone(),
            data,
            shape: [points.len() as u64, 2],
        });
        record.value = Value::Tensor {
            array: path,
            region: vec![[0, points.len() as u64], [0, 2]],
        };
    }
    let mut params = common_params(dec, layout, support, raw_artifacts);
    params["window"] = serde_json::json!({
        "samples": window,
        "hop_samples": HOP,
        "positions": "end_frame",
        "columns": ["end_frame", "lufs"],
    });
    record.params = params;
    records.push(record);
}

fn emit_program_records(
    dec: &DecodedInput,
    measurement: Result<ProgramMeasurement, String>,
    layout: &str,
    lra_enabled: bool,
    raw_artifacts: &[String],
    records: &mut Vec<FeatureRecord>,
    tensors: &mut Vec<NamedTensor>,
) {
    match measurement {
        Ok(measurement) => {
            let integrated = measurement.integrated;
            let measured_reason = match integrated.state {
                LoudnessState::Insufficient => Some(INSUFFICIENT_REASON),
                LoudnessState::BelowGate => Some(BELOW_GATE_REASON),
                LoudnessState::Measured => None,
                _ => Some("unsupported loudness meter state"),
            };
            let validity = match integrated.state {
                LoudnessState::Insufficient => Validity::InsufficientSupport,
                LoudnessState::BelowGate => Validity::SilenceInsufficientEnergy,
                LoudnessState::Measured => Validity::Valid,
                _ => Validity::ComputationFailed,
            };
            let mut record = builder(dec, ResolutionClass::Segment).scalar(
                "level.program_i_lufs",
                integrated.value.unwrap_or(f64::NAN),
                "LUFS",
                None,
                if measurement.support.incomplete() {
                    Confidence::Medium
                } else {
                    Confidence::High
                },
                validity,
                incomplete_reason(measured_reason, &measurement.support),
                integrated.blocks as u64,
            );
            let mut params = common_params(dec, layout, &measurement.support, raw_artifacts);
            let state = match integrated.state {
                LoudnessState::Insufficient => "insufficient",
                LoudnessState::BelowGate => "below_gate",
                LoudnessState::Measured => "measured",
                _ => "unknown",
            };
            params["integrated"] = serde_json::json!({
                "state": state,
                "blocks": integrated.blocks,
                "absolute_count": integrated.absolute_count,
                "relative_count": integrated.relative_count,
                "relative_threshold_lufs": integrated.relative_threshold,
            });
            record.params = params;
            records.push(record);

            emit_trajectory(
                dec,
                "level.program_m_lufs",
                ResolutionClass::Wide500ms,
                MOMENTARY_WINDOW,
                &measurement.momentary,
                &measurement.support,
                layout,
                raw_artifacts,
                records,
                tensors,
            );
            emit_trajectory(
                dec,
                "level.program_s_lufs",
                ResolutionClass::Seconds,
                SHORT_WINDOW,
                &measurement.short_term,
                &measurement.support,
                layout,
                raw_artifacts,
                records,
                tensors,
            );
            emit_lra_record(dec, &measurement, layout, raw_artifacts, records);
        }
        Err(error) => {
            for feature_id in PROGRAM_FEATURE_IDS {
                let mut record = builder(dec, ResolutionClass::Segment).scalar(
                    feature_id,
                    f64::NAN,
                    "LUFS",
                    None,
                    Confidence::Low,
                    Validity::ComputationFailed,
                    Some(error.clone()),
                    0,
                );
                let support = Support {
                    spans: Vec::new(),
                    total_frames: 0,
                    valid_frames: 0,
                };
                record.params = common_params(dec, layout, &support, raw_artifacts);
                records.push(record);
            }
            if lra_enabled {
                emit_lra_unavailable(
                    dec,
                    layout,
                    &error,
                    Validity::ComputationFailed,
                    raw_artifacts,
                    records,
                );
            }
        }
    }
}

fn emit_true_peak_records(
    dec: &DecodedInput,
    rate_supported: bool,
    layout: &str,
    raw_artifacts: &[String],
    records: &mut Vec<FeatureRecord>,
) {
    for channel in 0..usize::from(dec.channels) {
        let selector = Some(ChannelSelector::Channel(channel as u16));
        if !rate_supported {
            records.push(unavailable_scalar(
                dec,
                "level.true_peak_dbtp",
                "dBTP",
                UNSUPPORTED_RATE_REASON,
                selector,
                layout,
                raw_artifacts,
            ));
            continue;
        }
        let samples = &dec.channel_samples[channel];
        let support = channel_support(dec, channel, samples.len());
        match measure_true_peak_support(samples, &support, HOP) {
            Ok(measurement) => {
                let zero = measurement.frames > 0 && measurement.level == 0.0;
                let empty = measurement.frames == 0;
                let reason = incomplete_reason(
                    if empty {
                        Some(INSUFFICIENT_REASON)
                    } else if zero {
                        Some(ZERO_TP_REASON)
                    } else {
                        None
                    },
                    &support,
                );
                let validity = if empty {
                    Validity::InsufficientSupport
                } else if zero {
                    Validity::SilenceInsufficientEnergy
                } else {
                    Validity::Valid
                };
                let mut record = builder(dec, ResolutionClass::Segment).scalar(
                    "level.true_peak_dbtp",
                    measurement.dbtp.unwrap_or(f64::NAN),
                    "dBTP",
                    None,
                    if support.incomplete() {
                        Confidence::Medium
                    } else {
                        Confidence::High
                    },
                    validity,
                    reason,
                    measurement.frames,
                );
                record.channels = selector;
                let mut params = common_params(dec, layout, &support, raw_artifacts);
                params["true_peak"] = serde_json::json!({
                    "frames": measurement.frames,
                    "original_sample_peak": measurement.sample,
                    "filtered_peak": measurement.filtered,
                    "combined_linear_peak": measurement.level,
                });
                record.params = params;
                records.push(record);
            }
            Err(error) => {
                let mut record = builder(dec, ResolutionClass::Segment).scalar(
                    "level.true_peak_dbtp",
                    f64::NAN,
                    "dBTP",
                    None,
                    Confidence::Low,
                    Validity::ComputationFailed,
                    Some(error),
                    0,
                );
                record.channels = selector;
                record.params = common_params(dec, layout, &support, raw_artifacts);
                records.push(record);
            }
        }
    }
}

/// Measure one decoded input. Disabled or unavailable configurations still
/// produce no implicit estimates: unsupported prerequisites are explicit
/// invalid records when the family is enabled.
pub fn analyze_level_program(dec: &DecodedInput, cfg: &LevelProgramConfig) -> LevelProgramResult {
    let mut out = LevelProgramResult::default();
    if !cfg.enabled {
        return out;
    }
    let raw_artifacts: Vec<String> = dec
        .artifact_ids
        .iter()
        .map(|id| id.as_str().to_string())
        .collect();
    let rate_supported = dec.sample_rate == RATE_48K;

    if !rate_supported {
        emit_unavailable_program_records(
            dec,
            "unknown",
            UNSUPPORTED_RATE_REASON,
            cfg.lra,
            &raw_artifacts,
            &mut out.records,
        );
    } else if let Some((layout, layout_name, layout_channels)) = explicit_layout(dec.channels) {
        if layout_channels <= dec.channel_samples.len() {
            let measurement = measure_program(dec, layout, layout_channels, cfg.lra);
            emit_program_records(
                dec,
                measurement,
                layout_name,
                cfg.lra,
                &raw_artifacts,
                &mut out.records,
                &mut out.tensors,
            );
        } else {
            emit_unavailable_program_records(
                dec,
                layout_name,
                "decoded channel planes do not match the explicit channel count",
                cfg.lra,
                &raw_artifacts,
                &mut out.records,
            );
        }
    } else {
        emit_unavailable_program_records(
            dec,
            "unknown",
            UNSUPPORTED_LAYOUT_REASON,
            cfg.lra,
            &raw_artifacts,
            &mut out.records,
        );
    }

    let true_peak_layout = explicit_layout(dec.channels).map_or("unknown", |(_, name, _)| name);
    emit_true_peak_records(
        dec,
        rate_supported,
        true_peak_layout,
        &raw_artifacts,
        &mut out.records,
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finite_support(len: usize) -> Support {
        Support {
            spans: vec![(0, len)],
            total_frames: len as u64,
            valid_frames: len as u64,
        }
    }

    #[test]
    fn true_peak_is_partition_invariant() {
        let pcm = [0.7, 0.7, -0.7, -0.7].repeat(12_000);
        let support = finite_support(pcm.len());
        let reference = measure_true_peak_support(&pcm, &support, pcm.len()).unwrap();
        for step in [1, 17, 257, 4_096] {
            let observed = measure_true_peak_support(&pcm, &support, step).unwrap();
            assert_eq!(observed.frames, reference.frames);
            assert_eq!(observed.sample.to_bits(), reference.sample.to_bits());
            assert_eq!(observed.filtered.to_bits(), reference.filtered.to_bits());
            assert_eq!(observed.level.to_bits(), reference.level.to_bits());
        }
    }

    #[test]
    fn support_splits_on_merged_nonfinite_ranges() {
        let support = support_from_events([(10, 12), (11, 20), (25, 26)].into_iter(), 30);
        assert_eq!(support.spans, vec![(0, 10), (20, 25), (26, 30)]);
        assert_eq!(support.valid_frames, 19);
        assert!(support.incomplete());
    }

    #[test]
    fn integrated_gate_is_strict_and_energy_based() {
        let points = vec![
            LoudnessPoint {
                end_frame: 19_200,
                power: lufs_to_power(-70.0),
                lufs: Some(-70.0),
            },
            LoudnessPoint {
                end_frame: 24_000,
                power: lufs_to_power(-23.0),
                lufs: Some(-23.0),
            },
        ];
        let integrated = integrate_momentary(&points);
        assert_eq!(integrated.blocks, 2);
        assert_eq!(integrated.absolute_count, 1);
        assert!((integrated.value.unwrap() - -23.0).abs() < 1e-9);
    }
}

//! Independently versioned stereo coherence records over persisted complex STFT.
//!
//! The v2 family keeps the legacy first-64-frame observation unchanged and
//! measures ordered `(left, right)` pairs in explicit STFT-frame intervals.
//! `left` is the conjugated side: every cross-spectrum is
//! `conj(X_left) * Y_right`.

use std::io;

use al_core::{Confidence, Validity};
use al_dataset::reader::DatasetReader;
use al_dataset::types::{ChannelSelector, FeatureRecord, Range, ResolutionClass, Value};
use ruviform_numeric::xspec::CrossSpectrum;

use crate::cheap::NamedTensor;
use crate::records::RecordBuilder;

/// Stable producer id for this record family.
pub const STEREO_V2_ALGORITHM_ID: &str = "stereo.coherence.v2";
/// Version of the persisted record/parameter contract.
pub const STEREO_V2_ALGORITHM_VERSION: &str = "1.0.0";
/// Complete local observation window in persisted STFT frames.
pub const OBSERVATION_WINDOW_FRAMES: usize = 64;
/// Hop between local observation windows in persisted STFT frames.
pub const OBSERVATION_HOP_FRAMES: usize = 32;
/// Number of simultaneously active windows at the fixed 64/32 geometry.
const ACTIVE_WINDOWS: usize = 2;
/// Frames read from the persisted tensors per block.
const READ_BLOCK_FRAMES: usize = 128;

/// `analysis.stereo_v2` configuration.
#[derive(Debug, Clone, Default)]
pub struct StereoV2Config {
    /// Enable the opt-in coherence family. Absence is disabled.
    pub enabled: bool,
    /// Optional ordered `(left, right)` channel pairs. `left` is conjugated.
    /// When absent, every ordered pair `a < b` is measured.
    pub pairs: Option<Vec<(u16, u16)>>,
}

impl StereoV2Config {
    /// Parse `config.analysis.stereo_v2`; absence is disabled.
    pub fn from_job(config: &serde_json::Value) -> Self {
        let c = &config["analysis"]["stereo_v2"];
        let pairs = c["pairs"].as_array().map(|entries| {
            entries
                .iter()
                .filter_map(|entry| {
                    if let Some(pair) = entry.as_array() {
                        let left = pair.first()?.as_u64()?;
                        let right = pair.get(1)?.as_u64()?;
                        return Some((u16::try_from(left).ok()?, u16::try_from(right).ok()?));
                    }
                    let left = entry["left"].as_u64()?;
                    let right = entry["right"].as_u64()?;
                    Some((u16::try_from(left).ok()?, u16::try_from(right).ok()?))
                })
                .collect()
        });
        Self {
            enabled: c["enabled"].as_bool().unwrap_or(false),
            pairs,
        }
    }
}

/// One persisted complex-STFT frame pair for ordered channels `(x, y)`.
#[derive(Debug, Clone)]
pub struct StereoFrame {
    /// Left real part.
    pub x_re: Vec<f64>,
    /// Left imaginary part.
    pub x_im: Vec<f64>,
    /// Right real part.
    pub y_re: Vec<f64>,
    /// Right imaginary part.
    pub y_im: Vec<f64>,
}

impl StereoFrame {
    fn finite(&self) -> bool {
        [&self.x_re, &self.x_im, &self.y_re, &self.y_im]
            .into_iter()
            .flatten()
            .all(|v| v.is_finite())
    }
}

/// Ordered access to persisted frames without loading the whole STFT.
pub trait StereoFrameSource {
    /// Number of persisted frames.
    fn frames(&self) -> usize;
    /// Number of FFT bins in each frame.
    fn bins(&self) -> usize;
    /// Read `[start, end)` in frame order.
    ///
    /// # Errors
    /// Returns the underlying persistence or shape error.
    fn read_block(&mut self, start: usize, end: usize) -> io::Result<Vec<StereoFrame>>;
}

/// One `[first, end)` STFT-frame observation.
#[derive(Debug, Clone)]
pub struct CoherenceObservation {
    /// First persisted STFT frame index.
    pub first: usize,
    /// End persisted STFT frame index, exclusive.
    pub end: usize,
    /// Finite frames accumulated inside the interval.
    pub support: usize,
    /// Magnitude-squared coherence per bin (`NaN` where undefined).
    pub msc: Vec<f64>,
    /// `atan2(Im C, Re C)` per bin (`NaN` where undefined).
    pub phase_rad: Vec<f64>,
    /// Summed `conj(X) * Y`, real part.
    pub csd_re: Vec<f64>,
    /// Summed `conj(X) * Y`, imaginary part.
    pub csd_im: Vec<f64>,
    /// Bins with a finite MSC value.
    pub valid_msc_bins: usize,
    /// Bins with a finite phase value.
    pub defined_phase_bins: usize,
    /// Bins where either auto-power sum is zero.
    pub zero_energy_bins: usize,
    /// Non-zero-auto-power bins whose cross-power sum is exactly zero.
    pub zero_cross_bins: usize,
    /// Bins rejected because an accumulated sum was non-finite.
    pub nonfinite_bins: usize,
}

/// Scaling-safe magnitude-squared coherence `|Sxy|² / (Sxx·Syy)` for
/// finite positive auto-power sums.
///
/// The naive denominator product `xx·yy` under/overflows for finite
/// extremes, so the quotient factors `m/xx` and `m/yy` (bounded whenever
/// Cauchy–Schwarz holds) are multiplied instead; a log-domain fallback
/// covers aspect ratios where one factor overflows while the other
/// compensates. Only roundoff-level overshoot above 1 is clamped to the
/// `[0, 1]` output contract; a larger overshoot is numerically impossible
/// for a meaningful accumulation and is rejected as `NaN`.
fn scaling_safe_msc(xx: f64, yy: f64, re: f64, im: f64) -> f64 {
    const ROUNDOFF_OVERSHOOT: f64 = 1e-12;
    let m = re.hypot(im);
    if m == 0.0 {
        return 0.0;
    }
    let a = m / xx;
    let b = m / yy;
    // The direct quotient product is correctly rounded only while both
    // factors are full-precision normals. A zero/subnormal factor is the
    // asymmetric aspect-ratio case the log domain exists for: there one
    // factor collapses while the other compensates, and multiplying the
    // collapsed factor would lose the result entirely (e.g. xx=1e308,
    // yy=1e-308, m=1e-150 has a representable true MSC of 1e-300).
    let raw = if a.is_normal() && b.is_normal() {
        a * b
    } else {
        (2.0 * (m.ln() - 0.5 * (xx.ln() + yy.ln()))).exp()
    };
    if raw > 1.0 && raw <= 1.0 + ROUNDOFF_OVERSHOOT {
        1.0
    } else if raw > 1.0 + ROUNDOFF_OVERSHOOT {
        f64::NAN
    } else {
        raw
    }
}

/// All local observations plus the full-range observation.
#[derive(Debug, Clone)]
pub struct StereoV2Measurement {
    /// Persisted frame count in the input tensors.
    pub frames: usize,
    /// FFT bins per frame.
    pub bins: usize,
    /// Frames rejected because any persisted complex value was non-finite.
    pub nonfinite_frames: usize,
    /// Complete 64-frame local observations.
    pub local: Vec<CoherenceObservation>,
    /// Observation over `[0, frames)`, including incomplete tail frames.
    pub full_range: CoherenceObservation,
}

struct ActiveWindow {
    first: usize,
    end: usize,
    support: usize,
    spectrum: CrossSpectrum,
}

impl ActiveWindow {
    fn new(first: usize, bins: usize) -> Self {
        Self {
            first,
            end: first + OBSERVATION_WINDOW_FRAMES,
            support: 0,
            spectrum: CrossSpectrum::new(bins),
        }
    }
}

fn finish_observation(
    first: usize,
    end: usize,
    support: usize,
    spectrum: CrossSpectrum,
) -> CoherenceObservation {
    let bins = spectrum.bins();
    let mut msc = vec![f64::NAN; bins];
    let mut phase_rad = vec![f64::NAN; bins];
    let mut csd_re = vec![f64::NAN; bins];
    let mut csd_im = vec![f64::NAN; bins];
    let mut valid_msc_bins = 0;
    let mut defined_phase_bins = 0;
    let mut zero_energy_bins = 0;
    let mut zero_cross_bins = 0;
    let mut nonfinite_bins = 0;

    if support > 0 {
        csd_re.copy_from_slice(spectrum.sum_xy_re());
        csd_im.copy_from_slice(spectrum.sum_xy_im());
    }
    if support >= 2 {
        for k in 0..bins {
            let xx = spectrum.sum_xx()[k];
            let yy = spectrum.sum_yy()[k];
            let re = spectrum.sum_xy_re()[k];
            let im = spectrum.sum_xy_im()[k];
            if !(xx.is_finite() && yy.is_finite() && re.is_finite() && im.is_finite()) {
                // Overflow/underflow during accumulation is rejected, never
                // silently coerced into a coherence value.
                nonfinite_bins += 1;
                continue;
            }
            if !(xx > 0.0 && yy > 0.0) {
                zero_energy_bins += 1;
                continue;
            }
            let value = scaling_safe_msc(xx, yy, re, im);
            if value.is_finite() {
                msc[k] = value;
                valid_msc_bins += 1;
            }
            if re == 0.0 && im == 0.0 {
                zero_cross_bins += 1;
            } else {
                // atan2 is invariant under positive scaling, so the phase
                // of the normalized coherence is the phase of the raw sums.
                phase_rad[k] = im.atan2(re);
                defined_phase_bins += 1;
            }
        }
    }

    CoherenceObservation {
        first,
        end,
        support,
        msc,
        phase_rad,
        csd_re,
        csd_im,
        valid_msc_bins,
        defined_phase_bins,
        zero_energy_bins,
        zero_cross_bins,
        nonfinite_bins,
    }
}

/// Measure a source in ascending frame order. Non-finite frames are excluded
/// and counted; they are never filled, bridged, or replaced.
///
/// # Errors
/// Propagates frame-source persistence and shape errors.
pub fn measure_source(
    source: &mut impl StereoFrameSource,
    block_frames: usize,
) -> io::Result<StereoV2Measurement> {
    let frames = source.frames();
    let bins = source.bins();
    let mut full = ActiveWindow::new(0, bins);
    full.end = frames;
    let mut local = Vec::new();
    let mut active: [Option<ActiveWindow>; ACTIVE_WINDOWS] = [None, None];
    let mut nonfinite_frames = 0usize;
    let block_frames = block_frames.max(1);

    for block_start in (0..frames).step_by(block_frames) {
        let block_end = (block_start + block_frames).min(frames);
        for (offset, frame) in source
            .read_block(block_start, block_end)?
            .into_iter()
            .enumerate()
        {
            let frame_index = block_start + offset;
            if frame.x_re.len() != bins
                || frame.x_im.len() != bins
                || frame.y_re.len() != bins
                || frame.y_im.len() != bins
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("stereo frame {frame_index} bin count differs from tensor shape"),
                ));
            }
            if frame_index % OBSERVATION_HOP_FRAMES == 0 {
                let slot = (frame_index / OBSERVATION_HOP_FRAMES) % ACTIVE_WINDOWS;
                active[slot] = Some(ActiveWindow::new(frame_index, bins));
            }

            let finite = frame.finite();
            if finite {
                full.spectrum
                    .accumulate(&frame.x_re, &frame.x_im, &frame.y_re, &frame.y_im)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
                full.support += 1;
                for window in active.iter_mut().flatten() {
                    if (window.first..window.end).contains(&frame_index) {
                        window
                            .spectrum
                            .accumulate(&frame.x_re, &frame.x_im, &frame.y_re, &frame.y_im)
                            .map_err(|e| {
                                io::Error::new(io::ErrorKind::InvalidData, e.to_string())
                            })?;
                        window.support += 1;
                    }
                }
            } else {
                nonfinite_frames += 1;
            }

            for slot in &mut active {
                if slot
                    .as_ref()
                    .is_some_and(|window| window.end == frame_index + 1)
                    && let Some(window) = slot.take()
                {
                    local.push(finish_observation(
                        window.first,
                        window.end,
                        window.support,
                        window.spectrum,
                    ));
                }
            }
        }
    }

    let full_range = finish_observation(0, frames, full.support, full.spectrum);
    Ok(StereoV2Measurement {
        frames,
        bins,
        nonfinite_frames,
        local,
        full_range,
    })
}

/// Measure already materialized frames. Production uses a persisted source;
/// this convenience exists only for the in-crate independent-oracle tests.
///
/// # Panics
/// Panics only if the in-memory source violates its own shape invariant.
#[cfg(test)]
fn measure_frames(frames: Vec<StereoFrame>) -> StereoV2Measurement {
    struct VecSource {
        frames: Vec<StereoFrame>,
        bins: usize,
    }
    impl StereoFrameSource for VecSource {
        fn frames(&self) -> usize {
            self.frames.len()
        }
        fn bins(&self) -> usize {
            self.bins
        }
        fn read_block(&mut self, start: usize, end: usize) -> io::Result<Vec<StereoFrame>> {
            Ok(self.frames[start..end].to_vec())
        }
    }
    let bins = frames.first().map_or(0, |frame| frame.x_re.len());
    let mut source = VecSource { frames, bins };
    measure_source(&mut source, READ_BLOCK_FRAMES).expect("in-memory frame source is infallible")
}

/// Records and tensors produced for one input.
#[derive(Debug, Default)]
pub struct StereoV2Result {
    /// Feature records appended to the input's cheap feature JSON.
    pub records: Vec<FeatureRecord>,
    /// Dense local/full-range metric tensors.
    pub tensors: Vec<NamedTensor>,
}

struct PersistedPairSource<'a> {
    reader: &'a DatasetReader,
    names: [String; 4],
    frames: usize,
    bins: usize,
}

impl StereoFrameSource for PersistedPairSource<'_> {
    fn frames(&self) -> usize {
        self.frames
    }
    fn bins(&self) -> usize {
        self.bins
    }
    fn read_block(&mut self, start: usize, end: usize) -> io::Result<Vec<StereoFrame>> {
        let mut parts = Vec::with_capacity(4);
        for name in &self.names {
            let (data, shape) = self.reader.read_tensor(
                "intermediate",
                name,
                &[[start as u64, end as u64], [0, self.bins as u64]],
            )?;
            if shape != vec![(end - start) as u64, self.bins as u64] {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("persisted STFT block {name} has unexpected shape {shape:?}"),
                ));
            }
            parts.push(data);
        }
        let rows = end - start;
        let mut out = Vec::with_capacity(rows);
        for row in 0..rows {
            let lo = row * self.bins;
            out.push(StereoFrame {
                x_re: parts[0][lo..lo + self.bins].to_vec(),
                x_im: parts[1][lo..lo + self.bins].to_vec(),
                y_re: parts[2][lo..lo + self.bins].to_vec(),
                y_im: parts[3][lo..lo + self.bins].to_vec(),
            });
        }
        Ok(out)
    }
}

fn tensor_shape(reader: &DatasetReader, name: &str) -> io::Result<Option<Vec<u64>>> {
    let path = format!("intermediate/{name}");
    if !reader
        .artifacts("intermediate")
        .iter()
        .any(|artifact| artifact.path == path)
    {
        return Ok(None);
    }
    Ok(Some(
        reader
            .open_tensor("intermediate", name)?
            .meta()
            .shape
            .clone(),
    ))
}

fn stft_names(input_id: &str, left: u16, right: u16) -> [String; 4] {
    [
        format!("{input_id}/ch{left}/stft_re"),
        format!("{input_id}/ch{left}/stft_im"),
        format!("{input_id}/ch{right}/stft_re"),
        format!("{input_id}/ch{right}/stft_im"),
    ]
}

fn builder(input_id: &str, class: ResolutionClass, lineage: &[String]) -> RecordBuilder {
    RecordBuilder::new(input_id, STEREO_V2_ALGORITHM_ID, class)
        .version(STEREO_V2_ALGORITHM_VERSION)
        .lineage(lineage.iter().cloned())
}

fn time_range(
    observation: &CoherenceObservation,
    stft_window: u64,
    stft_hop: u64,
    sample_rate: u32,
) -> Option<Range> {
    if observation.end <= observation.first || sample_rate == 0 {
        return None;
    }
    let first_sample = observation.first as u64 * stft_hop;
    let end_sample = (observation.end - 1) as u64 * stft_hop + stft_window;
    Some(Range {
        start: first_sample as f64 / f64::from(sample_rate),
        end: end_sample as f64 / f64::from(sample_rate),
    })
}

/// Coarse resolution class derived from the actual time support of a
/// local observation window. The class is the schema's stable axis for
/// cross-feature comparison, so it must agree with the exact persisted
/// sample-domain resolution rather than being a fixed per-family
/// constant: the fixed 64/32 STFT-frame geometry spans anything from
/// milliseconds to seconds depending on the job's STFT configuration
/// and sample rate. Boundaries are geometric midpoints between the
/// nominal class durations (5/20/100/500/1000 ms).
fn resolution_class_for(window_samples: u64, sample_rate: u32) -> ResolutionClass {
    if sample_rate == 0 || window_samples == 0 {
        return ResolutionClass::Segment;
    }
    let ms = window_samples as f64 * 1e3 / f64::from(sample_rate);
    if ms < 10.0 {
        ResolutionClass::Fine5ms
    } else if ms < 45.0 {
        ResolutionClass::Mid20ms
    } else if ms < 224.0 {
        ResolutionClass::Broad100ms
    } else if ms < 707.0 {
        ResolutionClass::Wide500ms
    } else {
        ResolutionClass::Seconds
    }
}

/// Sample-domain extent of one complete local observation window.
fn local_window_samples(stft_window: u64, stft_hop: u64) -> u64 {
    (OBSERVATION_WINDOW_FRAMES as u64 - 1) * stft_hop + stft_window
}

#[allow(clippy::too_many_arguments)]
fn common_params(
    pair: (u16, u16),
    observation: Option<&CoherenceObservation>,
    scope: &str,
    bins: usize,
    frames: usize,
    nonfinite_frames: usize,
    sample_rate: u32,
    stft_window: u64,
    stft_hop: u64,
) -> serde_json::Value {
    let interval = observation.map_or_else(
        || serde_json::json!({"state": "no_complete_window"}),
        |observation| {
            serde_json::json!({
                "first": observation.first,
                "end": observation.end,
                "unit": "stft_frame",
                "complete_window": scope == "local",
                "finite_support": observation.support,
                "expected_support": observation.end - observation.first,
                "nonfinite_bins_rejected": observation.nonfinite_bins,
            })
        },
    );
    serde_json::json!({
        "algorithm": STEREO_V2_ALGORITHM_ID,
        "algorithm_version": STEREO_V2_ALGORITHM_VERSION,
        "scope": scope,
        "pair": {
            "left": pair.0,
            "right": pair.1,
            "direction": "Sxy=conj(X_left)*Y_right",
        },
        "observation": interval,
        "fi": {
            "first": 0,
            "end": bins,
            "step": 1,
            "axis": 1,
            "unit": "fft_bin",
            "bin_hz": if sample_rate == 0 { f64::NAN } else { sample_rate as f64 / bins.max(1) as f64 },
        },
        "stft": {
            "fs": sample_rate,
            "window_samples": stft_window,
            "hop_samples": stft_hop,
            "fft_size": bins,
            "window_shape": "periodic Hann (ruviform_numeric Window::Hann): 0.5 - 0.5*cos(2*pi*n/N)",
            "dft_convention": "X[k] = sum_t x[t] * w[t] * exp(-i*2*pi*k*t/N)",
            "source": "persisted intermediate stft_re/stft_im tensors",
        },
        "aggregation": {
            "auto_spectra": "sum",
            "cross_spectrum": "sum",
            "coherence": "sum_then_complex_ratio",
        },
        "scaling": "unnormalized persisted complex STFT; coherence ratio is scale invariant",
        "xspec": "ruviform_numeric::xspec::CrossSpectrum",
        "frames": frames,
        "nonfinite_frames_excluded": nonfinite_frames,
        "undefined_bins": "NaN (serialized null) in bins where support, energy, or finiteness is insufficient",
    })
}

fn metric_state(
    metric: &str,
    observation: &CoherenceObservation,
) -> (Validity, Option<String>, Confidence) {
    if observation.support < 2 {
        return (
            Validity::InsufficientSupport,
            Some(format!(
                "need at least 2 finite STFT frames for coherence; support={}",
                observation.support
            )),
            Confidence::Low,
        );
    }
    let incomplete = observation.support < observation.end - observation.first;
    let mut reason = incomplete.then(|| {
        "non-finite persisted STFT frames excluded; interval support is incomplete".to_string()
    });
    let confidence = if incomplete {
        Confidence::Medium
    } else {
        Confidence::High
    };
    let defined = match metric {
        "msc" => observation.valid_msc_bins,
        "phase_rad" => observation.defined_phase_bins,
        _ => observation.support.min(1),
    };
    if defined == 0 {
        let zero_reason = match metric {
            "phase_rad" if observation.zero_cross_bins > 0 => {
                "phase is undefined because cross energy is zero in every bin"
            }
            _ => "coherence is undefined because auto energy is zero in every bin",
        };
        reason = Some(match reason {
            Some(existing) => format!("{existing}; {zero_reason}"),
            None => zero_reason.to_string(),
        });
        let validity = if metric == "phase_rad" && observation.zero_cross_bins > 0 {
            Validity::LowCoherence
        } else {
            Validity::SilenceInsufficientEnergy
        };
        return (validity, reason, Confidence::Low);
    }
    (Validity::Valid, reason, confidence)
}

#[allow(clippy::too_many_arguments)]
fn emit_observation_records(
    input_id: &str,
    pair: (u16, u16),
    scope: &str,
    observations: &[CoherenceObservation],
    frames: usize,
    nonfinite_frames: usize,
    sample_rate: u32,
    stft_window: u64,
    stft_hop: u64,
    lineage: &[String],
    records: &mut Vec<FeatureRecord>,
    tensors: &mut Vec<NamedTensor>,
) {
    if observations.is_empty() {
        emit_no_window_records(
            input_id,
            pair,
            scope,
            frames,
            nonfinite_frames,
            sample_rate,
            stft_window,
            stft_hop,
            lineage,
            records,
        );
        return;
    }
    let bins = observations[0].msc.len();
    let metrics = [
        ("msc", "ratio"),
        ("phase_rad", "rad"),
        ("csd_re", "linear"),
        ("csd_im", "linear"),
    ];
    let class = if scope == "local" {
        resolution_class_for(local_window_samples(stft_window, stft_hop), sample_rate)
    } else {
        ResolutionClass::Segment
    };
    // `Resolution` is sample-domain: local observations convert the fixed
    // 64/32 STFT-frame geometry through the persisted window/hop, while
    // full-range records omit it because their extent is the input itself
    // (`params.observation` carries the exact frame interval either way).
    let rb = if scope == "local" {
        builder(input_id, class, lineage).resolution(
            local_window_samples(stft_window, stft_hop),
            OBSERVATION_HOP_FRAMES as u64 * stft_hop,
            sample_rate,
        )
    } else {
        builder(input_id, class, lineage)
    };

    for (metric, unit) in metrics {
        let rows: Vec<Vec<f64>> = observations
            .iter()
            .map(|observation| match metric {
                "msc" => observation.msc.clone(),
                "phase_rad" => observation.phase_rad.clone(),
                "csd_re" => observation.csd_re.clone(),
                "csd_im" => observation.csd_im.clone(),
                _ => unreachable!("fixed stereo v2 metric list"),
            })
            .collect();
        let mut data = Vec::with_capacity(rows.iter().map(Vec::len).sum());
        for row in &rows {
            data.extend_from_slice(row);
        }
        let path = format!(
            "features/cheap/{input_id}/ch{}-ch{}/stereo_v2_{scope}_{metric}",
            pair.0, pair.1
        );
        tensors.push(NamedTensor {
            path: path.clone(),
            shape: [observations.len() as u64, bins as u64],
            data,
        });

        for (row, observation) in observations.iter().enumerate() {
            let (validity, invalid_reason, confidence) = metric_state(metric, observation);
            let mut record = rb.scalar(
                format!("stereo.v2.{metric}"),
                f64::NAN,
                unit,
                time_range(observation, stft_window, stft_hop, sample_rate),
                confidence,
                validity,
                invalid_reason,
                observation.support as u64,
            );
            record.value = Value::Tensor {
                array: path.clone(),
                region: vec![[row as u64, row as u64 + 1], [0, bins as u64]],
            };
            record.target = None;
            record.channels = Some(ChannelSelector::ChannelPair(pair.0, pair.1));
            record.freq_range = Some(Range {
                start: 0.0,
                end: f64::from(sample_rate),
            });
            record.params = common_params(
                pair,
                Some(observation),
                scope,
                bins,
                frames,
                nonfinite_frames,
                sample_rate,
                stft_window,
                stft_hop,
            );
            records.push(record);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_no_window_records(
    input_id: &str,
    pair: (u16, u16),
    scope: &str,
    frames: usize,
    nonfinite_frames: usize,
    sample_rate: u32,
    stft_window: u64,
    stft_hop: u64,
    lineage: &[String],
    records: &mut Vec<FeatureRecord>,
) {
    let class = if scope == "local" {
        resolution_class_for(local_window_samples(stft_window, stft_hop), sample_rate)
    } else {
        ResolutionClass::Segment
    };
    let rb = builder(input_id, class, lineage);
    for (metric, unit) in [
        ("msc", "ratio"),
        ("phase_rad", "rad"),
        ("csd_re", "linear"),
        ("csd_im", "linear"),
    ] {
        let mut record = rb.scalar(
            format!("stereo.v2.{metric}"),
            f64::NAN,
            unit,
            None,
            Confidence::Low,
            Validity::InsufficientSupport,
            Some(format!(
                "no complete {OBSERVATION_WINDOW_FRAMES}-frame local observation window"
            )),
            0,
        );
        record.channels = Some(ChannelSelector::ChannelPair(pair.0, pair.1));
        record.params = common_params(
            pair,
            None,
            scope,
            0,
            frames,
            nonfinite_frames,
            sample_rate,
            stft_window,
            stft_hop,
        );
        records.push(record);
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_missing_stft_records(
    input_id: &str,
    pair: (u16, u16),
    sample_rate: u32,
    stft_window: u64,
    stft_hop: u64,
    lineage: &[String],
    records: &mut Vec<FeatureRecord>,
) {
    for scope in ["local", "full_range"] {
        let class = if scope == "local" {
            resolution_class_for(local_window_samples(stft_window, stft_hop), sample_rate)
        } else {
            ResolutionClass::Segment
        };
        let rb = builder(input_id, class, lineage);
        for (metric, unit) in [
            ("msc", "ratio"),
            ("phase_rad", "rad"),
            ("csd_re", "linear"),
            ("csd_im", "linear"),
        ] {
            let mut record = rb.scalar(
                format!("stereo.v2.{metric}"),
                f64::NAN,
                unit,
                None,
                Confidence::Low,
                Validity::InsufficientSupport,
                Some("persisted complex STFT is unavailable for this channel pair".into()),
                0,
            );
            record.channels = Some(ChannelSelector::ChannelPair(pair.0, pair.1));
            record.params = common_params(
                pair,
                None,
                scope,
                0,
                0,
                0,
                sample_rate,
                stft_window,
                stft_hop,
            );
            records.push(record);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_measurement(
    input_id: &str,
    pair: (u16, u16),
    measurement: &StereoV2Measurement,
    sample_rate: u32,
    stft_window: u64,
    stft_hop: u64,
    lineage: &[String],
    out: &mut StereoV2Result,
) {
    emit_observation_records(
        input_id,
        pair,
        "local",
        &measurement.local,
        measurement.frames,
        measurement.nonfinite_frames,
        sample_rate,
        stft_window,
        stft_hop,
        lineage,
        &mut out.records,
        &mut out.tensors,
    );
    emit_observation_records(
        input_id,
        pair,
        "full_range",
        std::slice::from_ref(&measurement.full_range),
        measurement.frames,
        measurement.nonfinite_frames,
        sample_rate,
        stft_window,
        stft_hop,
        lineage,
        &mut out.records,
        &mut out.tensors,
    );
}

/// Measure ordered pairs from the persisted `intermediate` complex STFT.
///
/// `pairs == None` means every ordered pair `a < b`; an explicit list may
/// reverse direction to obtain the conjugate observation.
///
/// # Errors
/// Propagates malformed or unreadable persisted tensor shapes.
#[allow(clippy::too_many_arguments)]
pub fn analyze_persisted_input(
    reader: &DatasetReader,
    input_id: &str,
    channels: u16,
    sample_rate: u32,
    stft_window: u64,
    stft_hop: u64,
    configured_pairs: Option<&[(u16, u16)]>,
    lineage: &[String],
) -> io::Result<StereoV2Result> {
    let mut out = StereoV2Result::default();
    let pairs: Vec<(u16, u16)> = configured_pairs.map_or_else(
        || {
            (0..channels)
                .flat_map(|a| ((a + 1)..channels).map(move |b| (a, b)))
                .collect()
        },
        |pairs| {
            pairs
                .iter()
                .copied()
                .filter(|(a, b)| *a < channels && *b < channels && a != b)
                .collect()
        },
    );

    for pair in pairs {
        let names = stft_names(input_id, pair.0, pair.1);
        let mut shapes = Vec::with_capacity(4);
        let mut missing = false;
        for name in &names {
            match tensor_shape(reader, name)? {
                Some(shape) => shapes.push(shape),
                None => missing = true,
            }
        }
        if missing {
            emit_missing_stft_records(
                input_id,
                pair,
                sample_rate,
                stft_window,
                stft_hop,
                lineage,
                &mut out.records,
            );
            continue;
        }
        let shape = shapes[0].clone();
        if shapes.iter().any(|other| *other != shape) || shape.len() != 2 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("persisted STFT shapes differ for ch{}-ch{}", pair.0, pair.1),
            ));
        }
        let frames = usize::try_from(shape[0]).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "persisted STFT frame count overflows usize",
            )
        })?;
        let bins = usize::try_from(shape[1]).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "persisted STFT bin count overflows usize",
            )
        })?;
        let mut source = PersistedPairSource {
            reader,
            names,
            frames,
            bins,
        };
        let measurement = measure_source(&mut source, READ_BLOCK_FRAMES)?;
        emit_measurement(
            input_id,
            pair,
            &measurement,
            sample_rate,
            stft_window,
            stft_hop,
            lineage,
            &mut out,
        );
    }
    // Same invariant as every other record family: params.ruviform comes
    // from the standard stamp path, not family-local fields.
    crate::records::stamp_feature_records(&mut out.records);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(
        bin_values_x: &[(usize, f64, f64)],
        bin_values_y: &[(usize, f64, f64)],
        bins: usize,
    ) -> StereoFrame {
        let mut x_re = vec![0.0; bins];
        let mut x_im = vec![0.0; bins];
        let mut y_re = vec![0.0; bins];
        let mut y_im = vec![0.0; bins];
        for &(bin, re, im) in bin_values_x {
            x_re[bin] = re;
            x_im[bin] = im;
        }
        for &(bin, re, im) in bin_values_y {
            y_re[bin] = re;
            y_im[bin] = im;
        }
        StereoFrame {
            x_re,
            x_im,
            y_re,
            y_im,
        }
    }

    fn polarity_fixture() -> Vec<StereoFrame> {
        (0..128)
            .map(|index| {
                let sign = if index < 64 { 1.0 } else { -1.0 };
                frame(&[(7, 128.0, 0.0)], &[(7, 128.0 * sign, 0.0)], 256)
            })
            .collect()
    }

    #[test]
    fn polarity_flip_separates_local_windows_from_full_range() {
        let measured = measure_frames(polarity_fixture());
        assert_eq!(measured.local.len(), 3);
        assert_eq!(measured.local[0].first, 0);
        assert_eq!(measured.local[0].end, 64);
        assert_eq!(measured.local[2].first, 64);
        assert_eq!(measured.local[2].end, 128);
        assert!((measured.local[0].msc[7] - 1.0).abs() < 1e-12);
        assert!((measured.local[2].msc[7] - 1.0).abs() < 1e-12);
        assert!(measured.local[1].msc[7].abs() < 1e-12);
        assert!(measured.full_range.msc[7].abs() < 1e-12);
        assert_eq!(measured.full_range.first, 0);
        assert_eq!(measured.full_range.end, 128);
        assert_eq!(measured.full_range.support, 128);
    }

    #[test]
    fn positive_delay_phase_and_reverse_pair_conjugate_are_explicit() {
        let bins = 256;
        let phase = -2.0 * std::f64::consts::PI * 7.0 * 3.0 / 256.0;
        let y = [(7, 128.0 * phase.cos(), 128.0 * phase.sin())];
        let forward: Vec<StereoFrame> = (0..64)
            .map(|_| frame(&[(7, 128.0, 0.0)], &y, bins))
            .collect();
        let measured = measure_frames(forward.clone());
        assert!((measured.full_range.phase_rad[7] - phase).abs() < 1e-12);
        assert!(
            (measured.full_range.csd_im[7] / measured.full_range.csd_re[7] - phase.tan()).abs()
                < 1e-9
        );

        let reverse: Vec<StereoFrame> = forward
            .into_iter()
            .map(|frame| StereoFrame {
                x_re: frame.y_re,
                x_im: frame.y_im,
                y_re: frame.x_re,
                y_im: frame.x_im,
            })
            .collect();
        let reversed = measure_frames(reverse);
        assert!((reversed.full_range.phase_rad[7] + phase).abs() < 1e-12);
        assert_eq!(
            reversed.full_range.csd_re[7].to_bits(),
            measured.full_range.csd_re[7].to_bits()
        );
        assert_eq!(
            reversed.full_range.csd_im[7].to_bits(),
            (-measured.full_range.csd_im[7]).to_bits()
        );
    }

    #[test]
    fn silence_single_frame_and_nonfinite_support_are_explicit() {
        let silent = measure_frames(vec![frame(&[], &[], 8); 64]);
        assert_eq!(silent.full_range.support, 64);
        assert!(silent.full_range.msc.iter().all(|v| v.is_nan()));
        assert_eq!(silent.full_range.zero_energy_bins, 8);
        assert!(silent.full_range.csd_re.iter().all(|v| *v == 0.0));

        let single = measure_frames(vec![frame(&[(1, 1.0, 0.0)], &[(1, 1.0, 0.0)], 8)]);
        assert_eq!(single.full_range.support, 1);
        assert!(single.full_range.msc[1].is_nan());
        assert_eq!(single.full_range.csd_re[1], 1.0);
        assert!(single.local.is_empty());

        let mut bad = vec![frame(&[(1, 1.0, 0.0)], &[(1, 1.0, 0.0)], 8); 64];
        bad[10].x_re[1] = f64::NAN;
        let nonfinite = measure_frames(bad);
        assert_eq!(nonfinite.nonfinite_frames, 1);
        assert_eq!(nonfinite.full_range.support, 63);
        assert_eq!(nonfinite.local[0].support, 63);
        assert!((nonfinite.local[0].msc[1] - 1.0).abs() < 1e-12);
    }

    #[test]
    fn independent_rectangular_oracle_matches_sign_flip_and_crossing_window() {
        let measured = measure_frames(polarity_fixture());
        let mut oracle_xy = [0.0f64; 3];
        for (index, sign) in (0..96).map(|i| (i, if i < 64 { 1.0 } else { -1.0 })) {
            if (32..96).contains(&index) {
                oracle_xy[0] += 128.0 * 128.0 * sign;
                oracle_xy[1] += 128.0 * 128.0;
                oracle_xy[2] += 128.0 * 128.0;
            }
        }
        let crossing_msc = (oracle_xy[0] / (oracle_xy[1].sqrt() * oracle_xy[2].sqrt())).powi(2);
        assert_eq!(oracle_xy[0], 0.0);
        assert!((measured.local[1].msc[7] - crossing_msc).abs() < 1e-12);
    }

    #[test]
    fn msc_is_closed_under_extreme_but_finite_energy_scales() {
        // Identical spectra at scales where the naive `xx * yy` product
        // over/underflows: the scaling-safe quotient must still be 1.
        for scale in [1e150, 1e-150] {
            let frames = vec![frame(&[(1, scale, 0.0)], &[(1, scale, 0.0)], 8); 64];
            let measured = measure_frames(frames);
            assert_eq!(measured.full_range.msc[1], 1.0, "scale {scale}");
            assert_eq!(measured.full_range.valid_msc_bins, 1);
        }

        // Overflow inside the accumulation itself is rejected, never
        // coerced into a coherence value.
        let overflow = measure_frames(vec![frame(&[(1, 1e308, 0.0)], &[(1, 1e308, 0.0)], 8); 64]);
        assert!(overflow.full_range.msc[1].is_nan());
        assert_eq!(overflow.full_range.nonfinite_bins, 1);
        assert_eq!(overflow.full_range.valid_msc_bins, 0);
    }

    #[test]
    fn scaling_safe_msc_survives_asymmetric_energy_aspect_ratios() {
        // Reviewer counterexample: xx/yy aspect ratio 1e616 with a small
        // but representable true MSC. The direct factor `m/xx` underflows
        // to zero, so a trigger that only rejects non-finite factors
        // returns exactly 0.0 here.
        let msc = scaling_safe_msc(1e308, 1e-308, 1e-150, 0.0);
        assert!(
            (msc - 1e-300).abs() / 1e-300 < 1e-9,
            "asymmetric msc {msc:e} must be near 1e-300"
        );

        // Mirrored aspect ratio and the fully coherent extreme: y is a
        // scaled copy of x, so MSC is 1 even at the edge of the finite
        // range.
        let mirrored = scaling_safe_msc(1e-308, 1e308, 1e-150, 0.0);
        assert!((mirrored - 1e-300).abs() / 1e-300 < 1e-9);
        let coherent = scaling_safe_msc(1e308, 1e-308, 1.0, 0.0);
        assert!(
            (coherent - 1.0).abs() < 1e-9,
            "coherent extreme {coherent:e} must be near 1"
        );

        // Zero cross energy is exactly zero, not a log-domain artifact.
        assert_eq!(scaling_safe_msc(1.0, 1.0, 0.0, 0.0), 0.0);
    }

    #[test]
    fn resolution_class_tracks_the_actual_time_support() {
        // Production default STFT (2048/1024) at 48 kHz: the 64-frame
        // local window spans 66560 samples ≈ 1.39 s.
        assert_eq!(
            resolution_class_for(local_window_samples(2048, 1024), 48_000),
            ResolutionClass::Seconds
        );
        // 256/256 at 48 kHz: 16384 samples ≈ 341 ms.
        assert_eq!(
            resolution_class_for(local_window_samples(256, 256), 48_000),
            ResolutionClass::Wide500ms
        );
        // Small STFT geometries land in the millisecond classes.
        assert_eq!(
            resolution_class_for(local_window_samples(256, 128), 48_000),
            ResolutionClass::Broad100ms
        );
        assert_eq!(resolution_class_for(470, 48_000), ResolutionClass::Fine5ms);
        assert_eq!(resolution_class_for(960, 48_000), ResolutionClass::Mid20ms);
        // Degenerate inputs never pretend a time class.
        assert_eq!(resolution_class_for(66560, 0), ResolutionClass::Segment);
    }
}

//! Cheap feature families: always-on single-capture observations.
//!
//! All measurements are `FeatureRecord`s — failures surface as row
//! validity, never as stage failure. Per-frame trajectories are
//! persisted as tensors and referenced through `Value::Tensor`; the
//! spectral intermediates (`intermediate` role) are produced here so
//! reference/expensive stages can reuse them without recomputation.

use al_core::{Confidence, Validity};
use al_dataset::types::{FeatureRecord, Resolution, ResolutionClass, Value};
use al_locate::decode::DecodedInput;
use ruviform_numeric::corr::{CorrelationPlan, CorrelationWorkspace, overlap_ncc_direct};
use ruviform_numeric::spec;
use ruviform_numeric::vec::{corr0, rms, sum_sq};
use ruviform_numeric::xspec::CrossSpectrum;

use crate::records::{RecordBuilder, RobustSummary, robust_summary};
use crate::stft::{StftMatrix, band_power, complex_coherence, envelope, stft, third_octave_bands};

/// Cheap-stage tunables (`config.analysis.cheap.*` overrides).
#[derive(Debug, Clone)]
pub struct CheapConfig {
    /// STFT analysis window (samples).
    pub stft_window: usize,
    /// STFT hop (samples).
    pub stft_hop: usize,
    /// Level trajectory window (seconds).
    pub level_window_s: f64,
    /// Level trajectory hop (seconds).
    pub level_hop_s: f64,
    /// Sample value treated as clipping.
    pub clip_threshold: f64,
    /// Samples count as "stuck" when exactly equal to the previous.
    pub min_stuck_run: usize,
    /// Fixed analysis bands `[lo, hi)` Hz.
    pub bands: Vec<(f64, f64)>,
    /// Maximum channel-pair lag for IPD estimate (seconds).
    pub ipd_max_lag_s: f64,
}

impl Default for CheapConfig {
    fn default() -> Self {
        Self {
            stft_window: 2048,
            stft_hop: 1024,
            level_window_s: 0.020,
            level_hop_s: 0.010,
            clip_threshold: 0.999,
            min_stuck_run: 4,
            bands: vec![
                (20.0, 120.0),
                (120.0, 400.0),
                (400.0, 1500.0),
                (1500.0, 5000.0),
                (5000.0, 12000.0),
                (12000.0, 20000.0),
            ],
            ipd_max_lag_s: 0.001,
        }
    }
}

impl CheapConfig {
    /// Overlay `config.analysis.cheap` onto the defaults.
    pub fn from_job(config: &serde_json::Value) -> Self {
        let c = &config["analysis"]["cheap"];
        let mut cfg = Self::default();
        if let Some(v) = c["stft_window"].as_u64() {
            cfg.stft_window = v as usize;
        }
        if let Some(v) = c["stft_hop"].as_u64() {
            cfg.stft_hop = v as usize;
        }
        if let Some(v) = c["level_window_s"].as_f64() {
            cfg.level_window_s = v;
        }
        if let Some(v) = c["level_hop_s"].as_f64() {
            cfg.level_hop_s = v;
        }
        if let Some(v) = c["clip_threshold"].as_f64() {
            cfg.clip_threshold = v;
        }
        cfg
    }
}

/// One 2-D tensor to persist under `intermediate` or `features/cheap`.
#[derive(Debug)]
pub struct NamedTensor {
    /// Dataset-relative path (`intermediate/<input>/ch0/psd`).
    pub path: String,
    /// `[rows, cols]`.
    pub shape: [u64; 2],
    /// Row-major data.
    pub data: Vec<f64>,
}

/// Everything one decoded input produced.
#[derive(Debug, Default)]
pub struct CheapResult {
    /// Feature records (JSON rows under `features/cheap/<input>.json`).
    pub records: Vec<FeatureRecord>,
    /// Tensors for the `intermediate` and `features/cheap` roles.
    pub tensors: Vec<NamedTensor>,
}

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-12).log10()
}

fn windowed(samples: &[f64], window: usize, hop: usize) -> Vec<&[f64]> {
    if window == 0 || hop == 0 || samples.len() < window {
        return Vec::new();
    }
    (0..=samples.len() - window)
        .step_by(hop)
        .map(|s| &samples[s..s + window])
        .collect()
}

fn matrix_to_tensor(path: String, m: &[Vec<f64>]) -> NamedTensor {
    let rows = m.len() as u64;
    let cols = m.first().map_or(0, |r| r.len()) as u64;
    let mut data = Vec::with_capacity(m.iter().map(Vec::len).sum());
    for row in m {
        data.extend_from_slice(row);
    }
    NamedTensor {
        path,
        shape: [rows, cols],
        data,
    }
}

/// Analyze one decoded input. `base` is the dataset path prefix for
/// this input's artifacts (`<input_id>`).
pub fn analyze_input(dec: &DecodedInput, cfg: &CheapConfig) -> CheapResult {
    let mut out = CheapResult::default();
    let rate = dec.sample_rate;
    let lineage: Vec<String> = dec
        .artifact_ids
        .iter()
        .map(|a| a.as_str().to_string())
        .collect();

    // --- Per-channel level + digital anomaly + spectral families ---
    let mut channel_rms: Vec<Vec<f64>> = Vec::new();
    let mut channel_stft: Vec<Option<StftMatrix>> = Vec::new();
    let level_window = (cfg.level_window_s * rate as f64).round() as usize;
    let level_hop = (cfg.level_hop_s * rate as f64).round().max(1.0) as usize;

    for (ch, samples) in dec.channel_samples.iter().enumerate() {
        let path = format!("{}/ch{ch}", dec.input_id);
        let builder = RecordBuilder::new(&dec.input_id, "cheap.v1", ResolutionClass::Segment)
            .lineage(lineage.iter().cloned());
        let ch_sel = Some(al_dataset::types::ChannelSelector::Channel(ch as u16));
        let mut push = |mut rec: FeatureRecord| {
            rec.channels = ch_sel;
            out.records.push(rec);
        };

        if samples.is_empty() {
            push(builder.scalar(
                "level.rms_dbfs",
                f64::NEG_INFINITY,
                "dbfs",
                None,
                Confidence::Low,
                Validity::SilenceInsufficientEnergy,
                Some("empty channel".into()),
                0,
            ));
            channel_rms.push(Vec::new());
            channel_stft.push(None);
            continue;
        }

        // --- Input non-finite boundary ---
        // Ruviform policy is propagate: analysis never rewrites the PCM.
        // These explicit input-quality rows/tensors give NaN the product
        // meaning "missing" and count signed infinities as invalid support.
        let nonfinite = &dec.nonfinite[ch];
        let finite = finite_sample_stats(samples);
        debug_assert_eq!(finite.valid_samples, nonfinite.valid_samples);
        if !nonfinite.events.is_empty() {
            let mut data = Vec::with_capacity(nonfinite.events.len() * 3);
            for event in &nonfinite.events {
                data.extend_from_slice(&[
                    event.start as f64,
                    event.end as f64,
                    f64::from(event.kind_code()),
                ]);
            }
            out.tensors.push(NamedTensor {
                path: format!("features/cheap/{path}/input_nonfinite_events"),
                shape: [nonfinite.events.len() as u64, 3],
                data,
            });
        }
        let input_validity = if finite.valid_samples == 0 {
            Validity::InsufficientSupport
        } else {
            Validity::Valid
        };
        let mut count_rec = builder.scalar(
            "input.valid_sample_count",
            finite.valid_samples as f64,
            "samples",
            None,
            Confidence::High,
            input_validity,
            None,
            finite.valid_samples,
        );
        count_rec.params = nonfinite.params_json();
        push(count_rec);
        let mut missing_rec = builder.scalar(
            "input.nonfinite_missing_fraction",
            if nonfinite.scanned_samples == 0 {
                f64::NAN
            } else {
                nonfinite.nan_missing_samples as f64 / nonfinite.scanned_samples as f64
            },
            "fraction",
            None,
            Confidence::High,
            input_validity,
            None,
            nonfinite.valid_samples,
        );
        missing_rec.params = nonfinite.params_json();
        push(missing_rec);
        for (id, value, unit) in [
            ("level.finite_sample_peak", finite.peak, "linear"),
            ("level.finite_dc_offset", finite.dc, "linear"),
            (
                "level.finite_rms_dbfs",
                if finite.valid_samples == 0 {
                    f64::NAN
                } else {
                    db(finite.rms)
                },
                "dbfs",
            ),
        ] {
            let mut r = builder.scalar(
                id,
                value,
                unit,
                None,
                Confidence::High,
                input_validity,
                None,
                finite.valid_samples,
            );
            r.params = nonfinite.params_json();
            push(r);
        }

        // --- Level family ---
        // Signal computation is delegated to `measure_level`; this
        // block only maps measurements onto records.
        let level = measure_level(samples, rate, level_window, level_hop);
        let level_validity = level.validity;
        let support = level.support;
        channel_rms.push(level.rms_traj.clone());

        push(builder.scalar(
            "level.sample_peak",
            level.peak,
            "linear",
            None,
            Confidence::High,
            level_validity,
            None,
            support,
        ));
        let mut tp = builder.scalar(
            "level.true_peak_est",
            level.true_peak,
            "linear",
            None,
            Confidence::Medium,
            level_validity,
            None,
            support,
        );
        tp.params = serde_json::json!({"method": "linear4x"});
        push(tp);
        push(builder.scalar(
            "level.dc_offset",
            level.dc,
            "linear",
            None,
            Confidence::High,
            Validity::Valid,
            None,
            support,
        ));
        push(builder.scalar(
            "level.crest_factor",
            if level.rms_all > 0.0 {
                level.peak / level.rms_all
            } else {
                0.0
            },
            "ratio",
            None,
            Confidence::High,
            level_validity,
            None,
            support,
        ));
        push(builder.scalar(
            "level.rms_dbfs",
            db(level.rms_all),
            "dbfs",
            None,
            Confidence::High,
            level_validity,
            None,
            support,
        ));

        // Level trajectory (mid-resolution) + robust summary.
        let traj_tensor = matrix_to_tensor(
            format!("features/cheap/{path}/level_trajectory"),
            std::slice::from_ref(&level.rms_traj),
        );
        let traj_path = traj_tensor.path.clone();
        out.tensors.push(traj_tensor);
        let mut rec = builder.scalar(
            "level.trajectory",
            level.rms_all,
            "linear",
            None,
            Confidence::High,
            level_validity,
            None,
            level.rms_traj.len() as u64,
        );
        rec.value = Value::Tensor {
            array: traj_path,
            region: vec![[0, 1], [0, level.rms_traj.len() as u64]],
        };
        rec.resolution = Some(Resolution {
            sample_rate: rate,
            window: level_window as u64,
            hop: level_hop as u64,
        });
        rec.resolution_class = ResolutionClass::Mid20ms;
        push(rec);

        if let Some(s) = &level.summary {
            let rb = || {
                RecordBuilder::new(&dec.input_id, "cheap.v1", ResolutionClass::Mid20ms)
                    .resolution(level_window as u64, level_hop as u64, rate)
                    .lineage(lineage.iter().cloned())
            };
            push({
                let mut r = rb().scalar(
                    "level.rms_median_dbfs",
                    db(s.median),
                    "dbfs",
                    None,
                    Confidence::High,
                    level_validity,
                    None,
                    s.support,
                );
                r.channels = ch_sel;
                r
            });
            push({
                let mut r = rb().scalar(
                    "level.rms_mad_db",
                    db(s.median + s.mad) - db(s.median),
                    "db",
                    None,
                    Confidence::Medium,
                    level_validity,
                    None,
                    s.support,
                );
                r.channels = ch_sel;
                r
            });
            push({
                let mut r = rb().scalar(
                    "level.rms_p05_dbfs",
                    db(s.p05),
                    "dbfs",
                    None,
                    Confidence::High,
                    level_validity,
                    None,
                    s.support,
                );
                r.channels = ch_sel;
                r
            });
            push({
                let mut r = rb().scalar(
                    "level.rms_p95_dbfs",
                    db(s.p95),
                    "dbfs",
                    None,
                    Confidence::High,
                    level_validity,
                    None,
                    s.support,
                );
                r.channels = ch_sel;
                r
            });
        }

        // Momentary (400ms) / short-term (3s) / integrated loudness
        // estimates (energy domain, no K-weighting — params record it).
        for ((id, class), l) in [
            ("level.momentary_dbfs", ResolutionClass::Wide500ms),
            ("level.short_term_dbfs", ResolutionClass::Seconds),
        ]
        .iter()
        .zip(&level.loudness)
        {
            let mut r = RecordBuilder::new(&dec.input_id, "cheap.v1", *class)
                .resolution(l.win as u64, l.hop as u64, rate)
                .lineage(lineage.iter().cloned())
                .scalar(
                    *id,
                    l.value,
                    "dbfs",
                    None,
                    Confidence::Medium,
                    if l.support == 0 {
                        Validity::InsufficientSupport
                    } else {
                        level_validity
                    },
                    None,
                    l.support,
                );
            r.channels = ch_sel;
            r.params = serde_json::json!({"estimate": "energy, no K-weighting"});
            push(r);
        }
        // Integrated: mean energy of momentary blocks.
        let mut integ = builder.scalar(
            "level.integrated_dbfs",
            level.integrated.0,
            "dbfs",
            None,
            Confidence::Medium,
            if level.integrated.1 == 0 {
                Validity::InsufficientSupport
            } else {
                level_validity
            },
            None,
            level.integrated.1,
        );
        integ.channels = ch_sel;
        integ.params = serde_json::json!({"estimate": "energy, no gating/K-weighting"});
        push(integ);
        // LRA: p95 - p10 of short-term levels.
        let mut lra_rec = builder.scalar(
            "level.loudness_range_db",
            level.lra.0.unwrap_or(f64::NAN),
            "db",
            None,
            Confidence::Medium,
            match level.lra.0 {
                Some(_) => level_validity,
                None => Validity::InsufficientSupport,
            },
            None,
            level.lra.1,
        );
        lra_rec.channels = ch_sel;
        push(lra_rec);
        // --- Digital anomaly family ---
        let dig = measure_digital(samples, cfg.clip_threshold, level.rms_all);
        push(builder.scalar(
            "dig.clipping_rate",
            dig.clip_rate,
            "fraction",
            None,
            Confidence::High,
            Validity::Valid,
            None,
            support,
        ));
        push(builder.scalar(
            "dig.clip_max_run",
            dig.clip_max_run as f64,
            "samples",
            None,
            Confidence::High,
            Validity::Valid,
            None,
            support,
        ));
        push(builder.scalar(
            "dig.zero_run_count",
            dig.zero_runs as f64,
            "count",
            None,
            Confidence::High,
            Validity::Valid,
            None,
            support,
        ));
        push(builder.scalar(
            "dig.zero_run_max",
            dig.zero_max_run as f64,
            "samples",
            None,
            Confidence::High,
            Validity::Valid,
            None,
            support,
        ));
        push(builder.scalar(
            "dig.stuck_run_max",
            dig.stuck_max_run as f64,
            "samples",
            None,
            Confidence::High,
            Validity::Valid,
            None,
            support,
        ));
        push(builder.scalar(
            "dig.discontinuity_max",
            dig.max_step,
            "linear",
            None,
            Confidence::High,
            Validity::Valid,
            None,
            support,
        ));
        push(builder.scalar(
            "dig.click_count",
            dig.clicks as f64,
            "count",
            None,
            Confidence::Medium,
            Validity::Valid,
            None,
            support,
        ));

        // Identical-block candidates: hash 1024-sample blocks.
        push(builder.scalar(
            "dig.duplicate_block_candidates",
            dig.block_dup as f64,
            "count",
            None,
            Confidence::Medium,
            Validity::Valid,
            None,
            dig.block_support,
        ));
        // Quantization step estimate: smallest positive difference
        // between sorted distinct levels (plausible only when the
        // signal uses a small level set).
        let mut qr = builder.scalar(
            "dig.quant_step_est",
            dig.quant,
            "linear",
            None,
            Confidence::Low,
            if dig.quant.is_finite() {
                Validity::Valid
            } else {
                Validity::NotApplicable
            },
            None,
            dig.uniq_len,
        );
        qr.channels = ch_sel;
        push(qr);
        // --- Spectral family + intermediates ---
        let Some(spectral) = measure_spectral(samples, rate, cfg, &level.rms_traj, level_hop)
        else {
            push(builder.scalar(
                "spec.centroid_hz",
                f64::NAN,
                "hz",
                None,
                Confidence::Low,
                Validity::InsufficientSupport,
                Some("signal shorter than one stft window".into()),
                0,
            ));
            channel_stft.push(None);
            continue;
        };
        out.tensors.push(matrix_to_tensor(
            format!("intermediate/{path}/stft_re"),
            &spectral.m.re,
        ));
        out.tensors.push(matrix_to_tensor(
            format!("intermediate/{path}/stft_im"),
            &spectral.m.im,
        ));
        out.tensors.push(matrix_to_tensor(
            format!("intermediate/{path}/magnitude"),
            &spectral.mag,
        ));
        out.tensors.push(matrix_to_tensor(
            format!("intermediate/{path}/power"),
            &spectral.pow,
        ));
        out.tensors.push(matrix_to_tensor(
            format!("intermediate/{path}/psd"),
            &spectral.psd,
        ));
        out.tensors.push(matrix_to_tensor(
            format!("intermediate/{path}/band_power"),
            &spectral.bands,
        ));
        out.tensors.push(matrix_to_tensor(
            format!("intermediate/{path}/third_octave"),
            &spectral.third_p,
        ));
        out.tensors.push(matrix_to_tensor(
            format!("intermediate/{path}/envelope"),
            &spectral.env,
        ));
        channel_stft.push(Some(spectral.m));

        // Per-frame spectral shape trajectories + summaries.
        let bin_hz = spectral.bin_hz;
        let half = spectral.half;
        out.tensors.push(matrix_to_tensor(
            format!("features/cheap/{path}/spec_trajectories"),
            &[
                spectral.centroid.clone(),
                spectral.bandwidth.clone(),
                spectral.rolloff.clone(),
                spectral.flatness.clone(),
                spectral.entropy.clone(),
                spectral.flux.clone(),
            ],
        ));

        let rb = RecordBuilder::new(&dec.input_id, "cheap.v1", ResolutionClass::Mid20ms)
            .resolution(cfg.stft_window as u64, cfg.stft_hop as u64, rate)
            .lineage(lineage.iter().cloned());
        let mut spec_rec = |id: &str, vals: &[f64], unit: &str| {
            if let Some(s) = robust_summary(vals) {
                let mut r = rb.scalar(
                    id,
                    s.median,
                    unit,
                    None,
                    Confidence::High,
                    level_validity,
                    None,
                    s.support,
                );
                r.channels = ch_sel;
                r.params = serde_json::json!({"p95": s.p95, "mad": s.mad});
                out.records.push(r);
            }
        };
        spec_rec("spec.centroid_hz", &spectral.centroid, "hz");
        spec_rec("spec.bandwidth_hz", &spectral.bandwidth, "hz");
        spec_rec("spec.rolloff_hz", &spectral.rolloff, "hz");
        spec_rec("spec.flatness", &spectral.flatness, "ratio");
        spec_rec("spec.entropy", &spectral.entropy, "norm");
        spec_rec("spec.flux", &spectral.flux, "linear");
        let mut sr = rb.scalar(
            "spec.slope",
            spectral.slope,
            "log_log",
            None,
            Confidence::Medium,
            level_validity,
            None,
            spectral.frames as u64,
        );
        sr.channels = ch_sel;
        out.records.push(sr);
        let mut pr = rb.scalar(
            "spec.narrowband_peaks",
            spectral.narrowband_peaks as f64,
            "count",
            None,
            Confidence::Medium,
            level_validity,
            None,
            half as u64,
        );
        pr.channels = ch_sel;
        out.records.push(pr);
        let mut nr = rb.scalar(
            "spec.narrowband_notches",
            spectral.narrowband_notches as f64,
            "count",
            None,
            Confidence::Medium,
            level_validity,
            None,
            half as u64,
        );
        nr.channels = ch_sel;
        out.records.push(nr);
        // --- Noise / modulation family ---
        // Noise floor: p05 of the level trajectory.
        if let Some(s) = &level.summary {
            let mut nf = rb.scalar(
                "noise.floor_dbfs",
                db(s.p05),
                "dbfs",
                None,
                Confidence::Medium,
                Validity::Valid,
                None,
                s.support,
            );
            nf.channels = ch_sel;
            out.records.push(nf);
        }
        // Tonal peak: strongest narrowband peak frequency + level.
        let mut tn = rb.scalar(
            "noise.tonal_peak_hz",
            spectral.tonal.0 as f64 * bin_hz,
            "hz",
            None,
            Confidence::Medium,
            level_validity,
            None,
            spectral.frames as u64,
        );
        tn.channels = ch_sel;
        tn.params = serde_json::json!({"peak_mag": spectral.tonal.1});
        out.records.push(tn);
        let mut hum = rb.scalar(
            "noise.hum_ratio",
            spectral.hum_ratio,
            "fraction",
            None,
            Confidence::Medium,
            level_validity,
            None,
            half as u64,
        );
        hum.channels = ch_sel;
        out.records.push(hum);
        // AM spectrum: dominant modulation frequency of the RMS
        // trajectory below 20 Hz.
        if let Some((am_freq, am_depth)) = spectral.am {
            let mut am = rb.scalar(
                "mod.am_freq_hz",
                am_freq,
                "hz",
                None,
                Confidence::Low,
                Validity::Valid,
                None,
                level.rms_traj.len() as u64,
            );
            am.channels = ch_sel;
            out.records.push(am);
            let mut ad = rb.scalar(
                "mod.am_depth",
                am_depth,
                "ratio",
                None,
                Confidence::Low,
                Validity::Valid,
                None,
                level.rms_traj.len() as u64,
            );
            ad.channels = ch_sel;
            out.records.push(ad);
        }
    }

    // --- Stereo / channel-pair family ---
    for a in 0..dec.channel_samples.len() {
        for b in (a + 1)..dec.channel_samples.len() {
            let (x, y) = (&dec.channel_samples[a], &dec.channel_samples[b]);
            let pair_sel = Some(al_dataset::types::ChannelSelector::ChannelPair(
                a as u16, b as u16,
            ));
            let rb = RecordBuilder::new(&dec.input_id, "cheap.v1", ResolutionClass::Segment)
                .lineage(lineage.iter().cloned());
            let mut push = |mut rec: FeatureRecord| {
                rec.channels = pair_sel;
                out.records.push(rec);
            };
            let n = x.len().min(y.len());
            if n == 0 {
                push(rb.scalar(
                    "stereo.pair_correlation",
                    f64::NAN,
                    "corr",
                    None,
                    Confidence::Low,
                    Validity::SilenceInsufficientEnergy,
                    Some("empty channel pair".into()),
                    0,
                ));
                continue;
            }
            let st = measure_stereo(
                &x[..n],
                &y[..n],
                channel_stft[a].as_ref(),
                channel_stft[b].as_ref(),
                rate,
                cfg,
            );
            push(rb.scalar(
                "stereo.pair_correlation",
                st.corr,
                "corr",
                None,
                Confidence::High,
                if st.sx > 0.0 && st.sy > 0.0 {
                    Validity::Valid
                } else {
                    Validity::SilenceInsufficientEnergy
                },
                None,
                n as u64,
            ));
            // ILD: level difference.
            push(rb.scalar(
                "stereo.ild_db",
                st.ild,
                "db",
                None,
                Confidence::High,
                Validity::Valid,
                None,
                n as u64,
            ));
            // IPD: NCC peak lag within ±ipd_max_lag.
            let mut ipd = rb.scalar(
                "stereo.ipd_samples",
                st.ipd.0 as f64,
                "samples",
                None,
                Confidence::Medium,
                Validity::Valid,
                None,
                n as u64,
            );
            ipd.params = serde_json::json!({"lag_corr": st.ipd.1});
            push(ipd);
            // M/S power + band M/S.
            push(rb.scalar(
                "stereo.ms_power_ratio",
                if st.mid > 0.0 {
                    st.side / st.mid
                } else {
                    f64::NAN
                },
                "ratio",
                None,
                Confidence::High,
                if st.mid > 0.0 {
                    Validity::Valid
                } else {
                    Validity::SilenceInsufficientEnergy
                },
                None,
                n as u64,
            ));
            // Complex coherence + CSD intermediates from the two
            // channels' STFTs (same geometry).
            if let Some(coh) = st.coherence {
                let mut cr = rb.scalar(
                    "stereo.coherence_mean",
                    coh.mag_mean,
                    "ratio",
                    None,
                    Confidence::Medium,
                    if coh.mag_mean > 0.3 {
                        Validity::Valid
                    } else {
                        Validity::LowCoherence
                    },
                    None,
                    coh.frames as u64,
                );
                cr.channels = pair_sel;
                cr.resolution = Some(Resolution {
                    sample_rate: rate,
                    window: cfg.stft_window as u64,
                    hop: cfg.stft_hop as u64,
                });
                cr.resolution_class = ResolutionClass::Mid20ms;
                out.records.push(cr);
                out.tensors.push(matrix_to_tensor(
                    format!("intermediate/{}/ch{a}-ch{b}/coherence", dec.input_id),
                    &[coh.re, coh.im],
                ));
                out.tensors.push(matrix_to_tensor(
                    format!("intermediate/{}/ch{a}-ch{b}/csd", dec.input_id),
                    &[coh.csd_re, coh.csd_im],
                ));
            }
        }
    }

    // --- Transient / timing family (from mono mix) ---
    if !channel_rms.is_empty() && !channel_rms[0].is_empty() {
        let trans = measure_transient(
            &channel_rms[0],
            if dec.channel_samples.len() >= 2 {
                Some((&dec.channel_samples[0], &dec.channel_samples[1]))
            } else {
                None
            },
            level_hop,
            rate,
            cfg,
        );
        let rb = RecordBuilder::new(&dec.input_id, "cheap.v1", ResolutionClass::Mid20ms)
            .resolution(level_window as u64, level_hop as u64, rate)
            .lineage(lineage.iter().cloned());
        out.records.push(rb.scalar(
            "trans.onset_count",
            trans.onsets.len() as f64,
            "count",
            None,
            Confidence::Medium,
            Validity::Valid,
            None,
            channel_rms[0].len() as u64,
        ));
        let ot = matrix_to_tensor(
            format!("features/cheap/{}/onset_times", dec.input_id),
            &[trans.onset_times],
        );
        let mut rec = rb.scalar(
            "trans.onset_times",
            trans.onsets.len() as f64,
            "seconds",
            None,
            Confidence::Medium,
            Validity::Valid,
            None,
            trans.onsets.len() as u64,
        );
        rec.value = Value::Tensor {
            array: ot.path.clone(),
            region: vec![[0, 1], [0, trans.onsets.len() as u64]],
        };
        out.tensors.push(ot);
        out.records.push(rec);
        // Self-similarity: normalized autocorrelation of the RMS
        // trajectory at lag 2-8 windows (periodicity hint).
        if let Some(best) = trans.self_sim {
            out.records.push(rb.scalar(
                "trans.self_similarity",
                best,
                "corr",
                None,
                Confidence::Low,
                Validity::Valid,
                None,
                channel_rms[0].len() as u64,
            ));
        }
        // Coarse lag modulation between channels (drift of the IPD
        // estimate over time) — first pair only, per 100ms block.
        if let Some((drift, lags_n, block)) = trans.lag_drift {
            let mut lr = RecordBuilder::new(&dec.input_id, "cheap.v1", ResolutionClass::Broad100ms)
                .resolution(block as u64, block as u64, rate)
                .lineage(lineage.iter().cloned())
                .scalar(
                    "mod.lag_drift_samples",
                    drift,
                    "samples",
                    None,
                    Confidence::Low,
                    Validity::Valid,
                    None,
                    lags_n,
                );
            lr.channels = Some(al_dataset::types::ChannelSelector::ChannelPair(0, 1));
            out.records.push(lr);
        }
    }

    out
}

/// One loudness-window measurement (`level.momentary/short_term_dbfs`).
struct Loudness {
    /// Maximum block level in dBFS (`NEG_INFINITY` when no block fits).
    value: f64,
    /// Analysis window (samples).
    win: usize,
    /// Hop between blocks (samples).
    hop: usize,
    /// Number of blocks.
    support: u64,
}

/// Finite-only sample statistics used by the explicit missing-data rows.
struct FiniteSampleStats {
    valid_samples: u64,
    peak: f64,
    dc: f64,
    rms: f64,
}

fn finite_sample_stats(samples: &[f64]) -> FiniteSampleStats {
    let mut valid_samples = 0u64;
    let mut peak = 0.0f64;
    let mut sum = 0.0f64;
    let mut sum_sq = 0.0f64;
    for &sample in samples {
        if sample.is_finite() {
            valid_samples += 1;
            peak = peak.max(sample.abs());
            sum += sample;
            sum_sq += sample * sample;
        }
    }
    let n = valid_samples as f64;
    FiniteSampleStats {
        valid_samples,
        peak,
        dc: if valid_samples == 0 {
            f64::NAN
        } else {
            sum / n
        },
        rms: if valid_samples == 0 {
            f64::NAN
        } else {
            (sum_sq / n).sqrt()
        },
    }
}

/// Level-family measurements for one channel — signal computation
/// only, no `FeatureRecord` construction.
struct LevelMeasure {
    /// Sample peak (`max |x|`).
    peak: f64,
    /// 4x linear-interpolation true-peak estimate.
    true_peak: f64,
    /// Mean (DC offset).
    dc: f64,
    /// Whole-signal RMS.
    rms_all: f64,
    /// Validity shared by every level record.
    validity: Validity,
    /// `samples.len()`.
    support: u64,
    /// Per-frame RMS trajectory (`level_window`/`level_hop`).
    rms_traj: Vec<f64>,
    /// `robust_summary` of `rms_traj`.
    summary: Option<RobustSummary>,
    /// Momentary then short-term loudness, in emission order.
    loudness: Vec<Loudness>,
    /// `(integrated_dbfs, block_count)`.
    integrated: (f64, u64),
    /// `(lra, support)` — `None` without finite short-term values.
    lra: (Option<f64>, u64),
}

fn measure_level(
    samples: &[f64],
    rate: u32,
    level_window: usize,
    level_hop: usize,
) -> LevelMeasure {
    let peak = samples.iter().fold(0.0f64, |m, &v| m.max(v.abs()));
    let dc = samples.iter().sum::<f64>() / samples.len() as f64;
    let rms_all = rms(samples);
    let validity = if peak <= 0.0 {
        Validity::SilenceInsufficientEnergy
    } else {
        Validity::Valid
    };
    // True peak estimate: 4x linear interpolation between samples.
    let mut true_peak = peak;
    for w in samples.windows(2) {
        for k in 1..4 {
            let t = k as f64 / 4.0;
            true_peak = true_peak.max((w[0] + (w[1] - w[0]) * t).abs());
        }
    }
    // Level trajectory (mid-resolution) + robust summary.
    let frames = windowed(samples, level_window, level_hop);
    let rms_traj: Vec<f64> = frames.iter().map(|f| rms(f)).collect();
    let summary = robust_summary(&rms_traj);
    // Momentary (400ms) / short-term (3s) loudness estimates
    // (energy domain, no K-weighting — params record it).
    let loudness = [0.4f64, 3.0]
        .iter()
        .map(|&seconds| {
            let win = ((seconds * rate as f64).round() as usize).max(1);
            let tr: Vec<f64> = windowed(samples, win, win / 2)
                .iter()
                .map(|f| rms(f))
                .collect();
            Loudness {
                value: tr.iter().fold(f64::NEG_INFINITY, |m, &v| m.max(db(v))),
                win,
                hop: win / 2,
                support: tr.len() as u64,
            }
        })
        .collect();
    // Integrated: mean energy of momentary blocks.
    let m_win = ((0.4 * rate as f64).round() as usize).max(1);
    let mom: Vec<f64> = windowed(samples, m_win, m_win)
        .iter()
        .map(|f| sum_sq(f) / f.len() as f64)
        .collect();
    let integrated = (
        if mom.is_empty() {
            f64::NEG_INFINITY
        } else {
            db((mom.iter().sum::<f64>() / mom.len() as f64).sqrt())
        },
        mom.len() as u64,
    );
    // LRA: p95 - p10 of short-term levels.
    let st: Vec<f64> = {
        let w = ((3.0 * rate as f64).round() as usize).max(1);
        windowed(samples, w, w / 2)
            .iter()
            .map(|f| db(rms(f)))
            .collect()
    };
    let lra = (robust_summary(&st).map(|s| s.p95 - s.p05), st.len() as u64);
    LevelMeasure {
        peak,
        true_peak,
        dc,
        rms_all,
        validity,
        support: samples.len() as u64,
        rms_traj,
        summary,
        loudness,
        integrated,
        lra,
    }
}

/// Digital-anomaly-family measurements for one channel — signal
/// computation only.
struct DigitalMeasure {
    /// Clipped-sample fraction.
    clip_rate: f64,
    /// Longest consecutive clipped run.
    clip_max_run: u64,
    /// Number of zero runs.
    zero_runs: u64,
    /// Longest zero run.
    zero_max_run: u64,
    /// Longest equal-consecutive-sample run.
    stuck_max_run: u64,
    /// Largest sample-to-sample step.
    max_step: f64,
    /// Steps above `4 * local_rms` and `0.1`.
    clicks: u64,
    /// Repeated 1024-sample block hashes.
    block_dup: u64,
    /// `samples.len() / 1024`.
    block_support: u64,
    /// Smallest positive sorted-level difference (`NaN` outside the
    /// plausible level-set range, `INFINITY` when no positive diff).
    quant: f64,
    /// Distinct sample values.
    uniq_len: u64,
}

fn measure_digital(samples: &[f64], clip_thresh: f64, rms_all: f64) -> DigitalMeasure {
    let mut clip_count = 0u64;
    let mut clip_run = 0u64;
    let mut clip_max_run = 0u64;
    let mut zero_run = 0u64;
    let mut zero_max_run = 0u64;
    let mut zero_runs = 0u64;
    let mut stuck_run = 0u64;
    let mut stuck_max_run = 0u64;
    let mut max_step = 0.0f64;
    let mut clicks = 0u64;
    let local_rms = rms_all.max(1e-6);
    for (i, &v) in samples.iter().enumerate() {
        if v.abs() >= clip_thresh {
            clip_count += 1;
            clip_run += 1;
            clip_max_run = clip_max_run.max(clip_run);
        } else {
            clip_run = 0;
        }
        if v == 0.0 {
            if zero_run == 0 {
                zero_runs += 1;
            }
            zero_run += 1;
            zero_max_run = zero_max_run.max(zero_run);
        } else {
            zero_run = 0;
        }
        if i > 0 {
            if v == samples[i - 1] {
                stuck_run += 1;
                stuck_max_run = stuck_max_run.max(stuck_run);
            } else {
                stuck_run = 0;
            }
            let step = (v - samples[i - 1]).abs();
            if step > max_step {
                max_step = step;
            }
            if step > 4.0 * local_rms && step > 0.1 {
                clicks += 1;
            }
        }
    }
    // Identical-block candidates: hash 1024-sample blocks.
    const BLOCK: usize = 1024;
    let mut block_dup = 0u64;
    if samples.len() >= BLOCK * 2 {
        let mut seen = std::collections::HashMap::new();
        for chunk in samples.as_chunks::<BLOCK>().0 {
            let mut h: u64 = 1469598103934665603;
            for v in chunk {
                h = h.wrapping_mul(1099511628211) ^ v.to_bits();
            }
            if seen.insert(h, ()).is_some() {
                block_dup += 1;
            }
        }
    }
    // Quantization step estimate: smallest positive difference
    // between sorted distinct levels (plausible only when the
    // signal uses a small level set).
    let mut uniq: Vec<u64> = samples.iter().map(|v| v.to_bits()).collect();
    uniq.sort_unstable();
    uniq.dedup();
    let quant = if uniq.len() >= 2 && uniq.len() <= 1_000_000 {
        let mut sorted: Vec<f64> = uniq.iter().map(|b| f64::from_bits(*b)).collect();
        sorted.sort_by(|a, b| a.total_cmp(b));
        sorted
            .windows(2)
            .map(|w| w[1] - w[0])
            .filter(|d| *d > 0.0)
            .fold(f64::INFINITY, f64::min)
    } else {
        f64::NAN
    };
    DigitalMeasure {
        clip_rate: clip_count as f64 / samples.len() as f64,
        clip_max_run,
        zero_runs,
        zero_max_run,
        stuck_max_run,
        max_step,
        clicks,
        block_dup,
        block_support: (samples.len() / BLOCK) as u64,
        quant,
        uniq_len: uniq.len() as u64,
    }
}

/// Spectral-family measurements for one channel — STFT, derived
/// tensors, trajectories and tone/hum/AM metrics. Signal computation
/// only; `m` is handed back for the caller's `channel_stft` slot.
struct SpectralMeasure {
    /// STFT matrix (`intermediate` tensors + stereo coherence input).
    m: StftMatrix,
    /// Per-frame magnitude rows.
    mag: Vec<Vec<f64>>,
    /// Per-frame power rows.
    pow: Vec<Vec<f64>>,
    /// Per-frame PSD rows.
    psd: Vec<Vec<f64>>,
    /// Per-frame configured-band powers.
    bands: Vec<Vec<f64>>,
    /// Per-frame third-octave powers.
    third_p: Vec<Vec<f64>>,
    /// Per-frame spectral envelopes.
    env: Vec<Vec<f64>>,
    /// Frame count (`mag.len()`).
    frames: usize,
    /// Hz per bin.
    bin_hz: f64,
    /// `fft_size / 2` — usable upper bin bound.
    half: usize,
    /// Per-frame spectral centroid (Hz).
    centroid: Vec<f64>,
    /// Per-frame spectral bandwidth (Hz).
    bandwidth: Vec<f64>,
    /// Per-frame 85% rolloff (Hz).
    rolloff: Vec<f64>,
    /// Per-frame spectral flatness.
    flatness: Vec<f64>,
    /// Per-frame normalized entropy.
    entropy: Vec<f64>,
    /// Per-frame positive spectral flux.
    flux: Vec<f64>,
    /// Log-log slope over the first 90% of bins.
    slope: f64,
    /// Bins >6 dB above the neighborhood median.
    narrowband_peaks: u64,
    /// Bins >6 dB below the neighborhood median.
    narrowband_notches: u64,
    /// `(peak_bin, peak_magnitude)` of the strongest narrowband peak.
    tonal: (usize, f64),
    /// 50/60 Hz harmonic energy fraction.
    hum_ratio: f64,
    /// `(am_freq_hz, am_depth)` when the RMS trajectory supports an
    /// AM estimate.
    am: Option<(f64, f64)>,
}

fn measure_spectral(
    samples: &[f64],
    rate: u32,
    cfg: &CheapConfig,
    rms_traj: &[f64],
    level_hop: usize,
) -> Option<SpectralMeasure> {
    let m = stft(samples, cfg.stft_window, cfg.stft_hop, rate);
    if m.frames() == 0 {
        return None;
    }
    // A9: derive every spectral tensor from one `power()` pass.
    // `magnitude()`/`psd()` each re-run the same `mag_sq` scan,
    // so `pow` is the only pass and mag/psd/mean_row are caller-
    // side derivations. All of them — and every `m` field read —
    // must complete before `m` is moved out by the caller.
    let pow = m.power();
    let norm = (0.375 * m.window as f64) * m.sample_rate as f64;
    let inv = 1.0 / norm;
    let half = m.fft_size / 2;
    let mut mean_row = vec![0.0; half];
    let mag: Vec<Vec<f64>> = pow
        .iter()
        .map(|row| {
            let r: Vec<f64> = row.iter().map(|&v| v.sqrt()).collect();
            for (k, &v) in r.iter().take(half).enumerate() {
                mean_row[k] += v;
            }
            r
        })
        .collect();
    for v in &mut mean_row {
        *v /= mag.len() as f64;
    }
    let psd: Vec<Vec<f64>> = pow
        .iter()
        .map(|row| row.iter().map(|&v| v * inv).collect())
        .collect();
    let bands: Vec<Vec<f64>> = pow
        .iter()
        .map(|row| band_power(row, rate, m.fft_size, &cfg.bands))
        .collect();
    let third = third_octave_bands(20.0, (rate as f64 / 2.0).min(20000.0));
    let third_p: Vec<Vec<f64>> = pow
        .iter()
        .map(|row| band_power(row, rate, m.fft_size, &third))
        .collect();
    let env: Vec<Vec<f64>> = mag.iter().map(|r| envelope(r, 8)).collect();
    // Per-frame spectral shape trajectories.
    let bin_hz = rate as f64 / (half * 2) as f64;
    let mut centroid = Vec::with_capacity(mag.len());
    let mut flatness = Vec::with_capacity(mag.len());
    let mut rolloff = Vec::with_capacity(mag.len());
    let mut entropy = Vec::with_capacity(mag.len());
    let mut flux = Vec::with_capacity(mag.len());
    let mut prev: Option<Vec<f64>> = None;
    for row in &mag {
        let row = &row[..half];
        centroid.push(spec::centroid(row, bin_hz));
        flatness.push(spec::flatness(row));
        rolloff.push(spec::rolloff(row, bin_hz, 0.85));
        entropy.push(spec::entropy(row));
        flux.push(match &prev {
            Some(p) => spec::flux(row, p).expect("equal frame widths"),
            // First frame has no predecessor: flux is 0 so every
            // trajectory row shares the frame count.
            None => 0.0,
        });
        prev = Some(row.to_vec());
    }
    let bandwidth: Vec<f64> = mag
        .iter()
        .map(|row| spec::bandwidth(&row[..half], bin_hz))
        .collect();
    // Spectral slope (linear fit of log-magnitude vs log-freq,
    // first 90% of band). `mean_row` is fused into the A9
    // row-major pass above — same additions in row-ascending
    // order, same `/ mag.len()` divisor, bit-identical.
    let xs: Vec<f64> = (1..(half * 9 / 10).max(2))
        .map(|b| (b as f64 * bin_hz).ln())
        .collect();
    let ys: Vec<f64> = (1..(half * 9 / 10).max(2))
        .map(|b| (mean_row[b] + 1e-12).ln())
        .collect();
    let slope = spec::ols_slope(&xs, &ys).expect("slope inputs share length");
    // Narrowband peaks / notches: bins >6 dB above/below the
    // local neighborhood median.
    let mut narrowband_peaks = 0u64;
    let mut narrowband_notches = 0u64;
    for (b, &v) in mean_row.iter().enumerate().take(half).skip(4) {
        let lo = b.saturating_sub(4);
        let hi = (b + 5).min(half);
        let med = spec::median(&mean_row[lo..hi]).expect("narrowband neighborhood is non-empty");
        if v > med * 4.0 {
            narrowband_peaks += 1;
        }
        if v < med / 4.0 && med > 0.0 {
            narrowband_notches += 1;
        }
    }
    // Tonal peak: strongest narrowband peak frequency + level.
    let tonal = spec::argmax(mean_row.get(1..half).unwrap_or(&[]))
        .map(|(b, v)| (b + 1, v))
        .unwrap_or((0, 0.0));
    // Hum: energy at 50/60Hz fundamentals + first 5 harmonics
    // relative to total.
    let total_e: f64 = sum_sq(&mean_row);
    let hum_e: f64 = [50.0f64, 60.0]
        .iter()
        .flat_map(|&f| (1..=5).map(move |h| f * h as f64))
        .filter(|&f| f < rate as f64 / 2.0)
        .map(|f| {
            let b = (f / bin_hz).round() as usize;
            let lo = b.saturating_sub(1);
            let hi = (b + 2).min(half);
            sum_sq(&mean_row[lo..hi])
        })
        .sum();
    let hum_ratio = if total_e > 0.0 { hum_e / total_e } else { 0.0 };
    // AM spectrum: dominant modulation frequency of the RMS
    // trajectory below 20 Hz.
    let am = (rms_traj.len() >= 16).then(|| {
        let traj_rate = rate as f64 / level_hop as f64;
        let mut tm: Vec<f64> = rms_traj.to_vec();
        let mean = tm.iter().sum::<f64>() / tm.len() as f64;
        tm.iter_mut().for_each(|v| *v -= mean);
        let mm = crate::stft::stft(&tm, tm.len().min(256), tm.len().min(256), traj_rate as u32);
        (mm, mean)
    });
    let am = am.and_then(|(mm, mean)| {
        (mm.frames() > 0).then(|| {
            let mmag = mm.magnitude();
            let row = &mmag[0];
            let traj_rate = rate as f64 / level_hop as f64;
            let bin_f = traj_rate / mm.fft_size as f64;
            let span = row
                .iter()
                .enumerate()
                .take_while(|(b, _)| *b as f64 * bin_f <= 20.0)
                .count();
            let (am_bin, _) = spec::argmax(row.get(1..span).unwrap_or(&[]))
                .map(|(b, v)| (b + 1, v))
                .unwrap_or((0, 0.0));
            let depth = if mean > 0.0 {
                (rms_traj.iter().fold(0.0f64, |m, &v| m.max(v)) / mean) - 1.0
            } else {
                0.0
            };
            (am_bin as f64 * bin_f, depth)
        })
    });
    Some(SpectralMeasure {
        frames: mag.len(),
        bin_hz,
        half,
        m,
        mag,
        pow,
        psd,
        bands,
        third_p,
        env,
        centroid,
        bandwidth,
        rolloff,
        flatness,
        entropy,
        flux,
        slope,
        narrowband_peaks,
        narrowband_notches,
        tonal,
        hum_ratio,
        am,
    })
}

/// Stereo-pair measurements — zero-lag correlation, ILD, IPD lag,
/// M/S power and (when both channels' STFTs match) complex coherence
/// plus the CSD intermediates.
struct StereoMeasure {
    /// Zero-lag normalized correlation.
    corr: f64,
    /// `sum_sq` of each channel (Validity gate + ILD input).
    sx: f64,
    /// See `sx`.
    sy: f64,
    /// Inter-channel level difference (dB).
    ild: f64,
    /// `(best_lag, lag_corr)` — NCC peak lag within ±`ipd_max_lag`.
    ipd: (isize, f64),
    /// Mid-channel power.
    mid: f64,
    /// Side-channel power.
    side: f64,
    /// Coherence products, when both STFTs share geometry.
    coherence: Option<CoherenceMeasure>,
}

/// Products of the pair's `CrossSpectrum` accumulation.
struct CoherenceMeasure {
    /// Complex coherence, real part.
    re: Vec<f64>,
    /// Complex coherence, imaginary part.
    im: Vec<f64>,
    /// Cross-spectral density sums, real part.
    csd_re: Vec<f64>,
    /// Cross-spectral density sums, imaginary part.
    csd_im: Vec<f64>,
    /// Mean `|coherence|` over the lower half bins.
    mag_mean: f64,
    /// Accumulated frame count.
    frames: usize,
}

fn measure_stereo(
    xs: &[f64],
    ys: &[f64],
    ma: Option<&StftMatrix>,
    mb: Option<&StftMatrix>,
    rate: u32,
    cfg: &CheapConfig,
) -> StereoMeasure {
    let n = xs.len();
    // Zero-lag normalized correlation. sx/sy are also consumed by the
    // Validity gate and `stereo.ild_db` below, so they are computed
    // separately from `corr0`.
    let corr = corr0(xs, ys).expect("equal channel lengths");
    let sx = sum_sq(xs);
    let sy = sum_sq(ys);
    // ILD: level difference.
    let ild = db(sy.sqrt() / n.max(1) as f64) - db(sx.sqrt() / n.max(1) as f64);
    // IPD: NCC peak lag within ±ipd_max_lag.
    // `curve[i]` は lag `i − max_lag` の overlap `corr0` と bit-exact
    // (#168 直算 API。AL の lag 符号規約は x/y を入れ替えた呼出で一致)。
    let max_lag = (cfg.ipd_max_lag_s * rate as f64).round() as usize;
    let mut best_lag = 0isize;
    let mut best_v = f64::MIN;
    let curve = overlap_ncc_direct(ys, xs, max_lag).expect("equal channel lengths");
    for (i, &c) in curve.iter().enumerate() {
        let lag = i as isize - max_lag as isize;
        // |lag| ≥ n の空 overlap 区間は旧 sweep と同じく採用しない。
        if lag.unsigned_abs() >= n {
            continue;
        }
        if c > best_v {
            best_v = c;
            best_lag = lag;
        }
    }
    // M/S power + band M/S.
    let mid: f64 = xs
        .iter()
        .zip(ys)
        .map(|(&a, &b2)| (a + b2) * (a + b2) / 4.0)
        .sum();
    let side: f64 = xs
        .iter()
        .zip(ys)
        .map(|(&a, &b2)| (a - b2) * (a - b2) / 4.0)
        .sum();
    // Complex coherence + CSD intermediates from the two channels'
    // STFTs (same geometry).
    let coherence = match (ma, mb) {
        (Some(ma), Some(mb)) if ma.frames() == mb.frames() && ma.fft_size == mb.fft_size => {
            let frames = ma.frames().min(64);
            // Welch 累積は `ruviform_numeric::xspec::CrossSpectrum`
            // (AL#101。旧インライン loop との bit-exact 等価は
            // #153 比較記録で検証済み)。
            let mut spectrum = CrossSpectrum::new(ma.fft_size);
            for f in 0..frames {
                spectrum
                    .accumulate(&ma.re[f], &ma.im[f], &mb.re[f], &mb.im[f])
                    .expect("stft frame bin count must match");
            }
            let csd_re = spectrum.sum_xy_re().to_vec();
            let csd_im = spectrum.sum_xy_im().to_vec();
            let paa = spectrum.sum_xx();
            let pbb = spectrum.sum_yy();
            let pxy_re_avg: Vec<f64> = csd_re.iter().map(|v| v / frames as f64).collect();
            let pxy_im_avg: Vec<f64> = csd_im.iter().map(|v| v / frames as f64).collect();
            let paa_avg: Vec<f64> = paa.iter().map(|v| v / frames as f64).collect();
            let pbb_avg: Vec<f64> = pbb.iter().map(|v| v / frames as f64).collect();
            let (coh_re, coh_im) = complex_coherence(&paa_avg, &pbb_avg, &pxy_re_avg, &pxy_im_avg);
            let half = ma.fft_size / 2;
            let mag_mean = coh_re[..half]
                .iter()
                .zip(&coh_im[..half])
                .map(|(&r, &i)| (r * r + i * i).sqrt())
                .sum::<f64>()
                / half as f64;
            Some(CoherenceMeasure {
                re: coh_re,
                im: coh_im,
                csd_re,
                csd_im,
                mag_mean,
                frames,
            })
        }
        _ => None,
    };
    StereoMeasure {
        corr,
        sx,
        sy,
        ild,
        ipd: (best_lag, best_v),
        mid,
        side,
        coherence,
    }
}

/// Transient/timing-family measurements over the mono (ch0) RMS
/// trajectory plus the first channel pair's block-lag drift.
struct TransientMeasure {
    /// Onset frame indices.
    onsets: Vec<usize>,
    /// Onset times in seconds.
    onset_times: Vec<f64>,
    /// Best lag-2..8 RMS-trajectory autocorrelation.
    self_sim: Option<f64>,
    /// `(max-min lag, block_lag_count, block_size)` of the first
    /// channel pair.
    lag_drift: Option<(f64, u64, usize)>,
}

fn measure_transient(
    rms: &[f64],
    pair: Option<(&[f64], &[f64])>,
    level_hop: usize,
    rate: u32,
    cfg: &CheapConfig,
) -> TransientMeasure {
    // Onset strength: positive RMS-trajectory derivative peaks.
    let mut onsets = Vec::new();
    for i in 1..rms.len() {
        let d = rms[i] - rms[i - 1];
        let local_med = {
            let lo = i.saturating_sub(8);
            spec::median(&rms[lo..=i.min(rms.len() - 1)]).expect("onset neighborhood is non-empty")
        };
        if d > local_med * 1.5 && d > 0.01 {
            onsets.push(i);
        }
    }
    let onset_times: Vec<f64> = onsets
        .iter()
        .map(|&i| i as f64 * level_hop as f64 / rate as f64)
        .collect();
    // Self-similarity: normalized autocorrelation of the RMS
    // trajectory at lag 2-8 windows (periodicity hint).
    let self_sim = (rms.len() > 16).then(|| {
        // 正 lag の curve 値は旧 `corr0(a, b)` sweep と bit-exact(#168)。
        let curve = overlap_ncc_direct(rms, rms, 8).expect("self-correlation is equal-length");
        curve[8 + 2..=8 + 8].iter().copied().fold(0.0f64, f64::max)
    });
    // Coarse lag modulation between channels (drift of the IPD
    // estimate over time) — first pair only, per 100ms block.
    let lag_drift = pair.and_then(|(x, y)| {
        let block = ((0.1 * rate as f64).round() as usize).max(64);
        let max_lag = ((cfg.ipd_max_lag_s * 4.0) * rate as f64).round() as usize;
        let lags = ipd_lags(x, y, block, max_lag);
        (!lags.is_empty()).then(|| {
            let drift = lags.iter().copied().fold(f64::MIN, f64::max)
                - lags.iter().copied().fold(f64::MAX, f64::min);
            (drift, lags.len() as u64, block)
        })
    });
    TransientMeasure {
        onsets,
        onset_times,
        self_sim,
        lag_drift,
    }
}

/// IPD の各 block に左右の探索余白を確保し、符号付き lag を返す。
fn ipd_lags(x: &[f64], y: &[f64], block: usize, max_lag: usize) -> Vec<f64> {
    let n = x.len().min(y.len());
    // この条件により block + 2 * max_lag が入力内に収まる。
    if n < block || max_lag > (n - block) / 2 {
        return Vec::new();
    }
    let plan = CorrelationPlan::new_ncc(block, block + 2 * max_lag)
        .expect("correlation plan shape must be valid");
    let mut workspace = CorrelationWorkspace::new(&plan);
    (max_lag..=n - block - max_lag)
        .step_by(block)
        .map(|start| {
            ipd_block_lag(
                &plan,
                &mut workspace,
                &x[start..start + block],
                &y[start - max_lag..start + block + max_lag],
                max_lag,
            )
        })
        .collect()
}

/// NCC index は探索窓先頭からの offset。中央の原点を引き signed lag にする。
fn ipd_block_lag(
    plan: &CorrelationPlan,
    workspace: &mut CorrelationWorkspace,
    template: &[f64],
    search: &[f64],
    origin: usize,
) -> f64 {
    let curve = plan
        .ncc(workspace, template, search, 2 * origin)
        .expect("correlation template/signal shapes must be valid")
        .values;
    let index = spec::argmax(curve)
        .expect("IPD search window contains the complete template")
        .0;
    index as f64 - origin as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use al_core::ArtifactId;

    fn dec(samples: Vec<Vec<f64>>, rate: u32) -> DecodedInput {
        let channels = samples.len() as u16;
        DecodedInput::new("IN-1", rate, channels, samples, vec![ArtifactId::new()])
    }

    fn rec<'a>(out: &'a CheapResult, id: &str) -> &'a FeatureRecord {
        out.records
            .iter()
            .find(|r| r.feature_id == id)
            .unwrap_or_else(|| panic!("missing record {id}"))
    }

    fn ipd_noise(n: usize) -> Vec<f64> {
        let mut state = 0x52_u64;
        (0..n)
            .map(|_| {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                ((state >> 33) as f64 / (1_u64 << 31) as f64 - 0.5) * 0.4
            })
            .collect()
    }

    #[test]
    fn ipd_lag_drift_reports_negative_to_positive_change_for_first_pair() {
        let rate = 8000;
        let x = ipd_noise(4800);
        let y: Vec<_> = (0..x.len())
            .map(|j| {
                let lag = if j < x.len() / 2 { -3 } else { 5 };
                let source = j as isize - lag;
                if source >= 0 {
                    x.get(source as usize).copied().unwrap_or(0.0)
                } else {
                    0.0
                }
            })
            .collect();
        let out = analyze_input(
            &dec(vec![x, y, vec![0.0; 4800]], rate),
            &CheapConfig::default(),
        );
        let record = rec(&out, "mod.lag_drift_samples");
        assert_eq!(record.target, Some(8.0));
        assert_eq!(
            record.channels,
            Some(al_dataset::types::ChannelSelector::ChannelPair(0, 1))
        );
    }

    #[test]
    fn ipd_lag_zero_width_exact_block_is_observed() {
        let x = ipd_noise(800);
        let cfg = CheapConfig {
            ipd_max_lag_s: 0.0,
            ..CheapConfig::default()
        };
        let out = analyze_input(&dec(vec![x.clone(), x], 8000), &cfg);
        let record = rec(&out, "mod.lag_drift_samples");
        assert_eq!(record.target, Some(0.0));
        assert_eq!(record.support_count, 1);
    }

    #[test]
    fn ipd_lag_search_origin_preserves_signed_offsets_including_edges() {
        let template = ipd_noise(64);
        let origin = 8;
        let plan = CorrelationPlan::new_ncc(template.len(), template.len() + 2 * origin)
            .expect("correlation plan shape must be valid");
        let mut workspace = CorrelationWorkspace::new(&plan);
        for lag in [-8_isize, -3, 0, 5, 8] {
            let mut search = vec![0.0; template.len() + 2 * origin];
            let offset = (origin as isize + lag) as usize;
            search[offset..offset + template.len()].copy_from_slice(&template);
            assert_eq!(
                ipd_block_lag(&plan, &mut workspace, &template, &search, origin),
                lag as f64
            );
        }
    }

    #[test]
    fn ipd_lag_fixed_offset_has_no_drift() {
        let x = ipd_noise(512);
        for lag in [-3_isize, 5] {
            let y: Vec<_> = (0..x.len())
                .map(|j| {
                    let source = j as isize - lag;
                    if source >= 0 {
                        x.get(source as usize).copied().unwrap_or(0.0)
                    } else {
                        0.0
                    }
                })
                .collect();
            let lags = ipd_lags(&x, &y, 64, 8);
            assert!(!lags.is_empty());
            assert!(lags.iter().all(|&v| v == lag as f64), "{lags:?}");
        }
    }

    #[test]
    fn ipd_lag_requires_complete_margins_in_both_channels() {
        let x = ipd_noise(128);
        assert!(ipd_lags(&x[..63], &x[..63], 64, 0).is_empty());
        assert!(ipd_lags(&x, &x[..79], 64, 8).is_empty());
        assert_eq!(ipd_lags(&x[..80], &x[..80], 64, 8), vec![0.0]);
        assert!(ipd_lags(&x, &x, 64, usize::MAX).is_empty());
    }

    #[test]
    fn ipd_lag_negative_config_keeps_zero_width_conversion() {
        let x = ipd_noise(800);
        let cfg = CheapConfig {
            ipd_max_lag_s: -0.001,
            ..CheapConfig::default()
        };
        let out = analyze_input(&dec(vec![x.clone(), x], 8000), &cfg);
        assert_eq!(rec(&out, "mod.lag_drift_samples").target, Some(0.0));
    }

    #[test]
    fn windowed_records_persist_the_decoded_sample_rate() {
        for rate in [32_000, 44_100] {
            let samples: Vec<f64> = (0..8192)
                .map(|i| 0.5 * (2.0 * std::f64::consts::PI * 440.0 * i as f64 / rate as f64).sin())
                .collect();
            let out = analyze_input(
                &dec(vec![samples.clone(), samples], rate),
                &CheapConfig::default(),
            );
            let windowed: Vec<_> = out
                .records
                .iter()
                .filter(|r| r.resolution.is_some())
                .collect();
            assert!(!windowed.is_empty());
            for record in windowed {
                let json = serde_json::to_value(record).unwrap();
                assert_eq!(
                    json["resolution"]["sample_rate"], rate,
                    "{}",
                    record.feature_id
                );
            }
        }
    }

    #[test]
    fn silent_input_marks_silence_validity() {
        let d = dec(vec![vec![0.0; 48000]], 48000);
        let out = analyze_input(&d, &CheapConfig::default());
        let r = rec(&out, "level.rms_dbfs");
        assert_eq!(r.validity, Validity::SilenceInsufficientEnergy);
    }

    #[test]
    fn sine_yields_expected_levels() {
        let rate = 48000;
        let x: Vec<f64> = (0..48000)
            .map(|i| 0.5 * (2.0 * std::f64::consts::PI * 1000.0 * i as f64 / rate as f64).sin())
            .collect();
        let d = dec(vec![x], rate);
        let out = analyze_input(&d, &CheapConfig::default());
        let peak = rec(&out, "level.sample_peak");
        assert!((peak.target.unwrap() - 0.5).abs() < 0.01);
        let rms = rec(&out, "level.rms_dbfs");
        // 0.5 sine → -9.03 dBFS.
        assert!((rms.target.unwrap() - (-9.03)).abs() < 0.3);
        let centroid = rec(&out, "spec.centroid_hz");
        assert!((centroid.target.unwrap() - 1000.0).abs() < 300.0);
        assert_eq!(centroid.resolution_class, ResolutionClass::Mid20ms);
        // Intermediates persisted as tensors.
        assert!(
            out.tensors
                .iter()
                .any(|t| t.path == "intermediate/IN-1/ch0/psd")
        );
        assert!(
            out.tensors
                .iter()
                .any(|t| t.path == "intermediate/IN-1/ch0/stft_re")
        );
    }

    #[test]
    fn clipping_is_detected() {
        let mut x = vec![0.1f64; 48000];
        x[1000] = 1.0;
        x[1001] = 1.0;
        let d = dec(vec![x], 48000);
        let out = analyze_input(&d, &CheapConfig::default());
        assert!(rec(&out, "dig.clipping_rate").target.unwrap() > 0.0);
        assert_eq!(rec(&out, "dig.clip_max_run").target.unwrap(), 2.0);
    }

    #[test]
    fn stereo_pair_features() {
        let rate = 48000;
        let x: Vec<f64> = (0..48000)
            .map(|i| 0.4 * (2.0 * std::f64::consts::PI * 440.0 * i as f64 / rate as f64).sin())
            .collect();
        let y: Vec<f64> = x.iter().map(|v| v * 0.5).collect();
        let d = dec(vec![x, y], rate);
        let out = analyze_input(&d, &CheapConfig::default());
        let corr = rec(&out, "stereo.pair_correlation");
        assert!((corr.target.unwrap() - 1.0).abs() < 0.01);
        let ild = rec(&out, "stereo.ild_db");
        assert!((ild.target.unwrap() - (-6.02)).abs() < 0.3);
        assert!(out.tensors.iter().any(|t| t.path.contains("coherence")));
    }

    #[test]
    fn short_input_reports_insufficient_support() {
        let d = dec(vec![vec![0.5; 500]], 48000);
        let out = analyze_input(&d, &CheapConfig::default());
        let r = rec(&out, "spec.centroid_hz");
        assert_eq!(r.validity, Validity::InsufficientSupport);
    }

    // ==== mechanical-caller-cleanup characterization ====
    // TASK-034EO484s25JM8bsb6zUCh (plan T1). Pins the CURRENT
    // outputs of the cheap-stage sites the mechanical caller
    // cleanup bundle touches — A9 (magnitude/power/psd tensors +
    // `spec.slope`), A12 (`dig.quant_step_est` in-gate and >1M
    // distinct skip), A7 stereo (`stereo.coherence_mean`) — via
    // `f64::to_bits` / element-exact comparison against oracles
    // that re-implement the current formulas over public API.
    // No tolerance predicate is applied (test-spec Rules C/D/E).

    /// Deterministic zero-mean pseudo-noise (LCG, same generator
    /// shape as the other in-tree test fixtures).
    fn noise(n: usize, seed: u64) -> Vec<f64> {
        let mut s = seed;
        (0..n)
            .map(|_| {
                s = s
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                ((s >> 33) as f64 / (1u64 << 31) as f64) * 2.0 - 1.0
            })
            .collect()
    }

    fn tensor<'a>(out: &'a CheapResult, path: &str) -> &'a NamedTensor {
        out.tensors
            .iter()
            .find(|t| t.path == path)
            .unwrap_or_else(|| panic!("missing tensor {path}"))
    }

    fn assert_bits(actual: &[f64], expected: &[f64], what: &str) {
        assert_eq!(
            actual.len(),
            expected.len(),
            "{what} length {} vs {}",
            actual.len(),
            expected.len()
        );
        for (i, (&a, &e)) in actual.iter().zip(expected).enumerate() {
            assert_eq!(a.to_bits(), e.to_bits(), "{what}[{i}]");
        }
    }

    fn flat(m: &[Vec<f64>]) -> Vec<f64> {
        m.iter().flatten().copied().collect()
    }

    /// A9: the persisted magnitude/power/psd tensors must equal the
    /// `StftMatrix::{magnitude,power,psd}` outputs on the same
    /// STFT — the single `power()`-derivation change must keep
    /// every element bit-identical.
    #[test]
    fn a9_mag_pow_psd_tensors_are_bit_exact() {
        let rate = 48_000u32;
        let samples = noise(32_768, 0x5eed);
        let d = dec(vec![samples.clone()], rate);
        let cfg = CheapConfig::default();
        let out = analyze_input(&d, &cfg);

        let m = stft(&samples, cfg.stft_window, cfg.stft_hop, rate);
        assert!(m.frames() > 0);
        let mag_t = tensor(&out, "intermediate/IN-1/ch0/magnitude");
        let pow_t = tensor(&out, "intermediate/IN-1/ch0/power");
        let psd_t = tensor(&out, "intermediate/IN-1/ch0/psd");
        assert_eq!(mag_t.shape, [m.frames() as u64, m.fft_size as u64]);
        assert_bits(&mag_t.data, &flat(&m.magnitude()), "magnitude");
        assert_bits(&pow_t.data, &flat(&m.power()), "power");
        assert_bits(&psd_t.data, &flat(&m.psd()), "psd");
    }

    /// A9: `spec.slope` consumes `mean_row` (per-bin row-mean of
    /// `mag[..half]`). The row-major fused accumulation must keep
    /// the record bit-identical to the current column-scan value.
    #[test]
    fn a9_spec_slope_record_is_bit_exact() {
        let rate = 48_000u32;
        let samples = noise(32_768, 0xbeef);
        let d = dec(vec![samples.clone()], rate);
        let cfg = CheapConfig::default();
        let out = analyze_input(&d, &cfg);

        // Oracle: the current mean_row + log-log linear fit shape.
        let m = stft(&samples, cfg.stft_window, cfg.stft_hop, rate);
        let mag = m.magnitude();
        let half = mag[0].len() / 2;
        let bin_hz = rate as f64 / (half * 2) as f64;
        let mean_row: Vec<f64> = (0..half)
            .map(|b| mag.iter().map(|r| r[b]).sum::<f64>() / mag.len() as f64)
            .collect();
        let xs: Vec<f64> = (1..(half * 9 / 10).max(2))
            .map(|b| (b as f64 * bin_hz).ln())
            .collect();
        let ys: Vec<f64> = (1..(half * 9 / 10).max(2))
            .map(|b| (mean_row[b] + 1e-12).ln())
            .collect();
        let n = xs.len() as f64;
        let (sx, sy, sxy, sxx) = xs
            .iter()
            .zip(&ys)
            .fold((0.0, 0.0, 0.0, 0.0), |(ax, ay, axy, axx), (&x, &y)| {
                (ax + x, ay + y, axy + x * y, axx + x * x)
            });
        let expected = if sxx * n - sx * sx != 0.0 {
            (sxy * n - sx * sy) / (sxx * n - sx * sx)
        } else {
            0.0
        };
        let r = rec(&out, "spec.slope");
        assert_eq!(
            r.target.unwrap().to_bits(),
            expected.to_bits(),
            "spec.slope"
        );
    }

    /// A12 oracle: the current `uniq` sort/dedup → gate → f64
    /// `total_cmp` sort → min positive difference shape. Returns
    /// `(quant, support)`.
    fn quant_oracle(samples: &[f64]) -> (f64, u64) {
        let mut uniq: Vec<u64> = samples.iter().map(|v| v.to_bits()).collect();
        uniq.sort_unstable();
        uniq.dedup();
        let quant = if uniq.len() >= 2 && uniq.len() <= 1_000_000 {
            let mut sorted: Vec<f64> = uniq.iter().map(|b| f64::from_bits(*b)).collect();
            sorted.sort_by(|a, b| a.total_cmp(b));
            sorted
                .windows(2)
                .map(|w| w[1] - w[0])
                .filter(|d| *d > 0.0)
                .fold(f64::INFINITY, f64::min)
        } else {
            f64::NAN
        };
        (quant, uniq.len() as u64)
    }

    fn assert_quant_step(out: &CheapResult, samples: &[f64], what: &str) {
        let (expected, support) = quant_oracle(samples);
        let r = rec(out, "dig.quant_step_est");
        assert_eq!(
            r.target.unwrap().to_bits(),
            expected.to_bits(),
            "{what} quant_step value"
        );
        assert_eq!(r.support_count, support, "{what} support");
        assert_eq!(
            r.validity,
            if expected.is_finite() {
                Validity::Valid
            } else {
                Validity::NotApplicable
            },
            "{what} validity"
        );
    }

    /// A12 in-gate path (2..=1M distinct): a 1/16-grid quantized
    /// signal exercises the sort → min-positive-difference branch.
    #[test]
    fn a12_quant_step_in_gate_is_bit_exact() {
        let rate = 48_000u32;
        let samples: Vec<f64> = noise(65_536, 0x9e37)
            .iter()
            .map(|&v| (v * 16.0).round() / 16.0)
            .collect();
        let (expected, support) = quant_oracle(&samples);
        assert!((2..=1_000_000).contains(&support), "in-gate premise");
        assert!(expected.is_finite(), "in-gate must yield a step");
        let out = analyze_input(&dec(vec![samples.clone()], rate), &CheapConfig::default());
        assert_quant_step(&out, &samples, "in_gate");
    }

    /// A12 >1M distinct skip path: the gate fails and the record
    /// reports NaN / `NotApplicable` with the distinct count as
    /// support — same record semantics the HashSet pre-count keeps.
    #[test]
    fn a12_quant_step_over_1m_skip_is_bit_exact() {
        let rate = 48_000u32;
        let samples = noise(1_300_000, 0x51ed);
        let (_, support) = quant_oracle(&samples);
        assert!(
            support > 1_000_000,
            "fixture must exceed the gate: {support}"
        );
        let out = analyze_input(&dec(vec![samples.clone()], rate), &CheapConfig::default());
        assert_quant_step(&out, &samples, "over_1m");
    }

    /// A7 stereo site: `stereo.coherence_mean` is the mean magnitude
    /// of the complex coherence between channels' STFTs, over at
    /// most `min(64)` frames of `csd` accumulation.
    #[test]
    fn a7_stereo_coherence_mean_is_bit_exact() {
        let rate = 48_000u32;
        let a = noise(65_536, 0xa11);
        let b: Vec<f64> = a
            .iter()
            .enumerate()
            .map(|(i, &v)| if i >= 11 { 0.6 * a[i - 11] } else { v * 0.3 })
            .collect();
        let d = dec(vec![a.clone(), b.clone()], rate);
        let cfg = CheapConfig::default();
        let out = analyze_input(&d, &cfg);

        // `csd` stays public (the production import is pruned in the
        // A7A8 commit); keep the oracle import local to this test.
        use crate::stft::csd;
        // Oracle: the cheap.rs stereo-pair accumulation shape.
        let ma = stft(&a, cfg.stft_window, cfg.stft_hop, rate);
        let mb = stft(&b, cfg.stft_window, cfg.stft_hop, rate);
        assert_eq!(ma.frames(), mb.frames());
        assert_eq!(ma.fft_size, mb.fft_size);
        let frames = ma.frames().min(64);
        let mut csd_re = vec![0.0f64; ma.fft_size];
        let mut csd_im = vec![0.0f64; ma.fft_size];
        let mut paa = vec![0.0f64; ma.fft_size];
        let mut pbb = vec![0.0f64; ma.fft_size];
        for f in 0..frames {
            let (pxy_re, pxy_im) = csd(&ma.re[f], &ma.im[f], &mb.re[f], &mb.im[f]);
            for (k, (&pr, &pi)) in pxy_re.iter().zip(&pxy_im).enumerate() {
                csd_re[k] += pr;
                csd_im[k] += pi;
                paa[k] += ma.re[f][k] * ma.re[f][k] + ma.im[f][k] * ma.im[f][k];
                pbb[k] += mb.re[f][k] * mb.re[f][k] + mb.im[f][k] * mb.im[f][k];
            }
        }
        let pxy_re_avg: Vec<f64> = csd_re.iter().map(|v| v / frames as f64).collect();
        let pxy_im_avg: Vec<f64> = csd_im.iter().map(|v| v / frames as f64).collect();
        let paa_avg: Vec<f64> = paa.iter().map(|v| v / frames as f64).collect();
        let pbb_avg: Vec<f64> = pbb.iter().map(|v| v / frames as f64).collect();
        let (coh_re, coh_im) = complex_coherence(&paa_avg, &pbb_avg, &pxy_re_avg, &pxy_im_avg);
        let half = ma.fft_size / 2;
        let expected = coh_re[..half]
            .iter()
            .zip(&coh_im[..half])
            .map(|(&r, &i)| (r * r + i * i).sqrt())
            .sum::<f64>()
            / half as f64;
        let r = rec(&out, "stereo.coherence_mean");
        assert_eq!(
            r.target.unwrap().to_bits(),
            expected.to_bits(),
            "stereo.coherence_mean"
        );
    }

    /// Pre-migration `corr0` sweep oracle for the IPD curve and the
    /// self-similarity scan (#168). The direct API must reproduce the
    /// per-lag values bit-exact, including the signed-lag origin.
    #[test]
    fn overlap_ncc_direct_matches_corr0_sweeps_bit_exact() {
        let n = 192usize;
        let xs = ipd_noise(n);
        let ys: Vec<f64> = (0..n)
            .map(|i| if i >= 5 { xs[i - 5] * 0.7 } else { 0.0 })
            .collect();
        let max_lag = 24usize;

        // IPD oracle: the old per-lag `corr0` overlap sweep.
        let curve =
            overlap_ncc_direct(ys.as_slice(), xs.as_slice(), max_lag).expect("equal lengths");
        for (i, &c) in curve.iter().enumerate() {
            let lag = i as isize - max_lag as isize;
            let expected = if lag.unsigned_abs() < n {
                let (xa, ya) = if lag >= 0 {
                    (&xs[lag as usize..], &ys[..n - lag as usize])
                } else {
                    (&xs[..n - lag.unsigned_abs()], &ys[lag.unsigned_abs()..])
                };
                corr0(xa, ya).expect("equal lag spans")
            } else {
                0.0
            };
            assert_eq!(c.to_bits(), expected.to_bits(), "ipd curve lag {lag}");
        }

        // self_sim oracle: corr0 of the rms trajectory at lags 2..=8.
        let rms: Vec<f64> = ipd_noise(64);
        let curve = overlap_ncc_direct(rms.as_slice(), rms.as_slice(), 8).expect("equal lengths");
        for lag in 2usize..=8 {
            let a = &rms[..rms.len() - lag];
            let b = &rms[lag..];
            let expected = corr0(a, b).expect("equal slice lengths");
            assert_eq!(
                curve[8 + lag].to_bits(),
                expected.to_bits(),
                "self_sim lag {lag}"
            );
        }
    }
}

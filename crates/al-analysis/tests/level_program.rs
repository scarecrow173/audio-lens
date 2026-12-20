//! Behavior tests for independently versioned program loudness,
//! true-peak, and gated loudness-range records.

use std::fs;
use std::path::PathBuf;

use al_analysis::level_program::{LevelProgramConfig, analyze_level_program};
use al_core::{ArtifactId, InputRole, JobId, StageKind, Validity};
use al_dataset::types::{ChannelSelector, Value};
use al_job::job::input;
use al_job::manifest::{ArtifactRecord, Manifest};
use al_job::registry::ArtifactRegistry;
use al_job::stage::{Stage, StageContext};
use al_locate::decode::DecodedInput;
use al_testkit::temp::TempDir;

const RATE: u32 = 48_000;

fn enabled() -> LevelProgramConfig {
    LevelProgramConfig {
        enabled: true,
        lra: false,
    }
}

fn enabled_lra() -> LevelProgramConfig {
    LevelProgramConfig {
        enabled: true,
        lra: true,
    }
}

fn decoded(id: &str, rate: u32, channels: Vec<Vec<f64>>) -> DecodedInput {
    DecodedInput::new(
        id,
        rate,
        channels.len() as u16,
        channels,
        vec![ArtifactId::new()],
    )
}

fn tone(frames: usize, gain: f64) -> Vec<f64> {
    (0..frames)
        .map(|i| gain * (std::f64::consts::TAU * 1_000.0 * i as f64 / f64::from(RATE)).sin())
        .collect()
}

fn program_out(channels: Vec<Vec<f64>>) -> al_analysis::level_program::LevelProgramResult {
    analyze_level_program(&decoded("in", RATE, channels), &enabled())
}

fn lra_out(channels: Vec<Vec<f64>>) -> al_analysis::level_program::LevelProgramResult {
    analyze_level_program(&decoded("in", RATE, channels), &enabled_lra())
}

fn feature<'a>(
    out: &'a al_analysis::level_program::LevelProgramResult,
    id: &str,
    channel: Option<u16>,
) -> &'a al_dataset::types::FeatureRecord {
    out.records
        .iter()
        .find(|record| {
            record.feature_id == id && record.channels == channel.map(ChannelSelector::Channel)
        })
        .unwrap_or_else(|| panic!("missing {id} channel {channel:?}"))
}

fn scalar(record: &al_dataset::types::FeatureRecord) -> f64 {
    match &record.value {
        Value::Scalar(value) => *value,
        Value::Tensor { .. } => record.target.unwrap_or(f64::NAN),
    }
}

#[derive(Clone, Copy, Default)]
struct OracleBiquad {
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl OracleBiquad {
    fn filter(&mut self, x: f64, coefficients: [f64; 5]) -> f64 {
        let [b0, b1, b2, a1, a2] = coefficients;
        let y = b0 * x + b1 * self.x1 + b2 * self.x2 - a1 * self.y1 - a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

fn oracle_k_filtered(samples: &[f64]) -> Vec<f64> {
    let mut shelf = OracleBiquad::default();
    let mut high_pass = OracleBiquad::default();
    samples
        .iter()
        .map(|&x| {
            let y = shelf.filter(
                x,
                [
                    1.535_124_859_586_97,
                    -2.691_696_189_406_38,
                    1.198_392_810_852_85,
                    -1.690_659_293_182_41,
                    0.732_480_774_215_85,
                ],
            );
            high_pass.filter(
                y,
                [1.0, -2.0, 1.0, -1.990_047_454_833_98, 0.990_072_250_366_21],
            )
        })
        .collect()
}

struct IndependentLra {
    powers: usize,
    absolute_count: usize,
    relative_count: usize,
    relative_threshold: Option<f64>,
    p10: Option<f64>,
    p95: Option<f64>,
    range: Option<f64>,
}

fn oracle_level(power: f64) -> Option<f64> {
    (power > 0.0).then(|| -0.691 + 10.0 * power.log10())
}

fn percentile_index(len: usize, q: usize) -> usize {
    ((len - 1) * q + 50) / 100
}

fn independent_lra(samples: &[f64]) -> IndependentLra {
    let filtered = oracle_k_filtered(samples);
    let (hop_chunks, _) = filtered.as_chunks::<4_800>();
    let hop_powers: Vec<f64> = hop_chunks
        .iter()
        .map(|chunk| chunk.iter().map(|x| x * x).sum())
        .collect();
    let mut powers = Vec::new();
    if hop_powers.len() >= 30 {
        for start in 0..=hop_powers.len() - 30 {
            powers.push(hop_powers[start..start + 30].iter().sum::<f64>() / 144_000.0);
        }
    }

    let mut absolute_power = 0.0;
    let mut absolute_count = 0;
    for &power in &powers {
        if oracle_level(power).is_some_and(|level| level >= -70.0) {
            absolute_power += power;
            absolute_count += 1;
        }
    }
    if absolute_count == 0 {
        return IndependentLra {
            powers: powers.len(),
            absolute_count,
            relative_count: 0,
            relative_threshold: None,
            p10: None,
            p95: None,
            range: None,
        };
    }
    let relative_threshold = oracle_level(absolute_power / absolute_count as f64).map(|x| x - 20.0);
    let mut gated: Vec<f64> = powers
        .iter()
        .filter_map(|&power| oracle_level(power))
        .filter(|level| {
            *level >= -70.0 && relative_threshold.is_some_and(|threshold| *level >= threshold)
        })
        .collect();
    gated.sort_by(f64::total_cmp);
    let percentile = |q| (!gated.is_empty()).then(|| gated[percentile_index(gated.len(), q)]);
    let (p10, p95) = (percentile(10), percentile(95));
    IndependentLra {
        powers: powers.len(),
        absolute_count,
        relative_count: gated.len(),
        relative_threshold,
        p10,
        p95,
        range: p95.zip(p10).map(|(hi, lo)| hi - lo),
    }
}

fn assert_close(label: &str, actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{label}: actual {actual}, expected {expected}, tolerance {tolerance}"
    );
}

#[test]
fn sine_program_matches_reference_and_counts_only_complete_windows() {
    let out = program_out(vec![tone(480_000, 0.1)]);
    let integrated = feature(&out, "level.program_i_lufs", None);
    assert_eq!(integrated.validity, Validity::Valid);
    assert!(
        (scalar(integrated) - -23.0).abs() <= 0.1,
        "integrated {} LUFS",
        scalar(integrated)
    );
    assert_eq!(integrated.unit, "LUFS");
    assert_eq!(integrated.support_count, 97);
    assert_eq!(integrated.algorithm_id, "bs1770.program.v1");
    assert_eq!(integrated.algorithm_version, "1.0.0");
    for key in [
        "algorithm",
        "algorithm_version",
        "K",
        "layout",
        "fs",
        "gate",
        "filter",
        "delay",
        "hop",
        "raw_artifact",
        "rf_rev",
    ] {
        assert!(integrated.params.get(key).is_some(), "missing param {key}");
    }

    let momentary = feature(&out, "level.program_m_lufs", None);
    let short_term = feature(&out, "level.program_s_lufs", None);
    assert_eq!(momentary.support_count, 97);
    assert_eq!(short_term.support_count, 71);
    assert!(matches!(momentary.value, Value::Tensor { .. }));
    assert!(matches!(short_term.value, Value::Tensor { .. }));

    let true_peak = feature(&out, "level.true_peak_dbtp", Some(0));
    assert_eq!(true_peak.unit, "dBTP");
    assert_eq!(true_peak.validity, Validity::Valid);
    assert!(
        (scalar(true_peak) - -20.0).abs() <= 0.2,
        "true peak {} dBTP",
        scalar(true_peak)
    );
}

#[test]
fn gated_lra_matches_independent_energy_oracle() {
    let mut pcm = tone(RATE as usize * 20, 0.1);
    pcm.extend(tone(RATE as usize * 20, 0.01));
    let oracle = independent_lra(&pcm);
    assert_eq!(oracle.powers, 371);

    let out = lra_out(vec![pcm]);
    let record = feature(&out, "level.program_lra_lu", None);
    assert_eq!(record.validity, Validity::Valid);
    assert_eq!(record.unit, "LU");
    assert_eq!(record.support_count, 371);
    assert_eq!(record.algorithm_id, "bs1770.lra.v1");
    assert_eq!(record.algorithm_version, "1.0.0");
    assert_close(
        "LRA against independent oracle",
        scalar(record),
        oracle.range.unwrap(),
        1e-9,
    );
    assert_close("LRA comparison value", scalar(record), 20.0, 0.1);
    assert_close(
        "program loudness comparison value",
        scalar(feature(&out, "level.program_i_lufs", None)),
        -23.0,
        0.1,
    );

    let lra = &record.params["lra"];
    assert_eq!(lra["n_total"].as_u64(), Some(371));
    assert_eq!(lra["n_complete"].as_u64(), Some(371));
    assert_eq!(lra["n_abs"].as_u64(), Some(oracle.absolute_count as u64));
    assert_eq!(lra["n_rel"].as_u64(), Some(oracle.relative_count as u64));
    assert_eq!(lra["state"], "measured");
    assert_eq!(lra["window_samples"], 144_000);
    assert_eq!(lra["hop_samples"], 4_800);
    assert_eq!(lra["terminal_zero_padding"], false);
    assert_eq!(
        lra["positions"],
        "integer end_frame; each contiguous valid span restarts at its start frame"
    );
    assert_eq!(lra["absolute_cutoff_lufs"], -70.0);
    assert_close(
        "p10",
        lra["p10_lufs"].as_f64().unwrap(),
        oracle.p10.unwrap(),
        1e-9,
    );
    assert_close(
        "p95",
        lra["p95_lufs"].as_f64().unwrap(),
        oracle.p95.unwrap(),
        1e-9,
    );
    assert_close(
        "relative cutoff",
        lra["relative_cutoff_lufs"].as_f64().unwrap(),
        oracle.relative_threshold.unwrap(),
        1e-9,
    );
}

#[test]
fn lra_relative_gate_rejects_windows_below_the_independent_cutoff() {
    let mut pcm = tone(RATE as usize * 20, 0.1);
    pcm.extend(tone(RATE as usize * 20, 0.003_162_277_660_168_379_4));
    let oracle = independent_lra(&pcm);
    assert_eq!(oracle.powers, 371);
    assert_eq!(oracle.absolute_count, 371);
    assert_eq!(oracle.relative_count, 200);
    assert!(oracle.relative_count < oracle.absolute_count);

    let out = lra_out(vec![pcm]);
    let record = feature(&out, "level.program_lra_lu", None);
    assert_eq!(record.validity, Validity::Valid);
    let lra = &record.params["lra"];
    assert_eq!(lra["n_abs"], 371);
    assert_eq!(lra["n_rel"], 200);
    assert_close(
        "relative-gated LRA",
        scalar(record),
        oracle.range.unwrap(),
        1e-9,
    );
    assert_close(
        "relative cutoff",
        lra["relative_cutoff_lufs"].as_f64().unwrap(),
        oracle.relative_threshold.unwrap(),
        1e-9,
    );
}

#[test]
fn repeated_level_has_valid_zero_lra_distinct_from_missing_or_silence() {
    let out = lra_out(vec![tone(RATE as usize * 20, 0.1)]);
    let record = feature(&out, "level.program_lra_lu", None);
    assert_eq!(record.validity, Validity::Valid);
    assert_close("constant-level LRA", scalar(record), 0.0, 1e-9);
    assert!(record.invalid_reason.is_none());

    let silence = lra_out(vec![vec![0.0; RATE as usize * 3]]);
    let silent = feature(&silence, "level.program_lra_lu", None);
    assert_eq!(silent.validity, Validity::SilenceInsufficientEnergy);
    assert!(scalar(silent).is_nan());
    assert_eq!(silent.support_count, 1);
    assert_eq!(silent.params["lra"]["n_complete"], 1);
    assert_eq!(silent.params["lra"]["n_abs"], 0);
    assert_eq!(silent.params["lra"]["n_rel"], 0);
    assert!(silent.invalid_reason.is_some());

    let short = lra_out(vec![tone(143_952, 0.1)]);
    let insufficient = feature(&short, "level.program_lra_lu", None);
    assert_eq!(insufficient.validity, Validity::InsufficientSupport);
    assert!(scalar(insufficient).is_nan());
    assert_eq!(insufficient.support_count, 0);
    assert_eq!(insufficient.params["lra"]["n_total"], 0);
    assert!(insufficient.invalid_reason.is_some());
}

#[test]
fn split_lra_support_is_explicitly_not_hand_computed() {
    let mut pcm = tone(RATE as usize * 10, 0.1);
    pcm.extend(vec![f64::NAN; 4_800]);
    pcm.extend(tone(RATE as usize * 10, 0.1));
    let out = lra_out(vec![pcm]);
    let record = feature(&out, "level.program_lra_lu", None);
    assert_eq!(record.validity, Validity::Unsupported);
    assert!(scalar(record).is_nan());
    assert_eq!(record.support_count, 142);
    let lra = &record.params["lra"];
    assert_eq!(lra["state"], "split_support");
    assert_eq!(lra["n_total"], 172);
    assert_eq!(lra["n_complete"], 142);
    assert_eq!(lra["n_abs"], 142);
    assert!(lra["n_rel"].is_null());
    assert_eq!(lra["complete_window_spans"], 2);
    assert_eq!(lra["upstream_issue"], "scarecrow173/ruviform#1838");
    assert!(
        record
            .invalid_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("ruviform#1838")),
        "split-support reason must name the upstream boundary"
    );
}

#[test]
fn split_lra_with_only_one_productive_span_is_still_unsupported() {
    let mut pcm = tone(RATE as usize * 10, 0.1);
    pcm.extend(vec![f64::NAN; 4_800]);
    pcm.extend(tone(RATE as usize * 2, 0.1));
    let out = lra_out(vec![pcm]);
    let record = feature(&out, "level.program_lra_lu", None);
    assert_eq!(record.validity, Validity::Unsupported);
    assert!(scalar(record).is_nan());
    assert_eq!(record.support_count, 71);
    let lra = &record.params["lra"];
    assert_eq!(lra["state"], "split_support");
    assert_eq!(record.params["support"]["span_count"], 2);
    assert_eq!(lra["n_total"], 92);
    assert_eq!(lra["n_complete"], 71);
    assert_eq!(lra["n_abs"], 71);
    assert!(lra["n_rel"].is_null());
    assert!(lra["p10_lufs"].is_null());
    assert!(lra["p95_lufs"].is_null());
    assert!(lra["relative_cutoff_lufs"].is_null());
    assert_eq!(lra["complete_window_spans"], 1);
    assert_eq!(lra["upstream_issue"], "scarecrow173/ruviform#1838");
}

#[test]
fn edge_gaps_do_not_split_lra_support() {
    let valid = tone(RATE as usize * 10, 0.1);
    let mut leading = vec![f64::NAN; 4_800];
    leading.extend(valid.clone());
    let mut trailing = valid;
    trailing.extend(vec![f64::NAN; 4_800]);

    for pcm in [leading, trailing] {
        let out = lra_out(vec![pcm]);
        let record = feature(&out, "level.program_lra_lu", None);
        assert_eq!(record.validity, Validity::Valid);
        assert_eq!(record.confidence, al_core::Confidence::Medium);
        assert!(scalar(record).is_finite());
        assert_close("single-span edge-gap LRA", scalar(record), 0.0, 1e-9);
        assert!(
            record
                .invalid_reason
                .as_deref()
                .is_some_and(|reason| reason.contains("incomplete")),
            "edge gaps must remain visible as incomplete support"
        );
        let lra = &record.params["lra"];
        assert_eq!(lra["state"], "measured");
        assert_eq!(record.params["support"]["span_count"], 1);
        assert_eq!(lra["n_total"], 72);
        assert_eq!(lra["n_complete"], 71);
        assert_eq!(lra["n_abs"], 71);
        assert_eq!(lra["n_rel"], 71);
        assert_eq!(lra["complete_window_spans"], 1);
        assert!(lra.get("upstream_issue").is_none());
    }
}

#[test]
fn lra_is_independently_opt_in_and_requires_level_program() {
    let pcm = tone(RATE as usize, 0.1);
    let without_lra = analyze_level_program(&decoded("in", RATE, vec![pcm.clone()]), &enabled());
    assert!(
        without_lra
            .records
            .iter()
            .all(|record| record.feature_id != "level.program_lra_lu")
    );

    let disabled = analyze_level_program(
        &decoded("in", RATE, vec![pcm]),
        &LevelProgramConfig {
            enabled: false,
            lra: true,
        },
    );
    assert!(disabled.records.is_empty());
    assert!(disabled.tensors.is_empty());
}

#[test]
fn duration_gate_channel_weight_and_layout_cases_are_explicit() {
    let zero = program_out(vec![vec![0.0; 48_000]]);
    let zero_i = feature(&zero, "level.program_i_lufs", None);
    assert_eq!(zero_i.validity, Validity::SilenceInsufficientEnergy);
    assert!(
        scalar(zero_i).is_nan(),
        "below-gate output must not be 0 LUFS"
    );
    assert!(zero_i.invalid_reason.is_some());
    assert_eq!(zero_i.support_count, 7);

    let short = program_out(vec![tone(19_152, 0.1)]);
    let short_i = feature(&short, "level.program_i_lufs", None);
    assert_eq!(short_i.validity, Validity::InsufficientSupport);
    assert!(scalar(short_i).is_nan());
    assert_eq!(short_i.support_count, 0);
    assert!(short_i.invalid_reason.is_some());

    let exact_m = program_out(vec![tone(19_200, 0.1)]);
    assert_eq!(
        feature(&exact_m, "level.program_m_lufs", None).support_count,
        1
    );
    assert_eq!(
        feature(&exact_m, "level.program_s_lufs", None).support_count,
        0
    );
    let exact_s = program_out(vec![tone(144_000, 0.1)]);
    assert_eq!(
        feature(&exact_s, "level.program_s_lufs", None).support_count,
        1
    );

    let mono = program_out(vec![tone(48_000, 0.1)]);
    let stereo = program_out(vec![tone(48_000, 0.1), tone(48_000, 0.1)]);
    let mono_i = scalar(feature(&mono, "level.program_i_lufs", None));
    let stereo_i = scalar(feature(&stereo, "level.program_i_lufs", None));
    assert!((stereo_i - mono_i - 3.010_299_956_6).abs() < 0.02);

    let mut lfe_only = vec![vec![0.0; 48_000]; 6];
    lfe_only[3] = tone(48_000, 0.5);
    let lfe = program_out(lfe_only);
    let lfe_i = feature(&lfe, "level.program_i_lufs", None);
    assert_eq!(lfe_i.validity, Validity::SilenceInsufficientEnergy);
    assert!(scalar(lfe_i).is_nan());

    let quad = program_out(vec![tone(48_000, 0.1); 4]);
    let quad_i = feature(&quad, "level.program_i_lufs", None);
    assert_eq!(quad_i.validity, Validity::Unsupported);
    assert!(quad_i.invalid_reason.is_some());
    assert_eq!(
        feature(&quad, "level.true_peak_dbtp", Some(0)).validity,
        Validity::Valid
    );
}

#[test]
fn unsupported_sample_rate_is_explicitly_unavailable() {
    let dec = decoded("in", 44_100, vec![tone(44_100, 0.1)]);
    let out = analyze_level_program(&dec, &enabled());
    for id in [
        "level.program_i_lufs",
        "level.program_m_lufs",
        "level.program_s_lufs",
    ] {
        let record = feature(&out, id, None);
        assert_eq!(record.validity, Validity::Unsupported);
        assert!(record.invalid_reason.is_some());
        assert!(scalar(record).is_nan());
    }
    let true_peak = feature(&out, "level.true_peak_dbtp", Some(0));
    assert_eq!(true_peak.validity, Validity::Unsupported);
    assert!(true_peak.invalid_reason.is_some());
    assert!(scalar(true_peak).is_nan());

    let out = analyze_level_program(&dec, &enabled_lra());
    let lra = feature(&out, "level.program_lra_lu", None);
    assert_eq!(lra.validity, Validity::Unsupported);
    assert!(lra.invalid_reason.is_some());
    assert!(scalar(lra).is_nan());
    assert_eq!(lra.params["lra"]["n_complete"], 0);
}

const TRUE_PEAK_TAPS: [[i16; 4]; 12] = [
    [14, -239, -155, -68],
    [90, 240, 271, 122],
    [-161, -424, -477, -218],
    [272, 730, 832, 390],
    [-487, -1364, -1641, -838],
    [1125, 3810, 6388, 7964],
    [7964, 6388, 3810, 1125],
    [-838, -1641, -1364, -487],
    [390, 832, 730, 272],
    [-218, -477, -424, -161],
    [122, 271, 240, 90],
    [-68, -155, -239, 14],
];

fn independent_convolution(samples: &[f64], end: usize, phase: usize) -> f64 {
    let mut y = 0.0f64;
    for (tap_index, tap) in TRUE_PEAK_TAPS.iter().enumerate() {
        if end >= tap_index {
            let sample_index = end - tap_index;
            if sample_index < samples.len() {
                y += samples[sample_index] * (f64::from(tap[phase]) / 8192.0);
            }
        }
    }
    y
}

fn independent_true_peak(samples: &[f64]) -> (f64, usize, usize) {
    let mut best = 0.0f64;
    let mut best_end = 0usize;
    let mut best_phase = 0usize;
    for end in 0..samples.len() + 11 {
        for phase in 0..4 {
            let y = independent_convolution(samples, end, phase);
            if y.abs() > best {
                best = y.abs();
                best_end = end;
                best_phase = phase;
            }
        }
    }
    (best, best_end, best_phase)
}

#[test]
fn true_peak_matches_independent_convolution_for_repeated_edge_pattern() {
    let pcm = [0.7, 0.7, -0.7, -0.7].repeat(12_000);
    let (oracle_peak, oracle_end, oracle_phase) = independent_true_peak(&pcm);
    assert!(oracle_peak > 0.7);
    assert_eq!((oracle_end, oracle_phase), (8, 1));
    let terminal_max = independent_convolution(&pcm, pcm.len() + 2, 2).abs();
    assert!(
        (terminal_max - oracle_peak).abs() < 1e-12,
        "terminal flush must reproduce the same maximum at the endpoint"
    );

    let out = program_out(vec![pcm]);
    let record = feature(&out, "level.true_peak_dbtp", Some(0));
    let filtered = record.params["true_peak"]["filtered_peak"]
        .as_f64()
        .unwrap();
    assert!(
        (filtered - oracle_peak).abs() < 1e-12,
        "filtered {filtered}, independent convolution {oracle_peak}"
    );
    assert_eq!(
        record.params["true_peak"]["original_sample_peak"].as_f64(),
        Some(0.7)
    );
    let want_dbtp = 20.0 * oracle_peak.log10();
    assert!((scalar(record) - want_dbtp).abs() < 1e-12);
}

#[test]
fn nonfinite_gap_splits_support_without_crossing_or_bridging_windows() {
    let mut pcm = tone(48_000, 0.1);
    pcm.extend(vec![f64::NAN; 4_800]);
    pcm.extend(tone(48_000, 0.1));
    let out = program_out(vec![pcm]);
    let integrated = feature(&out, "level.program_i_lufs", None);
    assert_eq!(integrated.validity, Validity::Valid);
    assert_eq!(integrated.confidence, al_core::Confidence::Medium);
    assert!(
        integrated
            .invalid_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("incomplete")),
        "incomplete support must stay visible"
    );
    assert_eq!(
        integrated.params["support"]["incomplete"].as_bool(),
        Some(true)
    );

    let Value::Tensor { array, .. } = &feature(&out, "level.program_m_lufs", None).value else {
        panic!("momentary program must be a tensor");
    };
    let tensor = out
        .tensors
        .iter()
        .find(|tensor| &tensor.path == array)
        .expect("momentary tensor");
    for row in 0..tensor.shape[0] as usize {
        let end = tensor.data[row * 2] as u64;
        assert!(
            !(48_001..72_000).contains(&end),
            "window ending at {end} crosses the NaN gap"
        );
    }

    let true_peak = feature(&out, "level.true_peak_dbtp", Some(0));
    assert_eq!(true_peak.support_count, 96_000);
    assert!(true_peak.invalid_reason.is_some());
}

struct OracleJob {
    dir: TempDir,
    manifest: Manifest,
    config: serde_json::Value,
    input_ids: Vec<al_core::InputId>,
}

fn pcm_f64le(samples: &[f64]) -> Vec<u8> {
    samples.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn interleave(channels: &[Vec<f64>]) -> Vec<f64> {
    let frames = channels.iter().map(Vec::len).min().unwrap_or(0);
    let mut out = Vec::with_capacity(frames * channels.len());
    for frame in 0..frames {
        for channel in channels {
            out.push(channel[frame]);
        }
    }
    out
}

fn new_job(tag: &str, config: serde_json::Value) -> OracleJob {
    let dir = TempDir::new(&format!("al-level-program-{tag}"));
    let mut inp = input(InputRole::CaptureBug, dir.join("in.bin"));
    inp.source_sha256 = Some("ab".repeat(32));
    let input_ids = vec![inp.input_id.clone()];
    let manifest = Manifest::new(
        JobId::new(),
        vec![inp],
        config.clone(),
        &[StageKind::Ingest, StageKind::CheapAnalysis],
    );
    OracleJob {
        dir,
        manifest,
        config,
        input_ids,
    }
}

fn add_decoded_pcm(job: &mut OracleJob, rel: &str, channels: &[Vec<f64>]) {
    let path = job.dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, pcm_f64le(&interleave(channels))).unwrap();
    let declared = job.manifest.input_artifact(&job.input_ids[0]).unwrap();
    job.manifest.register_artifact(ArtifactRecord {
        artifact_id: ArtifactId::new(),
        role: "decoded_pcm".into(),
        path: PathBuf::from(rel),
        produced_by: Some(StageKind::Ingest),
        inputs: vec![declared],
        params: serde_json::json!({
            "sample_rate": RATE,
            "channels": channels.len(),
        }),
    });
}

fn run_cheap(job: &mut OracleJob) {
    let registry = ArtifactRegistry::new(job.dir.as_ref());
    let ctx = StageContext {
        manifest: &job.manifest,
        registry: &registry,
        config: &job.config,
    };
    for record in al_analysis::stage::CheapAnalysisStage::new()
        .run(&ctx)
        .expect("cheap analysis stage")
    {
        job.manifest.register_artifact(record);
    }
}

fn load_records(job: &OracleJob) -> Vec<serde_json::Value> {
    let id = job.input_ids[0].to_string();
    let body: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(
            job.dir
                .join("analysis")
                .join("features")
                .join("cheap")
                .join(format!("{id}.json")),
        )
        .expect("cheap feature records persisted"),
    )
    .expect("cheap records parse");
    body["records"].as_array().expect("records array").clone()
}

fn json_feature<'a>(records: &'a [serde_json::Value], id: &str) -> &'a serde_json::Value {
    records
        .iter()
        .find(|record| record["feature_id"] == id)
        .unwrap_or_else(|| panic!("missing {id}"))
}

#[test]
fn enabled_stage_persists_new_records_without_changing_legacy_dbfs_estimates() {
    let pcm = [0.7, 0.7, -0.7, -0.7].repeat(12_000);
    let mut job = new_job(
        "enabled",
        serde_json::json!({"analysis": {"level_program": {"enabled": true, "lra": true}}}),
    );
    add_decoded_pcm(&mut job, "inputs/0.f64le", std::slice::from_ref(&pcm));
    run_cheap(&mut job);
    let records = load_records(&job);

    let legacy = json_feature(&records, "level.true_peak_est");
    assert_eq!(legacy["unit"], "linear");
    assert!((legacy["value"]["scalar"].as_f64().unwrap() - 0.7).abs() < 1e-12);
    assert_eq!(legacy["algorithm_id"], "cheap.v1");

    let integrated = json_feature(&records, "level.program_i_lufs");
    assert_eq!(integrated["unit"], "LUFS");
    assert_eq!(integrated["algorithm_id"], "bs1770.program.v1");
    assert_eq!(integrated["algorithm_version"], "1.0.0");
    assert!(integrated["params"]["rf_rev"].as_str().is_some());
    assert!(integrated["params"]["raw_artifact"].as_array().is_some());

    let lra = json_feature(&records, "level.program_lra_lu");
    assert_eq!(lra["unit"], "LU");
    assert_eq!(lra["algorithm_id"], "bs1770.lra.v1");
    assert_eq!(lra["algorithm_version"], "1.0.0");
    assert_eq!(lra["validity"], "insufficient_support");
    assert_eq!(lra["params"]["lra"]["hop_samples"], 4_800);

    let true_peak = records
        .iter()
        .find(|record| {
            record["feature_id"] == "level.true_peak_dbtp"
                && record["channels"]["channel"].as_u64() == Some(0)
        })
        .expect("channel true peak");
    assert_eq!(true_peak["unit"], "dBTP");
    assert!(true_peak["value"]["scalar"].as_f64().unwrap() > -3.0);

    let momentary = json_feature(&records, "level.program_m_lufs");
    let array = momentary["value"]["tensor"]["array"].as_str().unwrap();
    let name = array.strip_prefix("features/cheap/").unwrap();
    let rows = momentary["support_count"].as_u64().unwrap();
    let reader = al_dataset::reader::DatasetReader::open(&job.dir.join("analysis")).unwrap();
    let (data, shape) = reader
        .read_tensor("features/cheap", name, &[[0, rows], [0, 2]])
        .expect("momentary tensor");
    assert_eq!(shape, vec![rows, 2]);
    assert_eq!(data.len(), rows as usize * 2);
    assert_eq!(data[0], 19_200.0);
    assert!(data[1].is_finite());
}

#[test]
fn default_config_emits_no_program_loudness_or_dbtp_records() {
    let pcm = tone(48_000, 0.1);
    let mut job = new_job("default-off", serde_json::json!({}));
    add_decoded_pcm(&mut job, "inputs/0.f64le", std::slice::from_ref(&pcm));
    run_cheap(&mut job);
    let records = load_records(&job);
    assert!(
        records.iter().all(|record| {
            !record["feature_id"]
                .as_str()
                .unwrap_or_default()
                .starts_with("level.program_")
                && record["feature_id"] != "level.true_peak_dbtp"
        }),
        "default configuration must preserve the legacy-only record set"
    );
    assert!(json_feature(&records, "level.true_peak_est")["value"]["scalar"].is_number());
}

//! Issue #479 behavior tests for independently versioned program loudness
//! and true-peak records.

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
    LevelProgramConfig { enabled: true }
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
        serde_json::json!({"analysis": {"level_program": {"enabled": true}}}),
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

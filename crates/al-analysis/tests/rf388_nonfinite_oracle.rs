//! AL#388 consumer oracle for the ruviform non-finite PCM policy seam.
//!
//! The oracle recomputes missing positions, finite support, and aggregate
//! values from the decoded samples without calling the production scanner or
//! finite-statistics implementation.

use std::fs;
use std::path::PathBuf;

use al_core::{InputRole, JobId, StageKind};
use al_job::job::input;
use al_job::manifest::{ArtifactRecord, Manifest};
use al_job::registry::ArtifactRegistry;
use al_job::stage::{Stage, StageContext};
use al_testkit::temp::TempDir;

const RATE: u32 = 48_000;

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

fn new_job(tag: &str, input_count: usize) -> OracleJob {
    let dir = TempDir::new(&format!("al-rf388-{tag}"));
    let inputs: Vec<_> = (0..input_count)
        .map(|i| {
            let mut inp = input(InputRole::CaptureBug, dir.join(format!("in{i}.bin")));
            inp.source_sha256 = Some(format!("{:02x}", i + 1).repeat(32));
            inp
        })
        .collect();
    let input_ids = inputs.iter().map(|i| i.input_id.clone()).collect();
    let config = serde_json::json!({});
    let manifest = Manifest::new(
        JobId::new(),
        inputs,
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

fn add_decoded_pcm(job: &mut OracleJob, idx: usize, rel: &str, channels: &[Vec<f64>]) {
    let path = job.dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, pcm_f64le(&interleave(channels))).unwrap();
    let declared = job.manifest.input_artifact(&job.input_ids[idx]).unwrap();
    job.manifest.register_artifact(ArtifactRecord {
        artifact_id: al_core::ArtifactId::new(),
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

fn load_records(job: &OracleJob, input_index: usize) -> Vec<serde_json::Value> {
    let id = job.input_ids[input_index].to_string();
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

fn find<'a>(records: &'a [serde_json::Value], id: &str, channel: u64) -> &'a serde_json::Value {
    records
        .iter()
        .find(|r| r["feature_id"] == id && r["channels"]["channel"].as_u64() == Some(channel))
        .unwrap_or_else(|| panic!("missing record {id} ch{channel}"))
}

fn scalar(rec: &serde_json::Value) -> Option<f64> {
    rec["value"]["scalar"].as_f64()
}

/// Independent event oracle. Rows are `[start, end, kind]` with end exclusive
/// and kind 1=NaN, 2=+Inf, 3=-Inf.
fn oracle_events(samples: &[f64]) -> Vec<[u64; 3]> {
    fn kind(sample: f64) -> Option<u64> {
        if sample.is_nan() {
            Some(1)
        } else if sample == f64::INFINITY {
            Some(2)
        } else if sample == f64::NEG_INFINITY {
            Some(3)
        } else {
            None
        }
    }
    let mut out: Vec<[u64; 3]> = Vec::new();
    for (index, &sample) in samples.iter().enumerate() {
        if let Some(kind) = kind(sample) {
            let index = index as u64;
            match out.last_mut() {
                Some(last) if last[2] == kind && last[1] == index => last[1] += 1,
                _ => out.push([index, index + 1, kind]),
            }
        }
    }
    out
}

/// Independent finite-only aggregate oracle.
fn oracle_finite_stats(samples: &[f64]) -> (u64, f64, f64, f64) {
    let finite: Vec<f64> = samples.iter().copied().filter(|v| v.is_finite()).collect();
    let n = finite.len() as u64;
    if n == 0 {
        return (0, f64::NAN, f64::NAN, f64::NAN);
    }
    let peak = finite.iter().fold(0.0f64, |m, &v| m.max(v.abs()));
    let dc = finite.iter().sum::<f64>() / n as f64;
    let rms = (finite.iter().map(|v| v * v).sum::<f64>() / n as f64).sqrt();
    (n, peak, dc, rms)
}

fn mixed_samples() -> Vec<f64> {
    let mut samples = vec![0.0; 4096];
    for (i, sample) in samples.iter_mut().enumerate() {
        *sample = 0.2 * (i as f64 * 0.01).sin();
    }
    // ±0 and a subnormal are finite support, never missing/invalid.
    samples[5] = -0.0;
    samples[6] = f64::from_bits(1);
    // Distinct NaN payloads/quiet-bit choices collapse to missing positions.
    samples[17] = f64::from_bits(0x7ff8_0000_0000_0123);
    samples[18] = f64::from_bits(0x7ff0_0000_0000_0456);
    samples[19] = f64::from_bits(0xfff8_0000_0000_0789);
    samples[2048] = f64::INFINITY;
    samples[2049] = f64::NEG_INFINITY;
    samples[3000] = f64::NAN;
    samples
}

#[test]
fn rf388_nan_missing_validity_provenance_and_events_match_independent_oracle() {
    let mixed = mixed_samples();
    let all_nonfinite = vec![f64::NAN; 256];
    let mut job = new_job("missing", 2);
    add_decoded_pcm(&mut job, 0, "inputs/0.f64le", std::slice::from_ref(&mixed));
    add_decoded_pcm(&mut job, 1, "inputs/1.f64le", &[all_nonfinite]);
    run_cheap(&mut job);
    let records = load_records(&job, 0);

    let want_events = oracle_events(&mixed);
    assert_eq!(
        want_events,
        vec![
            [17, 20, 1],
            [2048, 2049, 2],
            [2049, 2050, 3],
            [3000, 3001, 1]
        ]
    );
    let (valid, peak, dc, rms) = oracle_finite_stats(&mixed);
    assert_eq!(valid, 4090);

    let count = find(&records, "input.valid_sample_count", 0);
    assert_eq!(scalar(count), Some(valid as f64));
    assert_eq!(count["support_count"].as_u64(), Some(valid));
    assert_eq!(count["validity"], "valid");

    let missing = find(&records, "input.nonfinite_missing_fraction", 0);
    let want_fraction = 4.0 / 4096.0;
    assert!((scalar(missing).unwrap() - want_fraction).abs() < 1e-15);
    assert_eq!(missing["support_count"].as_u64(), Some(valid));

    for (id, want) in [
        ("level.finite_sample_peak", peak),
        ("level.finite_dc_offset", dc),
        ("level.finite_rms_dbfs", 20.0 * rms.log10()),
    ] {
        let rec = find(&records, id, 0);
        assert!(
            (scalar(rec).unwrap() - want).abs() < 1e-12,
            "{id}: got {:?}, want {want}",
            scalar(rec)
        );
        assert_eq!(rec["support_count"].as_u64(), Some(valid), "{id} support");
        assert_eq!(rec["validity"], "valid", "{id} validity");
        assert_eq!(rec["params"]["non_finite_policy"], "propagate");
        assert_eq!(rec["params"]["non_finite_outcome"], "propagated");
        assert_eq!(rec["params"]["valid_samples"].as_u64(), Some(valid));
        assert_eq!(rec["params"]["nan_missing_samples"].as_u64(), Some(4));
        assert_eq!(rec["params"]["positive_infinity_samples"].as_u64(), Some(1));
        assert_eq!(rec["params"]["negative_infinity_samples"].as_u64(), Some(1));
        let stamp = &rec["params"]["ruviform"];
        assert_eq!(stamp["precision"], "f64");
        assert!(stamp["rev"].as_str().is_some_and(|rev| rev.len() == 40));
    }

    // Representative raw algorithms still propagate NaN rather than silently
    // replacing it: dc becomes non-finite (JSON null), while the finite rows
    // above expose the missing-aware aggregate.
    assert_eq!(scalar(find(&records, "level.dc_offset", 0)), None);

    // Missing/invalid event positions are persisted as tensor rows.
    let reader = al_dataset::reader::DatasetReader::open(&job.dir.join("analysis")).unwrap();
    let input_id = job.input_ids[0].to_string();
    let tensor_name = format!("{input_id}/ch0/input_nonfinite_events");
    let rows = want_events.len() as u64;
    let (data, shape) = reader
        .read_tensor("features/cheap", &tensor_name, &[[0, rows], [0, 3]])
        .expect("non-finite events tensor");
    assert_eq!(shape, vec![rows, 3]);
    for (row, want) in want_events.iter().enumerate() {
        for col in 0..3 {
            assert_eq!(
                data[row * 3 + col],
                want[col] as f64,
                "event row {row} col {col}"
            );
        }
    }

    // Tensor artifact provenance carries both the product policy and the
    // resolved ruviform f64 stamp.
    let dataset_manifest: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(job.dir.join("analysis").join("manifest.json")).unwrap(),
    )
    .unwrap();
    let artifact = dataset_manifest["artifacts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["path"] == format!("features/cheap/{tensor_name}"))
        .expect("tensor artifact in dataset manifest");
    let params = &artifact["provenance"]["params"];
    assert_eq!(params["non_finite_policy"], "propagate");
    assert_eq!(params["valid_samples"].as_u64(), Some(valid));
    assert_eq!(params["ruviform"]["precision"], "f64");
    assert!(
        params["ruviform"]["rev"]
            .as_str()
            .is_some_and(|rev| rev.len() == 40)
    );

    // An input with no finite support is explicitly insufficient rather than
    // a valid zero-valued measurement.
    let invalid_records = load_records(&job, 1);
    for id in [
        "input.valid_sample_count",
        "input.nonfinite_missing_fraction",
        "level.finite_sample_peak",
        "level.finite_dc_offset",
        "level.finite_rms_dbfs",
    ] {
        let rec = find(&invalid_records, id, 0);
        assert_eq!(rec["validity"], "insufficient_support", "{id} validity");
        assert_eq!(rec["support_count"].as_u64(), Some(0), "{id} support");
    }
}

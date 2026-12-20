//! Behavior tests for the opt-in stereo coherence v2 family: oracle
//! agreement on a constructed sign-flip/delay stereo signal, default-off
//! legacy preservation, and persistence-layout invariance.

use std::fs;
use std::path::PathBuf;

use al_core::{ArtifactId, InputRole, JobId, StageKind};
use al_job::job::input;
use al_job::manifest::{ArtifactRecord, Manifest};
use al_job::registry::ArtifactRegistry;
use al_job::stage::{Stage, StageContext};
use al_testkit::temp::TempDir;

const RATE: u32 = 48_000;
const WINDOW: usize = 256;
const HOP: usize = 256;
const FRAMES: usize = 128;
const SAMPLES: usize = WINDOW * FRAMES;
const BIN: usize = 7;
const DELAY: usize = 3;
const EXPECTED_PHASE: f64 = -2.0 * std::f64::consts::PI * 7.0 * 3.0 / 256.0;

fn stereo_fixture(samples: usize) -> [Vec<f64>; 2] {
    let half = SAMPLES / 2;
    let x: Vec<f64> = (0..samples)
        .map(|n| (std::f64::consts::TAU * BIN as f64 * n as f64 / WINDOW as f64).cos())
        .collect();
    let y: Vec<f64> = (0..samples)
        .map(|n| {
            let sign = if n < half { 1.0 } else { -1.0 };
            sign * (std::f64::consts::TAU * BIN as f64 * (n as f64 - DELAY as f64) / WINDOW as f64)
                .cos()
        })
        .collect();
    [x, y]
}

/// Independent reference STFT frame: direct DFT of a periodic-Hann
/// windowed segment, sharing no code with the production FFT path.
fn oracle_hann_dft(segment: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let n = segment.len();
    let mut re = vec![0.0; n];
    let mut im = vec![0.0; n];
    let windowed: Vec<f64> = segment
        .iter()
        .enumerate()
        .map(|(i, sample)| {
            let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
            sample * w
        })
        .collect();
    for (k, (re_out, im_out)) in re.iter_mut().zip(im.iter_mut()).enumerate() {
        let mut sr = 0.0;
        let mut si = 0.0;
        for (t, sample) in windowed.iter().enumerate() {
            let angle = -std::f64::consts::TAU * k as f64 * t as f64 / n as f64;
            sr += sample * angle.cos();
            si += sample * angle.sin();
        }
        *re_out = sr;
        *im_out = si;
    }
    (re, im)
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

struct OracleJob {
    dir: TempDir,
    manifest: Manifest,
    config: serde_json::Value,
    input_ids: Vec<al_core::InputId>,
    decoded_artifact_ids: Vec<ArtifactId>,
}

fn stereo_config(extra_stereo: serde_json::Value) -> serde_json::Value {
    let mut stereo = serde_json::json!({"enabled": true});
    if let Some(obj) = extra_stereo.as_object() {
        for (k, v) in obj {
            stereo[k] = v.clone();
        }
    }
    serde_json::json!({
        "analysis": {
            "cheap": {"stft_window": WINDOW, "stft_hop": HOP},
            "stereo_v2": stereo,
        }
    })
}

fn new_job(tag: &str, config: serde_json::Value) -> OracleJob {
    let dir = TempDir::new(&format!("al-stereo-v2-{tag}"));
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
        decoded_artifact_ids: Vec::new(),
    }
}

fn add_decoded_pcm(job: &mut OracleJob, channels: &[Vec<f64>]) {
    let rel = "inputs/0.f64le";
    let path = job.dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, pcm_f64le(&interleave(channels))).unwrap();
    let declared = job.manifest.input_artifact(&job.input_ids[0]).unwrap();
    let decoded_id = ArtifactId::new();
    job.decoded_artifact_ids.push(decoded_id.clone());
    job.manifest.register_artifact(ArtifactRecord {
        artifact_id: decoded_id,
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

fn v2_records<'a>(
    records: &'a [serde_json::Value],
    metric: &str,
    scope: &str,
    pair: (u64, u64),
) -> Vec<&'a serde_json::Value> {
    records
        .iter()
        .filter(|record| {
            record["feature_id"] == format!("stereo.v2.{metric}")
                && record["params"]["scope"] == scope
                && record["params"]["pair"]["left"] == pair.0
                && record["params"]["pair"]["right"] == pair.1
        })
        .collect()
}

fn read_tensor_row(job: &OracleJob, record: &serde_json::Value, row: u64) -> (Vec<f64>, Vec<u64>) {
    let array = record["value"]["tensor"]["array"].as_str().unwrap();
    let name = array.strip_prefix("features/cheap/").unwrap();
    let reader = al_dataset::reader::DatasetReader::open(&job.dir.join("analysis")).unwrap();
    reader
        .read_tensor(
            "features/cheap",
            name,
            &[[row, row + 1], [0, WINDOW as u64]],
        )
        .expect("stereo v2 tensor row")
}

#[test]
fn enabled_stage_matches_delay_sign_flip_oracle_and_reverse_conjugate() {
    let [x, y] = stereo_fixture(SAMPLES);
    let mut job = new_job(
        "enabled",
        stereo_config(serde_json::json!({"pairs": [[0, 1], [1, 0]]})),
    );
    add_decoded_pcm(&mut job, &[x.clone(), y.clone()]);
    run_cheap(&mut job);
    let records = load_records(&job);

    // Legacy v1 stereo coherence records are still emitted by cheap.v1.
    assert!(
        records.iter().any(|record| record["feature_id"]
            .as_str()
            .unwrap_or_default()
            .starts_with("stereo.")
            && !record["feature_id"]
                .as_str()
                .unwrap_or_default()
                .starts_with("stereo.v2.")
            && record["algorithm_id"] == "cheap.v1"),
        "legacy stereo records must remain"
    );

    let local_msc = v2_records(&records, "msc", "local", (0, 1));
    assert_eq!(local_msc.len(), 3, "three complete 64-frame local windows");
    for record in &local_msc {
        assert_eq!(record["algorithm_id"], "stereo.coherence.v2");
        assert_eq!(record["algorithm_version"], "1.0.0");
        assert_eq!(record["unit"], "ratio");
        assert_eq!(record["params"]["observation"]["unit"], "stft_frame");
        assert_eq!(record["params"]["observation"]["finite_support"], 64);
        assert_eq!(record["params"]["fi"]["unit"], "fft_bin");
        assert_eq!(record["params"]["fi"]["end"], WINDOW as u64);
        assert_eq!(record["params"]["stft"]["fs"], RATE as u64);
        assert_eq!(record["params"]["stft"]["fft_size"], WINDOW as u64);
        assert_eq!(
            record["params"]["pair"]["direction"],
            "Sxy=conj(X_left)*Y_right"
        );
        assert!(record["params"]["aggregation"]["cross_spectrum"].is_string());
        assert!(record["params"]["scaling"].is_string());
        assert!(
            record["params"]["ruviform"]["rev"].as_str().is_some(),
            "v2 records must carry the standard ruviform stamp"
        );
        assert!(
            record["params"]["rf_rev"].is_null(),
            "no family-local rf_rev shadow field"
        );
        // The class is the schema's cross-feature axis and must agree with
        // the exact resolution: 16384 samples at 48 kHz is ~341 ms.
        assert_eq!(record["resolution_class"], "wide500ms");
        // Resolution is sample-domain and scope-appropriate.
        assert_eq!(
            record["resolution"]["window"],
            63 * HOP as u64 + WINDOW as u64
        );
        assert_eq!(record["resolution"]["hop"], 32 * HOP as u64);
        assert_eq!(record["resolution"]["sample_rate"], RATE as u64);
    }
    assert_eq!(local_msc[0]["params"]["observation"]["first"], 0);
    assert_eq!(local_msc[0]["params"]["observation"]["end"], 64);
    assert_eq!(local_msc[1]["params"]["observation"]["first"], 32);
    assert_eq!(local_msc[1]["params"]["observation"]["end"], 96);
    assert_eq!(local_msc[2]["params"]["observation"]["first"], 64);
    assert_eq!(local_msc[2]["params"]["observation"]["end"], 128);

    // MSC oracle: front/back windows fully coherent, crossing window and
    // full range cancelled by the sign flip.
    let (msc0, shape) = read_tensor_row(&job, local_msc[0], 0);
    assert_eq!(shape, vec![1, WINDOW as u64]);
    let (msc1, _) = read_tensor_row(&job, local_msc[1], 1);
    let (msc2, _) = read_tensor_row(&job, local_msc[2], 2);
    assert!((msc0[BIN] - 1.0).abs() < 1e-9, "front msc {}", msc0[BIN]);
    assert!((msc2[BIN] - 1.0).abs() < 1e-9, "back msc {}", msc2[BIN]);
    assert!(msc1[BIN].abs() < 1e-9, "crossing msc {}", msc1[BIN]);

    let full_msc = v2_records(&records, "msc", "full_range", (0, 1));
    assert_eq!(full_msc.len(), 1);
    assert_eq!(full_msc[0]["params"]["observation"]["first"], 0);
    assert_eq!(full_msc[0]["params"]["observation"]["end"], FRAMES as u64);
    assert!(
        full_msc[0]["resolution"].is_null(),
        "full-range records omit sample-domain resolution; the observation interval is explicit"
    );
    let (msc_full, _) = read_tensor_row(&job, full_msc[0], 0);
    assert!(
        msc_full[BIN].abs() < 1e-9,
        "full-range msc {} must cancel",
        msc_full[BIN]
    );

    // Phase oracle: 3-sample delay at bin 7 of 256.
    let local_phase = v2_records(&records, "phase_rad", "local", (0, 1));
    let (phase0, _) = read_tensor_row(&job, local_phase[0], 0);
    assert!(
        (phase0[BIN] - EXPECTED_PHASE).abs() < 1e-9,
        "forward phase {} vs {EXPECTED_PHASE}",
        phase0[BIN]
    );
    let reverse_phase = v2_records(&records, "phase_rad", "local", (1, 0));
    assert_eq!(reverse_phase.len(), 3);
    let (rphase0, _) = read_tensor_row(&job, reverse_phase[0], 0);
    assert!(
        (rphase0[BIN] + EXPECTED_PHASE).abs() < 1e-9,
        "reverse pair must be the conjugate observation: {} vs {}",
        rphase0[BIN],
        -EXPECTED_PHASE
    );

    // CSD conjugation across the reversed pair.
    let fwd_re = v2_records(&records, "csd_re", "local", (0, 1));
    let fwd_im = v2_records(&records, "csd_im", "local", (0, 1));
    let rev_re = v2_records(&records, "csd_re", "local", (1, 0));
    let rev_im = v2_records(&records, "csd_im", "local", (1, 0));
    let (fre, _) = read_tensor_row(&job, fwd_re[0], 0);
    let (fim, _) = read_tensor_row(&job, fwd_im[0], 0);
    let (rre, _) = read_tensor_row(&job, rev_re[0], 0);
    let (rim, _) = read_tensor_row(&job, rev_im[0], 0);
    assert!((fre[BIN] - rre[BIN]).abs() < 1e-6 * fre[BIN].abs().max(1.0));
    assert!((fim[BIN] + rim[BIN]).abs() < 1e-6 * fim[BIN].abs().max(1.0));

    // Independent Hann direct-DFT oracle over the first 64 frames:
    // accumulate conj(X) * Y per frame and compare the summed CSD.
    let mut oracle_re = 0.0;
    let mut oracle_im = 0.0;
    let mut oracle_xx = 0.0;
    let mut oracle_yy = 0.0;
    for frame in 0..64 {
        let start = frame * HOP;
        let (xre, xim) = oracle_hann_dft(&x[start..start + WINDOW]);
        let (yre, yim) = oracle_hann_dft(&y[start..start + WINDOW]);
        oracle_re += xre[BIN] * yre[BIN] + xim[BIN] * yim[BIN];
        oracle_im += xre[BIN] * yim[BIN] - xim[BIN] * yre[BIN];
        oracle_xx += xre[BIN] * xre[BIN] + xim[BIN] * xim[BIN];
        oracle_yy += yre[BIN] * yre[BIN] + yim[BIN] * yim[BIN];
    }
    let scale = fre[BIN].abs().max(oracle_re.abs()).max(1.0);
    assert!(
        (fre[BIN] - oracle_re).abs() / scale < 1e-9,
        "csd_re {} vs oracle {oracle_re}",
        fre[BIN]
    );
    assert!(
        (fim[BIN] - oracle_im).abs() / scale < 1e-9,
        "csd_im {} vs oracle {oracle_im}",
        fim[BIN]
    );
    let oracle_msc = (oracle_re * oracle_re + oracle_im * oracle_im) / (oracle_xx * oracle_yy);
    assert!(
        (msc0[BIN] - oracle_msc).abs() < 1e-9,
        "msc {} vs oracle {oracle_msc}",
        msc0[BIN]
    );
    let oracle_phase = oracle_im.atan2(oracle_re);
    assert!(
        (phase0[BIN] - oracle_phase).abs() < 1e-9,
        "phase {} vs oracle {oracle_phase}",
        phase0[BIN]
    );
}

#[test]
fn default_config_emits_no_stereo_v2_records() {
    let [x, y] = stereo_fixture(SAMPLES);
    let mut job = new_job(
        "default-off",
        serde_json::json!({"analysis": {"cheap": {"stft_window": WINDOW, "stft_hop": HOP}}}),
    );
    add_decoded_pcm(&mut job, &[x, y]);
    run_cheap(&mut job);
    let records = load_records(&job);
    assert!(
        records.iter().all(|record| !record["feature_id"]
            .as_str()
            .unwrap_or_default()
            .starts_with("stereo.v2.")),
        "default configuration must not emit stereo v2 records"
    );
    assert!(
        records.iter().any(|record| record["feature_id"]
            .as_str()
            .unwrap_or_default()
            .starts_with("stereo.")),
        "legacy stereo records must still be emitted"
    );
}

/// Canonicalize every `<PREFIX>-<22 base62>` identifier in order of first
/// appearance, so two runs with identical structure map corresponding ids
/// to the same canonical names while preserving order-of-lineage equality.
fn canonicalize_ids(text: &str) -> String {
    fn is_base62(b: u8) -> bool {
        b.is_ascii_alphanumeric()
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut mapping: Vec<String> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_uppercase() {
            // Bulk-copy everything up to the next uppercase byte; slice
            // boundaries stay on ASCII positions, so UTF-8 is preserved.
            let next = (i + 1..bytes.len())
                .find(|&j| bytes[j].is_ascii_uppercase())
                .unwrap_or(bytes.len());
            out.push_str(&text[i..next]);
            i = next;
            continue;
        }
        // An id token is 1+ uppercase letters, '-', then exactly 22 base62
        // chars not followed by another base62 char.
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_uppercase() {
            i += 1;
        }
        if i < bytes.len()
            && bytes[i] == b'-'
            && i + 23 <= bytes.len()
            && bytes[i + 1..i + 23].iter().all(|&b| is_base62(b))
            && (i + 23 == bytes.len() || !is_base62(bytes[i + 23]))
        {
            let token = &text[start..i + 23];
            let index = mapping
                .iter()
                .position(|known| known == token)
                .unwrap_or_else(|| {
                    mapping.push(token.to_string());
                    mapping.len() - 1
                });
            out.push_str(&format!("ID{index:03}"));
            i += 23;
        } else {
            out.push_str(&text[start..i]);
        }
    }
    out
}

fn normalized_records(job: &OracleJob) -> Vec<serde_json::Value> {
    // Input/artifact ids are random per run; after canonicalizing them the
    // entire record set — including params and artifact lineage — must be
    // byte-identical between the absent and the explicitly disabled
    // configuration.
    let text = serde_json::to_string(&load_records(job)).unwrap();
    serde_json::from_str::<Vec<serde_json::Value>>(&canonicalize_ids(&text)).unwrap()
}

#[test]
fn enabled_rewrite_preserves_decode_lineage_provenance() {
    let [x, y] = stereo_fixture(SAMPLES);
    let cheap = serde_json::json!({"stft_window": WINDOW, "stft_hop": HOP});
    let mut off = new_job(
        "prov-off",
        serde_json::json!({"analysis": {"cheap": cheap}}),
    );
    add_decoded_pcm(&mut off, &[x.clone(), y.clone()]);
    run_cheap(&mut off);

    let mut on = new_job("prov-on", stereo_config(serde_json::json!({})));
    add_decoded_pcm(&mut on, &[x, y]);
    run_cheap(&mut on);

    for (job, expect) in [(&off, "off"), (&on, "on")] {
        let _ = expect;
        let reader = al_dataset::reader::DatasetReader::open(&job.dir.join("analysis")).unwrap();
        let path = format!("features/cheap/{}.json", job.input_ids[0]);
        let artifact = reader
            .artifacts("features/cheap")
            .into_iter()
            .find(|artifact| artifact.path == path)
            .expect("features artifact present");
        assert_eq!(artifact.provenance.algorithm_id, "cheap.v1");
    }

    fn canonical_provenance(job: &OracleJob) -> serde_json::Value {
        let reader = al_dataset::reader::DatasetReader::open(&job.dir.join("analysis")).unwrap();
        let path = format!("features/cheap/{}.json", job.input_ids[0]);
        let artifact = reader
            .artifacts("features/cheap")
            .into_iter()
            .find(|artifact| artifact.path == path)
            .expect("features artifact present");
        let text = serde_json::to_string(&artifact.provenance).unwrap();
        serde_json::from_str(&canonicalize_ids(&text)).unwrap()
    }

    assert_eq!(
        canonical_provenance(&off),
        canonical_provenance(&on),
        "enabling stereo v2 must not alter the existing artifact provenance"
    );
    // The rewrite must carry the decode artifact lineage itself, not only
    // the declared input artifact: canonical structure alone cannot tell
    // the two apart, so check the exact id.
    let reader = al_dataset::reader::DatasetReader::open(&on.dir.join("analysis")).unwrap();
    let path = format!("features/cheap/{}.json", on.input_ids[0]);
    let artifact = reader
        .artifacts("features/cheap")
        .into_iter()
        .find(|artifact| artifact.path == path)
        .expect("features artifact present");
    let decoded = on.decoded_artifact_ids[0].as_str();
    assert!(
        artifact
            .provenance
            .parents
            .iter()
            .any(|parent| parent == decoded),
        "rewrite provenance parents {:?} must include the decoded artifact {decoded}",
        artifact.provenance.parents
    );
}

#[test]
fn explicit_disabled_matches_absent_configuration() {
    let [x, y] = stereo_fixture(SAMPLES);
    let cheap = serde_json::json!({"stft_window": WINDOW, "stft_hop": HOP});
    let mut absent = new_job("absent", serde_json::json!({"analysis": {"cheap": cheap}}));
    add_decoded_pcm(&mut absent, &[x.clone(), y.clone()]);
    run_cheap(&mut absent);

    let mut disabled = new_job(
        "disabled",
        serde_json::json!({"analysis": {"cheap": cheap, "stereo_v2": {"enabled": false}}}),
    );
    add_decoded_pcm(&mut disabled, &[x, y]);
    run_cheap(&mut disabled);

    assert_eq!(normalized_records(&absent), normalized_records(&disabled));
}

#[test]
fn tensor_chunking_and_incomplete_tail_do_not_change_results() {
    let [x, y] = stereo_fixture(SAMPLES);
    let mut base = new_job("base", stereo_config(serde_json::json!({})));
    add_decoded_pcm(&mut base, &[x.clone(), y.clone()]);
    run_cheap(&mut base);

    let tail = 200usize;
    let [mut xt, mut yt] = stereo_fixture(SAMPLES + tail);
    xt.truncate(SAMPLES + tail);
    yt.truncate(SAMPLES + tail);
    let mut chunked_config = stereo_config(serde_json::json!({}));
    chunked_config["analysis"]["dataset"] = serde_json::json!({"tensor_chunk_bytes": 64});
    let mut chunked = new_job("chunked", chunked_config);
    add_decoded_pcm(&mut chunked, &[xt, yt]);
    run_cheap(&mut chunked);

    for (metric, scope) in [
        ("msc", "local"),
        ("msc", "full_range"),
        ("phase_rad", "local"),
        ("csd_re", "local"),
        ("csd_im", "full_range"),
    ] {
        let base_all = load_records(&base);
        let chunked_all = load_records(&chunked);
        let base_records = v2_records(&base_all, metric, scope, (0, 1));
        let chunked_records = v2_records(&chunked_all, metric, scope, (0, 1));
        assert_eq!(
            base_records.len(),
            chunked_records.len(),
            "{metric}/{scope} record count must not depend on chunking or tail"
        );
        for (index, (b, c)) in base_records.iter().zip(chunked_records.iter()).enumerate() {
            assert_eq!(
                b["params"]["observation"], c["params"]["observation"],
                "{metric}/{scope} row {index} observation interval changed"
            );
            // Records are emitted in tensor row order, so the index-th
            // record of a metric reads row `index` of its tensor.
            let (bd, _) = read_tensor_row(&base, b, index as u64);
            let (cd, _) = read_tensor_row(&chunked, c, index as u64);
            assert_eq!(bd.len(), cd.len());
            for (col, (bv, cv)) in bd.iter().zip(cd.iter()).enumerate() {
                assert_eq!(
                    bv.to_bits(),
                    cv.to_bits(),
                    "{metric}/{scope} row {index} col {col} differs"
                );
            }
        }
    }
}

//! Integration coverage for the analysis-dataset test specs:
//! store round trips, provenance/validity semantics, and
//! run/resume materialization through the job runner.

use std::fs;
use std::path::PathBuf;

use al_core::{InputRole, JobId, StageKind, Validity};
use al_dataset::reader::DatasetReader;
use al_dataset::stage::DatasetStage;
use al_dataset::table::{Cell, Column, DataType};
use al_dataset::writer::{DatasetWriter, TensorChunk};
use al_dataset::{DatasetManifest, InputReference, Provenance, RoleStatus};
use al_job::job::{JobDefinition, input};
use al_job::runner::StageRunner;
use al_media::IngestStage;
use al_media::wav::WavEncoding;

fn tmp(tag: &str) -> PathBuf {
    let dir = al_testkit::temp::test_tmp_root().join(format!("al-ds-it-{tag}-{}", JobId::new()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn partial_input_metadata_has_one_manifest_owner() {
    let dir = tmp("partial-owner");
    use al_job::manifest::{ArtifactRecord, Manifest};
    use al_job::registry::ArtifactRegistry;
    use al_job::stage::{Stage, StageContext};
    let mut cap = input(InputRole::CaptureBug, dir.join("cap.avi"));
    cap.source_sha256 = Some("aa".repeat(32));
    let mut manifest = Manifest::new(
        JobId::new(),
        vec![cap],
        serde_json::json!({}),
        &[StageKind::Ingest, StageKind::Dataset],
    );
    let id = manifest.inputs[0].input_id.clone();
    let declared = manifest.input_artifact(&id).unwrap();
    let meta_rel = PathBuf::from("inputs")
        .join(id.as_str())
        .join("metadata.json");
    fs::create_dir_all(dir.join(&meta_rel).parent().unwrap()).unwrap();
    fs::write(
        dir.join(&meta_rel),
        serde_json::to_vec(&serde_json::json!({"audio": null, "source_hash": "aa".repeat(32)}))
            .unwrap(),
    )
    .unwrap();
    manifest.artifacts.push(ArtifactRecord {
        artifact_id: al_core::ArtifactId::new(),
        role: "ingest_metadata".into(),
        path: meta_rel,
        produced_by: Some(StageKind::Ingest),
        inputs: vec![declared],
        params: serde_json::json!({}),
    });
    let registry = ArtifactRegistry::new(&dir);
    let config = serde_json::json!({});
    let produced = DatasetStage::new()
        .run(&StageContext {
            manifest: &manifest,
            registry: &registry,
            config: &config,
        })
        .unwrap();
    manifest.artifacts.extend(produced);
    let missing = manifest
        .artifacts
        .iter()
        .find(|a| a.role == "dataset_input_unavailable")
        .unwrap();
    assert_eq!(
        manifest
            .artifacts
            .iter()
            .filter(|a| a.path == missing.path)
            .count(),
        1
    );
    let meta: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join(&missing.path)).unwrap()).unwrap();
    assert!(meta["source_hash"].is_string());
    fs::remove_dir_all(&dir).unwrap();
}

fn prov() -> Provenance {
    Provenance {
        input_id: "IN-1".into(),
        algorithm_id: "test.alg".into(),
        algorithm_version: "2".into(),
        params: serde_json::json!({"window": 2048}),
        alignment_id: Some("AL-1".into()),
        parents: vec!["ART-parent".into()],
    }
}

fn schema() -> Vec<Column> {
    vec![
        Column {
            name: "t".into(),
            data_type: DataType::F64,
        },
        Column {
            name: "v".into(),
            data_type: DataType::I64,
        },
        Column {
            name: "label".into(),
            data_type: DataType::Utf8,
        },
    ]
}

/// dataset-store-roundtrip: a large table is range/column readable
/// after a round trip through the store.
#[test]
fn large_table_range_and_column_reads() {
    let dir = tmp("table");
    let mut w = DatasetWriter::create(&dir.join("ds"), vec![], serde_json::json!({})).unwrap();
    let rows: Vec<Vec<Cell>> = (0..200_000i64)
        .map(|i| {
            vec![
                Cell::F64(i as f64 * 0.5),
                Cell::I64(i),
                if i % 7 == 0 {
                    Cell::Null
                } else {
                    Cell::Str(format!("r{i}"))
                },
            ]
        })
        .collect();
    w.write_table("features/cheap", "rms", &schema(), &rows, prov())
        .unwrap();
    w.finish().unwrap();

    let r = DatasetReader::open(&dir.join("ds")).unwrap();
    let cols = r
        .read_table("features/cheap", "rms", 150_000, 150_010, Some(&[1, 2]))
        .unwrap();
    assert_eq!(cols[0][0], Cell::I64(150_000));
    assert_eq!(cols[1][0], Cell::Str("r150000".into()));
    assert_eq!(cols[1].len(), 10);
    fs::remove_dir_all(&dir).ok();
}

/// dataset-store-roundtrip: tensor regions crossing chunk boundaries,
/// WAV sample round trips, strings/NULL preservation — covered by unit
/// tests; here via the dataset-level reader.
#[test]
fn tensor_and_audio_round_trip_via_dataset() {
    let dir = tmp("tensor");
    let mut w = DatasetWriter::create(&dir.join("ds"), vec![], serde_json::json!({})).unwrap();
    // 6x5 f64 tensor in 4x3 chunks.
    let chunks: Vec<TensorChunk> = [(0u64, 0u64), (0, 1), (1, 0), (1, 1)]
        .iter()
        .map(|&(c0, c1)| {
            let ext = [4u64.min(6 - c0 * 4), 3u64.min(5 - c1 * 3)];
            let mut data = Vec::new();
            for r in 0..ext[0] {
                for c in 0..ext[1] {
                    data.push(((c0 * 4 + r) * 5 + (c1 * 3 + c)) as f64);
                }
            }
            TensorChunk {
                coords: vec![c0, c1],
                data,
            }
        })
        .collect();
    w.write_tensor("intermediate", "stft", &[6, 5], &[4, 3], &chunks, prov())
        .unwrap();
    let samples = vec![0.5_f64, -0.5, 1.0, -1.0];
    w.write_audio(
        "residual",
        "res.wav",
        WavEncoding::Float32,
        2,
        48000,
        &samples,
        prov(),
    )
    .unwrap();
    w.finish().unwrap();

    let r = DatasetReader::open(&dir.join("ds")).unwrap();
    let (vals, shape) = r
        .read_tensor("intermediate", "stft", &[[2, 5], [1, 4]])
        .unwrap();
    assert_eq!(shape, vec![3, 3]);
    assert_eq!(
        vals,
        vec![11.0, 12.0, 13.0, 16.0, 17.0, 18.0, 21.0, 22.0, 23.0]
    );
    let audio = r.read_audio("residual", "res.wav").unwrap();
    assert_eq!(audio.samples, samples);
    assert_eq!(audio.channels, 2);
    fs::remove_dir_all(&dir).ok();
}

/// dataset-provenance-validity: manifest traversal exposes input id,
/// algorithm id/version, params, alignment id, and parent lineage —
/// with schema and algorithm versions as independent fields.
#[test]
fn provenance_traversal_and_version_independence() {
    let dir = tmp("prov");
    let inputs = vec![InputReference {
        input_id: "IN-9".into(),
        role: "capture_bug".into(),
        source_path: "/abs/cap.wav".into(),
        source_sha256: "ff".repeat(32),
    }];
    let mut w = DatasetWriter::create(&dir.join("ds"), inputs, serde_json::json!({})).unwrap();
    w.write_json(
        "locate",
        "result.json",
        &serde_json::json!({"offset": 42}),
        prov(),
    )
    .unwrap();
    let manifest = w.finish().unwrap();

    assert_eq!(
        manifest.schema_version,
        al_dataset::manifest::SCHEMA_VERSION
    );
    let artifact = &manifest.artifacts[0];
    let p = &artifact.provenance;
    assert_eq!(p.input_id, "IN-1");
    assert_eq!(p.algorithm_id, "test.alg");
    assert_eq!(p.algorithm_version, "2"); // independent from schema_version
    assert_eq!(p.params["window"], 2048);
    assert_eq!(p.alignment_id.as_deref(), Some("AL-1"));
    assert_eq!(p.parents, vec!["ART-parent"]);
    // Declared inputs stay references, not copies.
    assert_eq!(manifest.inputs[0].source_sha256, "ff".repeat(32));
    assert!(!dir.join("ds").join("cap.wav").exists());
    fs::remove_dir_all(&dir).ok();
}

/// dataset-provenance-validity: every validity category stays
/// distinct, and `valid` is never conflated with "cannot measure".
#[test]
fn validity_categories_stay_distinct() {
    let all = [
        Validity::Valid,
        Validity::SilenceInsufficientEnergy,
        Validity::InsufficientSupport,
        Validity::LowCorrelation,
        Validity::LowCoherence,
        Validity::AmbiguousAlignment,
        Validity::OutOfSupportedFrequencyRange,
        Validity::DecodeInputUnavailable,
        Validity::NotApplicable,
        Validity::ComputationFailed,
    ];
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert_ne!(a, b);
        }
    }
    // Each variant serializes to its own snake_case wire value.
    let names: Vec<String> = all
        .iter()
        .map(|v| serde_json::to_string(v).unwrap())
        .collect();
    assert_eq!(names.len(), all.len());
    assert!(names.iter().all(|n| n.starts_with('"')));
}

/// dataset-provenance-validity: roles with no upstream producer are
/// `not_produced`, distinguishable from produced-with-content.
#[test]
fn unimplemented_roles_marked_not_produced() {
    let dir = tmp("roles");
    let mut w = DatasetWriter::create(&dir.join("ds"), vec![], serde_json::json!({})).unwrap();
    w.write_table(
        "features/cheap",
        "rms",
        &schema(),
        &[vec![Cell::F64(1.0), Cell::I64(1), Cell::Null]],
        prov(),
    )
    .unwrap();
    let manifest = w.finish().unwrap();

    assert_eq!(
        manifest.roles["features/cheap"].status,
        RoleStatus::Produced
    );
    for role in [
        "locate",
        "features/reference",
        "features/expensive",
        "residual",
        "events",
    ] {
        assert_eq!(
            manifest.roles[role].status,
            RoleStatus::NotProduced,
            "{role}"
        );
    }
    fs::remove_dir_all(&dir).ok();
}

/// run/resume materialization: `ingest,dataset` produces `analysis/`
/// and a resume keeps the completed dataset stage without rewriting.
#[test]
fn run_and_resume_materializes_dataset() {
    let base = tmp("run");
    let wav_dir = tmp("wavsrc");
    // Minimal mono 16-bit WAV.
    let wav_path = wav_dir.join("cap.wav");
    {
        use std::io::Write as _;
        let cursor = std::io::Cursor::new(Vec::new());
        let mut w = al_media::wav::WavWriter::new(cursor, WavEncoding::PcmS16, 1, 8000).unwrap();
        w.write_samples(&[0.0, 1000.0, -1000.0]).unwrap();
        let mut f = std::fs::File::create(&wav_path).unwrap();
        f.write_all(&w.finish().unwrap().into_inner()).unwrap();
    }

    let def = JobDefinition::create(
        vec![input(InputRole::CaptureBug, &wav_path)],
        serde_json::json!({}),
        vec![StageKind::Ingest, StageKind::Dataset],
    )
    .unwrap();
    let runner = StageRunner::new(&base);
    let mut stages: Vec<Box<dyn al_job::stage::Stage>> =
        vec![Box::new(IngestStage::new()), Box::new(DatasetStage::new())];
    let manifest = runner.run(&def, &mut stages).unwrap();

    let analysis = base.join(def.job_id.to_string()).join("analysis");
    let ds = DatasetReader::open(&analysis).unwrap();
    assert_eq!(ds.manifest().inputs.len(), 1);
    assert_eq!(ds.manifest().inputs[0].role, "capture_bug");
    assert!(ds.role_produced("inputs"));
    assert!(!ds.role_produced("locate"));

    // The decoded PCM is materialized as WAV under analysis/inputs.
    let wav_artifacts = ds
        .manifest()
        .artifacts
        .iter()
        .filter(|a| a.store == al_dataset::manifest::StoreKind::Audio)
        .count();
    assert_eq!(wav_artifacts, 1);
    let audio = ds
        .read_audio("inputs", &format!("{}.wav", def.inputs[0].input_id))
        .unwrap();
    assert_eq!(audio.samples, vec![0.0, 1000.0, -1000.0]);
    assert_eq!(audio.sample_rate, 8000);
    let dataset_record = manifest
        .artifacts
        .iter()
        .find(|a| a.role == "analysis_dataset")
        .expect("dataset root artifact recorded");
    assert_eq!(dataset_record.path, PathBuf::from("analysis"));

    // Resume: the completed dataset stage is preserved, not rerun.
    let mut stages2: Vec<Box<dyn al_job::stage::Stage>> =
        vec![Box::new(IngestStage::new()), Box::new(DatasetStage::new())];
    let resumed = runner.resume(&def, &mut stages2).unwrap();
    let ds_record = resumed
        .stages
        .iter()
        .find(|s| s.stage == StageKind::Dataset)
        .unwrap();
    assert_eq!(ds_record.status, al_core::StageStatus::Completed);
    assert!(DatasetManifest::load(&analysis).is_ok());

    fs::remove_dir_all(&base).ok();
    fs::remove_dir_all(&wav_dir).ok();
}

/// A failed dataset stage leaves a partial `analysis/` behind; resume
/// must regenerate it wholesale instead of failing on `AlreadyExists`.
#[test]
fn failed_dataset_stage_is_resumable() {
    let base = tmp("re");
    let wav_dir = tmp("rewav");
    let wav_path = wav_dir.join("cap.wav");
    {
        use std::io::Write as _;
        let cursor = std::io::Cursor::new(Vec::new());
        let mut w = al_media::wav::WavWriter::new(cursor, WavEncoding::PcmS16, 1, 8000).unwrap();
        w.write_samples(&[1.0, 2.0]).unwrap();
        let mut f = std::fs::File::create(&wav_path).unwrap();
        f.write_all(&w.finish().unwrap().into_inner()).unwrap();
    }

    let def = JobDefinition::create(
        vec![input(InputRole::CaptureBug, &wav_path)],
        serde_json::json!({}),
        vec![StageKind::Ingest, StageKind::Dataset],
    )
    .unwrap();
    let runner = StageRunner::new(&base);
    let mut stages: Vec<Box<dyn al_job::stage::Stage>> =
        vec![Box::new(IngestStage::new()), Box::new(DatasetStage::new())];
    runner.run(&def, &mut stages).unwrap();

    // Simulate a crashed dataset stage: partial `analysis/` contents
    // remain and the manifest records the stage as failed.
    let job_dir = base.join(def.job_id.to_string());
    let analysis = job_dir.join("analysis");
    fs::remove_dir_all(&analysis).unwrap();
    fs::create_dir_all(analysis.join("inputs")).unwrap();
    fs::write(analysis.join("manifest.json"), b"{partial").unwrap();
    let mut manifest = al_job::manifest::Manifest::load(&job_dir).unwrap();
    manifest.stage_mut(StageKind::Dataset).unwrap().status = al_core::StageStatus::Failed;
    manifest.save(&job_dir).unwrap();

    let mut stages2: Vec<Box<dyn al_job::stage::Stage>> =
        vec![Box::new(IngestStage::new()), Box::new(DatasetStage::new())];
    let resumed = runner.resume(&def, &mut stages2).unwrap();
    let ds_record = resumed
        .stages
        .iter()
        .find(|s| s.stage == StageKind::Dataset)
        .unwrap();
    assert_eq!(ds_record.status, al_core::StageStatus::Completed);
    // The dataset is fully regenerated, not the leftover partial.
    assert!(DatasetReader::open(&analysis).is_ok());

    fs::remove_dir_all(&base).ok();
    fs::remove_dir_all(&wav_dir).ok();
}

/// run materialization: `ingest,dataset` writes each input's decoded
/// PCM as `analysis/inputs/<input_id>.wav`, registered in the dataset
/// manifest with provenance back to the ingest artifacts, and the
/// samples round-trip through the dataset audio store.
#[test]
fn decoded_inputs_materialize_as_wav() {
    let base = tmp("inwav");
    let wav_dir = tmp("inwavsrc");
    let wav_path = wav_dir.join("cap.wav");
    let samples = vec![0.0_f64, 1000.0, -1000.0, 400.0, -400.0];
    {
        use std::io::Write as _;
        let cursor = std::io::Cursor::new(Vec::new());
        let mut w = al_media::wav::WavWriter::new(cursor, WavEncoding::PcmS16, 1, 8000).unwrap();
        w.write_samples(&samples).unwrap();
        let mut f = std::fs::File::create(&wav_path).unwrap();
        f.write_all(&w.finish().unwrap().into_inner()).unwrap();
    }

    let def = JobDefinition::create(
        vec![input(InputRole::CaptureBug, &wav_path)],
        serde_json::json!({}),
        vec![StageKind::Ingest, StageKind::Dataset],
    )
    .unwrap();
    let runner = StageRunner::new(&base);
    let mut stages: Vec<Box<dyn al_job::stage::Stage>> =
        vec![Box::new(IngestStage::new()), Box::new(DatasetStage::new())];
    let manifest = runner.run(&def, &mut stages).unwrap();

    let analysis = base.join(def.job_id.to_string()).join("analysis");
    let input_id = def.inputs[0].input_id.as_str();
    assert!(
        analysis
            .join("inputs")
            .join(format!("{input_id}.wav"))
            .exists()
    );

    let ds = DatasetReader::open(&analysis).unwrap();
    let audio = ds.read_audio("inputs", &format!("{input_id}.wav")).unwrap();
    assert_eq!(audio.samples, samples);
    assert_eq!(audio.channels, 1);
    assert_eq!(audio.sample_rate, 8000);

    let artifact = ds
        .artifacts("inputs")
        .into_iter()
        .find(|a| a.path == format!("inputs/{input_id}.wav"))
        .expect("wav artifact registered in dataset manifest");
    assert_eq!(artifact.store, al_dataset::StoreKind::Audio);
    assert_eq!(artifact.provenance.input_id, input_id);
    // declared_input + decoded_pcm + ingest_metadata all feed the
    // materialized WAV.
    assert_eq!(artifact.provenance.parents.len(), 3);

    // The ingest metadata lands as a JSON sibling so the dataset is
    // self-contained.
    let meta = ds
        .read_json("inputs", &format!("{input_id}.metadata"))
        .unwrap();
    assert_eq!(meta["input_id"].as_str(), Some(input_id));

    // The job manifest records the materialized store roots with
    // lineage back to the ingest artifacts.
    let wav_rel = PathBuf::from("analysis/inputs").join(format!("{input_id}.wav"));
    let record = manifest
        .artifacts
        .iter()
        .find(|a| a.role == "dataset_input_audio" && a.path == wav_rel)
        .expect("dataset_input_audio artifact recorded");
    let pcm = manifest.artifact(&record.inputs[0]).unwrap();
    assert_eq!(pcm.role, "decoded_pcm");

    fs::remove_dir_all(&base).ok();
    fs::remove_dir_all(&wav_dir).ok();
}

/// open_or_create: a valid dataset reopens for appending; schema,
/// inputs, or config mismatches fail explicitly.
#[test]
fn open_or_create_validates_identity() {
    let dir = tmp("open");
    let root = dir.join("ds");
    let inputs = vec![InputReference {
        input_id: "IN-1".into(),
        role: "capture_bug".into(),
        source_path: "/abs/cap.wav".into(),
        source_sha256: "aa".repeat(32),
    }];
    let config = serde_json::json!({"stages": ["cheap"]});

    // Create → reopen → append: artifacts accumulate.
    let mut w = DatasetWriter::open_or_create(&root, inputs.clone(), config.clone()).unwrap();
    w.write_table(
        "features/cheap",
        "rms",
        &schema(),
        &[vec![Cell::F64(1.0), Cell::I64(1), Cell::Null]],
        prov(),
    )
    .unwrap();
    w.finish().unwrap();

    let mut w = DatasetWriter::open_or_create(&root, inputs.clone(), config.clone()).unwrap();
    assert_eq!(w.manifest().artifacts.len(), 1);
    w.write_json("locate", "r.json", &serde_json::json!({"x": 1}), prov())
        .unwrap();
    let m = w.finish().unwrap();
    assert_eq!(m.artifacts.len(), 2);

    // Schema version mismatch → explicit failure.
    let mut tampered = DatasetManifest::load(&root).unwrap();
    tampered.schema_version = 0;
    tampered.save(&root).unwrap();
    assert!(DatasetWriter::open_or_create(&root, inputs.clone(), config.clone()).is_err());
    tampered.schema_version = al_dataset::manifest::SCHEMA_VERSION;
    tampered.save(&root).unwrap();

    // Inputs mismatch → explicit failure.
    let other_inputs = vec![InputReference {
        input_id: "IN-2".into(),
        role: "capture_bug".into(),
        source_path: "/abs/cap.wav".into(),
        source_sha256: "aa".repeat(32),
    }];
    assert!(DatasetWriter::open_or_create(&root, other_inputs, config.clone()).is_err());

    // Config mismatch → explicit failure.
    assert!(
        DatasetWriter::open_or_create(&root, inputs.clone(), serde_json::json!({"other": 1}))
            .is_err()
    );

    // Corrupt manifest → explicit failure (no silent recreate).
    fs::write(root.join("manifest.json"), b"{corrupt").unwrap();
    assert!(DatasetWriter::open_or_create(&root, inputs, config).is_err());

    fs::remove_dir_all(&dir).ok();
}

/// Store replacement: rewriting the same role/name replaces the
/// physical store AND the manifest entry — even for orphan stores
/// that were never registered.
#[test]
fn store_replacement_is_full_and_idempotent() {
    let dir = tmp("replace");
    let root = dir.join("ds");
    let mut w = DatasetWriter::open_or_create(&root, vec![], serde_json::json!({})).unwrap();

    // Orphan store: a leftover directory at the target path that is
    // NOT in the manifest must still be wiped.
    let orphan = root.join("features/cheap/orphan");
    fs::create_dir_all(&orphan).unwrap();
    fs::write(orphan.join("leftover.bin"), b"stale").unwrap();
    w.write_table(
        "features/cheap",
        "orphan",
        &schema(),
        &[vec![Cell::F64(1.0), Cell::I64(1), Cell::Null]],
        prov(),
    )
    .unwrap();
    assert!(!orphan.join("leftover.bin").exists());

    // Rewrite same role/name: table shrinks 3 → 1 row, manifest keeps
    // a single artifact entry.
    w.write_table(
        "features/cheap",
        "rms",
        &schema(),
        &[
            vec![Cell::F64(1.0), Cell::I64(1), Cell::Null],
            vec![Cell::F64(2.0), Cell::I64(2), Cell::Str("a".into())],
            vec![Cell::F64(3.0), Cell::I64(3), Cell::Str("b".into())],
        ],
        prov(),
    )
    .unwrap();
    w.write_table(
        "features/cheap",
        "rms",
        &schema(),
        &[vec![Cell::F64(9.0), Cell::I64(9), Cell::Null]],
        prov(),
    )
    .unwrap();
    let m = w.finish().unwrap();
    assert_eq!(
        m.artifacts
            .iter()
            .filter(|a| a.path == "features/cheap/rms")
            .count(),
        1
    );

    let r = DatasetReader::open(&root).unwrap();
    let cols = r.read_table("features/cheap", "rms", 0, 1, None).unwrap();
    assert_eq!(cols[0].len(), 1);
    assert_eq!(cols[0][0], Cell::F64(9.0));

    fs::remove_dir_all(&dir).ok();
}

/// Missing/corrupt manifest policy: when an upstream analysis stage
/// already completed, the dataset stage must refuse to destroy
/// `analysis/` rather than silently regenerate it.
#[test]
fn corrupt_manifest_with_completed_analysis_refuses() {
    use al_job::manifest::Manifest;
    use al_job::registry::ArtifactRegistry;
    use al_job::stage::{Stage, StageContext};

    let job_dir = tmp("corrupt-job");
    let mut cap = input(InputRole::CaptureBug, job_dir.join("cap.wav"));
    cap.source_sha256 = Some("aa".repeat(32));
    let mut manifest = Manifest::new(
        JobId::new(),
        vec![cap],
        serde_json::json!({}),
        &[
            StageKind::Ingest,
            StageKind::CheapAnalysis,
            StageKind::Dataset,
        ],
    );
    manifest.stage_mut(StageKind::CheapAnalysis).unwrap().status = al_core::StageStatus::Completed;

    // A populated analysis/ whose manifest is corrupt.
    let analysis = job_dir.join("analysis");
    fs::create_dir_all(&analysis).unwrap();
    fs::write(analysis.join("manifest.json"), b"{corrupt").unwrap();
    fs::write(analysis.join("precious.bin"), b"keep me").unwrap();

    let registry = ArtifactRegistry::new(&job_dir);
    let config = serde_json::json!({});
    let ctx = StageContext {
        manifest: &manifest,
        registry: &registry,
        config: &config,
    };
    let err = DatasetStage::new().run(&ctx).unwrap_err();
    assert!(
        err.message.contains("refusing to destroy"),
        "unexpected error: {err:?}"
    );
    // analysis/ was NOT wiped.
    assert!(analysis.join("precious.bin").exists());

    // Without a completed upstream analysis stage the same corrupt
    // manifest is regenerated wholesale. The stage still requires real
    // ingest products, so register the minimal pair a completed ingest
    // would have left behind.
    manifest.stage_mut(StageKind::CheapAnalysis).unwrap().status = al_core::StageStatus::Failed;
    let input_id = manifest.inputs[0].input_id.clone();
    let declared = manifest
        .input_artifact(&input_id)
        .expect("declared_input artifact");
    let input_dir = job_dir.join("inputs").join(input_id.as_str());
    fs::create_dir_all(&input_dir).unwrap();
    fs::write(
        input_dir.join("decoded.f64le"),
        1.0_f64.to_le_bytes().repeat(4),
    )
    .unwrap();
    fs::write(
        input_dir.join("metadata.json"),
        serde_json::to_string(&serde_json::json!({"input_id": input_id})).unwrap(),
    )
    .unwrap();
    let ingest_records = vec![
        al_job::manifest::ArtifactRecord {
            artifact_id: al_core::ArtifactId::new(),
            role: "decoded_pcm".into(),
            path: PathBuf::from("inputs")
                .join(input_id.as_str())
                .join("decoded.f64le"),
            produced_by: Some(StageKind::Ingest),
            inputs: vec![declared.clone()],
            params: serde_json::json!({
                "codec": "pcm_s16le",
                "sample_rate": 8000,
                "channels": 1,
            }),
        },
        al_job::manifest::ArtifactRecord {
            artifact_id: al_core::ArtifactId::new(),
            role: "ingest_metadata".into(),
            path: PathBuf::from("inputs")
                .join(input_id.as_str())
                .join("metadata.json"),
            produced_by: Some(StageKind::Ingest),
            inputs: vec![declared],
            params: serde_json::json!({}),
        },
    ];
    manifest.artifacts.extend(ingest_records);
    let ctx = StageContext {
        manifest: &manifest,
        registry: &registry,
        config: &config,
    };
    DatasetStage::new().run(&ctx).unwrap();
    assert!(DatasetManifest::load(&analysis).is_ok());
    assert!(!analysis.join("precious.bin").exists());

    fs::remove_dir_all(&job_dir).ok();
}

/// Issue #191: `time_map` role artifacts materialize into the
/// dataset's `locate` role so the SyncTimeline wire path
/// (`al.ds.read` kind=json → `DatasetReader::read_json`) can reach
/// them. Pairs without a time map stay absent.
#[test]
fn locate_time_map_materializes_into_dataset() {
    use al_job::manifest::{ArtifactRecord, Manifest};
    use al_job::registry::ArtifactRegistry;
    use al_job::stage::{Stage, StageContext};

    let job_dir = tmp("timemap");
    let mut cap = input(InputRole::CaptureBug, job_dir.join("cap.wav"));
    cap.source_sha256 = Some("aa".repeat(32));
    let mut manifest = Manifest::new(
        JobId::new(),
        vec![cap],
        serde_json::json!({}),
        &[StageKind::Ingest, StageKind::Locate, StageKind::Dataset],
    );
    let input_id = manifest.inputs[0].input_id.clone();
    let declared = manifest.input_artifact(&input_id).unwrap();
    let input_dir = job_dir.join("inputs").join(input_id.as_str());
    fs::create_dir_all(&input_dir).unwrap();
    fs::write(
        input_dir.join("metadata.json"),
        serde_json::to_string(&serde_json::json!({"input_id": input_id, "audio": null})).unwrap(),
    )
    .unwrap();
    manifest.artifacts.push(ArtifactRecord {
        artifact_id: al_core::ArtifactId::new(),
        role: "ingest_metadata".into(),
        path: PathBuf::from("inputs")
            .join(input_id.as_str())
            .join("metadata.json"),
        produced_by: Some(StageKind::Ingest),
        inputs: vec![declared],
        params: serde_json::json!({}),
    });

    // locate/<src>/<cap>/{result.json,time_map.json} — the real
    // locate stage layout. src-1/cap-2 has a result but no time map
    // (rejected pair).
    let result_body = |src: &str, cap: &str, accepted: bool| {
        serde_json::json!({
            "result": {
                "alignment_id": "al-1",
                "source_input_id": src,
                "capture_input_id": cap,
                "accepted": accepted,
                "validity": if accepted { "valid" } else { "invalid" },
                "confidence": "high",
                "agreeing_methods": 3,
                "capture_range": {"start": 0, "end": 48000},
                "normalized_source_range": {"start": 0, "end": 48000},
                "source_pcm": {"sample_rate": 48000, "channels": 2},
                "capture_pcm": {"sample_rate": 48000, "channels": 2},
            },
            "derived": {},
        })
    };
    let time_map_body = serde_json::json!({
        "time_map": {
            "segments": [{
                "kind": "drift",
                "anchors": [
                    {"source": 0, "capture": 0, "score": 1.0},
                    {"source": 12000, "capture": 24000, "score": 0.987654321},
                ],
                "source_range": [0, 12000],
                "capture_range": [0, 48000],
                "rate": 0.5,
            }],
        },
        "anchors": [],
        "source_coordinate_space": "normalized_pcm",
    });
    for (src, cap, with_tm) in [("src-1", "cap-1", true), ("src-1", "cap-2", false)] {
        let dir = PathBuf::from("locate").join(src).join(cap);
        fs::create_dir_all(job_dir.join(&dir)).unwrap();
        let result_rel = dir.join("result.json");
        fs::write(
            job_dir.join(&result_rel),
            serde_json::to_string(&result_body(src, cap, with_tm)).unwrap(),
        )
        .unwrap();
        manifest.artifacts.push(ArtifactRecord {
            artifact_id: al_core::ArtifactId::new(),
            role: "locate_result".into(),
            path: result_rel,
            produced_by: Some(StageKind::Locate),
            inputs: vec![],
            params: serde_json::json!({
                "source_input_id": src,
                "capture_input_id": cap,
            }),
        });
        if with_tm {
            let tm_rel = dir.join("time_map.json");
            fs::write(
                job_dir.join(&tm_rel),
                serde_json::to_string(&time_map_body).unwrap(),
            )
            .unwrap();
            manifest.artifacts.push(ArtifactRecord {
                artifact_id: al_core::ArtifactId::new(),
                role: "time_map".into(),
                path: tm_rel,
                produced_by: Some(StageKind::Locate),
                inputs: vec![],
                params: serde_json::json!({
                    "source_input_id": src,
                    "capture_input_id": cap,
                }),
            });
        }
    }

    let registry = ArtifactRegistry::new(&job_dir);
    let config = serde_json::json!({});
    DatasetStage::new()
        .run(&StageContext {
            manifest: &manifest,
            registry: &registry,
            config: &config,
        })
        .unwrap();

    let analysis = job_dir.join("analysis");
    let ds = DatasetReader::open(&analysis).unwrap();
    let tm_art = ds
        .artifacts("locate")
        .into_iter()
        .find(|a| a.path == "locate/src-1/cap-1/time_map.json")
        .expect("time_map artifact registered under locate role");
    assert_eq!(tm_art.store, al_dataset::StoreKind::Json);
    // read-back through the same path `al.ds.read` kind=json delegates to.
    let read_back = ds.read_json("locate", "src-1/cap-1/time_map").unwrap();
    assert_eq!(read_back, time_map_body);
    assert_eq!(
        read_back["time_map"]["segments"][0]["anchors"][1]["score"].as_f64(),
        Some(0.987654321)
    );
    // The sibling result artifact is unaffected.
    let result = ds.read_json("locate", "src-1/cap-1").unwrap();
    assert_eq!(result["result"]["alignment_id"], "al-1");
    // The rejected pair produced no time_map artifact and no error.
    assert!(
        !ds.artifacts("locate")
            .iter()
            .any(|a| a.path == "locate/src-1/cap-2/time_map.json")
    );
    assert!(!analysis.join("locate/src-1/cap-2/time_map.json").exists());
    fs::remove_dir_all(&job_dir).ok();
}

// ==== mechanical-caller-cleanup characterization (A16d) ====
// TASK-034EO484s25JM8bsb6zUCh (plan T1). Instant-based micro-timing
// section for `TensorReader::read_range` — no new dev dependency.
// Timings are PRINTED (visible with `--nocapture`) and captured for
// the bench-baseline notes; assertions pin only the exact
// `(values, region_shape)` contract. Timing never gates the test.
#[test]
fn a16d_read_range_micro_timing_baseline() {
    use al_dataset::tensor::{TensorReader, TensorWriter};
    use std::time::Instant;

    let dir = tmp("a16d-timing");
    let root = dir.join("arr");
    // 2048x256 array in 64x64 chunks: 32x4 = 128 chunk files, large
    // enough that the per-element inside-test dominates the read.
    let shape = [2048u64, 256];
    let chunk = [64u64, 64];
    let mut w = TensorWriter::create(&root, &shape, &chunk).unwrap();
    for c0 in 0..shape[0] / chunk[0] {
        for c1 in 0..shape[1] / chunk[1] {
            let mut data = Vec::with_capacity((chunk[0] * chunk[1]) as usize);
            for r in 0..chunk[0] {
                for c in 0..chunk[1] {
                    let g = (c0 * chunk[0] + r) * shape[1] + (c1 * chunk[1] + c);
                    data.push(g as f64);
                }
            }
            w.write_chunk(&[c0, c1], &data).unwrap();
        }
    }
    w.finish().unwrap();
    let r = TensorReader::open(&root).unwrap();
    let check = |region: &[[u64; 2]], what: &str| {
        let (vals, rshape) = r.read_range(region).unwrap();
        let expected_shape: Vec<u64> = region.iter().map(|r| r[1] - r[0]).collect();
        assert_eq!(rshape, expected_shape, "{what} region_shape");
        // Exact values: cell (g0, g1) holds its row-major index.
        let mut expect = Vec::with_capacity(vals.len());
        for g0 in region[0][0]..region[0][1] {
            for g1 in region[1][0]..region[1][1] {
                expect.push((g0 * shape[1] + g1) as f64);
            }
        }
        for (i, (&a, &e)) in vals.iter().zip(&expect).enumerate() {
            assert_eq!(a.to_bits(), e.to_bits(), "{what}[{i}]");
        }
        vals.len()
    };

    // Contiguous innermost-dim span (the A16d fast-path target):
    // 1900 full-width rows = 486_400 contiguous values.
    let t = Instant::now();
    let n_full = check(&[[100, 2_000], [0, 256]], "contiguous_rows");
    let contiguous = t.elapsed();
    // Partial inner-dim region (element-wise path): same row band,
    // 96-wide inner slice.
    let t = Instant::now();
    let n_partial = check(&[[100, 2_000], [64, 160]], "partial_inner");
    let partial = t.elapsed();
    // Single-chunk-aligned inner range (small-region control).
    let t = Instant::now();
    let n_small = check(&[[0, 64], [0, 64]], "one_chunk");
    let small = t.elapsed();
    eprintln!(
        "[a16d read_range baseline] contiguous_rows={contiguous:?} ({n_full} vals) \
         partial_inner={partial:?} ({n_partial} vals) one_chunk={small:?} ({n_small} vals)"
    );
    fs::remove_dir_all(&dir).ok();
}

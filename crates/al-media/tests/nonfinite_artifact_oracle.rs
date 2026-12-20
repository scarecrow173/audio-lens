//! AL#388 artifact-boundary oracle: f64 PCM bit patterns survive ingest in
//! order, and the independent bit oracle rejects value, quiet-bit, payload,
//! and ordering mutations.

use std::path::{Path, PathBuf};

use al_core::{InputRole, StageKind, StageStatus};
use al_job::job::{JobDefinition, input};
use al_job::runner::StageRunner;
use al_job::stage::Stage;
use al_media::{Dictionary, IngestStage};

const BITS: [u64; 12] = [
    0x7ff8_0000_0000_0123, // +qNaN payload
    0x8000_0000_0000_0000, // -0
    0x7ff0_0000_0000_0456, // +sNaN payload
    0x0000_0000_0000_0001, // +min subnormal
    0xfff8_0000_0000_0789, // -qNaN payload
    0x7ff0_0000_0000_0000, // +Inf
    0x3ff8_0000_0000_0000, // +1.5
    0xfff0_0000_0000_0abc, // -sNaN payload
    0x0000_0000_0000_0000, // +0
    0xfff0_0000_0000_0000, // -Inf
    0x8000_0000_0000_0001, // -min subnormal
    0xc004_0000_0000_0000, // -2.5
];

fn wav_f64le(rate: u32, bits: &[u64]) -> Vec<u8> {
    let channels = 1u16;
    let block_align = channels * 8;
    let data_len = bits.len() as u32 * 8;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&3u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * u32::from(block_align)).to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&64u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for bits in bits {
        out.extend_from_slice(&bits.to_le_bytes());
    }
    out
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = al_testkit::temp::test_tmp_root()
        .join(format!("al-rf388-artifact-{tag}-{}", al_core::JobId::new()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn bundled_dictionary() -> Dictionary {
    Dictionary::load(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../dictionaries/capture-artifacts.v1.json"),
    )
    .unwrap()
}

/// Independent artifact oracle over exact little-endian f64 words.
fn compare_artifact_bits(want: &[u64], artifact: &[u8]) -> Result<(), String> {
    if artifact.len() != want.len() * 8 {
        return Err(format!("length {} != {}", artifact.len(), want.len() * 8));
    }
    for (index, (&want, bytes)) in want.iter().zip(artifact.as_chunks::<8>().0).enumerate() {
        let got = u64::from_le_bytes(*bytes);
        if got != want {
            return Err(format!("sample {index}: got {got:016x}, want {want:016x}"));
        }
    }
    Ok(())
}

fn ingest_f64_wav(dir: &Path) -> Vec<u8> {
    let wav_path = dir.join("capture.wav");
    std::fs::write(&wav_path, wav_f64le(48_000, &BITS)).unwrap();
    let job_dir = temp_dir("job");
    let runner = StageRunner::new(&job_dir);
    let def = JobDefinition::create(
        vec![input(InputRole::CaptureBug, &wav_path)],
        serde_json::json!({}),
        vec![StageKind::Ingest],
    )
    .unwrap();
    let mut stages: Vec<Box<dyn Stage>> =
        vec![Box::new(IngestStage::with_dictionary(bundled_dictionary()))];
    let manifest = runner.run(&def, &mut stages).unwrap();
    assert_eq!(
        manifest.stage(StageKind::Ingest).unwrap().status,
        StageStatus::Completed
    );
    let pcm = manifest
        .artifacts
        .iter()
        .find(|a| a.role == "decoded_pcm")
        .expect("decoded_pcm artifact");
    std::fs::read(runner.job_dir(&manifest.job_id).join(&pcm.path)).unwrap()
}

#[test]
fn rf388_f64_artifact_bit_oracle_accepts_preservation_and_detects_mutations() {
    let dir = temp_dir("input");
    let artifact = ingest_f64_wav(&dir);
    compare_artifact_bits(&BITS, &artifact).expect("f64 artifact preserves bits and order");

    let mutate_sample = |sample: usize, bits: u64| {
        let mut mutated = artifact.clone();
        mutated[sample * 8..sample * 8 + 8].copy_from_slice(&bits.to_le_bytes());
        mutated
    };
    // NaN -> finite and NaN -> infinity mutations.
    for replacement in [0x0000_0000_0000_0000, 0x7ff0_0000_0000_0000] {
        assert!(compare_artifact_bits(&BITS, &mutate_sample(0, replacement)).is_err());
    }
    // Quiet-bit flip (bit 51) and payload mutation on a NaN.
    let mut quiet_flipped = artifact.clone();
    quiet_flipped[6] ^= 0x08;
    assert!(compare_artifact_bits(&BITS, &quiet_flipped).is_err());
    let mut payload_changed = artifact.clone();
    payload_changed[0] ^= 0x01;
    assert!(compare_artifact_bits(&BITS, &payload_changed).is_err());
    // Sample-order mutation.
    let mut reordered = artifact.clone();
    reordered[..8].copy_from_slice(&artifact[8..16]);
    reordered[8..16].copy_from_slice(&artifact[..8]);
    assert!(compare_artifact_bits(&BITS, &reordered).is_err());
}

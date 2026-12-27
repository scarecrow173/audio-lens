//! Acceptance fixtures for WAVE_FORMAT_EXTENSIBLE and time-only BWF bext
//! provenance (Issue #488).

use std::path::{Path, PathBuf};

use al_core::{InputRole, StageKind, StageStatus};
use al_job::job::{JobDefinition, input};
use al_job::runner::StageRunner;
use al_job::stage::Stage;
use al_media::decoder::{DecodeRequest, DecoderRegistry};
use al_media::metadata::{WavChannelOrderStatus, WavSubformatKind};
use al_media::{IngestStage, sha256_hex};
use al_testkit::temp::TempDir;

const PCM_GUID_LE: [u8; 16] = *b"\x01\0\0\0\0\0\x10\0\x80\0\0\xaa\x00\x38\x9b\x71";
const UNKNOWN_GUID_LE: [u8; 16] = *b"\x99\0\0\0\0\0\x10\0\x80\0\0\xaa\x00\x38\x9b\x71";
const ENDPOINTS24: [i32; 6] = [-8_388_608, -1, 0, 1, 257, 8_388_607];

fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 9);
    out.extend_from_slice(id);
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(body);
    if body.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn riff(chunks: &[&[u8]]) -> Vec<u8> {
    let body_len: usize = 4 + chunks.iter().map(|c| c.len()).sum::<usize>();
    let mut out = Vec::with_capacity(body_len + 8);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(body_len as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    for c in chunks {
        out.extend_from_slice(c);
    }
    out
}

fn fmt_extensible(mask: u32, guid: [u8; 16]) -> Vec<u8> {
    let channels = 6u16;
    let rate = 48_000u32;
    let block_align = channels * 4;
    let mut body = Vec::with_capacity(40);
    body.extend_from_slice(&0xfffeu16.to_le_bytes());
    body.extend_from_slice(&channels.to_le_bytes());
    body.extend_from_slice(&rate.to_le_bytes());
    body.extend_from_slice(&(rate * u32::from(block_align)).to_le_bytes());
    body.extend_from_slice(&block_align.to_le_bytes());
    body.extend_from_slice(&32u16.to_le_bytes());
    body.extend_from_slice(&22u16.to_le_bytes());
    body.extend_from_slice(&24u16.to_le_bytes());
    body.extend_from_slice(&mask.to_le_bytes());
    body.extend_from_slice(&guid);
    body
}

fn fmt_pcm24() -> Vec<u8> {
    let channels = 6u16;
    let rate = 48_000u32;
    let block_align = channels * 3;
    let mut body = Vec::with_capacity(16);
    body.extend_from_slice(&1u16.to_le_bytes());
    body.extend_from_slice(&channels.to_le_bytes());
    body.extend_from_slice(&rate.to_le_bytes());
    body.extend_from_slice(&(rate * u32::from(block_align)).to_le_bytes());
    body.extend_from_slice(&block_align.to_le_bytes());
    body.extend_from_slice(&24u16.to_le_bytes());
    body
}

fn pcm24_in_32(samples: &[i32]) -> Vec<u8> {
    samples
        .iter()
        .flat_map(|sample| (sample << 8).to_le_bytes())
        .collect()
}

fn pcm24(samples: &[i32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len() * 3);
    for sample in samples {
        let bytes = sample.to_le_bytes();
        out.extend_from_slice(&bytes[..3]);
    }
    out
}

fn bext(time_reference: u64) -> Vec<u8> {
    let mut body = vec![0u8; 602];
    body[338..346].copy_from_slice(&time_reference.to_le_bytes());
    // version 0; date/time fields stay zeroed. No UTC or timezone is inferred.
    chunk(b"bext", &body)
}

fn extensible_wav(mask: u32, guid: [u8; 16], time_reference: Option<u64>) -> Vec<u8> {
    let fmt = chunk(b"fmt ", &fmt_extensible(mask, guid));
    let data = chunk(b"data", &pcm24_in_32(&ENDPOINTS24));
    if let Some(reference) = time_reference {
        let bext = bext(reference);
        riff(&[&fmt, &bext, &data])
    } else {
        riff(&[&fmt, &data])
    }
}

fn pcm24_wav() -> Vec<u8> {
    let fmt = chunk(b"fmt ", &fmt_pcm24());
    let data = chunk(b"data", &pcm24(&ENDPOINTS24));
    riff(&[&fmt, &data])
}

fn decode(bytes: &[u8]) -> al_media::decoder::IngestResult {
    DecoderRegistry::ruviform()
        .decode(bytes, &DecodeRequest::default())
        .expect("ruviform ingest result")
}

fn speakers(mask: u32) -> Vec<String> {
    let result = decode(&extensible_wav(mask, PCM_GUID_LE, None));
    let wav = result.wav.expect("wav facts");
    let ext = wav.extensible.expect("extensible facts");
    ext.channel_order.speakers
}

#[test]
fn extensible_masks_distinguish_back_and_side_channels() {
    assert_eq!(
        speakers(0x3f),
        [
            "front_left",
            "front_right",
            "front_center",
            "low_frequency",
            "back_left",
            "back_right",
        ]
    );
    assert_eq!(
        speakers(0x60f),
        [
            "front_left",
            "front_right",
            "front_center",
            "low_frequency",
            "side_left",
            "side_right",
        ]
    );

    let back = decode(&extensible_wav(0x3f, PCM_GUID_LE, None));
    let side = decode(&extensible_wav(0x60f, PCM_GUID_LE, None));
    assert_eq!(
        back.wav
            .as_ref()
            .unwrap()
            .extensible
            .as_ref()
            .unwrap()
            .channel_order
            .layout,
        "5.1"
    );
    assert_eq!(
        side.wav
            .as_ref()
            .unwrap()
            .extensible
            .as_ref()
            .unwrap()
            .channel_order
            .layout,
        "5.1(side)"
    );
}

#[test]
fn zero_conflicting_or_unknown_layout_evidence_is_not_assumed_to_be_51() {
    for (mask, guid, status) in [
        (0, PCM_GUID_LE, WavChannelOrderStatus::Unspecified),
        (0x3, PCM_GUID_LE, WavChannelOrderStatus::Conflict),
        (0x5f, PCM_GUID_LE, WavChannelOrderStatus::UnsupportedBits),
        (0x3f, UNKNOWN_GUID_LE, WavChannelOrderStatus::Declared),
    ] {
        let result = decode(&extensible_wav(mask, guid, None));
        let wav = result.wav.expect("wav facts");
        let ext = wav.extensible.expect("extensible facts");
        assert_eq!(ext.channel_order.status, status);
        if status == WavChannelOrderStatus::Declared {
            assert_eq!(ext.subformat, WavSubformatKind::Other);
            assert_ne!(ext.subformat_guid_le, "0100000000001000800000aa00389b71");
            assert_eq!(ext.channel_order.layout, "unknown");
            assert!(ext.channel_order.speakers.is_empty());
            assert!(result.audio.is_none());
        } else {
            assert_eq!(ext.channel_order.layout, "unknown");
            assert!(ext.channel_order.speakers.is_empty());
        }
    }

    let conflict = decode(&extensible_wav(0x3, PCM_GUID_LE, None));
    assert!(
        conflict
            .integrity
            .iter()
            .any(|o| o.kind == "wav_channel_order_conflict")
    );
}

#[test]
fn valid_24_in_32_pcm_is_left_justified_in_container_scale() {
    let packed = decode(&extensible_wav(0x3f, PCM_GUID_LE, None));
    let plain = decode(&pcm24_wav());
    let packed_audio = packed.audio.expect("24-in-32 audio");
    let plain_audio = plain.audio.expect("plain 24-bit audio");

    assert_eq!(
        packed_audio.samples,
        [
            -2_147_483_648.0,
            -256.0,
            0.0,
            256.0,
            65_792.0,
            2_147_483_392.0
        ]
    );
    assert_eq!(
        plain_audio.samples,
        [-8_388_608.0, -1.0, 0.0, 1.0, 257.0, 8_388_607.0]
    );
    for (packed, plain) in packed_audio.samples.iter().zip(&plain_audio.samples) {
        assert_eq!(
            (packed / 2_147_483_648.0).to_bits(),
            (plain / 8_388_608.0).to_bits()
        );
    }

    let ext = packed.wav.as_ref().unwrap().extensible.as_ref().unwrap();
    assert_eq!(ext.container_bits, 32);
    assert_eq!(ext.valid_bits, 24);
    assert_eq!(ext.subformat, WavSubformatKind::Pcm);
    assert_eq!(ext.subformat_guid_le, "0100000000001000800000aa00389b71");
}

fn temp_dir(tag: &str) -> TempDir {
    TempDir::new(&format!("al488-{tag}"))
}

fn write_fixture(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn ingest_job(path: &Path) -> JobDefinition {
    JobDefinition::create(
        vec![input(InputRole::CaptureBug, path)],
        serde_json::json!({}),
        vec![StageKind::Ingest],
    )
    .unwrap()
}

fn ingest_metadata(path: &Path, job_dir: &Path) -> (al_job::manifest::Manifest, serde_json::Value) {
    let runner = StageRunner::new(job_dir);
    let def = ingest_job(path);
    let mut stages: Vec<Box<dyn Stage>> = vec![Box::new(IngestStage::new())];
    let manifest = runner.run(&def, &mut stages).unwrap();
    assert_eq!(
        manifest.stage(StageKind::Ingest).unwrap().status,
        StageStatus::Completed
    );
    let record = manifest
        .artifacts
        .iter()
        .find(|artifact| artifact.role == "ingest_metadata")
        .unwrap();
    let text =
        std::fs::read_to_string(runner.job_dir(&manifest.job_id).join(&record.path)).unwrap();
    (manifest, serde_json::from_str(&text).unwrap())
}

#[test]
fn unknown_guid_ingest_error_reports_wav_facts() {
    let dir = temp_dir("unknown-guid");
    let bytes = extensible_wav(0x3f, UNKNOWN_GUID_LE, None);
    let path = write_fixture(&dir, "unknown.wav", &bytes);
    let def = ingest_job(&path);
    let runner = StageRunner::new(&*dir);
    let mut stages: Vec<Box<dyn Stage>> = vec![Box::new(IngestStage::new())];

    let err = runner.run(&def, &mut stages).unwrap_err();
    assert_eq!(err.stage, StageKind::Ingest);
    assert!(err.message.starts_with("WAV audio decode unavailable"));
    for fact in [
        "subformat_guid_le=9900000000001000800000aa00389b71",
        "channel_mask=0x0000003f",
        "valid_bits=24",
    ] {
        assert!(
            err.message.contains(fact),
            "missing {fact}: {}",
            err.message
        );
    }
    assert!(!err.message.contains("5.1"));

    let manifest = al_job::Manifest::load(&runner.job_dir(&def.job_id)).unwrap();
    let stage = manifest.stage(StageKind::Ingest).unwrap();
    assert_eq!(stage.status, StageStatus::Failed);
    assert_eq!(stage.error.as_deref(), Some(err.message.as_str()));
    assert!(
        !manifest
            .artifacts
            .iter()
            .any(|a| matches!(a.role.as_str(), "ingest_metadata" | "decoded_pcm"))
    );
}

#[test]
fn bext_time_reference_is_a_decimal_string_and_never_rounded_or_dated() {
    let dir = temp_dir("bext");
    let with_bext_bytes = extensible_wav(0x3f, PCM_GUID_LE, Some(4_294_967_419));
    let without_bext_bytes = extensible_wav(0x3f, PCM_GUID_LE, None);
    assert_ne!(
        sha256_hex(&with_bext_bytes),
        sha256_hex(&without_bext_bytes)
    );

    let with_bext = write_fixture(&dir, "with-bext.wav", &with_bext_bytes);
    let job_dir = temp_dir("job");
    let (_manifest, meta) = ingest_metadata(&with_bext, &job_dir);
    assert_eq!(
        meta["wav"]["bext"]["time_reference_samples"],
        serde_json::Value::String("4294967419".into())
    );
    assert_eq!(meta["wav"]["bext"]["version"], 0);
    assert!(meta["wav"]["bext"].get("date").is_none());
    assert!(meta["wav"]["bext"].get("timezone").is_none());
    assert!(meta["wav"]["bext"].get("utc").is_none());
    assert!(!meta.to_string().contains("speaker_weight"));

    let pcm = decode(&with_bext_bytes).audio.unwrap().samples;
    assert_eq!(pcm, decode(&without_bext_bytes).audio.unwrap().samples);
}

#[test]
fn classic_fmt16_wav_keeps_the_existing_metadata_shape() {
    let samples = [0i16, 100, -200, 300];
    let mut fmt = Vec::new();
    fmt.extend_from_slice(&1u16.to_le_bytes());
    fmt.extend_from_slice(&1u16.to_le_bytes());
    fmt.extend_from_slice(&48_000u32.to_le_bytes());
    fmt.extend_from_slice(&96_000u32.to_le_bytes());
    fmt.extend_from_slice(&2u16.to_le_bytes());
    fmt.extend_from_slice(&16u16.to_le_bytes());
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let fmt = chunk(b"fmt ", &fmt);
    let data = chunk(b"data", &data);
    let bytes = riff(&[&fmt, &data]);

    let dir = temp_dir("classic");
    let wav = write_fixture(&dir, "classic.wav", &bytes);
    let job_dir = temp_dir("classic-job");
    let (_manifest, meta) = ingest_metadata(&wav, &job_dir);
    assert!(meta.get("wav").is_none());
    assert_eq!(meta["audio"]["codec"], "pcm_s16le");
}

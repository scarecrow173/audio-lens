//! Regression checks for the binary formats emitted by AudioLens's Rust service.
//! Decode the stable little-endian wire independently of the production encoder.

use std::path::PathBuf;

use al_core::JobId;
use al_dataset::provenance::Provenance;
use al_dataset::writer::{DatasetWriter, TensorChunk};
use al_media::metadata::SampleFormat;
use al_media::wav::WavEncoding;
use al_service::dataset::DatasetSession;
use serde_json::json;

const INPUT: &str = "capture";
const RATE: u32 = 8192;
const EXACT: f64 = 0.500_000_000_000_000_1;

struct Fixture {
    root: PathBuf,
    dataset: DatasetSession,
}

impl Fixture {
    fn new() -> Self {
        let root =
            al_testkit::temp::test_tmp_root().join(format!("al-service-wire-{}", JobId::new()));
        let mut writer = DatasetWriter::create(
            &root,
            vec![],
            json!({"analysis": {"cheap": {"stft_window": 4, "stft_hop": 2}}}),
        )
        .unwrap();
        let provenance = || Provenance {
            input_id: INPUT.to_owned(),
            algorithm_id: "service-wire-fixture".to_owned(),
            algorithm_version: "1".to_owned(),
            params: json!({}),
            alignment_id: None,
            parents: vec![],
        };
        writer
            .write_audio(
                "inputs",
                INPUT,
                WavEncoding::Float64,
                1,
                RATE,
                &[0.25, EXACT, f64::NAN, -0.5, 0.75],
                provenance(),
            )
            .unwrap();
        writer
            .write_json(
                "inputs",
                &format!("{INPUT}.metadata"),
                &json!({"audio": {
                    "channels": 1, "sample_rate": RATE, "sample_format": SampleFormat::Float64,
                }}),
                provenance(),
            )
            .unwrap();
        // The first frame is deliberately excluded by the request. The remaining
        // frame-major magnitudes are [0.1, 13] and [NaN, 15].
        for (component, data) in [
            ("stft_re", vec![5.0, 7.0, 0.1, 12.0, f64::NAN, 12.0]),
            ("stft_im", vec![0.0, 0.0, 0.0, 5.0, 0.0, 9.0]),
        ] {
            writer
                .write_tensor(
                    "intermediate",
                    &format!("{INPUT}/ch0/{component}"),
                    &[3, 2],
                    &[3, 2],
                    &[TensorChunk {
                        coords: vec![0, 0],
                        data,
                    }],
                    provenance(),
                )
                .unwrap();
        }
        writer.finish().unwrap();
        let dataset = DatasetSession::open(&root).unwrap();
        Self { root, dataset }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).ok();
    }
}

fn le<const N: usize>(payload: &[u8], offset: usize) -> [u8; N] {
    payload[offset..offset + N].try_into().unwrap()
}

#[test]
fn waveform_wire_preserves_f64_bits_and_empty_bin() {
    let fixture = Fixture::new();
    let seconds = |frame: u32| f64::from(frame) / f64::from(RATE);
    let (lod, metadata) = fixture
        .dataset
        .waveform_view(INPUT, 0, seconds(1), seconds(4), 3)
        .unwrap();
    let payload = &lod.bytes.0;
    // RVBW v1: 16-byte header, then 48-byte records. Count is a full u64.
    assert_eq!(payload.len(), 16 + 3 * 48);
    assert_eq!(&payload[..4], b"RVBW");
    assert_eq!(u16::from_le_bytes(le(payload, 4)), 1);
    assert_eq!(u16::from_le_bytes(le(payload, 6)), 0);
    assert_eq!(u32::from_le_bytes(le(payload, 8)), 3);
    assert_eq!(u32::from_le_bytes(le(payload, 12)), 0);
    assert_eq!(metadata["format"], "RVBW");
    assert_eq!(metadata["sample_rate"], RATE);
    assert_eq!((lod.start, lod.end, lod.bins), (1, 4, 3));

    let (bins, remainder) = payload[16..].as_chunks::<48>();
    assert!(remainder.is_empty());
    for ((frame, expected), bin) in [(1, Some(EXACT)), (2, None), (3, Some(-0.5))]
        .into_iter()
        .zip(bins)
    {
        assert_eq!(u64::from_le_bytes(le(bin, 0)), frame);
        assert_eq!(u64::from_le_bytes(le(bin, 8)), frame + 1);
        let min = f64::from_le_bytes(le(bin, 16));
        let max = f64::from_le_bytes(le(bin, 24));
        let rms = f64::from_le_bytes(le(bin, 32));
        let count = u64::from_le_bytes(le(bin, 40));
        if let Some(expected) = expected {
            assert_eq!(count, 1);
            assert_eq!(min.to_bits(), expected.to_bits());
            assert_eq!(max.to_bits(), expected.to_bits());
            assert_eq!(rms.to_bits(), expected.abs().to_bits());
        } else {
            assert_eq!(count, 0);
            assert!(min.is_nan() && max.is_nan() && rms.is_nan());
        }
    }
}

#[test]
fn spectrogram_wire_is_row_major_f32_with_nan_gaps() {
    let fixture = Fixture::new();
    let (tile, metadata) = fixture
        .dataset
        .spectrogram_tile(INPUT, 0, 1..3, 2, 2)
        .unwrap();
    let payload = &tile.0;
    // RVST v1: 24-byte header, then row-major magnitudes, lowest bin first.
    assert_eq!(payload.len(), 24 + 4 * 4);
    assert_eq!(&payload[..4], b"RVST");
    assert_eq!(u16::from_le_bytes(le(payload, 4)), 1);
    assert_eq!(u16::from_le_bytes(le(payload, 6)), 1); // F32 dtype
    assert_eq!(u32::from_le_bytes(le(payload, 8)), 2);
    assert_eq!(u32::from_le_bytes(le(payload, 12)), 2);
    assert_eq!(u64::from_le_bytes(le(payload, 16)), 1);
    assert_eq!(metadata["format"], "RVST-f32");
    assert_eq!(metadata["frame_start"], 1);
    assert_eq!(metadata["frame_end"], 3);

    for (cell, expected) in [Some(0.1_f32), None, Some(13.0), Some(15.0)]
        .into_iter()
        .enumerate()
    {
        let value = f32::from_le_bytes(le(payload, 24 + cell * 4));
        if let Some(expected) = expected {
            assert_eq!(value.to_bits(), expected.to_bits(), "cell {cell}");
        } else {
            assert!(value.is_nan(), "cell {cell} must remain a gap");
        }
    }
}

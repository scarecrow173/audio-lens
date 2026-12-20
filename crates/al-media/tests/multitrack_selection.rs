//! Issue #482: pinned multi-track stream selection by container position.

use std::path::{Path, PathBuf};

use al_core::{InputId, InputRole, StageKind, StageStatus};
use al_job::job::{JobDefinition, JobInput, input};
use al_job::manifest::{ArtifactRecord, Manifest};
use al_job::runner::StageRunner;
use al_job::stage::Stage;
use al_media::decoder::{DecodeRequest, DecoderRegistry, IngestResult};
use al_media::{IngestStage, MediaError, VideoFeatureArtifact};
use al_testkit::media::{AviSpec, AviStreamSpec, MoviPacket, pcm_s16le, write_avi};
use al_testkit::mp4::{Mp4EntrySpec, Mp4Spec, Mp4TableSpec, Mp4TrackSpec, mp4_language, write_mp4};

const RATE: u32 = 48_000;
const FRAMES: usize = 4_800;

fn sine(freq: f64, leading_zeros: usize) -> Vec<f64> {
    (0..FRAMES)
        .map(|i| {
            if i < leading_zeros {
                0.0
            } else {
                (2.0 * std::f64::consts::PI * freq * (i - leading_zeros) as f64 / f64::from(RATE)
                    + if leading_zeros == 0 {
                        0.0
                    } else {
                        std::f64::consts::FRAC_PI_2
                    })
                .sin()
                    * 12_000.0
            }
        })
        .collect()
}

fn positive_crossings(samples: &[f64]) -> usize {
    samples
        .windows(2)
        .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
        .count()
}

fn first_nonzero(samples: &[f64]) -> usize {
    samples.iter().position(|v| *v != 0.0).unwrap_or(usize::MAX)
}

fn assert_tone(samples: &[f64], freq440: bool, leading_zeros: usize) {
    let crossings = positive_crossings(samples);
    if freq440 {
        assert!(
            (42..=46).contains(&crossings),
            "440 Hz crossings={crossings}"
        );
    } else {
        assert!(
            (95..=100).contains(&crossings),
            "997 Hz crossings={crossings}"
        );
    }
    assert_eq!(
        first_nonzero(samples),
        if leading_zeros == 0 { 1 } else { leading_zeros }
    );
}

fn avi_spec(reverse_audio: bool) -> AviSpec {
    let audio440 = pcm_s16le(&sine(440.0, 0));
    let audio997 = pcm_s16le(&sine(997.0, 128));
    let (first, second) = if reverse_audio {
        (audio997, audio440)
    } else {
        (audio440, audio997)
    };
    AviSpec {
        width: 4,
        height: 4,
        usec_per_frame: 100_000,
        total_frames: None,
        streams: vec![
            AviStreamSpec::video(4, 4, 10),
            AviStreamSpec::pcm_audio(1, RATE),
            AviStreamSpec::pcm_audio(1, RATE),
        ],
        packets: vec![
            MoviPacket::video_frame(0, vec![7; 4 * 4 * 3]),
            MoviPacket::audio(1, first),
            MoviPacket::audio(2, second),
        ],
    }
}

fn avi_multitrack(reverse_audio: bool) -> Vec<u8> {
    write_avi(&avi_spec(reverse_audio))
}

fn mp4_sound_track(track_id: u32, freq: f64, leading_zeros: usize) -> Mp4TrackSpec {
    let pcm = pcm_s16le(&sine(freq, leading_zeros));
    Mp4TrackSpec {
        track_id,
        handler: *b"soun",
        timescale: RATE,
        duration: FRAMES as u64,
        language: mp4_language(b"und"),
        entry: Mp4EntrySpec::Sound {
            codec: *b"sowt",
            channels: 1,
            bits: 16,
            rate: RATE,
            version: 0,
            lpcm_flags: 0,
            pcmc: None,
        },
        table: Mp4TableSpec::uniform(pcm, FRAMES as u32, 2, 1),
        extra_trak_boxes: vec![],
    }
}

fn mp4_video_track() -> Mp4TrackSpec {
    Mp4TrackSpec {
        track_id: 10,
        handler: *b"vide",
        timescale: 10,
        duration: 1,
        language: mp4_language(b"und"),
        entry: Mp4EntrySpec::Video {
            codec: *b"avc1",
            width: 4,
            height: 4,
        },
        table: Mp4TableSpec::uniform(vec![0xAB; 4], 1, 4, 1),
        extra_trak_boxes: vec![],
    }
}

fn mp4_multitrack(reverse_audio: bool) -> Vec<u8> {
    let one = mp4_sound_track(20, 440.0, 0);
    let two = mp4_sound_track(30, 997.0, 128);
    let (first, second) = if reverse_audio {
        (two, one)
    } else {
        (one, two)
    };
    write_mp4(&Mp4Spec {
        major_brand: *b"isom",
        compatible_brands: vec![*b"isom", *b"mp41"],
        movie_timescale: 1000,
        tracks: vec![mp4_video_track(), first, second],
        extra_top_boxes: vec![],
    })
}

fn decode(bytes: &[u8], audio_stream: Option<u32>) -> Result<IngestResult, MediaError> {
    let request = DecodeRequest {
        audio_stream,
        ..DecodeRequest::default()
    };
    DecoderRegistry::ruviform().decode(bytes, &request)
}

fn assert_selected_audio(result: &IngestResult, index: u32, freq440: bool, leading: usize) {
    let audio = result.audio.as_ref().expect("selected audio");
    assert_tone(&audio.samples, freq440, leading);
    let selected = result
        .provenance
        .streams
        .iter()
        .find(|s| s.kind == "audio" && s.decoded)
        .expect("decoded stream provenance");
    assert_eq!(selected.stream, Some(index));
    assert!(selected.requested && selected.selected);
    assert_eq!(selected.skip_reason, None);
    for stream in result
        .provenance
        .streams
        .iter()
        .filter(|s| s.kind == "audio" && s.stream != Some(index))
    {
        assert!(!stream.requested && !stream.selected && !stream.decoded);
        assert!(stream.skip_reason.is_some());
    }
}

#[test]
fn default_selection_marks_policy_choice_without_marking_it_requested() {
    let bytes = avi_multitrack(false);
    let result = decode(&bytes, None).expect("default selection");
    let audio = result
        .provenance
        .streams
        .iter()
        .find(|s| s.kind == "audio" && s.decoded)
        .expect("default decoded audio");
    assert_eq!(audio.stream, Some(1));
    assert!(!audio.requested && audio.selected);
    let video = result
        .provenance
        .streams
        .iter()
        .find(|s| s.kind == "video" && s.decoded)
        .expect("default decoded video");
    assert_eq!(video.stream, Some(0));
    assert!(!video.requested && video.selected);
}

#[test]
fn avi_selects_audio_by_container_position() {
    let bytes = avi_multitrack(false);
    assert_selected_audio(&decode(&bytes, Some(1)).unwrap(), 1, true, 0);
    assert_selected_audio(&decode(&bytes, Some(2)).unwrap(), 2, false, 128);
}

#[test]
fn mp4_selects_audio_by_container_position_not_track_id() {
    let bytes = mp4_multitrack(false);
    assert_selected_audio(&decode(&bytes, Some(1)).unwrap(), 1, true, 0);
    assert_selected_audio(&decode(&bytes, Some(2)).unwrap(), 2, false, 128);
}

#[test]
fn aac_mp4_selection_uses_position_and_preserves_each_track_layout() {
    let bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/aac_lc_two_tracks.mp4"),
    )
    .unwrap();
    for (index, rate) in [(0, 48_000), (1, 44_100)] {
        let result = decode(&bytes, Some(index)).expect("AAC selection decodes");
        let audio = result.audio.expect("AAC audio");
        assert_eq!(audio.sample_rate, rate);
        assert_eq!(audio.channels, 1);
        let selected = result
            .provenance
            .streams
            .iter()
            .find(|s| s.kind == "audio" && s.decoded)
            .expect("decoded AAC provenance");
        assert_eq!(selected.stream, Some(index));
        assert!(selected.requested && selected.selected);
    }
}

#[test]
fn container_order_reversal_changes_the_meaning_of_each_position() {
    for bytes in [avi_multitrack(true), mp4_multitrack(true)] {
        assert_selected_audio(&decode(&bytes, Some(1)).unwrap(), 1, false, 128);
        assert_selected_audio(&decode(&bytes, Some(2)).unwrap(), 2, true, 0);
    }
}

#[test]
fn unsupported_explicit_stream_keeps_timing_and_never_falls_back() {
    let mut spec = avi_spec(false);
    spec.streams[2].format[..2].copy_from_slice(&0x55u16.to_le_bytes());
    let bytes = write_avi(&spec);
    assert_selected_audio(&decode(&bytes, Some(1)).unwrap(), 1, true, 0);
    let result = decode(&bytes, Some(2)).expect("partial ingest result");
    assert!(result.audio.is_none());
    assert!(!result.av_timing.is_empty());
    assert!(!result.streams.is_empty());
    let stream2 = result
        .provenance
        .streams
        .iter()
        .find(|s| s.stream == Some(2) && s.kind == "audio")
        .expect("stream 2 provenance");
    assert!(stream2.requested && stream2.selected && !stream2.decoded);
    assert!(stream2.unavailable.is_some());
    let stream1 = result
        .provenance
        .streams
        .iter()
        .find(|s| s.stream == Some(1) && s.kind == "audio")
        .expect("stream 1 provenance");
    assert!(!stream1.requested && !stream1.selected && !stream1.decoded);
    assert!(
        result
            .integrity
            .iter()
            .any(|o| o.kind == "decode_unavailable" && o.detail["track_index"] == 2)
    );
}

#[test]
fn unsupported_explicit_mp4_stream_keeps_timing_and_never_falls_back() {
    let mut unsupported = mp4_sound_track(30, 997.0, 128);
    unsupported.entry = Mp4EntrySpec::Sound {
        codec: *b"mp4a",
        channels: 1,
        bits: 16,
        rate: RATE,
        version: 0,
        lpcm_flags: 0,
        pcmc: None,
    };
    let bytes = write_mp4(&Mp4Spec {
        major_brand: *b"isom",
        compatible_brands: vec![*b"isom", *b"mp41"],
        movie_timescale: 1000,
        tracks: vec![
            mp4_video_track(),
            mp4_sound_track(20, 440.0, 0),
            unsupported,
        ],
        extra_top_boxes: vec![],
    });
    assert_selected_audio(&decode(&bytes, Some(1)).unwrap(), 1, true, 0);
    let result = decode(&bytes, Some(2)).expect("partial ingest result");
    assert!(result.audio.is_none());
    assert!(!result.av_timing.is_empty());
    assert!(result.mp4.is_some());
    let stream2 = result
        .provenance
        .streams
        .iter()
        .find(|s| s.stream == Some(2) && s.kind == "audio")
        .expect("stream 2 provenance");
    assert!(stream2.requested && stream2.selected && !stream2.decoded);
    assert!(stream2.unavailable.is_some());
    let stream1 = result
        .provenance
        .streams
        .iter()
        .find(|s| s.stream == Some(1) && s.kind == "audio")
        .expect("stream 1 provenance");
    assert!(!stream1.requested && !stream1.selected && !stream1.decoded);
    assert!(
        result
            .integrity
            .iter()
            .any(|o| o.kind == "decode_unavailable" && o.detail["track_index"] == 2)
    );
}

fn avi_two_video_multitrack() -> Vec<u8> {
    write_avi(&AviSpec {
        width: 4,
        height: 4,
        usec_per_frame: 100_000,
        total_frames: None,
        streams: vec![
            AviStreamSpec::video(4, 4, 10),
            AviStreamSpec::pcm_audio(1, RATE),
            AviStreamSpec::video(8, 4, 10),
        ],
        packets: vec![
            MoviPacket::video_frame(0, vec![7; 4 * 4 * 3]),
            MoviPacket::audio(1, pcm_s16le(&sine(440.0, 0))),
            MoviPacket::video_frame(2, vec![200; 8 * 4 * 3]),
        ],
    })
}

fn decode_with_video(
    bytes: &[u8],
    audio_stream: Option<u32>,
    video_stream: Option<u32>,
) -> Result<IngestResult, MediaError> {
    let request = DecodeRequest {
        audio_stream,
        video_stream,
        ..DecodeRequest::default()
    };
    DecoderRegistry::ruviform().decode(bytes, &request)
}

#[test]
fn avi_selects_video_by_container_position() {
    let bytes = avi_two_video_multitrack();
    for (index, width) in [(0, 4), (2, 8)] {
        let result = decode_with_video(&bytes, None, Some(index)).expect("video selection");
        assert_eq!(result.video.as_ref().expect("video facts").width, width);
        let VideoFeatureArtifact::Decoded(features) =
            result.video_features.as_ref().expect("video features")
        else {
            panic!("expected decoded video features")
        };
        assert_eq!(features.stream, index);
        assert_eq!(features.width, width);
        let selected = result
            .provenance
            .streams
            .iter()
            .find(|s| s.kind == "video" && s.stream == Some(index))
            .expect("selected video provenance");
        assert!(selected.requested && selected.selected && selected.decoded);
        let other = result
            .provenance
            .streams
            .iter()
            .find(|s| s.kind == "video" && s.stream != Some(index))
            .expect("unselected video provenance");
        assert!(!other.requested && !other.selected && !other.decoded);
        assert!(other.skip_reason.is_some());
    }
}

#[test]
fn unsupported_explicit_video_keeps_timing_and_never_falls_back() {
    let mut spec = AviSpec {
        width: 4,
        height: 4,
        usec_per_frame: 100_000,
        total_frames: None,
        streams: vec![
            AviStreamSpec::video(4, 4, 10),
            AviStreamSpec::pcm_audio(1, RATE),
            AviStreamSpec::video(8, 4, 10),
        ],
        packets: vec![
            MoviPacket::video_frame(0, vec![7; 4 * 4 * 3]),
            MoviPacket::audio(1, pcm_s16le(&sine(440.0, 0))),
            MoviPacket::video_frame(2, vec![200; 8 * 4 * 3]),
        ],
    };
    spec.streams[2].format[16..20].copy_from_slice(b"MJPG");
    let bytes = write_avi(&spec);
    let result = decode_with_video(&bytes, None, Some(2)).expect("partial ingest result");
    assert!(!result.av_timing.is_empty());
    let VideoFeatureArtifact::Unavailable { stream, .. } = result
        .video_features
        .as_ref()
        .expect("video unavailability")
    else {
        panic!("expected unavailable video features")
    };
    assert_eq!(*stream, 2);
    let selected = result
        .provenance
        .streams
        .iter()
        .find(|s| s.kind == "video" && s.stream == Some(2))
        .expect("selected video provenance");
    assert!(selected.requested && selected.selected && !selected.decoded);
    assert!(selected.skip_reason.is_some());
    let first = result
        .provenance
        .streams
        .iter()
        .find(|s| s.kind == "video" && s.stream == Some(0))
        .expect("unselected video provenance");
    assert!(!first.requested && !first.selected && !first.decoded);
}

#[test]
fn mp4_video_pin_is_recorded_without_decoding_or_substitution() {
    let mut second_video = mp4_video_track();
    second_video.track_id = 11;
    let bytes = write_mp4(&Mp4Spec {
        major_brand: *b"isom",
        compatible_brands: vec![*b"isom", *b"mp41"],
        movie_timescale: 1000,
        tracks: vec![
            mp4_video_track(),
            mp4_sound_track(20, 440.0, 0),
            mp4_sound_track(30, 997.0, 128),
            second_video,
        ],
        extra_top_boxes: vec![],
    });
    let result = decode_with_video(&bytes, Some(1), Some(3)).expect("partial ingest result");
    assert!(result.audio.is_some());
    let selected = result
        .provenance
        .streams
        .iter()
        .find(|s| s.kind == "video" && s.stream == Some(3))
        .expect("selected video provenance");
    assert!(selected.requested && selected.selected && !selected.decoded);
    let first = result
        .provenance
        .streams
        .iter()
        .find(|s| s.kind == "video" && s.stream == Some(0))
        .expect("unselected video provenance");
    assert!(!first.requested && !first.selected && !first.decoded);
}

#[test]
fn wrong_kind_or_nonexistent_video_selection_fails_without_fallback() {
    let bytes = avi_multitrack(false);
    for (index, expected) in [(1, "not video"), (99, "does not exist")] {
        let err = match decode_with_video(&bytes, None, Some(index)) {
            Ok(_) => panic!("invalid video selection unexpectedly decoded"),
            Err(err) => err,
        };
        assert!(
            matches!(err, MediaError::InputUnavailable { .. }),
            "unexpected error: {err}"
        );
        let text = err.to_string();
        assert!(text.contains(&format!("index {index}")), "{text}");
        assert!(text.contains(expected), "{text}");
    }
}

#[test]
fn wrong_kind_or_nonexistent_audio_selection_fails_without_fallback() {
    let bytes = avi_multitrack(false);
    for (index, expected) in [(0, "not audio"), (99, "does not exist")] {
        let err = match decode(&bytes, Some(index)) {
            Ok(_) => panic!("invalid selection unexpectedly decoded"),
            Err(err) => err,
        };
        assert!(
            matches!(err, MediaError::InputUnavailable { .. }),
            "unexpected error: {err}"
        );
        let text = err.to_string();
        assert!(text.contains(&format!("index {index}")), "{text}");
        assert!(text.contains(expected), "{text}");
    }
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = al_testkit::temp::test_tmp_root()
        .join(format!("al-multitrack-{tag}-{}", al_core::JobId::new()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_fixture(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn selection_config(pairs: &[(&InputId, u32)]) -> serde_json::Value {
    let mut streams = serde_json::Map::new();
    for (id, index) in pairs {
        streams.insert(id.to_string(), serde_json::json!({"audio": index}));
    }
    serde_json::json!({"ingest": {"streams": serde_json::Value::Object(streams)}})
}

fn run_ingest(
    job_dir: &Path,
    inputs: Vec<JobInput>,
    config: serde_json::Value,
) -> Result<(StageRunner, JobDefinition, Manifest), al_job::stage::StageError> {
    let runner = StageRunner::new(job_dir);
    let def = JobDefinition::create(inputs, config, vec![StageKind::Ingest]).unwrap();
    let mut stages: Vec<Box<dyn Stage>> = vec![Box::new(IngestStage::new())];
    runner
        .run(&def, &mut stages)
        .map(|manifest| (runner, def, manifest))
}

fn artifact_for_input<'a>(
    manifest: &'a Manifest,
    input_id: &InputId,
    role: &str,
) -> &'a ArtifactRecord {
    let declared = manifest.input_artifact(input_id).expect("declared input");
    manifest
        .artifacts
        .iter()
        .find(|a| a.role == role && a.inputs.contains(&declared))
        .unwrap_or_else(|| panic!("{role} artifact for {input_id}"))
}

fn read_f64le(path: &Path) -> Vec<f64> {
    let bytes = std::fs::read(path).unwrap();
    bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|b| f64::from_le_bytes(*b))
        .collect()
}

fn ingest_same_file_twice(container: &str, bytes: &[u8]) {
    let dir = temp_dir(container);
    let fixture = write_fixture(&dir, &format!("capture.{container}"), bytes);
    let first = input(InputRole::CaptureBug, &fixture);
    let second = input(InputRole::CaptureReference, &fixture);
    let ids = [first.input_id.clone(), second.input_id.clone()];
    let config = selection_config(&[(&ids[0], 1), (&ids[1], 2)]);
    let job_dir = temp_dir(&format!("job-{container}"));
    let (runner, _def, manifest) =
        run_ingest(job_dir.as_path(), vec![first, second], config).unwrap();
    assert_eq!(
        manifest.stage(StageKind::Ingest).unwrap().status,
        StageStatus::Completed
    );

    let mut declared_lineage = Vec::new();
    for (input_id, index, freq440, leading) in
        [(&ids[0], 1u32, true, 0usize), (&ids[1], 2, false, 128)]
    {
        let pcm_record = artifact_for_input(&manifest, input_id, "decoded_pcm");
        declared_lineage.push(pcm_record.inputs[0].clone());
        let samples = read_f64le(&runner.job_dir(&manifest.job_id).join(&pcm_record.path));
        assert_tone(&samples, freq440, leading);
        assert_eq!(
            pcm_record.params["decoder"]["request"]["audio_stream"],
            index
        );

        let meta_record = artifact_for_input(&manifest, input_id, "ingest_metadata");
        let meta_path = runner.job_dir(&manifest.job_id).join(&meta_record.path);
        let meta: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(meta_path).unwrap()).unwrap();
        assert_eq!(meta["decoder"]["request"]["audio_stream"], index);
        let selected = meta["decoder"]["streams"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["kind"] == "audio" && s["decoded"] == true)
            .expect("decoded audio provenance");
        assert_eq!(selected["stream"], index);
        assert_eq!(selected["requested"], true);
        assert_eq!(selected["selected"], true);
    }
    assert_ne!(declared_lineage[0], declared_lineage[1]);

    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&job_dir).ok();
}

#[test]
fn ingest_streams_keys_pin_same_file_inputs_independently() {
    ingest_same_file_twice("avi", &avi_multitrack(false));
    ingest_same_file_twice("mp4", &mp4_multitrack(false));
}

#[test]
fn stage_video_selection_is_read_from_ingest_streams() {
    let dir = temp_dir("video-selection");
    let fixture = write_fixture(&dir, "capture.avi", &avi_two_video_multitrack());
    let job_input = input(InputRole::CaptureBug, &fixture);
    let input_id = job_input.input_id.clone();
    let config = serde_json::json!({
        "ingest": {"streams": {input_id.to_string(): {"video": 2}}}
    });
    let job_dir = temp_dir("video-selection-job");
    let (runner, _def, manifest) = run_ingest(&job_dir, vec![job_input], config).unwrap();
    let record = artifact_for_input(&manifest, &input_id, "video_features");
    let path = runner.job_dir(&manifest.job_id).join(&record.path);
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(report["features"]["status"], "decoded");
    assert_eq!(report["features"]["stream"], 2);
    assert_eq!(record.params["decoder"]["request"]["video_stream"], 2);
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&job_dir).ok();
}

#[test]
fn invalid_stream_selection_config_is_rejected_before_publication() {
    let dir = temp_dir("invalid-config");
    let fixture = write_fixture(&dir, "capture.avi", &avi_multitrack(false));
    let job_input = input(InputRole::CaptureBug, &fixture);
    let valid_id = job_input.input_id.to_string();
    let unknown_id = InputId::new().to_string();
    for streams in [
        serde_json::json!({"not-an-input-id": {"audio": 1}}),
        serde_json::json!({unknown_id: {"audio": 1}}),
        serde_json::json!({valid_id.clone(): {"audio": "1"}}),
        serde_json::json!({valid_id.clone(): {"audio": null}}),
        serde_json::json!({valid_id.clone(): {"audio": -1}}),
        serde_json::json!({valid_id.clone(): {"audio": 1.5}}),
        serde_json::json!({valid_id.clone(): {"video": "0"}}),
        serde_json::json!({valid_id.clone(): {"subtitle": 1}}),
    ] {
        let job_dir = temp_dir("invalid-job");
        let config = serde_json::json!({"ingest": {"streams": streams}});
        let err = match run_ingest(&job_dir, vec![job_input.clone()], config) {
            Ok(_) => panic!("invalid selection config unexpectedly ran"),
            Err(err) => err,
        };
        assert!(err.message.contains("ingest.streams"), "{}", err.message);
        let job_root = std::fs::read_dir(&job_dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| p.is_dir())
            .expect("job directory");
        assert!(
            !job_root.join("inputs").exists(),
            "selection validation published input artifacts"
        );
        std::fs::remove_dir_all(&job_dir).ok();
    }

    let job_dir = temp_dir("invalid-ingest-job");
    let err = match run_ingest(
        &job_dir,
        vec![job_input.clone()],
        serde_json::json!({"ingest": []}),
    ) {
        Ok(_) => panic!("non-object ingest config unexpectedly ran"),
        Err(err) => err,
    };
    assert!(err.message.contains("invalid ingest"), "{}", err.message);
    std::fs::remove_dir_all(&job_dir).ok();
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn stage_selection_error_contains_input_id_and_index() {
    let dir = temp_dir("selection-error");
    let fixture = write_fixture(&dir, "capture.avi", &avi_multitrack(false));
    let job_input = input(InputRole::CaptureBug, &fixture);
    let input_id = job_input.input_id.clone();
    let config = selection_config(&[(&input_id, 0)]);
    let job_dir = temp_dir("selection-error-job");
    let err = match run_ingest(&job_dir, vec![job_input], config) {
        Ok(_) => panic!("wrong-kind selection unexpectedly ran"),
        Err(err) => err,
    };
    assert!(
        err.message.contains(&input_id.to_string()),
        "{}",
        err.message
    );
    assert!(err.message.contains("index 0"), "{}", err.message);
    assert!(err.message.contains("not audio"), "{}", err.message);
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&job_dir).ok();
}

#[test]
fn resume_reuses_only_the_recorded_selection_config() {
    let dir = temp_dir("resume-selection");
    let fixture = write_fixture(&dir, "capture.avi", &avi_multitrack(false));
    let job_input = input(InputRole::CaptureBug, &fixture);
    let input_id = job_input.input_id.clone();
    let config = selection_config(&[(&input_id, 2)]);
    let job_dir = temp_dir("resume-selection-job");
    let (runner, def, _manifest) = run_ingest(&job_dir, vec![job_input], config).unwrap();
    let mut stages: Vec<Box<dyn Stage>> = vec![Box::new(IngestStage::new())];
    runner.resume(&def, &mut stages).unwrap();

    let mut altered = def.clone();
    altered.config = selection_config(&[(&input_id, 1)]);
    let err = runner.resume(&altered, &mut stages).unwrap_err();
    assert!(err.message.contains("config differs"), "{}", err.message);
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&job_dir).ok();
}

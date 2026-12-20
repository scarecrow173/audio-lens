//! MP4 (ISO-BMFF) ingest tests: synthetic fixtures through `decode_mp4`
//! and the real ingest stage, covering sample-table timing recovery,
//! PCM extraction, the partial-ingest contract, and explicit failures.

use std::path::{Path, PathBuf};

use al_core::{InputRole, StageKind, StageStatus};
use al_job::job::{JobDefinition, input};
use al_job::runner::StageRunner;
use al_job::stage::Stage;
use al_media::{
    IngestStage, MediaError, MediaFormat, SampleFormat, TimestampOrigin, decode_mp4, detect_format,
};
use al_testkit::mp4::{
    Mp4EntrySpec, Mp4SampleTableEmission, Mp4Spec, Mp4TableSpec, Mp4TrackSpec, mp4_language,
    write_mp4, write_mp4_with_entries_and_tables,
};

fn temp_dir(tag: &str) -> PathBuf {
    let dir =
        al_testkit::temp::test_tmp_root().join(format!("al-mp4-{tag}-{}", al_core::JobId::new()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_fixture(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn sound_entry(codec: [u8; 4], channels: u16, bits: u16, rate: u32) -> Mp4EntrySpec {
    Mp4EntrySpec::Sound {
        codec,
        channels,
        bits,
        rate,
        version: 0,
        lpcm_flags: 0,
        pcmc: None,
    }
}

/// A `soun` PCM track spec with one chunk of `pcm` bytes.
fn soun_pcm_track(
    track_id: u32,
    codec: [u8; 4],
    channels: u16,
    rate: u32,
    pcm: &[u8],
) -> Mp4TrackSpec {
    let frames = pcm.len() as u32 / u32::from(channels * 2).max(1);
    Mp4TrackSpec {
        track_id,
        handler: *b"soun",
        timescale: rate,
        duration: u64::from(frames),
        language: mp4_language(b"und"),
        entry: sound_entry(codec, channels, 16, rate),
        table: Mp4TableSpec::uniform(pcm.to_vec(), frames, u32::from(channels) * 2, 1),
        extra_trak_boxes: vec![],
    }
}

/// A `vide` track spec with `n` constant-delta samples.
fn vide_track(track_id: u32, codec: [u8; 4], timescale: u32, n: u32, delta: u32) -> Mp4TrackSpec {
    Mp4TrackSpec {
        track_id,
        handler: *b"vide",
        timescale,
        duration: u64::from(n * delta),
        language: mp4_language(b"und"),
        entry: Mp4EntrySpec::Video {
            codec,
            width: 320,
            height: 240,
        },
        table: Mp4TableSpec {
            stts: vec![(n, delta)],
            ctts: None,
            stss: None,
            stsc: vec![(1, n, 1)],
            chunks: vec![vec![0xAB; n as usize * 4]],
            sample_sizes: vec![4; n as usize],
        },
        extra_trak_boxes: vec![],
    }
}

fn base_spec(tracks: Vec<Mp4TrackSpec>) -> Mp4Spec {
    Mp4Spec {
        major_brand: *b"isom",
        compatible_brands: vec![*b"isom", *b"mp41"],
        movie_timescale: 1000,
        tracks,
        extra_top_boxes: vec![],
    }
}

fn s16le_bytes(samples: &[i16]) -> Vec<u8> {
    samples.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn s16_samples(samples: &[i16]) -> Vec<f64> {
    samples.iter().map(|&v| f64::from(v)).collect()
}

struct ExpectedObservation {
    track_index: u64,
    kind: &'static str,
    reason: &'static str,
}

fn assert_integrity_oracle(media: &al_media::Mp4Media, expected: &[ExpectedObservation]) {
    assert_eq!(media.integrity.len(), expected.len());
    for (actual, expected) in media.integrity.iter().zip(expected) {
        assert_eq!(actual.kind, "decode_unavailable");
        assert_eq!(
            actual.detail["track_index"].as_u64(),
            Some(expected.track_index)
        );
        assert_eq!(actual.detail["handler"].as_str(), Some("soun"));
        assert_eq!(actual.detail["kind"].as_str(), Some(expected.kind));
        assert!(
            actual.detail["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains(expected.reason)),
            "unexpected reason: {}",
            actual.detail["reason"]
        );
    }
}

fn assert_decoded_s16le(
    media: &al_media::Mp4Media,
    stream: u32,
    samples: &[i16],
    channels: u16,
    rate: u32,
) {
    assert_eq!(media.audio_stream, Some(stream));
    let audio = media.audio.as_ref().expect("selected PCM audio");
    assert_eq!(audio.codec, "pcm_s16le");
    assert_eq!(audio.sample_format, SampleFormat::PcmS16);
    assert_eq!(audio.channels, channels);
    assert_eq!(audio.sample_rate, rate);
    assert_eq!(audio.bits_per_sample, 16);
    assert_eq!(audio.samples, s16_samples(samples));
}

#[test]
fn first_pcm_selection_uses_later_description_and_fixes_first_decoded_track() {
    let primary_values = [1000, -1000];
    let secondary_values = [2000, -2000];
    let primary_pcm = s16le_bytes(&primary_values);
    let secondary_pcm = s16le_bytes(&secondary_values);
    let mut primary = soun_pcm_track(1, *b"mp4a", 1, 48000, &primary_pcm);
    primary.table.stsc = vec![(1, 2, 2)];
    let secondary = soun_pcm_track(2, *b"sowt", 1, 48000, &secondary_pcm);
    let entries_by_track = vec![
        vec![
            sound_entry(*b"mp4a", 1, 16, 48000),
            sound_entry(*b"sowt", 1, 16, 48000),
        ],
        vec![sound_entry(*b"sowt", 1, 16, 48000)],
    ];
    let bytes = write_mp4_with_entries_and_tables(
        &base_spec(vec![primary, secondary]),
        Some(&entries_by_track),
        None,
    );

    let media = decode_mp4(&bytes).unwrap();
    assert_eq!(media.facts.tracks[0].codec.as_deref(), Some("mp4a"));
    assert_eq!(media.pcm_tracks, vec![0, 1]);
    assert_decoded_s16le(&media, 0, &primary_values, 1, 48000);
    assert_integrity_oracle(
        &media,
        &[ExpectedObservation {
            track_index: 1,
            kind: "capability",
            reason: "secondary soun track; first PCM-decodable track already selected",
        }],
    );
}

#[test]
fn third_pcm_description_is_selected_after_two_compressed_entries() {
    let primary_values = [6000, -6000];
    let secondary_values = [7000, -7000];
    let primary_pcm = s16le_bytes(&primary_values);
    let secondary_pcm = s16le_bytes(&secondary_values);
    let mut primary = soun_pcm_track(1, *b"mp4a", 1, 48000, &primary_pcm);
    primary.table.stsc = vec![(1, 2, 3)];
    let secondary = soun_pcm_track(2, *b"sowt", 1, 48000, &secondary_pcm);
    let entries_by_track = vec![
        vec![
            sound_entry(*b"mp4a", 1, 16, 48000),
            sound_entry(*b"ulaw", 1, 16, 48000),
            sound_entry(*b"sowt", 1, 16, 48000),
        ],
        vec![sound_entry(*b"sowt", 1, 16, 48000)],
    ];
    let bytes = write_mp4_with_entries_and_tables(
        &base_spec(vec![primary, secondary]),
        Some(&entries_by_track),
        None,
    );

    let media = decode_mp4(&bytes).unwrap();
    assert_eq!(media.facts.tracks[0].codec.as_deref(), Some("mp4a"));
    assert_eq!(media.pcm_tracks, vec![0, 1]);
    assert_decoded_s16le(&media, 0, &primary_values, 1, 48000);
    assert_integrity_oracle(
        &media,
        &[ExpectedObservation {
            track_index: 1,
            kind: "capability",
            reason: "secondary soun track; first PCM-decodable track already selected",
        }],
    );
}

#[test]
fn unsupported_first_pcm_description_is_not_replaced_inside_the_track() {
    let valid_values = [3000, -3000];
    let valid_pcm = s16le_bytes(&valid_values);
    let mut unsupported = soun_pcm_track(1, *b"sowt", 1, 48000, &[0; 4]);
    unsupported.entry = sound_entry(*b"sowt", 1, 12, 48000);
    let valid = soun_pcm_track(2, *b"sowt", 1, 48000, &valid_pcm);
    let entries_by_track = vec![
        vec![
            sound_entry(*b"sowt", 1, 12, 48000),
            sound_entry(*b"sowt", 1, 16, 48000),
        ],
        vec![sound_entry(*b"sowt", 1, 16, 48000)],
    ];
    let bytes = write_mp4_with_entries_and_tables(
        &base_spec(vec![unsupported, valid]),
        Some(&entries_by_track),
        None,
    );

    let media = decode_mp4(&bytes).unwrap();
    assert_eq!(media.pcm_tracks, vec![1]);
    assert_decoded_s16le(&media, 1, &valid_values, 1, 48000);
    assert_integrity_oracle(
        &media,
        &[ExpectedObservation {
            track_index: 0,
            kind: "capability",
            reason: "unsupported PCM width 12-bit float=false",
        }],
    );
}

#[test]
fn mid_sample_failure_allows_selection_of_a_later_pcm_track() {
    let valid_values = [4000, -4000];
    let valid_pcm = s16le_bytes(&valid_values);
    let mut truncated = soun_pcm_track(1, *b"sowt", 1, 48000, &[0; 2]);
    truncated.table = Mp4TableSpec::uniform(vec![0], 1, 1, 1);
    let valid = soun_pcm_track(2, *b"sowt", 1, 48000, &valid_pcm);
    let media = decode_mp4(&write_mp4(&base_spec(vec![truncated, valid]))).unwrap();

    assert_decoded_s16le(&media, 1, &valid_values, 1, 48000);
    assert_integrity_oracle(
        &media,
        &[ExpectedObservation {
            track_index: 0,
            kind: "malformed",
            reason: "PCM sample data ends mid-sample",
        }],
    );
}

#[test]
fn empty_valid_pcm_stream_fixes_selection_before_later_pcm_tracks() {
    let later_values = [5000, -5000];
    let later_pcm = s16le_bytes(&later_values);
    let mut empty = soun_pcm_track(1, *b"sowt", 1, 48000, &[]);
    empty.table.stts.clear();
    empty.table.stsc.clear();
    empty.table.chunks.clear();
    let later = soun_pcm_track(2, *b"sowt", 1, 48000, &later_pcm);
    let media = decode_mp4(&write_mp4(&base_spec(vec![empty, later]))).unwrap();

    assert_decoded_s16le(&media, 0, &[], 1, 48000);
    assert_integrity_oracle(
        &media,
        &[ExpectedObservation {
            track_index: 1,
            kind: "capability",
            reason: "secondary soun track; first PCM-decodable track already selected",
        }],
    );
}

#[test]
fn compressed_only_sound_track_is_capability_observation_without_audio() {
    let compressed = soun_pcm_track(1, *b"mp4a", 1, 48000, &[0; 4]);
    let media = decode_mp4(&write_mp4(&base_spec(vec![compressed]))).unwrap();

    assert!(media.pcm_tracks.is_empty());
    assert_eq!(media.audio_stream, None);
    assert!(media.audio.is_none());
    assert_integrity_oracle(
        &media,
        &[ExpectedObservation {
            track_index: 0,
            kind: "capability",
            reason: "compressed or unsupported audio codec is not decoded",
        }],
    );
}

#[test]
fn pcm_without_sample_table_is_observation_then_later_track_is_selected() {
    let valid_values = [6000, -6000];
    let valid_pcm = s16le_bytes(&valid_values);
    let missing = soun_pcm_track(1, *b"sowt", 1, 48000, &[0; 4]);
    let valid = soun_pcm_track(2, *b"sowt", 1, 48000, &valid_pcm);
    let emission = [
        Mp4SampleTableEmission::OmitAll,
        Mp4SampleTableEmission::Complete,
    ];
    let media = decode_mp4(&write_mp4_with_entries_and_tables(
        &base_spec(vec![missing, valid]),
        None,
        Some(&emission),
    ))
    .unwrap();

    assert_decoded_s16le(&media, 1, &valid_values, 1, 48000);
    assert_integrity_oracle(
        &media,
        &[ExpectedObservation {
            track_index: 0,
            kind: "capability",
            reason: "PCM sample entry has no sample table",
        }],
    );
}

#[test]
fn incomplete_sample_table_is_structural_error_not_track_fallback() {
    let valid_values = [7000, -7000];
    let valid_pcm = s16le_bytes(&valid_values);
    let incomplete = soun_pcm_track(1, *b"sowt", 1, 48000, &[0; 4]);
    let valid = soun_pcm_track(2, *b"sowt", 1, 48000, &valid_pcm);
    let emission = [
        Mp4SampleTableEmission::OmitSampleSizes,
        Mp4SampleTableEmission::Complete,
    ];
    let error = decode_mp4(&write_mp4_with_entries_and_tables(
        &base_spec(vec![incomplete, valid]),
        None,
        Some(&emission),
    ))
    .unwrap_err();

    assert!(matches!(error, MediaError::Malformed { .. }));
    assert!(
        error
            .to_string()
            .contains("incomplete sample table (stts/stsz/stsc/stco must appear together)")
    );
}

#[test]
fn nondecoded_tracks_validate_chunk_mapping_in_direct_and_registry_probe() {
    use al_media::decoder::{MediaDecoder, NativeDecoder};
    for codec in [*b"avc1", *b"jpeg"] {
        for stsc in [
            vec![(2, 2, 1)],
            vec![(1, 1, 1)],
            vec![(1, 2, 0)],
            vec![(1, 2, 2)],
            vec![(1, 0, 1)],
        ] {
            let mut track = vide_track(1, codec, 1000, 2, 40);
            track.table.stsc = stsc;
            let bytes = write_mp4(&base_spec(vec![track]));
            assert!(matches!(
                decode_mp4(&bytes),
                Err(MediaError::Malformed { .. })
            ));
            assert!(matches!(
                NativeDecoder.probe(&bytes),
                Err(MediaError::Malformed { .. })
            ));
        }
    }
}

#[test]
fn empty_complete_sample_table_remains_valid() {
    use al_media::decoder::{MediaDecoder, NativeDecoder};
    let mut track = vide_track(1, *b"avc1", 1000, 0, 40);
    track.table.stts.clear();
    track.table.stsc.clear();
    track.table.chunks.clear();
    let bytes = write_mp4(&base_spec(vec![track]));
    assert!(decode_mp4(&bytes).is_ok());
    assert!(NativeDecoder.probe(&bytes).is_ok());
}

#[test]
fn excessive_mapped_bytes_are_structural_for_all_codecs() {
    use al_media::decoder::{MediaDecoder, NativeDecoder};
    for codec in [*b"sowt", *b"mp4a"] {
        let mut track = soun_pcm_track(1, codec, 1, 48000, &[0; 4]);
        track.table = Mp4TableSpec {
            stts: vec![(2, 1)],
            ctts: None,
            stss: None,
            stsc: vec![(1, 1, 1)],
            chunks: vec![vec![0; 2000]; 2],
            sample_sizes: vec![4000; 2],
        };
        let mut bytes = write_mp4(&base_spec(vec![track]));
        let at = bytes.windows(4).position(|w| w == b"stco").unwrap();
        let first = bytes[at + 12..at + 16].to_vec();
        bytes[at + 16..at + 20].copy_from_slice(&first);
        assert!(matches!(
            decode_mp4(&bytes),
            Err(MediaError::Malformed { .. })
        ));
        assert!(matches!(
            NativeDecoder.probe(&bytes),
            Err(MediaError::Malformed { .. })
        ));
    }
}

#[test]
fn zero_rate_pcm_failure_is_malformed_in_direct_and_registry_results() {
    use al_media::decoder::{DecodeRequest, DecoderRegistry, UnavailableKind};
    let mut track = soun_pcm_track(1, *b"sowt", 1, 0, &[1; 8]);
    track.timescale = 48000;
    let bytes = write_mp4(&base_spec(vec![track]));
    let direct = decode_mp4(&bytes).unwrap();
    assert_eq!(direct.integrity[0].detail["kind"], "malformed");
    let result = DecoderRegistry::native()
        .decode(&bytes, &DecodeRequest::default())
        .unwrap();
    let audio = result
        .provenance
        .streams
        .iter()
        .find(|s| s.kind == "audio")
        .unwrap();
    assert_eq!(
        audio.unavailable.as_ref().unwrap().kind,
        UnavailableKind::Malformed
    );
    assert_eq!(
        result
            .integrity
            .iter()
            .filter(|o| o.detail["media_kind"] == "audio")
            .count(),
        1
    );
}

#[test]
fn incomplete_pcm_frame_is_local_malformed_in_direct_and_registry() {
    use al_media::decoder::{DecodeRequest, DecoderRegistry, UnavailableKind};
    let mut track = soun_pcm_track(1, *b"sowt", 2, 48000, &[0; 4]);
    track.table = Mp4TableSpec::uniform(vec![0; 2], 1, 2, 1);
    let bytes = write_mp4(&base_spec(vec![track]));
    let direct = decode_mp4(&bytes).unwrap();
    assert!(direct.audio.is_none());
    let result = DecoderRegistry::native()
        .decode(&bytes, &DecodeRequest::default())
        .unwrap();
    let audio = result
        .provenance
        .streams
        .iter()
        .find(|s| s.kind == "audio")
        .unwrap();
    assert_eq!(
        audio.unavailable.as_ref().unwrap().kind,
        UnavailableKind::Malformed
    );
}

#[test]
fn detects_mp4_and_decodes_track_metadata() {
    let s16: Vec<u8> = (0..48i16).flat_map(|v| v.to_le_bytes()).collect();
    let spec = base_spec(vec![
        vide_track(1, *b"avc1", 90000, 10, 3000),
        soun_pcm_track(2, *b"sowt", 1, 48000, &s16),
    ]);
    let bytes = write_mp4(&spec);
    assert_eq!(detect_format(&bytes), Some(MediaFormat::Mp4));

    let m = decode_mp4(&bytes).unwrap();
    assert_eq!(m.facts.brands.major_brand, "isom");
    assert_eq!(m.facts.brands.compatible_brands, vec!["isom", "mp41"]);
    assert_eq!(m.facts.movie_timescale, Some(1000));
    assert_eq!(m.facts.tracks.len(), 2);

    let v = &m.facts.tracks[0];
    assert_eq!(v.handler, "vide");
    assert_eq!(v.codec.as_deref(), Some("avc1"));
    assert_eq!(v.timescale, 90000);
    assert_eq!(v.track_id, Some(1));
    assert_eq!(v.sample_count, 10);
    assert_eq!(v.video.as_ref().unwrap().width, 320);

    let a = &m.facts.tracks[1];
    assert_eq!(a.handler, "soun");
    assert_eq!(a.codec.as_deref(), Some("sowt"));
    assert_eq!(a.audio.as_ref().unwrap().sample_rate, 48000);
}

#[test]
fn stts_decode_order_timing_is_recovered() {
    let spec = base_spec(vec![vide_track(1, *b"avc1", 90000, 10, 3000)]);
    let m = decode_mp4(&write_mp4(&spec)).unwrap();

    let t = m
        .timing
        .iter()
        .find(|t| t.timestamp_origin == TimestampOrigin::SampleTable)
        .expect("sample_table timing");
    assert_eq!(t.stream_type, "vide");
    assert_eq!(t.observation.timebase_hz, 90000);
    assert_eq!(
        t.stream_timestamps,
        (0..10).map(|i| i * 3000).collect::<Vec<_>>()
    );
    assert!(t.observation.discontinuities.is_empty());
}

#[test]
fn vfr_stts_is_observed_without_nominal_fps() {
    // VFR: per-sample deltas alternating 2000/3000 ticks — variation,
    // not a regime shift, so no discontinuities.
    let mut spec = base_spec(vec![]);
    let mut t = vide_track(1, *b"avc1", 90000, 0, 0);
    t.table = Mp4TableSpec {
        stts: vec![
            (1, 2000),
            (1, 3000),
            (1, 2000),
            (1, 3000),
            (1, 2000),
            (1, 3000),
            (1, 2000),
            (1, 3000),
            (1, 2000),
            (1, 3000),
        ],
        ctts: None,
        stss: None,
        stsc: vec![(1, 10, 1)],
        chunks: vec![vec![0u8; 40]],
        sample_sizes: vec![4; 10],
    };
    spec.tracks.push(t);
    let m = decode_mp4(&write_mp4(&spec)).unwrap();

    let v = m
        .timing
        .iter()
        .find(|t| t.timestamp_origin == TimestampOrigin::SampleTable)
        .unwrap();
    let expect: Vec<i64> = [
        0, 2000, 5000, 7000, 10000, 12000, 15000, 17000, 20000, 22000,
    ]
    .into_iter()
    .collect();
    assert_eq!(v.stream_timestamps, expect);
    // Mixed intervals are VFR facts, not discontinuities.
    assert!(v.observation.discontinuities.is_empty());
    let stats = v.observation.interval_stats.as_ref().unwrap();
    assert_eq!(stats.min_ticks, 2000);
    assert_eq!(stats.max_ticks, 3000);
}

#[test]
fn ctts_reorder_keeps_dts_series_clean_and_records_pts() {
    // B-frame-like reorder: ctts offsets make decode order differ from
    // presentation order.
    let mut t = vide_track(1, *b"avc1", 90000, 4, 3000);
    t.table.ctts = Some(vec![(1, 3000), (1, 0), (1, 0), (1, 0)]);
    // dts = 0,3000,6000,9000; pts = 3000,3000,6000,9000 — a duplicate,
    // the classic one-frame-delay reorder.
    let spec = base_spec(vec![t]);
    let m = decode_mp4(&write_mp4(&spec)).unwrap();

    let dts = m
        .timing
        .iter()
        .find(|t| t.timestamp_origin == TimestampOrigin::SampleTable)
        .expect("dts series");
    // The observed series is decode-order DTS: constant deltas, no
    // false discontinuity from the reorder.
    assert_eq!(dts.stream_timestamps, vec![0, 3000, 6000, 9000]);
    assert!(dts.observation.discontinuities.is_empty());

    let pts = m
        .timing
        .iter()
        .find(|t| t.timestamp_origin == TimestampOrigin::SampleTablePts)
        .expect("pts series");
    let mut expected = vec![3000i64, 3000, 6000, 9000];
    expected.sort_unstable();
    assert_eq!(pts.stream_timestamps, expected);
}

#[test]
fn finite_multi_run_table_drives_timing_and_pcm_order_through_parser() {
    let le16 = |values: &[i16]| {
        values
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>()
    };
    let sample_bytes = [
        le16(&[1]),
        le16(&[2, 3]),
        le16(&[4]),
        le16(&[5]),
        le16(&[6, 7]),
    ];
    let mut chunk1 = sample_bytes[1].clone();
    chunk1.extend_from_slice(&sample_bytes[2]);
    let chunks = vec![
        sample_bytes[0].clone(),
        chunk1,
        sample_bytes[3].clone(),
        sample_bytes[4].clone(),
    ];
    let mut track = soun_pcm_track(1, *b"sowt", 1, 48000, &[0u8; 2]);
    track.duration = 750;
    track.table = Mp4TableSpec {
        stts: vec![(2, 100), (1, 150), (2, 200)],
        ctts: Some(vec![(1, 200), (3, 0), (1, 10)]),
        stss: None,
        stsc: vec![(1, 1, 1), (2, 2, 1), (3, 1, 1)],
        chunks,
        sample_sizes: vec![2, 4, 2, 2, 4],
    };

    let m = decode_mp4(&write_mp4(&base_spec(vec![track]))).unwrap();
    assert_eq!(m.facts.tracks[0].sample_count, 5);
    assert_eq!(m.packet_lengths[0], vec![2, 4, 2, 2, 4]);
    let audio = m.audio.as_ref().expect("PCM track decoded");
    assert_eq!(audio.samples, vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]);
    assert!(m.integrity.is_empty());

    let dts = m
        .timing
        .iter()
        .find(|t| t.timestamp_origin == TimestampOrigin::SampleTable)
        .expect("sample-table DTS");
    assert_eq!(dts.stream_timestamps, vec![0, 100, 200, 350, 550]);
    let pts = m
        .timing
        .iter()
        .find(|t| t.timestamp_origin == TimestampOrigin::SampleTablePts)
        .expect("ctts-derived PTS");
    assert_eq!(pts.stream_timestamps, vec![100, 200, 200, 350, 560]);
}

#[test]
fn mixed_description_multi_chunk_table_copies_only_selected_pcm_in_decode_order() {
    let le16 = |values: &[i16]| {
        values
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>()
    };
    let samples = [
        le16(&[100]),
        le16(&[1]),
        le16(&[200, 201]),
        le16(&[202]),
        le16(&[2, 3]),
        le16(&[4]),
    ];
    let chunks = vec![
        samples[0].clone(),
        samples[1].clone(),
        [samples[2].clone(), samples[3].clone()].concat(),
        samples[4].clone(),
        samples[5].clone(),
    ];
    let mut track = soun_pcm_track(1, *b"mp4a", 1, 48000, &[0u8; 2]);
    track.duration = 600;
    track.table = Mp4TableSpec {
        stts: vec![(6, 100)],
        ctts: None,
        stss: None,
        stsc: vec![(1, 1, 1), (2, 1, 2), (3, 2, 1), (4, 1, 2)],
        chunks,
        sample_sizes: vec![2, 2, 4, 2, 4, 2],
    };
    let entries_by_track = vec![vec![
        sound_entry(*b"mp4a", 1, 16, 48000),
        sound_entry(*b"sowt", 1, 16, 48000),
    ]];

    let bytes =
        write_mp4_with_entries_and_tables(&base_spec(vec![track]), Some(&entries_by_track), None);
    let media = decode_mp4(&bytes).unwrap();

    assert_eq!(media.facts.tracks[0].sample_count, 6);
    assert_eq!(media.packet_lengths[0], vec![2, 2, 4, 2, 4, 2]);
    assert_decoded_s16le(&media, 0, &[1, 2, 3, 4], 1, 48000);
    assert!(media.integrity.is_empty());
}

#[test]
fn three_channel_integer_frames_preserve_generated_order_across_chunks() {
    let expected: [i16; 12] = [
        10, 20, 30, // frame 0
        40, 50, 60, // frame 1
        -70, -80, -90, // frame 2
        100, -110, 120, // frame 3
    ];
    let frame_bytes = |frame: usize| {
        expected[frame * 3..frame * 3 + 3]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>()
    };
    let mut track = soun_pcm_track(1, *b"sowt", 3, 48000, &[0u8; 6]);
    track.duration = 400;
    track.table = Mp4TableSpec {
        stts: vec![(4, 100)],
        ctts: None,
        stss: None,
        stsc: vec![(1, 1, 1)],
        chunks: (0..4).map(frame_bytes).collect(),
        sample_sizes: vec![6; 4],
    };

    let media = decode_mp4(&write_mp4(&base_spec(vec![track]))).unwrap();

    assert_decoded_s16le(&media, 0, &expected, 3, 48000);
    assert!(media.integrity.is_empty());
}

#[test]
fn float32_and_float64_streams_preserve_generated_frame_order() {
    for (bits, values) in [
        (32u16, vec![0.5f64, -1.25, 2.0, 3.5, -4.25, 5.75]),
        (64u16, vec![0.5f64, -1.25, 2.0, 3.5, -4.25, 5.75]),
    ] {
        let width = usize::from(bits / 8);
        let frame_size = 2 * width;
        let wire = values
            .iter()
            .flat_map(|&v| {
                if bits == 32 {
                    (v as f32).to_le_bytes().to_vec()
                } else {
                    v.to_le_bytes().to_vec()
                }
            })
            .collect::<Vec<_>>();
        let mut track = soun_pcm_track(1, *b"fpcm", 2, 48000, &wire);
        track.entry = Mp4EntrySpec::Sound {
            codec: *b"fpcm",
            channels: 2,
            bits,
            rate: 48000,
            version: 0,
            lpcm_flags: 0,
            pcmc: Some((1, bits as u8)),
        };
        track.table = Mp4TableSpec {
            stts: vec![(3, 100)],
            ctts: None,
            stss: None,
            stsc: vec![(1, 1, 1)],
            chunks: (0..3)
                .map(|frame| wire[frame * frame_size..(frame + 1) * frame_size].to_vec())
                .collect(),
            sample_sizes: vec![frame_size as u32; 3],
        };

        let media = decode_mp4(&write_mp4(&base_spec(vec![track]))).unwrap();
        let audio = media.audio.as_ref().expect("fpcm decoded");
        assert_eq!(audio.channels, 2);
        assert_eq!(audio.bits_per_sample, bits);
        assert_eq!(audio.samples, values);
        assert!(media.integrity.is_empty());
    }
}

#[test]
fn sowt_and_twos_decode_with_correct_endianness() {
    let le_samples: Vec<i16> = vec![0, 1000, -1000, 32767, -32768, 42];
    let le: Vec<u8> = le_samples.iter().flat_map(|v| v.to_le_bytes()).collect();
    let be: Vec<u8> = le_samples.iter().flat_map(|v| v.to_be_bytes()).collect();
    let expected: Vec<f64> = le_samples.iter().map(|&v| f64::from(v)).collect();

    let m = decode_mp4(&write_mp4(&base_spec(vec![soun_pcm_track(
        1, *b"sowt", 2, 48000, &le,
    )])))
    .unwrap();
    let a = m.audio.as_ref().expect("sowt decoded");
    assert_eq!(a.codec, "pcm_s16le");
    assert_eq!(a.channels, 2);
    assert_eq!(a.samples, expected);

    let m = decode_mp4(&write_mp4(&base_spec(vec![soun_pcm_track(
        1, *b"twos", 2, 48000, &be,
    )])))
    .unwrap();
    let a = m.audio.as_ref().expect("twos decoded");
    assert_eq!(a.codec, "pcm_s16be");
    assert_eq!(a.samples, expected);
}

#[test]
fn lpcm_v2_flags_select_endianness() {
    let samples: Vec<i16> = vec![1, -2, 300, -400];
    let le: Vec<u8> = samples.iter().flat_map(|v| v.to_le_bytes()).collect();
    // lpcm v2 entry, flags: isSignedInteger|isPacked (LE).
    let mut t = soun_pcm_track(1, *b"lpcm", 2, 48000, &le);
    t.entry = Mp4EntrySpec::Sound {
        codec: *b"lpcm",
        channels: 2,
        bits: 16,
        rate: 48000,
        version: 2,
        lpcm_flags: 4 | 8,
        pcmc: None,
    };
    let m = decode_mp4(&write_mp4(&base_spec(vec![t]))).unwrap();
    let a = m.audio.as_ref().expect("lpcm decoded");
    assert_eq!(a.codec, "pcm_s16le");
    assert_eq!(
        a.samples,
        samples.iter().map(|&v| f64::from(v)).collect::<Vec<_>>()
    );
}

#[test]
fn ipcm_decodes_via_pcmc_flags() {
    let samples: Vec<i16> = vec![5, -6, 700];
    let le: Vec<u8> = samples.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut t = soun_pcm_track(1, *b"ipcm", 1, 48000, &le);
    t.entry = Mp4EntrySpec::Sound {
        codec: *b"ipcm",
        channels: 1,
        bits: 16,
        rate: 48000,
        version: 0,
        lpcm_flags: 0,
        pcmc: Some((1, 16)), // little_endian flag, 16-bit
    };
    let m = decode_mp4(&write_mp4(&base_spec(vec![t]))).unwrap();
    let a = m.audio.as_ref().expect("ipcm decoded");
    assert_eq!(a.codec, "pcm_s16le");
    assert_eq!(
        a.samples,
        samples.iter().map(|&v| f64::from(v)).collect::<Vec<_>>()
    );
}

#[test]
fn mid_sample_pcm_data_is_integrity_observation_not_failure() {
    // A 3-byte stsz sample for a 16-bit soun track: extracted bytes
    // cannot end on a sample boundary. That is a data-layer failure —
    // an integrity observation, not a demux-aborting Malformed.
    let mut t = soun_pcm_track(1, *b"sowt", 1, 48000, &[0u8; 6]);
    t.table = Mp4TableSpec::uniform(vec![0u8; 3], 1, 3, 1);
    let m = decode_mp4(&write_mp4(&base_spec(vec![t]))).unwrap();
    assert!(m.audio.is_none());
    assert!(m.integrity.iter().any(|o| {
        o.kind == "decode_unavailable"
            && o.detail["kind"] == "malformed"
            && o.detail["reason"]
                .as_str()
                .is_some_and(|r| r.contains("mid-sample"))
    }));
}

#[test]
fn sample_past_eof_is_structural_failure_for_all_codecs() {
    use al_media::decoder::{MediaDecoder, NativeDecoder};
    for codec in [*b"sowt", *b"mp4a"] {
        let t = soun_pcm_track(1, codec, 1, 48000, &[1u8; 8]);
        let mut bytes = write_mp4(&base_spec(vec![t]));
        let at = bytes.windows(4).position(|w| w == b"stco").unwrap();
        bytes[at + 12..at + 16].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(matches!(
            decode_mp4(&bytes),
            Err(MediaError::Malformed { .. })
        ));
        assert!(matches!(
            NativeDecoder.probe(&bytes),
            Err(MediaError::Malformed { .. })
        ));
    }
}

#[test]
fn compressed_soun_is_an_integrity_observation_not_a_failure() {
    // soun mp4a + vide avc1: no PCM anywhere, demux still succeeds.
    let aac = soun_pcm_track(2, *b"mp4a", 2, 48000, &[0u8; 24]);
    let spec = base_spec(vec![vide_track(1, *b"avc1", 90000, 5, 3000), aac]);
    let m = decode_mp4(&write_mp4(&spec)).unwrap();

    assert!(m.audio.is_none());
    assert_eq!(m.integrity.len(), 1);
    assert_eq!(m.integrity[0].kind, "decode_unavailable");
    assert_eq!(m.integrity[0].detail["codec"], "mp4a");
    // Timing for both tracks is still observed.
    assert_eq!(
        m.timing
            .iter()
            .filter(|t| t.timestamp_origin == TimestampOrigin::SampleTable)
            .count(),
        2
    );
}

#[test]
fn signed_8bit_pcm_decodes_as_pcm_s8() {
    // twos with bits=8: signed single bytes; endianness is moot.
    let pcm: Vec<u8> = vec![0x00, 0x7f, 0x80, 0xfe, 0x01];
    let mut t = soun_pcm_track(1, *b"twos", 1, 8000, &pcm);
    let Mp4EntrySpec::Sound { bits, .. } = &mut t.entry else {
        unreachable!()
    };
    *bits = 8;
    t.table = Mp4TableSpec::uniform(pcm, 5, 1, 1);
    let m = decode_mp4(&write_mp4(&base_spec(vec![t]))).unwrap();
    let a = m.audio.as_ref().expect("s8 decoded");
    assert_eq!(a.codec, "pcm_s8");
    assert_eq!(a.sample_format, SampleFormat::PcmS8);
    assert_eq!(a.samples, vec![0.0, 127.0, -128.0, -2.0, 1.0]);
}

#[test]
fn raw_unsigned_8bit_pcm_uses_centered_integer_scale() {
    let pcm: Vec<u8> = vec![0x00, 0x80, 0xff];
    let mut t = soun_pcm_track(1, *b"raw ", 1, 8000, &pcm);
    t.table = Mp4TableSpec::uniform(pcm, 3, 1, 1);
    let m = decode_mp4(&write_mp4(&base_spec(vec![t]))).unwrap();
    let a = m.audio.as_ref().expect("raw u8 decoded");
    assert_eq!(a.codec, "pcm_u8");
    assert_eq!(a.sample_format, SampleFormat::PcmU8);
    assert_eq!(a.samples, vec![-128.0, 0.0, 127.0]);
}

#[test]
fn in24_and_in32_decode_big_endian_signed_pcm() {
    let pcm24: Vec<u8> = vec![0x80, 0x00, 0x00, 0x7f, 0xff, 0xff, 0x00, 0x00, 0x00];
    let mut t24 = soun_pcm_track(1, *b"in24", 1, 8000, &pcm24);
    t24.table = Mp4TableSpec::uniform(pcm24, 3, 3, 1);
    let m = decode_mp4(&write_mp4(&base_spec(vec![t24]))).unwrap();
    let a = m.audio.as_ref().expect("in24 decoded");
    assert_eq!(a.codec, "pcm_s24be");
    assert_eq!(a.sample_format, SampleFormat::PcmS24);
    assert_eq!(a.samples, vec![-8_388_608.0, 8_388_607.0, 0.0]);

    let pcm32: Vec<u8> = vec![
        0x80, 0x00, 0x00, 0x00, 0x7f, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00,
    ];
    let mut t32 = soun_pcm_track(1, *b"in32", 1, 8000, &pcm32);
    t32.table = Mp4TableSpec::uniform(pcm32, 3, 4, 1);
    let m = decode_mp4(&write_mp4(&base_spec(vec![t32]))).unwrap();
    let a = m.audio.as_ref().expect("in32 decoded");
    assert_eq!(a.codec, "pcm_s32be");
    assert_eq!(a.sample_format, SampleFormat::PcmS32);
    assert_eq!(a.samples, vec![-2_147_483_648.0, 2_147_483_647.0, 0.0]);
}

#[test]
fn lpcm_unsigned_integer_uses_centered_integer_scale() {
    let values: Vec<u16> = vec![0, 32768, 65535];
    let pcm: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut t = soun_pcm_track(1, *b"lpcm", 1, 8000, &pcm);
    let Mp4EntrySpec::Sound {
        version,
        lpcm_flags,
        ..
    } = &mut t.entry
    else {
        unreachable!()
    };
    *version = 2;
    *lpcm_flags = 8; // packed, little-endian, unsigned integer
    let m = decode_mp4(&write_mp4(&base_spec(vec![t]))).unwrap();
    let a = m.audio.as_ref().expect("unsigned lpcm decoded");
    assert_eq!(a.codec, "pcm_s16le");
    assert_eq!(a.sample_format, SampleFormat::PcmS16);
    assert_eq!(a.samples, vec![-32768.0, 0.0, 32767.0]);
}

#[test]
fn unsupported_pcm_width_is_integrity_observation_not_failure() {
    // twos with a 12-bit entry: the layout resolves but the width is
    // unsupported — metadata and timing survive as observations.
    let mut t = soun_pcm_track(1, *b"twos", 1, 8000, &[0x12, 0x34]);
    let Mp4EntrySpec::Sound { bits, .. } = &mut t.entry else {
        unreachable!()
    };
    *bits = 12;
    let m = decode_mp4(&write_mp4(&base_spec(vec![t]))).unwrap();
    assert!(m.audio.is_none());
    assert!(
        m.integrity.iter().any(|o| {
            o.kind == "decode_unavailable"
                && o.detail["reason"]
                    .as_str()
                    .is_some_and(|r| r.contains("unsupported PCM width"))
        }),
        "integrity: {:?}",
        m.integrity
    );
    assert_eq!(m.facts.tracks.len(), 1);
    assert!(!m.timing.is_empty());
}

#[test]
fn oversized_sample_count_is_malformed_not_an_alloc_bomb() {
    // stsz declares more samples than the file holds bytes: reject
    // before the size table expands.
    let spec = base_spec(vec![soun_pcm_track(1, *b"sowt", 1, 8000, &[0u8; 8])]);
    let mut bytes = write_mp4(&spec);
    // Locate the stsz body and inflate its declared sample count.
    let tag = bytes
        .windows(4)
        .position(|w| w == b"stsz")
        .expect("stsz box");
    let count_at = tag + 4 + 4 + 4 + 4;
    bytes[count_at..count_at + 4].copy_from_slice(&u32::MAX.to_be_bytes());
    let err = decode_mp4(&bytes).unwrap_err();
    assert!(
        matches!(err, MediaError::Malformed { .. }),
        "expected malformed, got {err:?}"
    );
}

#[test]
fn first_pcm_decodable_soun_track_wins() {
    // Track 1: mp4a (compressed). Track 2: sowt PCM — decoded; track 1
    // is metadata + integrity observation only.
    let pcm: Vec<u8> = (0..24i16).flat_map(|v| v.to_le_bytes()).collect();
    let spec = base_spec(vec![
        soun_pcm_track(1, *b"mp4a", 2, 48000, &[0u8; 16]),
        soun_pcm_track(2, *b"sowt", 2, 48000, &pcm),
    ]);
    let m = decode_mp4(&write_mp4(&spec)).unwrap();
    let a = m.audio.as_ref().expect("second soun decoded");
    assert_eq!(a.codec, "pcm_s16le");
    assert_eq!(a.samples.len(), 24);
    assert_eq!(m.integrity.len(), 1);
    assert_eq!(m.integrity[0].detail["track_index"], 0);
}

#[test]
fn fragmented_mp4_fails_explicitly() {
    let mut spec = base_spec(vec![vide_track(1, *b"avc1", 90000, 2, 3000)]);
    spec.extra_top_boxes.push((*b"moof", vec![0u8; 8]));
    let err = decode_mp4(&write_mp4(&spec)).unwrap_err();
    assert!(matches!(err, MediaError::InputUnavailable { .. }));
    assert!(err.to_string().contains("fragmented"));
}

#[test]
fn unknown_boxes_are_skipped_and_recorded() {
    let mut spec = base_spec(vec![vide_track(1, *b"avc1", 90000, 2, 3000)]);
    spec.extra_top_boxes.push((*b"zzzz", vec![1, 2, 3]));
    spec.tracks[0]
        .extra_trak_boxes
        .push((*b"wxyz", vec![9u8; 4]));
    let m = decode_mp4(&write_mp4(&spec)).unwrap();
    assert!(m.facts.skipped_boxes.contains(&"zzzz".to_string()));
    assert!(
        m.facts
            .skipped_boxes
            .contains(&"moov/trak/wxyz".to_string())
    );
}

#[test]
fn missing_moov_is_malformed() {
    // ftyp + mdat only: no moov.
    let spec = Mp4Spec {
        major_brand: *b"isom",
        compatible_brands: vec![],
        movie_timescale: 0,
        tracks: vec![],
        extra_top_boxes: vec![],
    };
    let err = decode_mp4(&write_mp4(&spec)).unwrap_err();
    assert!(matches!(err, MediaError::Malformed { .. }));
}

#[test]
fn no_leading_ftyp_is_input_unavailable() {
    let err = decode_mp4(b"\x00\x00\x00\x08free").unwrap_err();
    assert!(matches!(err, MediaError::InputUnavailable { .. }));
}

#[test]
fn malformed_sample_table_fails() {
    // stts declares 5 samples but stsz only 4.
    let mut t = vide_track(1, *b"avc1", 90000, 5, 3000);
    t.table.sample_sizes = vec![4; 4];
    let err = decode_mp4(&write_mp4(&base_spec(vec![t]))).unwrap_err();
    assert!(matches!(err, MediaError::Malformed { .. }));
}

#[test]
fn ctts_sample_count_mismatch_is_malformed() {
    let mut t = vide_track(1, *b"avc1", 90000, 5, 3000);
    t.table.ctts = Some(vec![(4, 0)]);
    let err = decode_mp4(&write_mp4(&base_spec(vec![t]))).unwrap_err();
    let MediaError::Malformed { reason } = err else {
        panic!("expected malformed ctts count mismatch: {err:?}");
    };
    assert_eq!(reason, "ctts sample count does not match stsz");
}

#[test]
fn stsc_overmapped_sample_count_is_malformed() {
    let mut t = soun_pcm_track(1, *b"sowt", 1, 48000, &[0u8; 2]);
    t.table = Mp4TableSpec {
        stts: vec![(1, 1)],
        ctts: None,
        stss: None,
        stsc: vec![(1, 2, 1)],
        chunks: vec![vec![0u8; 2]],
        sample_sizes: vec![2],
    };
    let err = decode_mp4(&write_mp4(&base_spec(vec![t]))).unwrap_err();
    let MediaError::Malformed { reason } = err else {
        panic!("expected malformed stsc overmapping: {err:?}");
    };
    assert_eq!(reason, "stsc declares more samples than stsz");
}

#[test]
fn stsc_undermapped_sample_count_is_malformed() {
    let mut t = soun_pcm_track(1, *b"sowt", 1, 48000, &[0u8; 4]);
    t.table = Mp4TableSpec {
        stts: vec![(2, 1)],
        ctts: None,
        stss: None,
        stsc: vec![(1, 1, 1)],
        chunks: vec![vec![0u8; 4]],
        sample_sizes: vec![2, 2],
    };
    let err = decode_mp4(&write_mp4(&base_spec(vec![t]))).unwrap_err();
    let MediaError::Malformed { reason } = err else {
        panic!("expected malformed stsc undermapping: {err:?}");
    };
    assert_eq!(reason, "stsz declares more samples than stsc maps");
}

#[test]
fn stss_sync_samples_are_recorded() {
    let mut t = vide_track(1, *b"avc1", 90000, 6, 3000);
    t.table.stss = Some(vec![1, 4]);
    let m = decode_mp4(&write_mp4(&base_spec(vec![t]))).unwrap();
    assert_eq!(m.facts.tracks[0].sync_samples, Some(vec![1, 4]));
}

#[test]
fn multi_chunk_sample_map_locates_pcm() {
    // PCM split across two chunks via stsc.
    let pcm: Vec<u8> = (0..16i16).flat_map(|v| v.to_le_bytes()).collect();
    let (c0, c1) = (pcm[..16].to_vec(), pcm[16..].to_vec());
    let mut t = soun_pcm_track(1, *b"sowt", 2, 48000, &[]);
    t.table = Mp4TableSpec {
        stts: vec![(8, 1)],
        ctts: None,
        stss: None,
        stsc: vec![(1, 4, 1), (2, 4, 1)],
        chunks: vec![c0, c1],
        sample_sizes: vec![4; 8],
    };
    let m = decode_mp4(&write_mp4(&base_spec(vec![t]))).unwrap();
    let a = m.audio.unwrap();
    let expected: Vec<f64> = (0..16i16).map(f64::from).collect();
    assert_eq!(a.samples, expected);
}

fn run_ingest(job_dir: &Path, inputs: Vec<al_job::job::JobInput>) -> al_job::manifest::Manifest {
    let runner = StageRunner::new(job_dir);
    let def =
        JobDefinition::create(inputs, serde_json::json!({}), vec![StageKind::Ingest]).unwrap();
    let mut stages: Vec<Box<dyn Stage>> = vec![Box::new(IngestStage::new())];
    runner.run(&def, &mut stages).unwrap()
}

fn read_metadata(job_dir: &Path, manifest: &al_job::manifest::Manifest) -> serde_json::Value {
    let runner = StageRunner::new(job_dir);
    let rec = manifest
        .artifacts
        .iter()
        .find(|a| a.role == "ingest_metadata")
        .expect("ingest_metadata artifact");
    let path = runner.job_dir(&manifest.job_id).join(&rec.path);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn ingest_mp4_produces_pcm_metadata_and_timing_artifacts() {
    let dir = temp_dir("ingest");
    let pcm: Vec<u8> = (0..960i16).flat_map(|v| v.to_le_bytes()).collect();
    let bytes = write_mp4(&base_spec(vec![
        vide_track(1, *b"avc1", 90000, 20, 3000),
        soun_pcm_track(2, *b"sowt", 2, 48000, &pcm),
    ]));
    let mp4 = write_fixture(&dir, "cap.mp4", &bytes);

    let job_dir = temp_dir("job");
    let manifest = run_ingest(&job_dir, vec![input(InputRole::CaptureBug, &mp4)]);
    assert_eq!(
        manifest.stage(StageKind::Ingest).unwrap().status,
        StageStatus::Completed
    );

    let meta = read_metadata(&job_dir, &manifest);
    assert_eq!(meta["container"], "mp4");
    assert_eq!(meta["audio"]["codec"], "pcm_s16le");
    assert_eq!(meta["audio"]["sample_rate"], 48000);
    assert_eq!(meta["mp4"]["brands"]["major_brand"], "isom");
    let tracks = meta["mp4"]["tracks"].as_array().unwrap();
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0]["handler"], "vide");
    assert_eq!(tracks[0]["codec"], "avc1");
    assert_eq!(tracks[1]["codec"], "sowt");
    assert!(meta.get("audio_presentation").is_none());
    assert!(tracks.iter().all(|track| track.get("edit_list").is_none()));

    let timing = meta["av_timing"].as_array().expect("av_timing array");
    let v = timing
        .iter()
        .find(|t| t["timestamp_origin"] == "sample_table" && t["stream_type"] == "vide")
        .expect("video timing");
    assert_eq!(v["observation"]["clock"], "video");
    assert_eq!(v["observation"]["timestamp_count"], 20);
    assert_eq!(v["stream_timestamps"].as_array().unwrap().len(), 20);

    // decoded_pcm artifact present for the PCM track.
    assert!(manifest.artifacts.iter().any(|a| a.role == "decoded_pcm"));

    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&job_dir).ok();
}

#[test]
fn compressed_only_mp4_completes_with_metadata_and_no_pcm() {
    let dir = temp_dir("compressed");
    let bytes = write_mp4(&base_spec(vec![
        vide_track(1, *b"avc1", 90000, 30, 3000),
        soun_pcm_track(2, *b"mp4a", 2, 48000, &[0u8; 48]),
    ]));
    let mp4 = write_fixture(&dir, "cap.mp4", &bytes);

    let job_dir = temp_dir("job-c");
    let manifest = run_ingest(&job_dir, vec![input(InputRole::CaptureBug, &mp4)]);
    // Partial ingest: the stage completes.
    assert_eq!(
        manifest.stage(StageKind::Ingest).unwrap().status,
        StageStatus::Completed
    );
    // No decoded_pcm artifact, but ingest_metadata persists.
    assert!(!manifest.artifacts.iter().any(|a| a.role == "decoded_pcm"));
    let meta = read_metadata(&job_dir, &manifest);
    assert!(meta["audio"].is_null());
    assert_eq!(meta["mp4"]["tracks"].as_array().unwrap().len(), 2);
    let integrity = meta["integrity"].as_array().expect("integrity array");
    assert_eq!(integrity.len(), 2);
    assert_eq!(integrity[0]["kind"], "decode_unavailable");
    assert_eq!(meta["source_hash"], al_core::sha256_hex(&bytes));
    assert!(
        integrity
            .iter()
            .all(|o| o["kind"] == "decode_unavailable" && o["detail"]["kind"] == "capability")
    );
    assert_eq!(integrity[0]["detail"]["codec"], "mp4a");
    // Timing artifacts persist independently of PCM.
    assert!(!meta["av_timing"].as_array().unwrap().is_empty());

    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&job_dir).ok();
}

#[test]
fn failed_input_does_not_block_other_inputs() {
    // A compressed-only MP4 still completes; a good WAV in the same
    // job keeps its PCM — per-input isolation by construction.
    let dir = temp_dir("mixed");
    let mp4_bytes = write_mp4(&base_spec(vec![soun_pcm_track(
        1, *b"mp4a", 2, 48000, &[0u8; 24],
    )]));
    let mp4 = write_fixture(&dir, "a.mp4", &mp4_bytes);
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&44u32.to_le_bytes());
    wav.extend_from_slice(
        b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x80\xbb\0\0\0\x77\x01\0\x02\0\x10\0data\x08\0\0\0",
    );
    wav.extend_from_slice(&[1u8, 0, 2, 0, 3, 0, 4, 0]);
    let wavp = write_fixture(&dir, "b.wav", &wav);

    let job_dir = temp_dir("job-m");
    let manifest = run_ingest(
        &job_dir,
        vec![
            input(InputRole::CaptureBug, &mp4),
            input(InputRole::CaptureReference, &wavp),
        ],
    );
    assert_eq!(
        manifest.stage(StageKind::Ingest).unwrap().status,
        StageStatus::Completed
    );
    // One decoded_pcm (the WAV), two ingest_metadata artifacts.
    assert_eq!(
        manifest
            .artifacts
            .iter()
            .filter(|a| a.role == "decoded_pcm")
            .count(),
        1
    );
    assert_eq!(
        manifest
            .artifacts
            .iter()
            .filter(|a| a.role == "ingest_metadata")
            .count(),
        2
    );

    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&job_dir).ok();
}

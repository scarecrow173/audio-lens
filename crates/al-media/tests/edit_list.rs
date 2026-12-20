//! MP4 edit-list persistence and decode-time projection tests.

use al_media::decoder::{DecodeRequest, DecoderRegistry};
use al_media::{PresentationDisposition, PresentationEdit, decode_mp4};
use al_testkit::mp4::{Mp4EntrySpec, Mp4Spec, Mp4TableSpec, Mp4TrackSpec, mp4_language, write_mp4};

fn put_box(out: &mut Vec<u8>, tag: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&((body.len() + 8) as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(body);
}

fn edts_v0(entries: &[(u32, i32, i16, u16)]) -> ([u8; 4], Vec<u8>) {
    let mut elst = Vec::new();
    elst.extend_from_slice(&0u32.to_be_bytes());
    elst.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    for &(duration, media_time, rate_integer, rate_fraction) in entries {
        elst.extend_from_slice(&duration.to_be_bytes());
        elst.extend_from_slice(&media_time.to_be_bytes());
        elst.extend_from_slice(&rate_integer.to_be_bytes());
        elst.extend_from_slice(&rate_fraction.to_be_bytes());
    }
    let mut edts = Vec::new();
    put_box(&mut edts, b"elst", &elst);
    (*b"edts", edts)
}

fn edts_v1(entries: &[(u64, i64, i16, u16)]) -> ([u8; 4], Vec<u8>) {
    let mut elst = Vec::new();
    elst.extend_from_slice(&0x0100_0000u32.to_be_bytes());
    elst.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    for &(duration, media_time, rate_integer, rate_fraction) in entries {
        elst.extend_from_slice(&duration.to_be_bytes());
        elst.extend_from_slice(&media_time.to_be_bytes());
        elst.extend_from_slice(&rate_integer.to_be_bytes());
        elst.extend_from_slice(&rate_fraction.to_be_bytes());
    }
    let mut edts = Vec::new();
    put_box(&mut edts, b"elst", &elst);
    (*b"edts", edts)
}

fn pcm_track_with_duration(
    track_id: u32,
    frames: u32,
    duration: u64,
    edit_box: Option<([u8; 4], Vec<u8>)>,
) -> Mp4TrackSpec {
    let pcm: Vec<u8> = (0..frames as i16)
        .flat_map(|value| value.to_le_bytes())
        .collect();
    Mp4TrackSpec {
        track_id,
        handler: *b"soun",
        timescale: 48_000,
        duration,
        language: mp4_language(b"und"),
        entry: Mp4EntrySpec::Sound {
            codec: *b"sowt",
            channels: 1,
            bits: 16,
            rate: 48_000,
            version: 0,
            lpcm_flags: 0,
            pcmc: None,
        },
        table: Mp4TableSpec::uniform(pcm, frames, 2, 1),
        extra_trak_boxes: edit_box.into_iter().collect(),
    }
}

fn pcm_track(track_id: u32, frames: u32, edit_box: Option<([u8; 4], Vec<u8>)>) -> Mp4TrackSpec {
    pcm_track_with_duration(track_id, frames, u64::from(frames), edit_box)
}

fn pcm_mp4_with_duration(
    frames: u32,
    duration: u64,
    edit_box: Option<([u8; 4], Vec<u8>)>,
) -> Vec<u8> {
    write_mp4(&Mp4Spec {
        major_brand: *b"isom",
        compatible_brands: vec![*b"isom"],
        movie_timescale: 48_000,
        tracks: vec![pcm_track_with_duration(1, frames, duration, edit_box)],
        extra_top_boxes: vec![],
    })
}

fn pcm_mp4(frames: u32, edit_box: Option<([u8; 4], Vec<u8>)>) -> Vec<u8> {
    pcm_mp4_with_duration(frames, u64::from(frames), edit_box)
}

fn video_track() -> Mp4TrackSpec {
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

fn decode(bytes: &[u8]) -> al_media::decoder::IngestResult {
    DecoderRegistry::ruviform()
        .decode(bytes, &DecodeRequest::default())
        .expect("decode completes")
}

#[test]
fn parser_preserves_ordered_entries_scales_gap_and_rate() {
    let bytes = pcm_mp4(
        100,
        Some(edts_v0(&[
            (10, -1, 1, 0),
            (12, 5, 1, 0),
            (8, 5, 1, 0),
            (4, 40, 0, 0),
        ])),
    );
    let media = decode_mp4(&bytes).unwrap();
    let track = &media.facts.tracks[0];
    assert!(track.has_edit_list);
    assert_eq!(track.edit_media_time_ticks, Some(5));
    let list = track.edit_list.as_ref().expect("edit list facts");
    assert_eq!(list.version, 0);
    assert_eq!(list.movie_timescale, Some(48_000));
    assert_eq!(list.media_timescale, 48_000);
    assert_eq!(list.entries.len(), 4);
    assert_eq!(list.entries[0].segment_duration_movie_ticks, 10);
    assert_eq!(list.entries[0].media_time_ticks, -1);
    assert_eq!(list.entries[1].media_time_ticks, 5);
    assert_eq!(list.entries[2].media_time_ticks, 5);
    assert_eq!(list.entries[3].media_rate_integer, 0);
}

#[test]
fn parser_preserves_version1_wide_durations_and_signed_media_times() {
    let wide_duration = u64::from(u32::MAX) + 10;
    let bytes = pcm_mp4(
        100,
        Some(edts_v1(&[(5, -1, 1, 0), (wide_duration, 20, 1, 0)])),
    );
    let media = decode_mp4(&bytes).unwrap();
    let list = media.facts.tracks[0].edit_list.as_ref().unwrap();
    assert_eq!(list.version, 1);
    assert_eq!(list.entries[0].media_time_ticks, -1);
    assert_eq!(list.entries[1].segment_duration_movie_ticks, wide_duration);
    assert_eq!(list.entries[1].media_time_ticks, 20);
    assert_eq!(media.facts.tracks[0].edit_media_time_ticks, Some(20));
}

#[test]
fn multiple_segments_repeat_media_and_gaps_create_no_samples_end_to_end() {
    let bytes = pcm_mp4(
        100,
        Some(edts_v0(&[
            (10, 5, 1, 0),
            (3, -1, 1, 0),
            (10, 5, 1, 0),
            (10, 40, 1, 0),
        ])),
    );
    let result = decode(&bytes);
    let audio = result.audio.expect("PCM decoded");
    let expected: Vec<f64> = (5..15)
        .chain(5..15)
        .chain(40..50)
        .map(|value| value as f64)
        .collect();
    assert_eq!(audio.samples, expected);
    let map = result.audio_presentation.expect("presentation map");
    assert_eq!(map.raw_frames, 100);
    assert_eq!(map.decoder_front_frames, 0);
    assert_eq!(map.delivered_frames, 100);
    let PresentationDisposition::Edits { edits } = &map.disposition else {
        panic!()
    };
    assert_eq!(edits.len(), 4);
    assert!(matches!(edits[1], PresentationEdit::Gap { .. }));
}

#[test]
fn leading_gap_preserves_movie_position_without_synthetic_samples() {
    let bytes = pcm_mp4(100, Some(edts_v0(&[(10, -1, 1, 0), (10, 5, 1, 0)])));
    let result = decode(&bytes);
    let audio = result.audio.expect("PCM decoded");
    assert_eq!(
        audio.samples,
        (5..15).map(|value| value as f64).collect::<Vec<_>>()
    );
    let map = result.audio_presentation.expect("presentation map");
    let PresentationDisposition::Edits { edits } = &map.disposition else {
        panic!()
    };
    let PresentationEdit::Media { movie_ticks, .. } = edits[1] else {
        panic!()
    };
    assert_eq!(movie_ticks.start, 10);
    assert_eq!(movie_ticks.end, 20);
}

#[test]
fn explicit_selection_projects_that_track_without_touching_video_clock() {
    let bytes = write_mp4(&Mp4Spec {
        major_brand: *b"isom",
        compatible_brands: vec![*b"isom"],
        movie_timescale: 48_000,
        tracks: vec![
            video_track(),
            pcm_track(20, 100, None),
            pcm_track(30, 100, Some(edts_v0(&[(10, -1, 1, 0), (10, 5, 1, 0)]))),
        ],
        extra_top_boxes: vec![],
    });
    let request = DecodeRequest {
        audio_stream: Some(2),
        ..DecodeRequest::default()
    };
    let result = DecoderRegistry::ruviform()
        .decode(&bytes, &request)
        .expect("decode completes");
    let audio = result.audio.expect("explicitly selected audio");
    assert_eq!(
        audio.samples,
        (5..15).map(|value| value as f64).collect::<Vec<_>>()
    );
    let map = result.audio_presentation.expect("presentation map");
    assert_eq!(map.track_index, 2);
    assert!(
        result
            .av_timing
            .iter()
            .any(|timing| timing.stream == 0 && timing.stream_type == "vide")
    );
    assert!(
        result
            .av_timing
            .iter()
            .any(|timing| timing.stream == 2 && timing.stream_type == "soun")
    );
}

#[test]
fn explicit_empty_edit_list_produces_empty_pcm_not_full_range() {
    let bytes = pcm_mp4(100, Some(edts_v0(&[])));
    let result = decode(&bytes);
    let audio = result.audio.expect("PCM decoded");
    assert!(audio.samples.is_empty());
    let map = result.audio_presentation.expect("presentation map");
    assert_eq!(map.disposition, PresentationDisposition::DeclaredEmpty);
}

#[test]
fn missing_edit_list_keeps_decoder_output_without_presentation_map() {
    let bytes = pcm_mp4(100, None);
    let result = decode(&bytes);
    let audio = result.audio.expect("PCM decoded");
    assert_eq!(audio.frames(), 100);
    assert!(result.audio_presentation.is_none());
}

#[test]
fn missing_edit_list_keeps_legacy_mdhd_tail_truncation() {
    let bytes = pcm_mp4_with_duration(100, 50, None);
    let result = decode(&bytes);
    let audio = result.audio.expect("PCM decoded");
    assert_eq!(
        audio.samples,
        (0..50).map(|value| value as f64).collect::<Vec<_>>()
    );
    assert!(result.audio_presentation.is_none());
}

#[test]
fn negative_media_time_other_than_gap_is_not_silent() {
    let bytes = pcm_mp4(100, Some(edts_v0(&[(10, -2, 1, 0)])));
    let result = decode(&bytes);
    assert!(result.audio.is_none());
    let reason = result.audio_unavailable.expect("audio unavailable reason");
    assert!(
        reason.contains("mp4 edit timing unsupported"),
        "unexpected reason: {reason}"
    );
    let mp4 = result.mp4.unwrap();
    let entries = &mp4.tracks[0].edit_list.as_ref().unwrap().entries;
    assert_eq!(entries[0].media_time_ticks, -2);
}

#[test]
fn unsupported_rate_is_timing_unavailable_and_raw_entries_remain() {
    let bytes = pcm_mp4(100, Some(edts_v0(&[(10, 5, 0, 0)])));
    let result = decode(&bytes);
    assert!(result.audio.is_none());
    let reason = result.audio_unavailable.expect("audio unavailable reason");
    assert!(
        reason.contains("mp4 edit timing unsupported"),
        "unexpected reason: {reason}"
    );
    let mp4 = result.mp4.expect("raw MP4 facts remain");
    let entries = &mp4.tracks[0].edit_list.as_ref().unwrap().entries;
    assert_eq!(entries[0].media_rate_integer, 0);
    assert!(result.integrity.iter().any(|observation| {
        observation.detail["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("mp4 edit timing unsupported"))
    }));
}

#[test]
fn aac_fixture_keeps_legacy_single_edit_and_exact_tail_padding_map() {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/aac_lc_48k_stereo.mp4"
    ))
    .unwrap();
    let result = decode(&bytes);
    let audio = result.audio.expect("AAC decoded");
    assert_eq!(audio.frames(), 12_000);
    let mp4 = result.mp4.expect("MP4 facts");
    let entries = &mp4.tracks[0].edit_list.as_ref().unwrap().entries;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].segment_duration_movie_ticks, 250);
    assert_eq!(entries[0].media_time_ticks, 1024);
    let map = result.audio_presentation.expect("presentation map");
    assert_eq!(map.raw_frames, 13_312);
    assert_eq!(map.decoder_front_frames, 0);
    assert_eq!(map.decoder_back_frames, 0);
    assert_eq!(map.delivered_frames, 13_312);
    let PresentationDisposition::Edits { edits } = &map.disposition else {
        panic!()
    };
    let PresentationEdit::Media {
        raw_frames,
        delivered_frames,
        edges,
        ..
    } = edits[0]
    else {
        panic!()
    };
    assert_eq!(raw_frames.start, 1024);
    assert_eq!(raw_frames.end, 13_024);
    assert_eq!(delivered_frames.start, 1024);
    assert_eq!(delivered_frames.end, 13_024);
    assert_eq!(edges.front.container_frames, 1024);
    assert_eq!(edges.back.container_frames, 288);
}

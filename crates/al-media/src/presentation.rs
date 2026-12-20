//! Raw-to-presentation audio edit maps and single-application PCM cropping.

use ruviform_media_io::{AudioEdit, AudioEditProjection, EditDisposition};

use crate::metadata::MediaError;
use crate::wav::DecodedAudio;

/// Half-open integer range used in persisted presentation maps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IntegerRange {
    /// Inclusive start.
    pub start: u64,
    /// Exclusive end.
    pub end: u64,
}

/// Actor responsible for the edge that survives in delivered PCM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppliedBy {
    /// Neither decoder nor container removed edge frames.
    None,
    /// The decoder removed the frames before delivering PCM.
    Decoder,
    /// The container edit projection omitted the frames.
    Container,
}

/// Edge trim attribution on the original raw-frame axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EdgeAttribution {
    /// Actor that determines the delivered edge.
    pub applied_by: AppliedBy,
    /// Frames the decoder had already consumed at this edge.
    pub decoder_frames: u64,
    /// Frames the container projection additionally omits at this edge.
    pub container_frames: u64,
    /// Raw source interval consumed by the decoder.
    pub decoder_source_frames: IntegerRange,
    /// Raw source interval omitted by the container projection.
    pub container_source_frames: IntegerRange,
}

/// Front and back attribution for one media edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EditEdgeAttribution {
    /// Leading edge.
    pub front: EdgeAttribution,
    /// Trailing edge.
    pub back: EdgeAttribution,
}

/// One ordered presentation edit. Gaps intentionally have no sample range.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PresentationEdit {
    /// Movie-time gap; no synthetic source samples are created.
    Gap {
        /// Half-open movie-tick range.
        movie_ticks: IntegerRange,
    },
    /// Source media selected by the container.
    Media {
        /// Half-open movie-tick range.
        movie_ticks: IntegerRange,
        /// Half-open original raw-frame range.
        raw_frames: IntegerRange,
        /// Half-open range relative to the first delivered decoder frame.
        delivered_frames: IntegerRange,
        /// Attribution of excluded leading and trailing source intervals.
        edges: EditEdgeAttribution,
    },
}

/// Edit disposition for the selected audio track.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum PresentationDisposition {
    /// No edit list was declared; decoder output is the observed PCM.
    NoEdits,
    /// An edit list was declared with zero entries.
    DeclaredEmpty,
    /// Ordered edits were projected onto source and delivered frame axes.
    Edits {
        /// Ordered edits, including gaps and repetitions.
        edits: Vec<PresentationEdit>,
    },
}

/// Whether stored PCM is decoder-observed or container-selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PcmBasis {
    /// No edit selection changed the decoder output.
    ObservedDecoderOutput,
    /// The edit list selected, repeated, or omitted source intervals.
    EditListSelection,
}

/// Raw-to-presentation map for the selected audio track.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AudioPresentationMap {
    /// Map schema version.
    pub schema_version: u32,
    /// Zero-based container track order index.
    pub track_index: u32,
    /// Movie ticks per second.
    pub movie_timescale: u32,
    /// Media ticks per second.
    pub media_timescale: u32,
    /// PCM sample frames per second.
    pub sample_rate: u32,
    /// Frames before decoder edge consumption.
    pub raw_frames: u64,
    /// Frames actually consumed by the decoder at the front.
    pub decoder_front_frames: u64,
    /// Frames actually consumed by the decoder at the back.
    pub decoder_back_frames: u64,
    /// Frames delivered by the decoder before container edit selection.
    pub delivered_frames: u64,
    /// Whether the PCM payload is observed decoder output or edit-selected.
    pub pcm_basis: PcmBasis,
    /// Ordered presentation disposition.
    pub disposition: PresentationDisposition,
}

fn range(start: u64, end: u64) -> IntegerRange {
    IntegerRange { start, end }
}

fn timing_unsupported(reason: impl Into<String>) -> MediaError {
    MediaError::input_unavailable(format!("mp4 edit timing unsupported: {}", reason.into()))
}

fn edge_attribution(
    decoder_frames: u64,
    container_frames: u64,
    decoder_source_frames: IntegerRange,
    container_source_frames: IntegerRange,
) -> EdgeAttribution {
    EdgeAttribution {
        applied_by: if container_frames != 0 {
            AppliedBy::Container
        } else if decoder_frames != 0 {
            AppliedBy::Decoder
        } else {
            AppliedBy::None
        },
        decoder_frames,
        container_frames,
        decoder_source_frames,
        container_source_frames,
    }
}

fn edges(
    projection: &AudioEditProjection,
    raw_frames: std::ops::Range<u64>,
    applied: ruviform_media_io::AppliedEdges,
) -> Result<EditEdgeAttribution, MediaError> {
    let extent = projection.extent;
    let available_end = extent
        .raw_frames
        .checked_sub(extent.decoder_back)
        .ok_or_else(|| timing_unsupported("decoder back trim exceeds raw extent"))?;
    if raw_frames.start < extent.decoder_front
        || raw_frames.end > available_end
        || applied.additional_front != raw_frames.start - extent.decoder_front
        || applied.additional_back != available_end - raw_frames.end
        || applied.decoder_front != extent.decoder_front
        || applied.decoder_back != extent.decoder_back
    {
        return Err(timing_unsupported(
            "projection edge evidence is inconsistent with the decoded extent",
        ));
    }
    Ok(EditEdgeAttribution {
        front: edge_attribution(
            extent.decoder_front,
            applied.additional_front,
            range(0, extent.decoder_front),
            range(extent.decoder_front, raw_frames.start),
        ),
        back: edge_attribution(
            extent.decoder_back,
            applied.additional_back,
            range(available_end, extent.raw_frames),
            range(raw_frames.end, available_end),
        ),
    })
}

/// Convert the Ruviform projection into AudioLens's persisted, serde-stable map.
pub(crate) fn presentation_map(
    projection: &AudioEditProjection,
) -> Result<AudioPresentationMap, MediaError> {
    let disposition = match &projection.disposition {
        EditDisposition::NoEdits => PresentationDisposition::NoEdits,
        EditDisposition::DeclaredEmpty => PresentationDisposition::DeclaredEmpty,
        EditDisposition::Edits(projected) => {
            let mut edits = Vec::with_capacity(projected.len());
            for edit in projected {
                let mapped = match edit {
                    AudioEdit::Gap { movie_ticks } => PresentationEdit::Gap {
                        movie_ticks: range(movie_ticks.start, movie_ticks.end),
                    },
                    AudioEdit::Media {
                        movie_ticks,
                        raw_frames,
                        delivered_frames,
                        applied_edges,
                    } => PresentationEdit::Media {
                        movie_ticks: range(movie_ticks.start, movie_ticks.end),
                        raw_frames: range(raw_frames.start, raw_frames.end),
                        delivered_frames: range(delivered_frames.start, delivered_frames.end),
                        edges: edges(projection, raw_frames.clone(), *applied_edges)?,
                    },
                    _ => {
                        return Err(timing_unsupported("unknown Ruviform audio edit variant"));
                    }
                };
                edits.push(mapped);
            }
            PresentationDisposition::Edits { edits }
        }
        _ => {
            return Err(timing_unsupported("unknown Ruviform edit disposition"));
        }
    };
    let pcm_basis = match disposition {
        PresentationDisposition::NoEdits => PcmBasis::ObservedDecoderOutput,
        _ => PcmBasis::EditListSelection,
    };
    Ok(AudioPresentationMap {
        schema_version: 1,
        track_index: projection.track_index,
        movie_timescale: projection.movie_timescale,
        media_timescale: projection.media_timescale,
        sample_rate: projection.rate.get(),
        raw_frames: projection.extent.raw_frames,
        decoder_front_frames: projection.extent.decoder_front,
        decoder_back_frames: projection.extent.decoder_back,
        delivered_frames: projection.extent.delivered_frames,
        pcm_basis,
        disposition,
    })
}

fn checked_sample_range(
    frames: std::ops::Range<u64>,
    channels: usize,
    available_samples: usize,
) -> Result<std::ops::Range<usize>, MediaError> {
    let start = frames
        .start
        .checked_mul(channels as u64)
        .and_then(|v| usize::try_from(v).ok())
        .ok_or_else(|| timing_unsupported("edit sample start overflows"))?;
    let end = frames
        .end
        .checked_mul(channels as u64)
        .and_then(|v| usize::try_from(v).ok())
        .ok_or_else(|| timing_unsupported("edit sample end overflows"))?;
    if start > end || end > available_samples {
        return Err(timing_unsupported(
            "projected edit range is outside the delivered PCM",
        ));
    }
    Ok(start..end)
}

/// Apply each projected media interval once to interleaved decoded PCM.
/// Gaps contribute no samples; repeated media intervals are repeated
/// because that is the declared presentation behavior.
pub(crate) fn apply_audio_edit_projection(
    audio: &mut DecodedAudio,
    projection: &AudioEditProjection,
) -> Result<AudioPresentationMap, MediaError> {
    let map = presentation_map(projection)?;
    let channels = usize::from(audio.channels);
    if channels == 0 || !audio.samples.len().is_multiple_of(channels) {
        return Err(MediaError::malformed(
            "decoded PCM violates interleaved channel layout before edit projection",
        ));
    }
    let delivered_frames = (audio.samples.len() / channels) as u64;
    if delivered_frames != projection.extent.delivered_frames {
        return Err(timing_unsupported(
            "decoded frame count does not match the proven extent",
        ));
    }
    match &projection.disposition {
        EditDisposition::NoEdits => {}
        EditDisposition::DeclaredEmpty => audio.samples.clear(),
        EditDisposition::Edits(edits) => {
            let source = std::mem::take(&mut audio.samples);
            let mut output = Vec::new();
            for edit in edits {
                let AudioEdit::Media {
                    delivered_frames, ..
                } = edit
                else {
                    continue;
                };
                let sample_range =
                    checked_sample_range(delivered_frames.clone(), channels, source.len())?;
                output
                    .try_reserve_exact(sample_range.end - sample_range.start)
                    .map_err(|_| timing_unsupported("edit-selected PCM allocation failed"))?;
                output.extend_from_slice(&source[sample_range]);
            }
            audio.samples = output;
        }
        _ => {
            return Err(timing_unsupported("unknown Ruviform edit disposition"));
        }
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruviform_audio_core::SampleRate;
    use ruviform_media_core::Fact;
    use ruviform_media_io::{
        DecodedExtent, IsobmffEditList, IsobmffEditListEntry, IsobmffMediaHeaderFacts,
        IsobmffMovieFacts, IsobmffTrackFacts, project_audio_edits,
    };

    fn projection_result(
        entries: Vec<IsobmffEditListEntry>,
        movie_timescale: u32,
        media_timescale: u32,
        media_duration: u64,
        rate: u32,
        extent: DecodedExtent,
    ) -> ruviform_media_io::Result<AudioEditProjection> {
        let movie = IsobmffMovieFacts {
            version: 0,
            timescale: movie_timescale,
            duration: 0,
        };
        let track = IsobmffTrackFacts {
            index: 0,
            track_id: Fact::Known(1),
            handler: Fact::Known(*b"soun"),
            media: Fact::Known(IsobmffMediaHeaderFacts {
                version: 0,
                timescale: media_timescale,
                duration: media_duration,
                language_packed: 0,
                language: "und".into(),
            }),
            movie_duration: Fact::NotDeclared,
            codec: Fact::NotDeclared,
            sample_entries: Fact::NotDeclared,
            edit_list: Fact::Known(IsobmffEditList {
                version: 0,
                entries,
            }),
            sync_samples: Fact::NotDeclared,
            sample_count: Fact::NotDeclared,
            sample_table: Fact::NotDeclared,
        };
        project_audio_edits(&movie, &track, SampleRate::new(rate).unwrap(), extent, 1024)
    }

    fn edits(entries: &[(u64, i64)]) -> Vec<IsobmffEditListEntry> {
        entries
            .iter()
            .map(|&(segment_duration, media_time)| IsobmffEditListEntry {
                segment_duration,
                media_time,
                media_rate_integer: 1,
                media_rate_fraction: 0,
            })
            .collect()
    }

    fn audio(extent: DecodedExtent, channels: u16) -> DecodedAudio {
        let first = extent.decoder_front;
        let mut samples = Vec::new();
        for frame in first..first + extent.delivered_frames {
            for _ in 0..channels {
                samples.push(frame as f64);
            }
        }
        DecodedAudio {
            samples,
            channels,
            sample_rate: 48_000,
            bits_per_sample: 32,
            sample_format: crate::SampleFormat::Float32,
            codec: "aac".into(),
        }
    }

    fn aac_projection(extent: DecodedExtent) -> AudioEditProjection {
        projection_result(
            edits(&[(250, -1), (1000, 1024)]),
            1000,
            48_000,
            49_536,
            48_000,
            extent,
        )
        .unwrap()
    }

    #[test]
    fn leading_gap_and_container_edges_crop_exactly_once() {
        let extent = DecodedExtent::new(49_536, 0, 0, 49_536).unwrap();
        let projection = aac_projection(extent);
        let mut pcm = audio(extent, 1);
        let map = apply_audio_edit_projection(&mut pcm, &projection).unwrap();
        assert_eq!(pcm.samples.len(), 48_000);
        assert_eq!(pcm.samples.first(), Some(&1024.0));
        assert_eq!(pcm.samples.last(), Some(&49_023.0));
        let PresentationDisposition::Edits { edits } = &map.disposition else {
            panic!()
        };
        assert_eq!(
            edits[0],
            PresentationEdit::Gap {
                movie_ticks: range(0, 250)
            }
        );
        let PresentationEdit::Media {
            movie_ticks,
            raw_frames,
            delivered_frames,
            edges,
        } = edits[1]
        else {
            panic!()
        };
        assert_eq!(movie_ticks, range(250, 1250));
        assert_eq!(raw_frames, range(1024, 49_024));
        assert_eq!(delivered_frames, range(1024, 49_024));
        assert_eq!(edges.front.applied_by, AppliedBy::Container);
        assert_eq!(edges.front.container_frames, 1024);
        assert_eq!(edges.back.container_frames, 512);
    }

    #[test]
    fn decoder_applied_trim_is_not_subtracted_again() {
        let extent = DecodedExtent::new(49_536, 1024, 512, 48_000).unwrap();
        let projection = aac_projection(extent);
        let mut pcm = audio(extent, 1);
        let map = apply_audio_edit_projection(&mut pcm, &projection).unwrap();
        assert_eq!(pcm.samples.len(), 48_000);
        assert_eq!(pcm.samples.first(), Some(&1024.0));
        assert_eq!(pcm.samples.last(), Some(&49_023.0));
        let PresentationDisposition::Edits { edits } = &map.disposition else {
            panic!()
        };
        let PresentationEdit::Media {
            delivered_frames,
            edges,
            ..
        } = edits[1]
        else {
            panic!()
        };
        assert_eq!(delivered_frames, range(0, 48_000));
        assert_eq!(edges.front.applied_by, AppliedBy::Decoder);
        assert_eq!(edges.front.decoder_source_frames, range(0, 1024));
        assert_eq!(edges.back.applied_by, AppliedBy::Decoder);
        assert_eq!(edges.back.decoder_source_frames, range(49_024, 49_536));
    }

    #[test]
    fn double_application_is_rejected_before_crop() {
        let extent = DecodedExtent::new(49_536, 1024, 512, 48_000).unwrap();
        let projection = aac_projection(extent);
        let mut pcm = audio(extent, 1);
        // Negative oracle: the legacy behavior subtracts the edit-list offset
        // again even though the decoder already consumed those edge frames.
        pcm.samples.drain(..1024);
        let error = apply_audio_edit_projection(&mut pcm, &projection).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("decoded frame count does not match the proven extent"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn decoder_front_beyond_edit_start_is_rejected() {
        let extent = DecodedExtent::new(49_536, 1025, 0, 48_511).unwrap();
        assert!(
            projection_result(
                edits(&[(250, -1), (1000, 1024)]),
                1000,
                48_000,
                49_536,
                48_000,
                extent,
            )
            .is_err()
        );
    }

    #[test]
    fn multiple_segments_repeat_media_and_gaps_create_no_samples() {
        let extent = DecodedExtent::new(100, 0, 0, 100).unwrap();
        let projection = projection_result(
            edits(&[(10, 5), (3, -1), (10, 5), (10, 40)]),
            48_000,
            48_000,
            100,
            48_000,
            extent,
        )
        .unwrap();
        let mut pcm = audio(extent, 1);
        apply_audio_edit_projection(&mut pcm, &projection).unwrap();
        let expected: Vec<f64> = (5..15)
            .chain(5..15)
            .chain(40..50)
            .map(|v| v as f64)
            .collect();
        assert_eq!(pcm.samples, expected);
    }

    #[test]
    fn media_ranges_crop_interleaved_channels_as_whole_frames() {
        let extent = DecodedExtent::new(4, 0, 0, 4).unwrap();
        let projection =
            projection_result(edits(&[(2, 2)]), 48_000, 48_000, 4, 48_000, extent).unwrap();
        let mut pcm = audio(extent, 2);
        apply_audio_edit_projection(&mut pcm, &projection).unwrap();
        assert_eq!(pcm.samples, vec![2.0, 2.0, 3.0, 3.0]);
    }

    #[test]
    fn uneven_channel_payload_is_rejected_instead_of_shortened() {
        let extent = DecodedExtent::new(4, 0, 0, 4).unwrap();
        let projection =
            projection_result(edits(&[(2, 2)]), 48_000, 48_000, 4, 48_000, extent).unwrap();
        let mut pcm = audio(extent, 2);
        pcm.samples.pop();
        let error = apply_audio_edit_projection(&mut pcm, &projection).unwrap_err();
        assert!(
            error.to_string().contains("interleaved channel layout"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn explicit_empty_edit_list_selects_no_samples() {
        let extent = DecodedExtent::new(100, 0, 0, 100).unwrap();
        let projection =
            projection_result(edits(&[]), 48_000, 48_000, 100, 48_000, extent).unwrap();
        let mut pcm = audio(extent, 1);
        let map = apply_audio_edit_projection(&mut pcm, &projection).unwrap();
        assert!(pcm.samples.is_empty());
        assert_eq!(map.disposition, PresentationDisposition::DeclaredEmpty);
    }

    #[test]
    fn fractional_movie_boundaries_use_absolute_ceiling() {
        let entries = (0..10)
            .map(|k| IsobmffEditListEntry {
                segment_duration: 1,
                media_time: k * 48,
                media_rate_integer: 1,
                media_rate_fraction: 0,
            })
            .collect();
        let extent = DecodedExtent::new(441, 0, 0, 441).unwrap();
        let projection = projection_result(entries, 1000, 48_000, 480, 44_100, extent).unwrap();
        let map = presentation_map(&projection).unwrap();
        let PresentationDisposition::Edits { edits } = map.disposition else {
            panic!()
        };
        let ends = [0, 45, 89, 133, 177, 221, 265, 309, 353, 397, 441];
        for (edit, pair) in edits.iter().zip(ends.windows(2)) {
            let PresentationEdit::Media { raw_frames, .. } = edit else {
                panic!()
            };
            assert_eq!(*raw_frames, range(pair[0], pair[1]));
        }
    }
}

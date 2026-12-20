//! `Ingest` stage implementation: detect, decode, hash, annotate, and
//! register artifacts through the manifest.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use al_core::{InputId, StageKind};
use al_job::manifest::ArtifactRecord;
use al_job::stage::{Stage, StageContext, StageError};

use al_core::sha256_hex;

use crate::decoder::{DecodeRequest, DecoderRegistry, IngestResult};
use crate::dictionary::Dictionary;
use crate::metadata::{AudioMetadata, IntegrityObservation};
use crate::video::{VideoFeatureArtifact, VideoFeatureConfig, VideoFeatureReport};

/// Per-input pinned stream selection from `config.ingest.streams`.
/// Indices are container positions (AVI `strl` order, MP4 `trak` order),
/// never decoder handles, track ids, or language ordering.
#[derive(Debug, Clone, Copy, Default)]
struct StreamSelection {
    audio: Option<u32>,
    video: Option<u32>,
}

fn stream_index(
    value: &serde_json::Value,
    input_id: &InputId,
    kind: &str,
) -> Result<u32, StageError> {
    match value {
        serde_json::Value::Number(n) => n
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .ok_or_else(|| {
                StageError::new(
                    StageKind::Ingest,
                    format!("invalid ingest.streams.{input_id}.{kind}: expected u32 container stream index"),
                )
            }),
        _ => Err(StageError::new(
            StageKind::Ingest,
            format!("invalid ingest.streams.{input_id}.{kind}: expected u32 container stream index"),
        )),
    }
}

/// Validate the complete selection map before any artifact is published.
/// Keys must be pinned input ids declared by the job; values may contain
/// only integer `audio`/`video` container positions. Missing inputs keep
/// the historical default selection.
fn stream_selections(
    config: &serde_json::Value,
    inputs: &[al_job::job::JobInput],
) -> Result<BTreeMap<InputId, StreamSelection>, StageError> {
    let mut out = BTreeMap::new();
    let Some(ingest) = config.get("ingest") else {
        return Ok(out);
    };
    if !ingest.is_object() {
        return Err(StageError::new(
            StageKind::Ingest,
            "invalid ingest: expected object",
        ));
    }
    let Some(streams) = ingest.get("streams") else {
        return Ok(out);
    };
    let Some(entries) = streams.as_object() else {
        return Err(StageError::new(
            StageKind::Ingest,
            "invalid ingest.streams: expected object keyed by pinned JobInput ID",
        ));
    };
    for (key, value) in entries {
        let input_id = InputId::parse(key).map_err(|e| {
            StageError::new(
                StageKind::Ingest,
                format!("invalid ingest.streams key {key:?}: {e}"),
            )
        })?;
        if !inputs.iter().any(|input| input.input_id == input_id) {
            return Err(StageError::new(
                StageKind::Ingest,
                format!("invalid ingest.streams key {key:?}: no such pinned JobInput ID"),
            ));
        }
        let Some(object) = value.as_object() else {
            return Err(StageError::new(
                StageKind::Ingest,
                format!("invalid ingest.streams.{input_id}: expected object"),
            ));
        };
        for field in object.keys() {
            if field != "audio" && field != "video" {
                return Err(StageError::new(
                    StageKind::Ingest,
                    format!(
                        "invalid ingest.streams.{input_id}.{field}: unknown stream selection key"
                    ),
                ));
            }
        }
        let selection = StreamSelection {
            audio: match object.get("audio") {
                Some(value) => Some(stream_index(value, &input_id, "audio")?),
                None => None,
            },
            video: match object.get("video") {
                Some(value) => Some(stream_index(value, &input_id, "video")?),
                None => None,
            },
        };
        out.insert(input_id, selection);
    }
    Ok(out)
}

/// Ingest stage: decodes declared inputs into pre-normalization PCM plus
/// metadata/annotation artifacts registered in the manifest.
///
/// A `None` dictionary simply produces no annotations; raw measurements
/// are always recorded.
#[derive(Debug, Default)]
pub struct IngestStage {
    dictionary: Option<Dictionary>,
}

impl IngestStage {
    /// Stage with no artifact dictionary.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stage that annotates observations with `dictionary`.
    pub fn with_dictionary(dictionary: Dictionary) -> Self {
        Self {
            dictionary: Some(dictionary),
        }
    }

    /// Stage that loads a dictionary from an explicit file path.
    /// A missing or unreadable file is an explicit error — an explicit
    /// configuration must not silently degrade to "no dictionary".
    pub fn with_dictionary_file(path: impl Into<PathBuf>) -> Result<Self, StageError> {
        let path = path.into();
        let dictionary = Dictionary::load(&path).map_err(|e| {
            StageError::new(
                StageKind::Ingest,
                format!("cannot load dictionary {}: {e}", path.display()),
            )
        })?;
        Ok(Self::with_dictionary(dictionary))
    }

    fn ingest_input(
        &self,
        input: &al_job::job::JobInput,
        video_cfg: &VideoFeatureConfig,
        selections: &BTreeMap<InputId, StreamSelection>,
        ctx: &StageContext<'_>,
    ) -> Result<Vec<ArtifactRecord>, StageError> {
        let span = tracing::info_span!(
            "media::ingest",
            input_id = %input.input_id,
            len = tracing::field::Empty,
            sha256 = tracing::field::Empty
        );
        let _enter = span.enter();
        let path = &input.path;
        let bytes = fs::read(path).map_err(|e| {
            StageError::new(
                StageKind::Ingest,
                format!(
                    "decode/input unavailable: cannot read {}: {e}",
                    path.display()
                ),
            )
        })?;
        span.record("len", bytes.len());
        let source_hash = sha256_hex(&bytes);
        span.record("sha256", source_hash.as_str());

        // The job pins input content at creation; a resume must not
        // silently ingest a replaced file under the same job id. An
        // unpinned input is an error, not a skip — the runner validates
        // this too, but the stage does not rely on that.
        let Some(expected) = &input.source_sha256 else {
            return Err(StageError::new(
                StageKind::Ingest,
                format!("input {} has no pinned source hash", path.display()),
            ));
        };
        if *expected != source_hash {
            return Err(StageError::new(
                StageKind::Ingest,
                format!(
                    "input content changed since job creation: {} \
                     (expected sha256 {expected}, got {source_hash})",
                    path.display()
                ),
            ));
        }

        let selection = selections.get(&input.input_id).copied().unwrap_or_default();
        let request = DecodeRequest {
            audio_stream: selection.audio,
            video_stream: selection.video,
            video_config: video_cfg.clone(),
            ..Default::default()
        };
        // Issue #100: ingest decode goes through the Ruviform media-I/O
        // backends; container-fact observation stays on the AudioLens
        // parsers (boundary documented in ruviform_backend.rs, tracked
        // for removal by Issue #104).
        let registry = DecoderRegistry::ruviform();
        let media = registry.decode(&bytes, &request).map_err(|e| {
            StageError::new(
                StageKind::Ingest,
                format!(
                    "{} (input_id={}): {e}",
                    input.path.display(),
                    input.input_id
                ),
            )
        })?;
        self.ingest_decoded(input, media, source_hash, ctx)
    }

    /// Register artifacts for one input: `metadata.json` always (with
    /// `video`, `av_timing`, `video_features`, `mp4`, and `integrity`
    /// sections for containers that carry them), plus `decoded.f64le`
    /// and `video_features.json` when produced. The partial-ingest
    /// contract: decode unavailability is an integrity observation, not
    /// a stage failure, so metadata and timing artifacts persist
    /// independently of PCM. Shared by every supported container.
    fn ingest_decoded(
        &self,
        input: &al_job::job::JobInput,
        mut mux: IngestResult,
        source_hash: String,
        ctx: &StageContext<'_>,
    ) -> Result<Vec<ArtifactRecord>, StageError> {
        // 部分 ingest のポリシーは backend ID ではなくコンテナ観測で決定。
        if mux.container == "wav" && mux.audio.is_none() {
            return Err(StageError::new(
                StageKind::Ingest,
                "WAV audio decode unavailable",
            ));
        }
        let audio = mux.audio.take();
        let container = mux.container;
        let codec_for_annotation = audio
            .as_ref()
            .map(|a| a.codec.as_str())
            .or(mux.fallback_codec.as_deref());
        let annotations: Vec<crate::dictionary::Annotation> = self
            .dictionary
            .as_ref()
            .map(|d| d.annotate(codec_for_annotation, Some(container)))
            .unwrap_or_default();
        let dictionary_info = self.dictionary.as_ref().map(|d| {
            serde_json::json!({
                "version": d.version,
                "sha256": d.sha256,
                "entries": d.entries.len(),
            })
        });

        // Audio stream facts — absent when the container could not
        // decode its audio; the container name stays a sibling field so
        // `metadata.json` is meaningful either way.
        let audio_metadata = audio.as_ref().map(|a| AudioMetadata {
            codec: a.codec.clone(),
            sample_rate: a.sample_rate,
            channels: a.channels,
            sample_format: a.sample_format,
            frames: Some(a.frames()),
            duration_secs: a.duration_secs(),
            source_hash: source_hash.clone(),
            history: vec![],
        });

        // Missing observations are recorded once, structurally —
        // downstream stages read facts, not implied absence.
        let integrity: Vec<IntegrityObservation> = mux.integrity.clone();

        let job_dir = ctx.registry.job_dir();
        let input_dir = job_dir.join("inputs").join(input.input_id.as_str());
        fs::create_dir_all(&input_dir).map_err(|e| {
            StageError::new(StageKind::Ingest, format!("cannot create inputs dir: {e}"))
        })?;

        // Small record files publish with file + directory sync. The
        // large decoded PCM payload uses the relaxed tier instead: it
        // is regenerable from the source input, so its syncs are
        // skipped and resume's artifact verification re-runs the
        // stage if power loss dropped it after the manifest had
        // already recorded the stage Completed.

        // Link produced artifacts to the declared-input artifact so the
        // manifest lineage reaches back to the source file.
        let lineage: Vec<_> = ctx
            .manifest
            .input_artifact(&input.input_id)
            .into_iter()
            .collect();

        let mut records = Vec::new();
        if let Some(a) = audio.as_ref() {
            // `decoded_pcm` exists only when PCM was actually decoded;
            // a missing artifact is what `decode_input` reports as
            // `Ok(None)` → `DecodeInputUnavailable` downstream.
            let pcm_rel = PathBuf::from("inputs")
                .join(input.input_id.as_str())
                .join("decoded.f64le");
            let pcm_bytes: Vec<u8> = a.samples.iter().flat_map(|v| v.to_le_bytes()).collect();
            al_job::fsutil::publish_bytes(
                &job_dir.join(&pcm_rel),
                &pcm_bytes,
                al_job::fsutil::PublishOptions::new(
                    al_job::fsutil::PublishMode::Replace,
                    al_job::fsutil::Durability::BestEffort,
                ),
            )
            .map_err(|e| StageError::new(StageKind::Ingest, format!("cannot write PCM: {e}")))?;
            records.push(ArtifactRecord {
                artifact_id: ctx.registry.issue(),
                role: "decoded_pcm".into(),
                path: pcm_rel,
                produced_by: Some(StageKind::Ingest),
                inputs: lineage.clone(),
                params: serde_json::json!({
                    "codec": a.codec,
                    "sample_rate": a.sample_rate,
                    "channels": a.channels,
                    "byte_len": pcm_bytes.len() as u64,
                }),
            });
        }

        let meta_rel = PathBuf::from("inputs")
            .join(input.input_id.as_str())
            .join("metadata.json");
        let mut meta_json = serde_json::json!({
            "input_id": input.input_id,
            "role": input.role,
            "source_path": input.path,
            "source_hash": source_hash,
            "container": container,
            "streams": mux.streams,
            "audio": audio_metadata,
            "video": mux.video,
            "av_timing": mux.av_timing,
            "video_features": mux.video_features.as_ref().map(video_feature_summary),
            "mp4": mux.mp4,
            "integrity": integrity,
            "dictionary": dictionary_info,
            "annotations": annotations,
            "decoder": mux.provenance,
        });
        if let Some(wav) = mux.wav {
            meta_json["wav"] = serde_json::to_value(wav).map_err(|e| {
                StageError::new(
                    StageKind::Ingest,
                    format!("cannot serialize WAV container facts: {e}"),
                )
            })?;
        }
        if let Some(audio_presentation) = mux.audio_presentation {
            meta_json["audio_presentation"] =
                serde_json::to_value(audio_presentation).map_err(|e| {
                    StageError::new(
                        StageKind::Ingest,
                        format!("cannot serialize audio presentation: {e}"),
                    )
                })?;
        }
        let meta_text = serde_json::to_string_pretty(&meta_json).map_err(|e| {
            StageError::new(StageKind::Ingest, format!("cannot serialize metadata: {e}"))
        })?;
        al_job::fsutil::publish_bytes(
            &job_dir.join(&meta_rel),
            meta_text.as_bytes(),
            al_job::fsutil::PublishOptions::new(
                al_job::fsutil::PublishMode::Replace,
                al_job::fsutil::Durability::FileAndDirectorySync,
            ),
        )
        .map_err(|e| StageError::new(StageKind::Ingest, format!("cannot write metadata: {e}")))?;

        if let Some(features) = &mux.video_features {
            // Standalone `video_features.json` — cheap analysis reads
            // this artifact, not `metadata.json`, so the series does
            // not need to be duplicated into metadata.
            let vf_rel = PathBuf::from("inputs")
                .join(input.input_id.as_str())
                .join("video_features.json");
            let vf = VideoFeatureReport {
                input_id: input.input_id.to_string(),
                features: features.clone(),
            };
            let vf_text = serde_json::to_string_pretty(&vf).map_err(|e| {
                StageError::new(
                    StageKind::Ingest,
                    format!("cannot serialize video features: {e}"),
                )
            })?;
            al_job::fsutil::publish_bytes(
                &job_dir.join(&vf_rel),
                vf_text.as_bytes(),
                al_job::fsutil::PublishOptions::new(
                    al_job::fsutil::PublishMode::Replace,
                    al_job::fsutil::Durability::FileAndDirectorySync,
                ),
            )
            .map_err(|e| {
                StageError::new(
                    StageKind::Ingest,
                    format!("cannot write video features: {e}"),
                )
            })?;
            records.push(ArtifactRecord {
                artifact_id: ctx.registry.issue(),
                role: "video_features".into(),
                path: vf_rel,
                produced_by: Some(StageKind::Ingest),
                inputs: lineage.clone(),
                params: video_feature_summary(features),
            });
        }

        if let Some(thumbs) = &mux.video_thumbs {
            // Preview thumbnails ride alongside `video_features.json`
            // so the dataset/report can render the decoded stream
            // without re-decoding the container.
            let vt_rel = PathBuf::from("inputs")
                .join(input.input_id.as_str())
                .join("video_thumbs.json");
            let vt_text = serde_json::to_string_pretty(&serde_json::json!({
                "input_id": input.input_id,
                "thumbs": thumbs,
            }))
            .map_err(|e| {
                StageError::new(
                    StageKind::Ingest,
                    format!("cannot serialize video thumbs: {e}"),
                )
            })?;
            al_job::fsutil::publish_bytes(
                &job_dir.join(&vt_rel),
                vt_text.as_bytes(),
                al_job::fsutil::PublishOptions::new(
                    al_job::fsutil::PublishMode::Replace,
                    al_job::fsutil::Durability::FileAndDirectorySync,
                ),
            )
            .map_err(|e| {
                StageError::new(StageKind::Ingest, format!("cannot write video thumbs: {e}"))
            })?;
            records.push(ArtifactRecord {
                artifact_id: ctx.registry.issue(),
                role: "video_thumbs".into(),
                path: vt_rel,
                produced_by: Some(StageKind::Ingest),
                inputs: lineage.clone(),
                params: serde_json::json!({
                    "frames": thumbs.frame_indices.len(),
                    "width": thumbs.width,
                    "height": thumbs.height,
                }),
            });
        }

        records.push(ArtifactRecord {
            artifact_id: ctx.registry.issue(),
            role: "ingest_metadata".into(),
            path: meta_rel,
            produced_by: Some(StageKind::Ingest),
            inputs: lineage,
            params: serde_json::json!({
                "source_hash": source_hash,
                "annotation_count": annotations.len(),
                "dictionary_version": self
                    .dictionary
                    .as_ref()
                    .map(|d| d.version.clone()),
                "dictionary_sha256": self
                    .dictionary
                    .as_ref()
                    .map(|d| d.sha256.clone()),
            }),
        });
        for record in &mut records {
            if let Some(params) = record.params.as_object_mut() {
                params.insert(
                    "decoder".into(),
                    serde_json::to_value(&mux.provenance).map_err(|e| {
                        StageError::new(
                            StageKind::Ingest,
                            format!("cannot serialize decoder provenance: {e}"),
                        )
                    })?,
                );
            }
        }
        Ok(records)
    }
}

/// Compact `video_features` summary for `metadata.json` and the
/// artifact record's `params` — status plus frame/event counts, never
/// the full series (that lives in `video_features.json`).
fn video_feature_summary(features: &VideoFeatureArtifact) -> serde_json::Value {
    match features {
        VideoFeatureArtifact::Decoded(f) => serde_json::json!({
            "status": "decoded",
            "stream": f.stream,
            "codec": f.codec,
            "frames": f.luminance.len(),
            "events": f.events.len(),
        }),
        VideoFeatureArtifact::Unavailable {
            stream,
            codec,
            reason,
        } => serde_json::json!({
            "status": "unavailable",
            "stream": stream,
            "codec": codec,
            "reason": reason,
        }),
    }
}

impl Stage for IngestStage {
    fn kind(&self) -> StageKind {
        StageKind::Ingest
    }

    fn run(&mut self, ctx: &StageContext<'_>) -> Result<Vec<ArtifactRecord>, StageError> {
        let video_cfg = VideoFeatureConfig::from_job(ctx.config)
            .map_err(|e| StageError::new(StageKind::Ingest, e))?;
        let selections = stream_selections(ctx.config, &ctx.manifest.inputs)?;
        let mut records = Vec::new();
        for input in &ctx.manifest.inputs {
            records.extend(self.ingest_input(input, &video_cfg, &selections, ctx)?);
        }
        Ok(records)
    }
}

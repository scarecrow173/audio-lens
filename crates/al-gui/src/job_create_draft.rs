//! Job 作成フォームの draft モデル。
//!
//! ruviform の `Input` は 1 回の submit で 1 param しか発行できないため、
//! フォーム全体の入力はここへ集約する。文字列の解釈は CLI と同じ
//! `al-service` の parser を使い、view/renderer の入力保持とは別の
//! 製品側正本として扱う。

use std::collections::HashSet;

use al_core::{InputId, InputRole, StageKind};
use al_service::{parse_input_parts, parse_stage};
use serde_json::{Value, json};

/// フォームの stage 未入力時の既定: Ingest から Dataset まで。
/// MVP spec の「Dataset まで+解析系」に合わせ、Export は既定に含めない。
/// CLI の `default_stage_kinds`(全 pipeline)とは意図的に異なる明示既定。
#[must_use]
pub fn job_create_default_stage_kinds() -> Vec<StageKind> {
    StageKind::PIPELINE_ORDER
        .iter()
        .copied()
        .filter(|kind| *kind != StageKind::Export)
        .collect()
}

fn stage_name(kind: StageKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .expect("stage kind serializes to a string")
}

/// フォーム既定 stage の comma-separated 表示。
#[must_use]
pub fn job_create_default_stages_text() -> String {
    job_create_default_stage_kinds()
        .into_iter()
        .map(stage_name)
        .collect::<Vec<_>>()
        .join(",")
}

/// role 入力欄に表示する serde vocabulary。
#[must_use]
pub fn input_role_vocabulary() -> String {
    [
        InputRole::CaptureBug,
        InputRole::CaptureReference,
        InputRole::SourceAsset,
        InputRole::Other,
    ]
    .into_iter()
    .map(|role| {
        serde_json::to_value(role)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .expect("input role serializes to a string")
    })
    .collect::<Vec<_>>()
    .join(" / ")
}

fn parse_stage_list(raw: &str) -> Result<Vec<StageKind>, String> {
    raw.split(',')
        .map(|part| {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                Err("stage list contains an empty element".to_string())
            } else {
                parse_stage(trimmed)
            }
        })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct InputDraft {
    path: String,
    role: String,
    input_id: String,
}

/// Job 作成フォームの draft。service が single-window MVP の正本として保持する。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobCreateDraft {
    inputs: Vec<InputDraft>,
    stages: String,
    config_path: String,
}

impl Default for JobCreateDraft {
    fn default() -> Self {
        Self {
            inputs: vec![InputDraft::default()],
            stages: String::new(),
            config_path: String::new(),
        }
    }
}

impl JobCreateDraft {
    /// 入力行数。
    #[must_use]
    pub fn input_count(&self) -> usize {
        self.inputs.len()
    }

    /// 空の入力行を追加する。
    pub fn add_input(&mut self) {
        self.inputs.push(InputDraft::default());
    }

    fn input_mut(&mut self, row: usize) -> Result<&mut InputDraft, String> {
        let len = self.inputs.len();
        self.inputs
            .get_mut(row)
            .ok_or_else(|| format!("input row {row} is outside {len} rows"))
    }

    /// 入力行の path を設定する。存在確認は run 時の JobDefinition に委ねる。
    pub fn set_path(&mut self, row: usize, value: String) -> Result<(), String> {
        self.input_mut(row)?.path = value;
        Ok(())
    }

    /// 入力行の role を設定し、serde vocabulary の検証結果を返す。
    /// 不正値も draft に残し、古い正常値で run が通ることを防ぐ。
    pub fn set_role(&mut self, row: usize, value: String) -> Result<(), String> {
        let validation = serde_json::from_value::<InputRole>(Value::String(value.clone()))
            .map_err(|_| format!("unknown input role {value:?}"));
        self.input_mut(row)?.role = value;
        validation.map(|_| ())
    }

    /// 入力行の任意 input_id を設定する。空文字は未指定へ戻す。
    /// 不正値も draft に残し、古い正常値で run が通ることを防ぐ。
    pub fn set_input_id(&mut self, row: usize, value: String) -> Result<(), String> {
        let validation = if value.is_empty() {
            Ok(())
        } else {
            InputId::parse(&value)
                .map(|_| ())
                .map_err(|e| format!("invalid input_id {value:?}: {e}"))
        };
        self.input_mut(row)?.input_id = value;
        validation
    }

    /// stage 欄を CLI と同じ comma-separated 構文で検証して設定する。
    /// 空文字はフォーム既定へ戻す。不正値も draft に残し、古い正常値で
    /// run が通ることを防ぐ。
    pub fn set_stages(&mut self, value: String) -> Result<(), String> {
        let validation = if value.is_empty() {
            Ok(())
        } else {
            parse_stage_list(&value).map(|_| ())
        };
        self.stages = value;
        validation
    }

    /// config path を設定する。読み出しと JSON 検証は run 時に行う。
    pub fn set_config_path(&mut self, value: String) {
        self.config_path = value;
    }

    /// draft を `al.job.run` op params へ写す。不完全な入力はここで拒否する。
    pub fn run_params(&self) -> Result<Value, String> {
        if self.inputs.is_empty() {
            return Err("at least one input row is required".to_string());
        }
        let mut explicit_ids = HashSet::new();
        let mut inputs = Vec::with_capacity(self.inputs.len());
        for (row, input) in self.inputs.iter().enumerate() {
            if input.path.trim().is_empty() {
                return Err(format!("input row {row} path is required"));
            }
            if input.role.is_empty() {
                return Err(format!("input row {row} role is required"));
            }
            parse_input_parts(&input.role, &input.path)?;
            if input.input_id.is_empty() {
                inputs.push(json!({
                    "role": input.role,
                    "path": input.path,
                }));
            } else {
                let id = InputId::parse(&input.input_id)
                    .map_err(|e| format!("invalid input_id {:?}: {e}", input.input_id))?;
                if !explicit_ids.insert(id) {
                    return Err(format!("input_id {:?} is duplicated", input.input_id));
                }
                inputs.push(json!({
                    "role": input.role,
                    "path": input.path,
                    "input_id": input.input_id,
                }));
            }
        }
        let stages = if self.stages.is_empty() {
            job_create_default_stage_kinds()
        } else {
            parse_stage_list(&self.stages)?
        };
        let stages = stages
            .into_iter()
            .map(|kind| serde_json::to_value(kind).expect("stage kind serializes"))
            .collect::<Vec<_>>();
        let mut params = json!({
            "inputs": inputs,
            "stages": stages,
        });
        if !self.config_path.is_empty() {
            params["config_path"] = Value::String(self.config_path.clone());
        }
        Ok(params)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_stages_mean_the_explicit_form_default() {
        let draft = JobCreateDraft::default();
        let params = draft.run_params().unwrap_err();
        assert!(params.contains("path is required"));
        assert_eq!(
            job_create_default_stages_text(),
            "ingest,locate,cheap_analysis,reference_analysis,expensive_analysis,dataset"
        );
    }

    #[test]
    fn blank_run_stages_expand_to_the_form_default_without_export() {
        let mut draft = JobCreateDraft::default();
        draft.set_path(0, "capture.wav".to_string()).unwrap();
        draft.set_role(0, "capture_bug".to_string()).unwrap();
        let params = draft.run_params().unwrap();
        assert_eq!(
            params["stages"],
            serde_json::json!([
                "ingest",
                "locate",
                "cheap_analysis",
                "reference_analysis",
                "expensive_analysis",
                "dataset"
            ])
        );
        assert!(params.get("config_path").is_none());
        assert!(params["inputs"][0].get("input_id").is_none());
    }

    #[test]
    fn stage_list_uses_the_cli_comma_syntax() {
        let mut draft = JobCreateDraft::default();
        draft.set_stages("ingest,dataset".to_string()).unwrap();
        draft.set_stages(" ingest, dataset ".to_string()).unwrap();
        assert!(draft.set_stages("ingest,nope".to_string()).is_err());
        assert!(draft.set_stages("ingest,,dataset".to_string()).is_err());
    }

    #[test]
    fn role_delimiter_injection_cannot_run_and_drive_letter_paths_pass_through() {
        // `capture_bug:C` + `\x.wav` は連結すると `capture_bug:C:\x.wav` として
        // 解釈できてしまう delimiter injection。draft は role と path を
        // 連結しないため、run_params は role 不正を正直に返す。
        let mut draft = JobCreateDraft::default();
        draft.set_path(0, "\\x.wav".to_string()).unwrap();
        assert!(draft.set_role(0, "capture_bug:C".to_string()).is_err());
        let err = draft.run_params().unwrap_err();
        assert!(err.contains("unknown input role"), "{err}");

        // valid な role と drive-letter を含む Windows path は変化せず通る。
        let mut draft = JobCreateDraft::default();
        draft.set_path(0, "C:\\media\\cap.wav".to_string()).unwrap();
        draft.set_role(0, "capture_bug".to_string()).unwrap();
        let params = draft.run_params().unwrap();
        assert_eq!(params["inputs"][0]["path"], "C:\\media\\cap.wav");
        assert_eq!(params["inputs"][0]["role"], "capture_bug");
    }

    #[test]
    fn invalid_edits_replace_the_prior_valid_value_so_run_cannot_use_it() {
        let mut draft = JobCreateDraft::default();
        draft.set_path(0, "capture.wav".to_string()).unwrap();
        draft.set_role(0, "capture_bug".to_string()).unwrap();
        assert!(draft.set_role(0, "source_reference".to_string()).is_err());
        assert!(
            draft
                .run_params()
                .unwrap_err()
                .contains("unknown input role")
        );

        let mut draft = JobCreateDraft::default();
        draft.set_path(0, "capture.wav".to_string()).unwrap();
        draft.set_role(0, "capture_bug".to_string()).unwrap();
        draft
            .set_input_id(0, InputId::new().as_str().to_string())
            .unwrap();
        assert!(
            draft
                .set_input_id(0, "not-an-input-id".to_string())
                .is_err()
        );
        assert!(draft.run_params().unwrap_err().contains("invalid input_id"));

        let mut draft = JobCreateDraft::default();
        draft.set_path(0, "capture.wav".to_string()).unwrap();
        draft.set_role(0, "capture_bug".to_string()).unwrap();
        draft.set_stages("ingest".to_string()).unwrap();
        assert!(draft.set_stages("ingest,nope".to_string()).is_err());
        assert!(draft.run_params().unwrap_err().contains("unknown stage"));
    }
}

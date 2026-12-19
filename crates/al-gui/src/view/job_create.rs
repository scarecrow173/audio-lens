//! Job 作成フォームの screen projection。
//!
//! 入力文字列そのものは renderer/ViewHost が保持するが、form の正本は
//! `AlGuiService` の draft。ここは input key と command 語彙を決定的に
//! 射影し、service 側の行数と validation メッセージだけを反映する。

use ruviform_ui::view::ViewSpec;

use super::{button, input, label, panel};
use crate::command;
use crate::job_create_draft::{input_role_vocabulary, job_create_default_stages_text};

/// Job 作成 tab の panel key。
pub const JOB_CREATE_PANEL_KEY: &str = "job-create-panel";

/// Job 作成フォームの射影状態。draft の入力文字列は複製せず、
/// 行数と service 側の validation メッセージだけを持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobCreateProjection {
    /// 表示する入力行数。
    pub input_count: usize,
    /// service が返した直近の validation メッセージ。
    pub validation: String,
}

impl Default for JobCreateProjection {
    fn default() -> Self {
        Self {
            input_count: 1,
            validation: String::new(),
        }
    }
}

fn input_row(row: usize) -> Vec<ruviform_ui::view::ComponentSpec> {
    vec![
        input(
            &command::job_create_input_key(row, "path"),
            &format!("input {} file path", row + 1),
            command::JOB_CREATE_TARGET,
            command::ACTION_JOB_CREATE_SET_FIELD,
            "value",
        ),
        input(
            &command::job_create_input_key(row, "role"),
            &format!("input {} role ({})", row + 1, input_role_vocabulary()),
            command::JOB_CREATE_TARGET,
            command::ACTION_JOB_CREATE_SET_FIELD,
            "value",
        ),
        input(
            &command::job_create_input_key(row, "input_id"),
            &format!("input {} input_id (optional)", row + 1),
            command::JOB_CREATE_TARGET,
            command::ACTION_JOB_CREATE_SET_FIELD,
            "value",
        ),
    ]
}

/// service の `input_count` と validation メッセージから Job 作成フォームを射影する。
#[must_use]
pub fn job_create_panel(input_count: usize, validation: &str) -> ViewSpec {
    let mut children = vec![
        label("job-create-title", "新規ジョブ".to_string()),
        label(command::JOB_CREATE_VALIDATION_KEY, validation.to_string()),
    ];
    for row in 0..input_count {
        children.extend(input_row(row));
    }
    children.extend([
        input(
            command::JOB_CREATE_STAGES_KEY,
            &format!(
                "stages (comma-separated; blank = {})",
                job_create_default_stages_text()
            ),
            command::JOB_CREATE_TARGET,
            command::ACTION_JOB_CREATE_SET_FIELD,
            "value",
        ),
        input(
            command::JOB_CREATE_CONFIG_KEY,
            "config.json path (optional)",
            command::JOB_CREATE_TARGET,
            command::ACTION_JOB_CREATE_SET_FIELD,
            "value",
        ),
        button(
            command::JOB_CREATE_ADD_INPUT_KEY,
            "Add input",
            command::JOB_CREATE_TARGET,
            command::ACTION_JOB_CREATE_ADD_INPUT,
            None,
        ),
        button(
            command::JOB_CREATE_RUN_KEY,
            "Run job",
            command::JOB_CREATE_TARGET,
            command::ACTION_JOB_CREATE_RUN,
            None,
        ),
    ]);
    panel(JOB_CREATE_PANEL_KEY, children)
}

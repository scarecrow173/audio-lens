---
id: "TSPEC-al458JobCreateForm0000"
type: "test-spec"
status: "draft"
title: "Native GUI の Job 作成フォーム検証仕様 (Issue #458)"
created: "2026-12-14"
updated: "2026-12-14"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/458"
  changes:
    added: []
    modified: []
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements: []
  implemented-by: []
  depends-on:
    - "../specs/native-gui-job-create-form.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "../designs/native-gui-job-create-form.md"
  refines: []
  refined-by: []
  derives-from:
    - "../specs/native-gui-job-create-form.md"
  derived-by: []
  verifies:
    - "../specs/native-gui-job-create-form.md"
  verified-by: []
  references: []
  defers: []
  deferred-by: []
---

# Native GUI の Job 作成フォーム検証仕様 (Issue #458)

## 検証対象と層

| 受入 | 検証 | 場所 | 層 |
| --- | --- | --- | --- |
| A1 4 tab | `desktop_mounts_jobs_run_dataset_and_job_create_tabs_for_the_selected_job`、`desktop_tabs_are_selectable_by_pointer_on_the_desktop_target` | `tests/desktop_screen.rs` | screen projection / Fake ViewHost |
| A1 index 上限 | `command_tab_select_applies_an_in_range_index_and_rejects_the_rest` | `tests/service_ops.rs` | service op |
| A2 form mount | `job_create_tab_mounts_inputs_validation_label_and_run_controls_without_base_dir`、`drawn_job_create_inputs_match_the_form_spec` | `tests/desktop_screen.rs`、`tests/gpui_parity.rs` | screen projection / Fake ViewHost / GPUI drawn plan |
| A3 draft 集約・run | `command_job_create_fields_accumulate_a_draft_and_run` | `tests/service_ops.rs` | service op + 実 JobService |
| A4/A5/A7 validation | `command_job_create_rejects_invalid_role_stage_input_id_and_incomplete_draft` | `tests/service_ops.rs` | service op |
| A6 明示既定 | `blank_run_stages_expand_to_the_form_default_without_export` | `src/job_create_draft.rs` unit test | draft model |
| A7 validation 投影 | `job_create_field_receipts_update_the_form_validation_projection`、`job_create_projection_controls_row_count_and_validation_text` | `tests/desktop.rs`、`tests/desktop_screen.rs` | session / screen projection |
| A8 selection adoption | `job_create_run_adopts_the_created_job_after_the_terminal_receipt` | `tests/desktop.rs` | session（FakeDriver） |
| A9 receipt phase | `job_create_run_receipt_moves_the_run_button_to_applied_and_adopts_the_job`、`job_create_field_receipts_reject_invalid_input_and_accept_the_correction` | `tests/receipt.rs` | ViewHost receipt harness |
| A10 submit_input parse rejection | `viewhost_submit_input_parse_rejection_emits_no_command` | `tests/desktop_screen.rs` | ViewHost contract seam |
| A11 real-OS 非回帰 | `mise run test-ui-gpui-real`（interactive 環境時）または `test-ui-gpui-real-headless` の fail-closed NotRun | mise lane | real-OS / blocked probe |

## 観測の規則

- form field command は `target=al.job_create`、`action=set-field`、input key 由来の row/field 解釈で判定する。
- run の正しさは永続 manifest の inputs・stages・config で確認し、service 内部呼び出しの mock では代替しない。
- selection adoption は ack 時点では `selected_job` が変わらず、terminal receipt 後に永続 JobId へ変わることを確認する。
- receipt phase は ViewHost の `CommandPhase` を観測し、session の driver event だけで代替しない。
- real-OS lane の headless blocked probe は GUI pass に昇格しない。

## 未検証（NotRun）

- real-OS lane での form text entry: upstream `ruviform` issue `1324` の submit-text action gap。
- real-OS scenario catalog の form case: 並行する oracle hardening との衝突回避のため follow-up。
- native file picker、dropdown role 選択、multi-window、IME/実キーボード入力。

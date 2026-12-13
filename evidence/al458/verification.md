# Issue #458 — Native GUI Job 作成フォーム検証証拠

実行環境: Windows (x86_64)、対話 desktop session あり。worktree は
`G:\orca\workspaces\audio-lens\al-job-create-form`。
`CARGO_BUILD_JOBS=4` を指定し、正規入口は `mise run` を使った。
検証実行時点のローカル base は `c6bcad624095f164e678d9f4175c5b4fc8ec47aa`
で、作業差分は未 commit の working tree に載せた。JSONL の `repo.sha` は
この base を示し、最終 PR head ではない。

## pin 検証

- `mise run check-ruviform-lock`: pass。ruviform resolved SHA は
  `60519d022002566c737d53eb7994baef61b3cd4f`、25 packages が単一 SHA。
- `mise run check-ruviform-rev`: pass。同じ SHA、lockfile-primary、vendor tree なし。
- 同 SHA の source には `ruviform-ui-gpui/src/render.rs` の `InputEditor`
  (line 446)、Enter からの `submit_input` 呼び出し (line 1531)、
  `ComponentSpec::Input` render (line 1785)、および
  `ruviform-ui/src/view.rs` の `ViewHost::submit_input` (line 2373) がある。
- したがって pin bump は不要。ruviform・gpui・`Cargo.lock` は変更していない。

## 受入結果

| 項目 | 結果 | 証拠 |
|---|---|---|
| A1 4 tab と `TAB_COUNT=4` | Pass | `desktop_mounts_jobs_run_dataset_and_job_create_tabs_for_the_selected_job`、`command_tab_select_applies_an_in_range_index_and_rejects_the_rest` |
| A2 form mount | Pass | `job_create_tab_mounts_inputs_validation_label_and_run_controls_without_base_dir`。GPUI drawn plan でも 5 つの Input が spec label と一致 (`drawn_job_create_inputs_match_the_form_spec`) |
| A3 draft 集約と `al.job.run` | Pass | `command_job_create_fields_accumulate_a_draft_and_run`。複数行の path/role/input_id、stages、config path を field command で集積し、永続 manifest に同じ inputs/stages/config を確認 |
| A4 role 検証 | Pass | `command_job_create_rejects_invalid_role_stage_input_id_and_incomplete_draft`。`source_reference` は `invalid_params`、serde vocabulary の `capture_reference` は受理 |
| A5 stage 検証 | Pass | 同上。`ingest,nope` は `invalid_params`。draft unit test で CLI comma 構文を確認 |
| A6 明示既定 | Pass | `blank_run_stages_expand_to_the_form_default_without_export`。空欄は `ingest,locate,cheap_analysis,reference_analysis,expensive_analysis,dataset` に展開し Export を含めない |
| A7 validation | Pass | service test で不正 role/stage/input_id/不存在行/incomplete draft を確認。`job_create_field_receipts_update_the_form_validation_projection` と `job_create_projection_controls_row_count_and_validation_text` で label 投影を確認 |
| A8 selection adoption | Pass | `job_create_run_adopts_the_created_job_after_the_terminal_receipt`。ack 時点では選択せず、terminal receipt 後に永続 JobId を adopt |
| A9 receipt phase | Pass | `job_create_run_receipt_moves_the_run_button_to_applied_and_adopts_the_job` で Run button が Pending → Accepted → Applied。`job_create_field_receipts_reject_invalid_input_and_accept_the_correction` で input が Rejected → Applied |
| A10 Input parse rejection | Pass | `viewhost_submit_input_parse_rejection_emits_no_command`。ruviform の parse rejection seam を numeric input probe で確認し、command intent が出ないことを確認。製品 form は `InputValueSpec::Text` であり、role/stage の意味検証は service 側で行う |
| A11 real-OS 非回帰 | Pass | `mise run test-ui-gpui-real` exit 0、9/9 pass。form text entry case は catalog に追加していない |
| form text entry の real-OS parity | NotRun | upstream `ruviform` issue `1324` (`semantic scenario に submit-text action を追加する`) の cross-driver submit-text gap。headless/Fake Pass を GUI pass に昇格しない |

## real-OS lane

- `gui-real-scenario.jsonl`: `mise run test-ui-gpui-real` exit 0、9/9 `pass`。
  `environment_kind=real-window`。既存 case の非回帰のみで、form text entry は含まない。
- `gui-real-headless.jsonl`: `mise run test-ui-gpui-real-headless` exit 0、
  9/9 `not_run`。これは blocked-probe の期待挙動であり GUI 証拠ではない。

pass 内訳:

| scenario | case | verdict |
|---|---|---|
| al.desktop.jobs | job-select-resume | pass |
| al.source.seek | seek-commit | pass |
| al.dataset.workspace | workspace-tabs | pass |
| al.real-os.input | os-input-preflight | pass |
| al.real-os.pointer | seek-pointer-click | pass |
| al.real-os.keyboard | seek-key-end | pass |
| al.real-os.visual | capture-frame-desktop | pass |
| al.real-os.visual | capture-frame-source | pass |
| al.real-os.window | close-veto-approve | pass |

## 正規検証 lane

| lane | 結果 |
|---|---|
| `mise run fmt` (`cargo fmt --all -- --check`) | pass |
| `mise run check al-gui` | pass |
| `mise run lint al-gui` | pass |
| `mise run test al-gui` | pass、126/126 |
| `mise run check-ui-gpui` | pass |
| `mise run lint-ui-gpui` | pass |
| `mise run test-ui-gpui` | pass、146/146 |
| `mise run build-ui-gpui` | pass |
| `mise run test-ui-gpui-real-headless` | pass、blocked-probe 9/9 not_run |
| `mise run test-ui-gpui-real` | pass、real-window 9/9 pass |
| `mise run check-ruviform-lock` | pass、SHA `60519d022002566c737d53eb7994baef61b3cd4f` |
| `mise run check-ruviform-rev` | pass、同 SHA |

## 境界確認

- `crates/al-service`、ruviform、gpui、`Cargo.lock` は未変更。
- `tests/common/scenario.rs` と `src/bin/al-gui-real-scenario.rs` は未変更。
- real-OS scenario catalog には form case を追加していない。追加は upstream
  `ruviform` issue `1324` 解決後の follow-up。
- 新規外部依存は追加していない。

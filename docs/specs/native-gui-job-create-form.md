---
id: "SPEC-al458JobCreateForm0000000"
type: "spec"
status: "draft"
title: "Native GUI の Job 作成フォーム仕様 (Issue #458)"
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
    - "gui-app-mvp.md"
    - "native-gui-interactive-job-run.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "../designs/native-gui-job-create-form.md"
    - "https://github.com/scarecrow173/ruviform/issues/1324"
  refines:
    - "gui-app-mvp.md"
  refined-by: []
  derives-from:
    - "gui-app-mvp.md"
  derived-by: []
  verifies: []
  verified-by: []
  references: []
  defers: []
  deferred-by: []
---

# Native GUI の Job 作成フォーム仕様 (Issue #458)

## 背景

`al.job.run` は service op として存在するが、al-desktop には新規 job を作る経路がなかった。
MVP spec (`gui-app-mvp.md`) の「新規ジョブ」を、ruviform `ComponentSpec::Input` を使う
4 番目の desktop tab として接続する。

## 目的

- desktop root Tabs に Jobs・Run・Dataset・新規ジョブの 4 tab を置く。
- 1 行以上の input を file path・role・任意 input_id で入力し、行追加できる。
- stage は CLI と同じ comma-separated 構文で入力し、任意 config path を指定できる。
- 不完全・不正な入力は job を作らず、validation error を表示へ返す。
- Run は集約済み draft で `al.job.run` を起動し、終端で作成 job を選択 job へ採用する。

## 受入条件

| # | 受入 | 判定基準 |
| --- | --- | --- |
| A1 | 4 tab | root Tabs が `tab-jobs`・`tab-run`・`tab-dataset`・`tab-job-create` を持ち、`TAB_COUNT=4` の index 検証が一致する |
| A2 | form mount | path・role・input_id の input、stages・config path、Add input、Run、validation label が mount される |
| A3 | draft 集約 | 複数 input の field submit が service 側 draft へ集積され、run が正しい `RunSpec` で発射される |
| A4 | role 検証 | role は `InputRole` serde vocabulary の `capture_bug`・`capture_reference`・`source_asset`・`other` のみ受理する |
| A5 | stage 検証 | stage は CLI と同じ parser・comma-separated 構文で検証する。不正 stage は `invalid_params` |
| A6 | 明示既定 | stages 未入力の既定は `ingest,locate,cheap_analysis,reference_analysis,expensive_analysis,dataset`。Export は含めない |
| A7 | validation | 不完全 draft・不正 role/stage/input_id・存在しない行は job を作らず、form validation label の射影へ error を返す |
| A8 | run receipt | run ack → job 終端 receipt `applied` の後、作成 job が `selected_job` に採用され再射影される |
| A9 | receipt phase | input/run control の ViewHost phase が Pending/Accepted/Applied または Rejected を正しく辿る |
| A10 | Input parse | `ViewHost::submit_input` の parse rejection は command intent を発行しない |
| A11 | real-OS 非回帰 | 既存 real-OS scenario は非回帰。form text entry は upstream gap により NotRun と明示する |

## スコープ

- `crates/al-gui`: command 語彙、service-side draft、desktop session の form projection と selection adoption、screen projection、`al-desktop` 再射影。
- `docs/specs`・`docs/designs`・`evidence/al458`。
- real-OS lane は既存 scenario case の非回帰のみ。

## 非スコープ

- native file picker。path は text entry とする。
- dropdown/select component。ruviform `ComponentSpec` に存在しないため role も text entry とする。
- multi-field form batching の upstream 提案。ruviform Input の 1 param submit を service で集約する。
- ruviform pin bump・`Cargo.lock` 変更・ruviform/gpui 側の変更。
- real-OS lane での form text entry。`ruviform-ui-test` の semantic scenario port に submit-text action がなく、upstream `ruviform` issue `1324` で扱う。本 slice では honest NotRun。
- real-OS scenario catalog への form case 追加。並行する oracle hardening との衝突を避け、follow-up へ defer する。
- multi-window、resume フォーム、IME/実キーボード入力検証。

## 不変条件

- form draft の正本は `AlGuiService` にのみある。renderer/ViewHost の input text は表示・編集の ephemeral state であり、run 可否の第二の正本にしない。
- session の form projection は行数と直近 validation メッセージだけを保持し、入力文字列を複製しない。
- stage/role/input の解釈は `al-service` と `al-core` の既存 parser/serde vocabulary を使い、GUI 独自 parser を作らない。
- headless/Fake の Pass を実 GUI Pass に昇格しない。

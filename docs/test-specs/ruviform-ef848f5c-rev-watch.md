---
id: "TSPEC-wrJKlvvRSBIBiCNRBUkfYN"
type: "test-spec"
status: "approved"
title: "ruviform ef848f5c pin 追従の検証仕様"
created: "2026-11-29"
updated: "2026-11-29"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  changes:
    added: []
    modified: []
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements:
    - "docs/specs/ruviform-ef848f5c-rev-watch.md"
  implemented-by: []
  depends-on: []
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/test-specs/ruviform-eea9e209-rev-watch.md"
  derives-from:
    - "docs/specs/ruviform-ef848f5c-rev-watch.md"
  derived-by: []
  verifies:
    - "docs/specs/ruviform-ef848f5c-rev-watch.md"
  verified-by: []
---

# ruviform `ef848f5c` pin 追従の検証仕様

## Feature: pin 一貫性

- Rule: `Cargo.lock` の全 `ruviform-*` git source が単一 resolved SHA
  `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` に一致する。
- Rule: `ui/vendor/ruviform/REV` が lockfile の resolved SHA と一致する
  （`sync-ui-deps` 生成物、commit 対象外）。
- Rule: manifest（ルート/各 crate の `Cargo.toml`）に `rev`/`branch`/`tag`
  を書かない lockfile-primary 契約を維持する。
- Rule: `Cargo.lock` の差分は 25 個の ruviform source fragment に限られる。
  無関係な package 追加・version bump があれば原因を分類する。
- 検証: `node tools/update-ruviform-rev.mjs <candidate>`、
  `mise run sync-ui-deps`、`mise exec -- cargo fetch --locked`、
  `mise run check-ruviform-lock`、`mise run check-ruviform-rev`、
  `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor`。

## Feature: target freeze と差分評価

- Rule: worker 開始時に `git ls-remote` で upstream main を再解決し、
  candidate `ef848f5c` との差を記録する。main が `697f7377` の場合は
  `ef848f5c..697f7377` が rf#1009 の docs/evidence-only diff であることを
  read-only clone で再確認し、freeze 継続の根拠にする。それ以外の drift は
  命名変更せず Coordinator へ確認する。
- Rule: `eea9e209..candidate` の `git log`/`git diff --stat`/
  `git diff --name-status`/必要な `git diff` を read-only clone で実測し、
  AL lock の ruviform package と照合する。
- Rule: rf#1015（WAV declaration boundary/SampleFormat inventory）、
  rf#1070（permission denied/wire v10）、rf#1071（scoped offline render
  attestation）、rf#1017（formal verification docs restructuring）、
  rf#1072（coordinated state capture/wire v11）と依存木外 fixture/adapter
  差分を個別に採用/保留/rollback/NotApplicable へ分類する。
- Rule: AL direct use と transitive compile surface を分ける。plugin、
  offline render、state capture API direct use が 0 件でも、AL lock 内の
  `ruviform-plugin-core`/`ruviform-plugin-host`/
  `ruviform-audio-plugin-bridge` は transitive compile 非退行として確認する。
- Rule: upstream candidate exact の covering CI/consumer-verify run を確認し、
  ancestor/scratch pin の結果を target exact の Pass へ昇格しない。

## Feature: 互換性（OS-L1/headless）

- Rule: `mise run verify-toolchain` と `mise run fmt` が合格する。
- Rule: `mise run check al-analysis`、`mise run test al-analysis`、
  `mise run check al-service`、`mise run test al-service`、
  `mise run check al-cli`、`mise run test al-cli` が非回帰。
- Rule: `test al-analysis` で rf628 oracle を含む f64/長尺/PTS/gap/
  Validity の standing oracle が非回帰。
- Rule: `mise run test al-cli --test obs_noninterference` を candidate
  resolved SHA に結び付けて実行し、exit code/test count/wall time を記録する。
  これは AL consumer oracle であり、upstream observability diff 検証や
  cross-consumer tuple ではない。
- Rule: `mise run check-cli-headless` で CLI 依存木に GUI/GPU/WebView
  framework crate が入らないこと。
- Rule: `mise run test-formal` で AL 固有 WAV+MP4/AVI formal property
  suites が非回帰。upstream rf#1015 proof の代用にしない。
- Rule: `mise run check al-gui`、`mise run lint al-gui`、
  `mise run test al-gui` が非回帰。
- Rule: `mise run check-ui`・`mise run test-ui` が非回帰。
- Rule: `mise run check-ui-gpui`・`mise run lint-ui-gpui`・
  `mise run test-ui-gpui` が非回帰。
- Rule: `mise run build-ui-gpui` で gpui fork 経由の `al-desktop`
  Native Build/Link が合格する。
- Rule: `mise exec -- prek run --all-files` が合格する。

## Feature: scenario contract

- Rule: 既存 `SemanticGuiTest`/`ScenarioReport` scenario
  （desktop.jobs / source.seek / dataset.workspace）が新 pin で同一契約を
  維持する。
- Rule: `mise run test-ui-gpui-real-headless` の blocked-probe が catalog
  全件 `not_run`+`environment_blocked` の fail-closed 形状を維持し、
  `environment_kind` が `real-window` を主張しない。
- Rule: headless/semantic lane の Pass を real window、pixel、OS input、
  IME の Pass へ昇格しない。interactive session の実測がない項目は
  NotRun/Deferred と記録する。

## Feature: 記録

- Rule: 検証証拠にはコマンド・OS・toolchain・exit code・結果を記録する。
- Rule: upstream covering CI、rollback 条件、NotRun/Unsupported/Deferred、
  `Cargo.lock` 差分、shared file 影響を記録する。
- Rule: `mise run test-formal-kani`、ruviform 側 formal/Kani lane の再実行、
  interactive `mise run test-ui-gpui-real`、consumer-verify workflow_dispatch
  の強制実行は本 slice の必須 lane にしない。未実行なら NotRun/Deferred と
  理由を記録する。
- Rule: docs index（`docs/**/README.md`）は更新しない。index 未同期は
  Coordinator が統合時に整備する残件として記録する。

---
id: "TSPEC-al274CostMatrixCompletion"
type: "test-spec"
status: "proposed"
title: "Issue #274 controlled assurance-pack cost matrix completion の検証"
created: "2026-12-03"
updated: "2026-12-03"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/274"
  changes:
    added:
      - type: "doc"
        path: "docs/test-specs/al274-cost-matrix-completion.md"
      - type: "dir"
        path: "evidence/al274-cost-matrix-completion/"
    modified: []
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements: []
  implemented-by: []
  depends-on:
    - "docs/specs/al274-cost-matrix-completion.md"
    - "docs/designs/al274-cost-matrix-completion.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/specs/formal-verification.md"
  refines: []
  refined-by: []
  derives-from:
    - "POLICIES.md"
  derived-by: []
  verifies:
    - "docs/specs/al274-cost-matrix-completion.md"
    - "docs/designs/al274-cost-matrix-completion.md"
  verified-by: []
  references:
    - "evidence/al274-cost-matrix-completion/verification.md"
  defers: []
  deferred-by: []
metadata:
  experiments:
    adopted: []
    rejected: []
---

# Issue #274 controlled assurance-pack cost matrix completion の検証

## Purpose

controlled assurance-pack measurement が、proof verdict を弱めずに Run/Attempt/Aggregate/Comparison を記録することを保証する。cost の欠測を補間せず、旧新比較の不能条件を残すことを確認する。

## Feature

Issue #274 AC9 の cost matrix completion。

## Rules

- Rule: assurance pack は canonical local Required proof だけを含み、legacy inventory を含まない。
- Rule: pack aggregate は harness 名で dedupe する。Property aggregate 同士の elapsed を合計して全体 cost にしない。
- Rule: timeout/abort を completed proof cost にしない。
- Rule: lane process tree peak RSS が未計測なら `null` または `unmeasured` のまま残す。
- Rule: cache reuse を直接証明できない場合は `unknown` とする。
- Rule: controlled lane の member Pass を Property overall Pass へ転用しない。
- Rule: legacy whole-call proof との厳密な速度比・メモリ削減率を計算しない。
- Scope: runner selection alias、cost measurement tool、matrix/evidence/docs。production parser/decoder、proof harness の入力領域、oracle、proof verdict は変更しない。

## Examples

- Example: `mise run measure-formal-cost-smoke` は Kani を実行せず、assurance-pack member が coverage matrix の canonical local rows と一致することを確認して exit 0 になる。
- Example: controlled measurement の `cost-measurement.json` は `run`、`attempts`、`aggregates.assurance_pack`、`aggregates.properties`、`rerun_scenarios`、`comparisons` を持つ。
- Example: 選択した member すべてが記録された場合、assurance pack の `missing_attempts` は空である。失敗や timeout がある場合は verdict breakdown と failure classification に残る。
- Example: `--reaggregate` は Kani を再実行せず、保存済み Run/Attempt から Aggregate/Comparison を再生成する。
- Example: `rerun-mp4-extract-sample-bytes-v1` は `mp4-pcm-stream-copy` の 2 member を選び、controlled lane の measured elapsed を予想 cost の根拠にする。scenario lane wall time は `null` である。
- Example: `new-local-vs-legacy-whole-call` comparison は `not-comparable` であり、旧 proof の timeout を完了時間にしない理由を持つ。

## Guarantees

- coverage matrix validator は assurance-pack alias、member 重複なし、legacy exclusion、cost matrix evidence、rerun scenario、comparison classification を fail-closed で照合する。
- measurement smoke は runner と matrix の選択単位のずれを検出する。
- `node --check` は measurement tool と runner の構文を検査する。
- raw proof output と verdict JSON は controlled measurement の evidence directory に残る。

## Verification checklist

- [ ] `mise run fmt` が exit 0。
- [ ] `mise run check al-media` が exit 0。
- [ ] `mise run lint al-media` が exit 0。
- [ ] `mise run test-formal` が exit 0。
- [ ] `mise run measure-formal-cost-smoke` が exit 0。
- [ ] `node --check tools/run-formal-kani.mjs` が exit 0。
- [ ] `node --check tools/measure-formal-cost.mjs` が exit 0。
- [ ] `mise run measure-formal-cost` が 1 回実行され、結果が Pass/Fail/NotRun/欠測に分類されて evidence に残る。
- [ ] `mise exec -- node tools/measure-formal-cost.mjs --reaggregate` が保存済み測定に対して exit 0。
- [ ] `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` が exit 0。
- [ ] `mise exec -- prek run --all-files` が exit 0。

## Non-goals

- legacy whole-call proof の再実行。
- MP4/AVI/WAV residual proof implementation。
- Issue close 判定や post-merge CI/Daily の代替。
- docs index の同期。

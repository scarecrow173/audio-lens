---
id: "SPEC-al274CostMatrixCompletion"
type: "spec"
status: "proposed"
title: "Issue #274 controlled assurance-pack cost matrix completion"
created: "2026-12-03"
updated: "2026-12-03"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/274"
  changes:
    added:
      - type: "doc"
        path: "docs/specs/al274-cost-matrix-completion.md"
      - type: "doc"
        path: "docs/designs/al274-cost-matrix-completion.md"
      - type: "doc"
        path: "docs/test-specs/al274-cost-matrix-completion.md"
      - type: "dir"
        path: "evidence/al274-cost-matrix-completion/"
    modified:
      - type: "file"
        path: "tools/run-formal-kani.mjs"
      - type: "file"
        path: "tools/measure-formal-cost.mjs"
      - type: "file"
        path: "mise.toml"
      - type: "dir"
        path: "evidence/al274-kani-coverage-matrix/"
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements: []
  implemented-by: []
  depends-on:
    - "POLICIES.md"
    - "evidence/al274-kani-coverage-matrix/cost-matrix-design.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/specs/formal-verification.md"
    - "docs/specs/al274-closeout-evaluation.md"
  refines: []
  refined-by: []
  derives-from:
    - "POLICIES.md"
  derived-by: []
  verifies: []
  verified-by:
    - "docs/test-specs/al274-cost-matrix-completion.md"
  references:
    - "evidence/al274-kani-coverage-matrix/coverage-matrix.json"
    - "evidence/al274-closeout-evaluation/cost-comparison-assessment.md"
  defers: []
  deferred-by: []
---

# Issue #274 controlled assurance-pack cost matrix completion

## What Should Be Built

Required な canonical local Kani proof からなる assurance pack を、1 回の controlled lane で実測する。測定結果を Run、Attempt、Property aggregate、assurance-pack aggregate、再実行 scenario、Comparison として coverage matrix と evidence に記録する。欠測は補間せず、測定できなかった値は `null` または `unmeasured` のまま残す。

## Why Now

closeout evaluation は AC9 を一部充足と判定した。group ごとの cost はあるが、別々に実行された値を足しただけであり、同一条件の assurance-pack lane ではない。Property aggregate、controlled lane wall time、再実行 scenario、比較不能条件の機械可読な集約が欠けている。この slice はその欠測だけを埋める。MP4/AVI residual proof implementation や Issue close は行わない。

## Users and Value

- Coordinator: AC9 の残る欠測と、close 判定に使える controlled measurement を確認する。
- 後続 slice の実装者: 変更箇所から選択すべき proof member と予想 cost を参照する。
- レビュアー: timeout、cache、RSS、保証範囲の違いを速度比へ転用していないことを確認する。

## Scope

### In Scope

- coverage matrix から Required な canonical local proof の group/member を特定し、assurance-pack lane の計測単位を固定する。
- `assurance-pack` 選択 alias と、Run/Attempt/Aggregate/Comparison を記録する計測 tool。
- 1 回の controlled assurance-pack measurement。lane wall time、proof ごとの verdict/time/RSS、cache 条件、OS/WSL、Rust/Kani/CBMC 版、runner revision を記録する。
- 重複計上のない Property aggregate と assurance-pack aggregate。欠測と verdict 内訳を示す。
- 少なくとも 1 つの再実行 scenario。選択根拠、選択 member、予想 cost を matrix に追加する。
- cost-comparison の `comparable` / `partial` / `not-comparable` 判定更新。

### Out of Scope

- production parser/decoder、Kani harness の入力領域、oracle、proof verdict の変更。
- MP4/AVI/WAV residual proof implementation、legacy proof retirement。
- AC7/AC13 の closeout、Issue #274 の close。
- CI/Daily workflow、docs index、他 crate、他リポジトリの変更。
- 旧 whole-call proof の再実行や timeout 値の完了時間への転記。

## Requirements

- assurance pack は coverage matrix で `canonical_classification = "canonical local"` かつ `requirement_state = "Required"` の proof だけを含む。legacy inventory は含めない。
- pack member は harness 名で dedupe する。同じ proof が複数 Property に対応しても pack では一度だけ数える。
- Property aggregate は Property ごとの view とし、Property 同士の elapsed を合計して全体 cost にしない。全体 cost は assurance-pack aggregate だけを使う。
- proof verdict、proof harness、production oracle を弱めない。既存 Pass を失敗や未実行へ書き換えない。
- timeout/abort の経過時間は observed attempt cost として記録し、completed proof cost にしない。
- cache の dependency/build/solver reuse を直接証明できない場合は `unknown` とする。mirror target の有無だけを理由に warm としない。
- lane process tree peak RSS を測定していない場合は unmeasured とする。proof ごとの max RSS を lane peak に転用しない。
- 新旧の保証範囲、完了可否、cache、測定方法が揃わない比較では速度比やメモリ削減率を計算しない。

## Acceptance Criteria

- [ ] AC-C1: controlled assurance-pack measurement が 1 回実行され、失敗、NotRun、欠測が分類されて残る。
- [ ] AC-C2: Property aggregate と assurance-pack aggregate が coverage matrix に追加され、重複計上と欠測の扱いが明示される。
- [ ] AC-C3: 変更箇所から影響 Property を選ぶ再実行 scenario が少なくとも 1 つ定義され、選択根拠と予想 cost が evidence 化される。
- [ ] AC-C4: cost-comparison が `comparable` / `partial` / `not-comparable` を更新し、厳密な旧新比較ができない理由を残す。
- [ ] AC-C5: `tools/run-formal-kani.mjs`、`tools/measure-formal-cost.mjs`、matrix validator が static check に Pass し、measurement smoke が Kani を実行せずに選択単位を検証する。

## Verification

正規検証は mise task と Node syntax check である。`mise run fmt`、`mise run check al-media`、`mise run lint al-media`、`mise run test-formal`、`mise run measure-formal-cost-smoke`、`mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs`、`node --check tools/run-formal-kani.mjs`、`node --check tools/measure-formal-cost.mjs`、`mise exec -- prek run --all-files` を実施する。controlled measurement は `mise run measure-formal-cost` で実施する。失敗や環境不足は Pass にせず、分類して evidence に残す。

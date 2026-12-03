---
id: "SPEC-al274CloseoutEvaluation"
type: "spec"
status: "proposed"
title: "Issue #274 closeout evidence evaluation"
created: "2026-12-03"
updated: "2026-12-03"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/274"
  changes:
    added:
      - type: "doc"
        path: "docs/specs/al274-closeout-evaluation.md"
      - type: "doc"
        path: "docs/designs/al274-closeout-evaluation.md"
      - type: "doc"
        path: "docs/test-specs/al274-closeout-evaluation.md"
      - type: "dir"
        path: "evidence/al274-closeout-evaluation/"
    modified: []
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements: []
  implemented-by: []
  depends-on:
    - "POLICIES.md"
    - "docs/specs/formal-verification-boundary.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/specs/formal-verification.md"
    - "docs/designs/al274-formal-verification-boundary.md"
  refines: []
  refined-by: []
  derives-from:
    - "POLICIES.md"
  derived-by: []
  verifies: []
  verified-by:
    - "docs/test-specs/al274-closeout-evaluation.md"
  references:
    - "evidence/al274-kani-coverage-matrix/coverage-matrix.json"
    - "evidence/al274-kani-coverage-matrix/cost-comparison.md"
    - "evidence/al274-mp4-pcm-extract-boundary/boundary-analysis.md"
  defers: []
  deferred-by: []
---

# Issue #274 closeout evidence evaluation

## What Should Be Built

Issue #274 の受入条件を、現行の coverage matrix、cost comparison、各 proof evidence に照合し、close 可能かどうかを判断するための材料を残す。本書は評価の対象、用語、判定基準を定める。proof の実装や再実行は行わない。

## Why Now

PR #334 までに AVI clock composition proof、coverage matrix、cost comparison が main に入った。一方で、local proof の Pass、Property overall の verdict、Required/Deferred、NotRun、Unsupported、Accepted residual が同じ表内に並ぶ。これらを混同すると、未証明領域を残したまま Issue を close する、あるいは意図的に Deferred へ置いた範囲を未実施と誤認する。close 判定には、 evidence が何を示し、何を示していないかを一度だけ明示する必要がある。

## Users and Value

- Coordinator: close 可否の根拠と残件 owner を確認し、Issue #274 を close するか判断する。
- 後続 slice の実装者: どの Property、接続条件、cost 計測が不足しているかを優先順位付きで追う。
- レビュアー: local proof Pass が Property overall Pass に転用されていないことを確認する。

## Scope

### In Scope

- Issue #274 の受入条件ごとの evidence 照合。
- MP4/AVI の Property 起点の検証構成、未証明領域、Required 検証の実走状況の評価。
- 旧新検証の保証範囲・実行時間・ピークメモリ・再実行コスト比較の充足度評価。
- close 可否の判定材料、残件 owner、優先順位付きの後続 slice 案。
- 評価入力の再現可能な集計と、評価台帳の軽量な fail-closed 衛生検査。

### Out of Scope

- proof implementation、runner semantics、production code、既存 proof harness の変更。
- Kani、proptest、旧 whole-call proof の再実行。
- coverage matrix や cost matrix の成果を弱める変更。
- Issue #274 の close、docs index の更新、他リポジトリへの変更。

## Requirements

- Required/Deferred/NotApplicable は要求状態、Pass/Fail/NotRun/Unsupported は verdict として独立に扱う。
- local proof の Pass は宣言した input domain/bound/boundary 内の保証とし、Property overall Pass や公開 API 全体 no-panic へ転用しない。
- `Property Tested Pass / formal Deferred` は、Property Tested が主保証として実行済みで、形式的な end-to-end proof を Deferred とした状態である。Required な selective formal proof の NotRun と混同しない。
- Accepted residual は、製品契約上その exactness を要求しないと明示した残留である。NotRun や Deferred と同じ語で扱わない。現行の対象は MP4 の f32 NaN sign/payload/quiet bit だけである。
- Timeout、環境不足、runner exit 0、CI green を Proof Pass にしない。
- 数値は測定条件と一緒に扱う。別々の group run の elapsed を合計した値は、単一 assurance-pack lane の実測値と区別する。

## Acceptance Criteria

- [ ] AC-E1: Issue #274 の受入条件ごとに、証拠、判定、未実行/Deferred/Accepted residual の分類が `evidence/al274-closeout-evaluation/acceptance-criteria-matrix.md` に残る。
- [ ] AC-E2: MP4/AVI の各 Property について、Property 起点構成の有無、Required 検証の実走状況、未証明領域が `evidence/al274-closeout-evaluation/mp4-avi-assurance-assessment.md` に残る。
- [ ] AC-E3: cost comparison の充足分と欠測、必要な最小追加計測が `evidence/al274-closeout-evaluation/cost-comparison-assessment.md` に残る。
- [ ] AC-E4: close 可否、根拠、残件 owner、後続 slice 案が `evidence/al274-closeout-evaluation/closeout-judgment.md` と `ledger.json` に残る。
- [ ] AC-E5: `validate-closeout.mjs` が coverage matrix の件数、local proof Pass の非転用、Accepted residual、close 判定台帳を fail-closed で照合する。

## Verification

文書・evidence-only の slice なので、Markdown/構成の軽量確認と evidence-local validator を正規検証とする。production code を変更しないため、Rust workspace の build/test は本 slice の必須検証に含めない。既存 proof verdict は参照し、再実行しない。

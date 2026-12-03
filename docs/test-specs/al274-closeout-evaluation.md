---
id: "TSPEC-al274CloseoutEvaluation"
type: "test-spec"
status: "proposed"
title: "Issue #274 closeout evidence evaluation の検証"
created: "2026-12-03"
updated: "2026-12-03"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/274"
  changes:
    added:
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
    - "docs/specs/al274-closeout-evaluation.md"
    - "docs/designs/al274-closeout-evaluation.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/specs/formal-verification-boundary.md"
  refines: []
  refined-by: []
  derives-from:
    - "POLICIES.md"
  derived-by: []
  verifies:
    - "docs/specs/al274-closeout-evaluation.md"
    - "docs/designs/al274-closeout-evaluation.md"
  verified-by: []
  references:
    - "evidence/al274-closeout-evaluation/verification.md"
  defers: []
  deferred-by: []
metadata:
  experiments:
    adopted: []
    rejected: []
---

# Issue #274 closeout evidence evaluation の検証

## Purpose

closeout evaluation が、coverage matrix と cost comparison の分類を壊さずに evidence 照合表・不足分類・close 判定材料を残すことを保証する。proof 自体の正しさや performance を再検証するものではない。

## Feature

Issue #274 closeout evidence evaluation。

## Rules

- Rule: 受入条件ごとに evidence、判定、分類、残件が記録される。
- Rule: `local proof Pass / Property overall NotRun` を Property overall Pass へ転用しない。
- Rule: Required/Deferred/NotRun/Unsupported/Accepted residual を独立に記録する。
- Rule: cost の合計値は、別々の group run の elapsed を合計した comparison input と単一 assurance-pack lane の実測を区別する。
- Rule: close 可否判定は `ledger.json` と Markdown evidence が一致する。
- Scope: docs/evidence-only。production code、proof harness、runner、coverage matrix 本体は変更しない。

## Examples

- Example: `validate-closeout.mjs` が canonical=90、local=71、legacy=19、properties=30 を coverage matrix と照合する。
- Example: 71 件の canonical local proof がすべて Pass、mutation evidence もすべて Pass であることを確認する。
- Example: Accepted residual が MP4 f32 NaN sign/payload/quiet bit の 1 件だけであることを確認する。
- Example: `ledger.json` の `close_ready` が false で、blocking criteria に AC7/AC9/AC13 が含まれることを確認する。

## Guarantees

- 受入条件照合表が Issue #274 の 15 件すべてをカバーする。
- MP4/AVI の不足が、実行済み、未実行、意図的残差、Deferred、Accepted residual に分類される。
- cost comparison の欠測が、補完に必要な最小追加計測へ結び付く。
- 後続 slice 案が依存関係順に並ぶ。

## Verification checklist

- [ ] `mise exec -- node evidence/al274-closeout-evaluation/build-closeout-inputs.mjs` が exit 0 で `coverage-closeout-inputs.json` を再生成する。
- [ ] `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` が exit 0。
- [ ] `mise exec -- node evidence/al274-closeout-evaluation/validate-closeout.mjs` が exit 0。
- [ ] `mise run fmt` が exit 0。
- [ ] pre-commit hook または `prek run --all-files` が exit 0、または docs/evidence-only の範囲で適用外理由を記録する。
- [ ] Kani/proptest の再実行をしていないことが verification evidence に明記される。

## Non-goals

- 新規 proof、 mutation lane、旧 whole-call proof の再実行。
- CI/Daily 統合検証の代替。
- docs index の同期。

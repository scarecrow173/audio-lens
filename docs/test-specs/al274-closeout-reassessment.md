---
id: "TESTSPEC-al274CloseoutReassessment"
type: "test-spec"
status: "proposed"
title: "Issue #274 closeout reassessment verification rules"
created: "2026-12-04"
updated: "2026-12-04"
owners: []
relations:
  source: []
  changes:
    added:
      - type: "doc"
        path: "docs/test-specs/al274-closeout-reassessment.md"
    modified: []
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements: []
  implemented-by: []
  depends-on:
    - "POLICIES.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/test-specs/al274-closeout-evaluation.md"
    - "docs/test-specs/al274-cost-matrix-completion.md"
  refines: []
  refined-by: []
  derives-from:
    - "docs/designs/al274-closeout-reassessment.md"
  derived-by: []
  verifies:
    - "docs/specs/al274-closeout-reassessment.md"
  verified-by: []
  references:
    - "evidence/al274-closeout-reassessment.md"
    - "evidence/al274-kani-coverage-matrix/coverage-matrix.json"
  defers: []
  deferred-by: []
---

# Issue #274 closeout reassessment verification rules

## 検証原則

この slice は文書と evidence のみを追加する。検証では、記録した verdict が machine-readable matrix と矛盾しないこと、文書内の参照が解決できること、実行していない検証を Pass にしていないことを確認する。proof、proptest、Runtime Verification の再実行はしない。

## 検証ルール

- TR1: `evidence/al274-closeout-reassessment.md` は 15 件の受入条件すべてを含む。
- TR2: 同じ evidence は 30 Property すべてを含み、`coverage-matrix.json` の overall verdict を変更しない。
- TR3: `local proof Pass / Property overall NotRun` を close 可能な Pass として扱わない。
- TR4: MP4-TABLE-005 の Pass を arbitrary-length/full integer table や parser whole-call symbolic proof の Pass と記述しない。
- TR5: cost measurement では measured、partial、not-comparable、unmeasured を混同しない。
- TR6: Lean/TLA+ は Required assurance として記載せず、条件付き候補として記載する。
- TR7: docs index は編集しない。

## 検証例

| id | 入力 | 期待結果 | 検証方法 |
| --- | --- | --- | --- |
| TE1 | 現行 `coverage-matrix.json` | canonical=125、local=106、legacy=19、spike_excluded=12、proptest=14、deterministic=22、Property=30 が evidence の入力値と一致する | `evidence/al274-kani-coverage-matrix/validate-matrix.mjs` と evidence 記載値の照合 |
| TE2 | MP4-TABLE-005 row | overall verdict は Pass で、residual は bounded assembly の外側を Deferred/未証明として扱う | matrix row と evidence の照合 |
| TE3 | cost measurement | controlled assurance-pack lane は 106/106 Pass。比較は partial/not-comparable/unmeasured に分類される | `cost-measurement.json` / `.md` と evidence の照合 |
| TE4 | close judgment | close 不可で、blocking row が WAV/MP4/AVI の残り Required assurance と AC14 の文書同期に限定される | evidence の verdict matrix と judgment の照合 |
| TE5 | docs chain | spec/design/test-spec/evidence の相互リンクが解決できる | Markdown リンクとファイル存在確認 |

## 検証コマンド

```bash
node evidence/al274-kani-coverage-matrix/validate-matrix.mjs
mise exec -- prek run --all-files
```

`prek` は Markdown を直接検査しない設定の場合、文書変更に比例した補助検査として扱う。文書のみの変更なので Rust workspace の check/test/build、Runtime Verification、Formal Verification は NotRun と記録する。

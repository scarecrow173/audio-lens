---
id: "SPEC-al274CloseoutReassessment"
type: "spec"
status: "proposed"
title: "Issue #274 closeout evidence reassessment"
created: "2026-12-04"
updated: "2026-12-04"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/274"
  changes:
    added:
      - type: "doc"
        path: "docs/specs/al274-closeout-reassessment.md"
      - type: "doc"
        path: "docs/designs/al274-closeout-reassessment.md"
      - type: "doc"
        path: "docs/test-specs/al274-closeout-reassessment.md"
      - type: "file"
        path: "evidence/al274-closeout-reassessment.md"
    modified: []
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements: []
  implemented-by: []
  depends-on:
    - "POLICIES.md"
    - "docs/specs/al274-closeout-evaluation.md"
    - "docs/specs/formal-verification-boundary.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/specs/al274-cost-matrix-completion.md"
    - "docs/specs/al274-mp4-table-overall.md"
    - "docs/specs/formal-verification.md"
  refines: []
  refined-by: []
  derives-from:
    - "POLICIES.md"
  derived-by: []
  verifies: []
  verified-by:
    - "docs/test-specs/al274-closeout-reassessment.md"
  references:
    - "evidence/al274-kani-coverage-matrix/coverage-matrix.json"
    - "evidence/al274-cost-matrix-completion/cost-measurement.json"
    - "evidence/al274-mp4-table-overall/verification.md"
  defers: []
  deferred-by: []
---

# Issue #274 closeout evidence reassessment

## 何を作るか

PR #337/#338 の closeout evaluation 後に main へ入った MP4-TABLE-005 Property overall evidence、MP4-PCM connection evidence、controlled assurance-pack cost measurement を反映し、Issue #274 の受入条件を再評価する。現行 evidence に基づく verdict matrix、close 可否、blocking row、残余分類、次の concrete slice を `evidence/al274-closeout-reassessment.md` に記録する。

## なぜ今か

closeout evaluation 時点では canonical local proof は 71 件で、MP4-TABLE-005 を含む 7 Property が `local proof Pass / Property overall NotRun`、cost matrix は別々の group run の集計に留まっていた。現行 main では canonical local proof は 106 件、MP4-TABLE-005 は bounded connection assembly に限定して Property overall Pass、controlled assurance-pack lane は 106/106 Pass になっている。旧 evaluation のままでは close 判定に使う verdict が古いため、同じ判定規則で再評価する必要がある。

## ユーザーと価値

- Coordinator: Issue #274 を close できない最小の理由と、次に dispatch すべき slice を確認する。
- 後続 slice の実装者: proof implementation が必要な残件と、境界判断だけが必要な残件を区別できる。
- レビュアー: 実行していない検証を Pass にしていないこと、local proof Pass を Property overall Pass へ転用していないことを確認する。

## 範囲

### In Scope

- Issue #274 の 15 件の受入条件に対する最新 evidence 照合。
- 30 Property の Required/Deferred/NotApplicable と Pass/Fail/NotRun/Unsupported の分類。
- MP4/AVI/WAV residual、cost matrix の解釈、Lean/TLA+ 等の追加 tooling 要否の分類。
- close 可否、blocking row、後続 slice の lease 候補と検証 lane の提示。
- docs chain と単一 Markdown evidence の作成。

### Out of Scope

- production code、test code、coverage matrix verdict、既存 evidence、docs index の変更。
- Kani、proptest、deterministic regression、Runtime Verification の再実行。
- Issue #274 の close、Issue 本文の更新、他リポジトリの変更。
- 新しい証明ツールの導入や採否の確定。

## 要件

- Required/Deferred/NotApplicable は要求状態、Pass/Fail/NotRun/Unsupported は verdict として独立に扱う。
- 実行・合格していない検証を Pass にしない。timeout、runner exit 0、CI green、文書上の意図だけを Pass にしない。
- local proof の Pass は宣言した input domain/bound/boundary 内の保証とし、Property overall Pass や公開 API 全体 no-panic へ転用しない。
- `Property Tested Pass / formal Deferred` は proptest primary の設計に従う実行済み状態とし、Required な selective formal proof の NotRun と混同しない。
- MP4-TABLE-005 の Pass は bounded connection assembly に限定された verdict として扱い、任意長/full integer table や parser whole-call symbolic proof の Pass に読み替えない。
- cost matrix の欠測は 0 や別 lane の値で補間せず、旧 whole-call timeout を完了時間にしない。
- 旧 closeout evaluation は基点時点の evidence とし、現行 verdict の正本には使わない。

## 受入条件

- [ ] AC-R1: 15 件の受入条件ごとに evidence、判定、残件が `evidence/al274-closeout-reassessment.md` に記録される。
- [ ] AC-R2: 30 Property すべてについて requirement state、overall verdict、close への影響、残余分類が記録される。
- [ ] AC-R3: `local proof Pass / Property overall NotRun` の残件が、proof implementation gap、境界判断 gap、Accepted residual/Deferred のいずれに属するか分類される。
- [ ] AC-R4: cost matrix の measured/unmeasured/not-comparable が区別され、AC9 の解釈が明示される。
- [ ] AC-R5: close 可否と blocking row が最小単位で示され、close 可能としない理由が evidence に結び付く。
- [ ] AC-R6: 次に dispatch すべき concrete slice がある場合、lease 候補と検証 lane が示される。

## 検証

文書・evidence-only の slice なので、Markdown/リンク/パス確認、coverage matrix validator、必要なら `mise exec -- prek run --all-files` を正規検証とする。production code と test code を変更しないため、Rust workspace の build/test、Runtime Verification、Formal Verification の再実行は NotRun と明記する。

---
id: "DESIGN-al274CloseoutEvaluation"
type: "design"
status: "draft"
title: "Issue #274 closeout evidence evaluation の設計"
created: "2026-12-03"
updated: "2026-12-03"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/274"
  changes:
    added:
      - type: "doc"
        path: "docs/designs/al274-closeout-evaluation.md"
      - type: "dir"
        path: "evidence/al274-closeout-evaluation/"
    modified: []
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements:
    - "docs/specs/al274-closeout-evaluation.md"
  implemented-by: []
  depends-on:
    - "docs/specs/al274-closeout-evaluation.md"
    - "docs/specs/formal-verification-boundary.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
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
    - "evidence/al274-kani-coverage-matrix/cost-matrix-design.md"
  defers: []
  deferred-by: []
---

# Issue #274 closeout evidence evaluation の設計

## Context

Issue #274 は、Media Parser の形式的検証を Property 起点へ再設計する長期 Issue である。PR #334 時点で canonical harness は 90 件、canonical local proof は 71 件、legacy inventory は 19 件、Property は 30 件である。coverage matrix は current runner registry と evidence path を fail-closed で照合するが、close 判定そのものは matrix の責務ではない。本設計は、matrix と cost comparison を読み、Issue の受入条件ごとの充足度と残件を評価する手順を定める。

評価対象の基点は `origin/main` `a71ee2df1ac21ffdeafe8f0c5f2b57a3b1d127f4` である。coverage matrix の generated at は 2026-12-03、最終更新 commit は PR #334 `80f96386a178b618afaed8038bc46f9608b94cc7` である。その後の main 変更は Ruviform pin 更新と docs index 同期であり、matrix の JSON 自体は変更していない。

## Data sources

| 入力 | 使途 | 扱い |
| --- | --- | --- |
| Issue #274 本文 | 受入条件の正本 | チェック済み/未チェックの状態だけでなく evidence を照合する |
| `docs/specs/formal-verification-boundary.md` | 検証境界、Property verdict、未証明 scope の正本 | local proof Pass と Property overall Pass を分ける |
| `docs/designs/al274-formal-verification-boundary.md` | assurance pack 設計、旧新比較、後続 slice の出自 | 設計予算と実測値を混同しない |
| `evidence/al274-kani-coverage-matrix/coverage-matrix.json` | Property/harness 件数、verdict、mutation evidence、group cost | 機械可読の主入力 |
| `evidence/al274-kani-coverage-matrix/cost-comparison.md` | group 別 cost、旧新比較不能条件 | cost AC の主入力 |
| `evidence/al274-mp4-pcm-extract-boundary/boundary-analysis.md` | MP4 PCM C1–C6 と f32 NaN Accepted residual | Accepted residual の正本 |
| `evidence/al274/verification.md` | legacy whole-call proof の timeout と RSS 記録 | timeout を完了時間にしない |

## Evaluation model

評価は三つの軸を分ける。

1. **要求状態**: Required、Deferred、NotApplicable。Deferred は未実施ではなく、要求をどこへ置くかの分類である。
2. **verdict**: Pass、Fail、NotRun、Unsupported。Required な検証が実行されていない場合は NotRun であり、環境非対応の Unsupported とは別に扱う。
3. **residual decision**: Accepted residual は、製品契約として保証しないと承認された残留である。現行の Accepted residual は MP4 f32 NaN sign/payload/quiet bit のみであり、NaN 分類や f64 wire exactness を弱めない。

受入条件の判定は `充足`、`一部充足`、`未充足`、`参考` の評価語で記録する。これらは closeout evaluation 上の充足度であり、個別 proof verdict の機械語彙ではない。混同を避けるため、証拠側の verdict は引用時に原文のまま記す。

## Procedure

1. Issue #274 の 15 件の受入条件を固定順に並べる。
2. coverage matrix の 30 Property を family、overall verdict、required assurance、implemented proof count、unproven scope へ展開する。
3. MP4/AVI について、Property 起点構成が定義済みか、Required な Kani/proptest が実走済みか、local proof のみで止まっていないかを分ける。
4. group cost を集計する。ただし別々に実行された group elapsed の合計は comparison input であり、単一 assurance-pack lane の実測ではないと明記する。
5. legacy whole-call proof の timeout/RSS 記録と比較できる値、比較できない値を分ける。timeout 到達時間を完了時間にしない。
6. close を止める AC、残件 owner、後続 slice の優先順位を `ledger.json` と Markdown evidence に固定する。
7. `validate-closeout.mjs` で件数、分類、close 判定台帳を照合する。validator は proof correctness を再検証しない。

## Decisions

- **coverage matrix を正本として読む。** 既存 matrix を書き換えず、closeout evaluation は別 evidence に分離する。
- **local proof Pass を集約しない。** `local proof Pass / Property overall NotRun` は Partial evidence であり、Property overall Pass に転用しない。
- **formal Deferred を不足と自動判定しない。** MP4/AVI の roundtrip/corruption/partial ingest は Property Tested primary の構成なので、Deferred formal proof だけを理由に Required verification 未実施とはしない。一方で selective formal が必要な WAV-FMT-005、WAV-WRITER-009、MP4/AVI core Property の overall NotRun は close blocker とする。
- **cost comparison は「比較不能の証明」を含めて評価する。** 旧 whole-call proof は大半が timeout で、RSS も進行中 sample が多い。新 local proof の完了時間と直接の速度比は計算できない。この不能性を明示したうえで、AC が要求する実行時間・ピークメモリ比較に残る欠測を判定する。
- **Accepted residual は close blocker 扱いしない。** f32 NaN bit 同一性は製品契約にないと明示済みであり、C1–C6 の Required 接続未証明とは別の残件である。

## Close judgment rule

close 可能とするには、少なくとも次を満たす必要がある。

- MP4/AVI の Property 起点構成と未証明領域が定義され、Required とされた検証が Pass または明示的に Deferred/Accepted residual へ分類されている。
- Required な selective/formal proof の NotRun が残っていない。
- cost comparison が保証範囲・実行時間・ピークメモリ・再実行コストを比較し、比較不能な部分は理由と最小補完計測が evidence 化されている。
- 未証明領域が Property 単位で owner と後続 slice に結び付いている。

現行 evidence では MP4/AVI core Property の overall NotRun、WAV の selective formal NotRun、cost matrix の Property/pack 計測欠測が残る。したがって本 evaluation の判定は close 不可である。Issue close の実行は Coordinator の責務であり、この slice では行わない。

## Follow-up slice ordering

後続 slice は依存順に並べる。

1. MP4-TABLE-005 residual closure。MP4 PCM C1 の前提になる。
2. MP4-PCM-EXTRACT-007 C1–C6 closure。table、copy、validation、scalar、interleaving、parser selection を接続する。
3. AVI-TIME-004 multi-packet accumulation/stream separation。初期化と 1 packet proof はあるが、列全体の invariant がない。
4. AVI-MOVI/STREAM/PCM residual closure。walker、body boundary/lifetime、PCM conversion semantics、parser integration を接続する。
5. WAV-FMT-005、WAV-WRITER-009、WAV-PCM-CONV-007 の selective/formal residual closure。MP4/AVI 以外だが Issue close には必要である。
6. cost matrix completion。controlled assurance-pack lane と、必要なら representative legacy measurement を行う。
7. matrix/spec vocabulary cleanup。Lean candidate の `Unsupported / evaluation not run` 表記と Accepted residual の機械可読分類を整理する。

## Verification boundary

本 slice は docs/evidence-only である。`validate-closeout.mjs` と coverage matrix validator、Markdown/pre-commit hygiene を実行する。Kani や proptest の再実行はしない。既存 evidence の verdict を引用するだけであり、新しい Runtime Verification や Formal Verification の Pass を主張しない。

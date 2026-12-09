---
id: "DES-al274CloseoutReassessment"
type: "design"
status: "draft"
title: "Issue #274 closeout reassessment design"
created: "2026-12-04"
updated: "2026-12-04"
owners: []
relations:
  source: []
  changes:
    added:
      - type: "doc"
        path: "docs/designs/al274-closeout-reassessment.md"
    modified: []
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements:
    - "docs/specs/al274-closeout-reassessment.md"
  implemented-by: []
  depends-on:
    - "POLICIES.md"
    - "docs/designs/al274-closeout-evaluation.md"
    - "docs/designs/al274-formal-verification-boundary.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/designs/al274-cost-matrix-completion.md"
    - "docs/designs/al274-mp4-table-overall.md"
  refines: []
  refined-by: []
  derives-from:
    - "docs/specs/al274-closeout-reassessment.md"
  derived-by: []
  verifies: []
  verified-by:
    - "docs/test-specs/al274-closeout-reassessment.md"
  references:
    - "evidence/al274-kani-coverage-matrix/coverage-matrix.json"
    - "evidence/al274-cost-matrix-completion/cost-measurement.json"
  defers: []
  deferred-by: []
---

# Issue #274 closeout reassessment design

## 設計の中心

reassessment は新しい検証結果を生成しない。coverage matrix の machine-readable verdict、cost matrix completion の measured/unmeasured 分類、MP4-TABLE-005 closure evidence、MP4-PCM connection evidence を入力に、既存の判定語だけで close 判定を再構成する。設計の中心は verdict vocabulary の保存であり、新しい証明手法の導入ではない。

## 判定データの流れ

1. `coverage-matrix.json` を正本として 30 Property の requirement state、overall verdict、formal/proptest/deterministic verdict を読む。
2. `coverage-matrix.md` と `validate-matrix.mjs` で matrix が registry/test/evidence と同期していることを確認する。
3. cost measurement は `cost-measurement.json` と `cost-measurement.md` から読み、measured lane、partial comparison、not-comparable comparison、unmeasured field を分ける。
4. MP4-TABLE-005 は `al274-mp4-table-overall` の verification evidence で Pass の境界を確認し、matrix の個別 verdict と照合する。
5. closeout judgment は旧 evaluation の blocker 一覧を直接引き継がず、現行 evidence に対して AC7/AC9/AC13 を含む 15 AC を再評価する。

## verdict の扱い

Required/Deferred/NotApplicable は要求状態、Pass/Fail/NotRun/Unsupported は verdict である。`Property Tested Pass / formal Deferred` は、proptest primary の Property で symbolic end-to-end または whole-call Kani を Deferred にした設計どおりの状態であり、実行されていない Required verification ではない。一方、`local proof Pass / Property overall NotRun` は、局所 proof の成功を Property overall へ転用できない状態であり、Required assurance が残るなら close blocker である。

MP4-TABLE-005 の Pass は有限形状 proof、prefix-step、parser oracle、mutation、cost evidence による bounded connection assembly の Pass である。任意長/full integer table、parser whole-call symbolic proof、無制限 scan termination は含まない。したがって Pass を MP4 全体の保証へ一般化しない。

## residual の分類軸

残余は次の 4 種に分ける。

- **Accepted residual**: 製品契約で保証しないと明示されたもの。現行 matrix で唯一機械可読に accepted となっているのは MP4 の f32 NaN sign/payload/quiet bit である。
- **Deferred**: 境界設計で形式的検証を Deferred としたもの。round-trip/corruption whole-call symbolic proof などが該当する。
- **evidence construction gap**: 証明対象や接続条件は定義されているが、必要な selective/local/connection proof または判定が未取得である。close blocker の主たる部分である。
- **boundary classification gap**: NaN exactness や documented induction を保証範囲に入れるかどうかなど、proof を書く前に保証契約の決定が必要なものである。

この分類は verdict ではない。例えば NaN の未証明は Accepted residual へ変換されない限り残件であり、documented induction を machine-checked theorem と同じ assurance kind にしない限り MP4-PCM-EXTRACT-007 の Property overall verdict は変えられない。

## cost matrix の解釈

controlled assurance-pack lane は同一環境の measured lane として扱う。106/106 Pass、lane wall time、completed harness time、max RSS の数値は新検証の実行コスト evidence とする。一方、controlled lane と別々の group run、member level aggregate の差は別実行・cache・group 構成をまたぐため `partial`、legacy whole-call timeout は完了しない実行であるため `not-comparable` とする。未計測の process-tree peak RSS、cache reuse、rerun lane wall、proptest/Deferred/legacy cost は 0 や既存値で補わない。

AC9 は「旧新検証の比較」を要求するが、旧 whole-call proof の多くは timeout で完了しなかった。reassessment では、完了時間や完了時ピークメモリが存在しないものを推定しないことを比較の結果として記録し、controlled assurance-pack measurement と comparison classification をもって AC9 を充足と解釈する。厳密に数値比だけを要求する解釈なら representative legacy measurement が必要になるが、その解釈は現行 cost evidence の設計意図とずれるため推奨しない。

## 追加 tooling の判定

Lean は任意長の prefix invariant、算術 accumulation、u64 overflow invariant に適する候補であるが、現行 Required assurance には含めない。MP4-PCM-EXTRACT-007 の documented induction や AVI-TIME-004 の multi-packet accumulation を machine-checked theorem として要求すると Coordinator が判断した場合にだけ、Lean evaluation slice が必要になる。

TLA+ は状態機械、track selection、packet interleaving、walker/body ownership のような振る舞いモデルに適する。ただし Rust implementation の byte-level exactness を直接証明しないため、TLA+ だけで AVI-STREAM-002 や AVI-MOVI-003 を閉じることはできない。最初に model/implementation correspondence を定義する必要がある。

scalar fixed-width proof、finite bounded scan、mutation oracle、parser oracle は既存 Kani/proptest lane で足りる。したがって追加 tooling は既定の next action ではなく、境界判断が任意長 machine-checked theorem を要求した場合の条件付き候補である。

## close 判定と後続 slice

close は可能としない。理由は AC9 ではなく、Required selective/local/connection assurance が残る AC7/AC13、および AC14 の文書同期である。MP4-TABLE-005 は改善されたが、WAV-FMT-005、WAV-WRITER-009、WAV-PCM-CONV-007、MP4-PCM-EXTRACT-007、AVI-STREAM-002、AVI-MOVI-003、AVI-TIME-004、AVI-PCM-005 が残る。最終 close にはさらに merge 後 main SHA の必須 CI/Daily 証拠が必要であり、これは文書 slice では取得できない。

後続 slice は proof implementation の前に境界判断を分ける。MP4-PCM-EXTRACT-007 の assurance 判定、WAV の selective formal gap、AVI の connection/composition gap を独立 lease にすると、coverage matrix verdict の更新権限と runtime/formal lane の責務を分けられる。詳細は evidence の blocking row と slice 提案に記録する。

## 検証設計

この reassessment 自身の検証は、リンク・パス・frontmatter の確認、coverage matrix validator、必要なら prek による軽量検査に限定する。Kani/proptest/Runtime Verification の再実行は行わず、NotRun と明記する。旧 closeout evaluation の validator は基点時点の固定値を検査するものであり、現行 main で失敗しても製品 regression とはみなさない。失敗した場合は旧 evaluation が古くなった evidence として扱う。

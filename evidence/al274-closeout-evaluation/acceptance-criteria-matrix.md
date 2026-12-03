# Issue #274 受入条件の evidence 照合表

評価基点は `origin/main` `a71ee2df1ac21ffdeafe8f0c5f2b57a3b1d127f4`。coverage matrix は 2026-12-03 生成、canonical 90 / local 71 / legacy 19 / proptest 13 / deterministic regression 1 / Property 30 である。本表は proof verdict を再計算せず、既存 evidence の内容を照合する。

## 判定語

- **充足**: evidence が受入条件を満たす。
- **一部充足**: 構成や一部証拠はあるが、受入条件の全部を満たさない。
- **未充足**: close に必要な evidence がない、または Required evidence が NotRun。
- **参考**: close を直接止めないが、明示が必要な状態。

 verdict の `NotRun`、要求状態の `Deferred`、環境や手法の `Unsupported`、製品契約上の `Accepted residual` は別の分類である。`local proof Pass / Property overall NotRun` は Pass へ転用しない。

## 照合表

| AC | 受入条件 | 判定 | evidence と分類 | 残件 |
| --- | --- | --- | --- | --- |
| AC1 | 既存21 proofと対応Property Testの旧契約・保証範囲・新検証・残留リスクの対応表が存在する | 充足 | `evidence/al274-boundary/proof-inventory.*`、`classification.*` が旧 canonical proof の disposition、requirement state、unproven scope を保持する。現行集約は `evidence/al274-kani-coverage-matrix/coverage-matrix.json` で legacy 19 件を含む | classification は baseline 由来の歴史的台帳も含む。現行判定は coverage matrix を参照する |
| AC2 | WAVの重要Propertyの必要保証・粒度・境界・手法・実行予算が定義されている | 充足 | `docs/specs/formal-verification-boundary.md` と `docs/designs/al274-formal-verification-boundary.md` が WAV の assurance 配分、境界、10分/4GiB 予算を定義する | なし |
| AC3 | チャンク境界・走査進行性・Range計算の代表的な局所形式検証が事前に定義した実用予算内で証明完了する | 充足 | `wav-chunk-scan` 2/2 Pass、14.514 s、300376 KiB。`wav-range` 2/2 Pass、15.389 s、279020 KiB。いずれも 10分/4GiB 以内 | なし |
| AC4 | 局所proofを未証明の公開API全体no-panicへ転用していない | 充足 | boundary spec §用語・判定基準、coverage matrix vocabulary、各 row の connection/unproven scope が転用禁止を明示する。本 evaluation でも同じ規則を validator で確認する | なし |
| AC5 | fmt Stubの等価性が再評価され、維持する場合は条件付き保証、妥当性、除外範囲、実用的効果が明示されている | 充足 | `docs/specs/formal-verification.md` §stub モデル化、`evidence/al274/stub-spike/` が採用理由、除外範囲、timeout のままだった実効を記録する。allocation stub と MP4 fmt stub は不採用 | なし。stub を使う legacy whole-call proof を Required Pass とみなさない点は維持する |
| AC6 | 入力領域・assume・Bound・Mutation/Truncation分割の監査と保証範囲の変更が記録されている | 充足 | coverage matrix の `input_state_domain`、`bound`、`assume_stub`、boundary split、mutation evidence。formal-verification-boundary §Stub/assume/Bound 監査規則 | なし |
| AC7 | MP4・AVIについてもProperty起点の検証構成・未証明領域を定義し、Requiredな検証を実走している | 一部充足 | Property 起点構成と未証明領域は 30 Property 分定義済み。MP4/AVI の proptest primary lane は実行済みで、MP4/AVI に対応する local proof も多数 Pass。しかし MP4-TABLE-005、MP4-PCM-EXTRACT-007、AVI-STREAM-002、AVI-MOVI-003、AVI-TIME-004、AVI-PCM-005 は `local proof Pass / Property overall NotRun` | Required な接続証拠と Property overall verdict が不足。詳細は `mp4-avi-assurance-assessment.md` |
| AC8 | 新規・変更検証のMutation等による検出能力が示されている | 充足 | canonical local 71/71 row の `mutation_evidence.status` が Pass。代表例: AVI clock composition の `checked_add` → `wrapping_add`、MP4 float ordering の順反転、MP4 chunk-map overflow rejection | なし |
| AC9 | 旧新検証の保証範囲・実行時間・ピークメモリ・再実行コストが比較されている | 一部充足 | 保証範囲の差と group 別再実行 cost は `cost-comparison.md` にある。71 local proof / 30 group の cost row は欠測なし。一方、legacy whole-call proof は 18/19 NotRun（多くは timeout）で、timeout wall clock と symex 中 RSS は新 local proof の完了時間/max RSS と同じ指標ではない。Property/pack 単位の実測もない | 比較不能条件は明示済みだが、AC が定量比較を要求する限り欠測が残る。最小追加計測は `cost-comparison-assessment.md` |
| AC10 | 実験用spike harnessと正式proofが実行・集計上分離されている | 充足 | coverage matrix で `spike_excluded=12`。canonical registry への混入なし。matrix validator Pass | なし |
| AC11 | 既存製品契約、対応形式、精度、正常/異常系の振る舞いが維持されている | 充足 | 各 proof slice の `mise run test al-media`、proptest roundtrip/corruption/partial ingest、mutation revert 後 regression が evidence に記録されている。本 slice は製品コードを変更しない | merge 後 main SHA に対する統合 CI/Daily 証拠は Coordinator が確認する統合検証であり、本 evaluation の代替ではない |
| AC12 | 正規Property Test・対象クレート回帰テストがPassする | 充足 | coverage matrix は正規 proptest 13 件を Property Tested Pass、deterministic regression 1 件を Pass と記録する。PR #334 evidence は `mise run test al-media` と `mise run test-formal` Pass を記録する | 本 slice は再実行しない。#335/#336 後の統合 CI/Daily は別証拠 |
| AC13 | Requiredな形式的保証がPassし、未証明領域を明示的に管理している | 未充足 | 未証明領域の管理は matrix/spec にある。しかし WAV-FMT-005 は NotRun、WAV-WRITER-009 は selective formal NotRun、7 Property は `local proof Pass / Property overall NotRun`、MP4/AVI core Property の Required 接続証拠が残る | Required な selective/local/connection proof の Pass が不足。formal Deferred 行は NotRun と混同しないが、Required とされた selective formal の欠測は close blocker |
| AC14 | 仕様・検証スキル・mise・証跡・Sync Commitが現行実装と整合している | 充足 | `validate-matrix.mjs` は runner registry、group、spike exclusion、proptest inventory、evidence path を照合し、本 evaluation でも exit 0。matrix generated at は 2026-12-03、最終更新 commit は PR #334 | docs index は Coordinator が統合時に整備する。matrix の `baseline_origin_main` は作成基点を示す履歴値であり、current sync SHA と読み替えない |
| AC15 | RFへ還元すべき課題がある場合は相互リンクされたIssueに分離されている | 充足 | `docs/designs/al274-formal-verification-boundary.md` §RF 還元判定が ruviform#1015 の既存領域と重複起票しない判断を記録する。本 evaluation で新たな RF 側欠陥は確認していない | 後続 slice で共通契約の欠陥を発見した場合は Ruviform Issue へ分離する |

## 集計

| 判定 | 件数 | AC |
| --- | ---: | --- |
| 充足 | 12 | AC1, AC2, AC3, AC4, AC5, AC6, AC8, AC10, AC11, AC12, AC14, AC15 |
| 一部充足 | 2 | AC7, AC9 |
| 未充足 | 1 | AC13 |

Issue 本文のチェック状態と異なるのは AC9 である。本 evaluation では、比較不能条件の明示は成果として認める一方、実行時間・ピークメモリの定量比較と Property/pack 実測が残るため「一部充足」と判定する。AC7 と AC13 は Issue 本文でも未チェックであり、本 evaluation でも close blocker と判定する。

# AL#274 cost matrix completion evidence

対象 Issue: `audio-lens#274`（本 slice は `Refs #274` であり、Issue close ではない）。

## 目的

Required な canonical local Kani proof からなる assurance pack を 1 回の controlled lane で実測し、Run、Attempt、Property aggregate、assurance-pack aggregate、再実行 scenario、Comparison を coverage matrix へ接続する。legacy inventory は対象外で、timeout/abort を完了時間に転記しない。

## 正本ファイル

- `cost-measurement.json`: controlled measurement の machine-readable 正本。`al274-cost-matrix-completion/v1`。
- `cost-measurement.md`: 人間向けの集計要約。
- `lane-stdout.txt` / `lane-stderr.txt` / `lane-exitcode.txt`: `mise run test-formal-kani` を呼んだ lane の記録。
- `kani/verdict.json` と `kani/kani-<harness>.txt`: runner が出力した proof ごとの verdict と raw output。commit 時の repository hook normalization（末尾空白・EOF newline・JSON formatting）が適用されている。
- `verification.md`: 本 slice の検証コマンド、exit code、結果、NotRun/欠測の分類。
- `ledger.json`: 判定と残件の集約。
- `actions.jsonl`: 作業判断と検証の時系列記録。

coverage matrix 側の正本は `evidence/al274-kani-coverage-matrix/coverage-matrix.json` の top-level `cost_matrix` である。この directory の JSON はその測定根拠である。

## 測定単位

assurance pack は coverage matrix で `canonical_classification = "canonical local"` かつ `requirement_state = "Required"` の proof だけを含む。現行は 46 group / 106 proof である。runner の `assurance-pack` alias は個別 rerun group を置き換えず、legacy inventory を除く選択単位としてだけ使う。

## 欠測の扱い

- lane process tree peak RSS は未計測なら `null` / `unmeasured` のまま残す。
- cache reuse は直接証明できない限り `unknown` とする。
- proptest、接続条件、Deferred、legacy whole-call proof は controlled Kani lane の cost に含めない。
- Property overall verdict は coverage matrix の値を参照するだけで、member Pass から引き上げない。

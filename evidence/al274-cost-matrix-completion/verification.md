# AL#274 cost matrix completion verification

対象: `Refs #274` / cost matrix completion slice。ローカル検証は変更範囲の検証であり、統合検証は merge 後の対象 SHA に対する CI 証拠で確認する。

## Controlled measurement

| item | value |
| --- | --- |
| command | `mise run measure-formal-cost` |
| exit code | 0 |
| run id | `controlled-assurance-pack-2026-12-03T14-07-08-907Z` |
| lane | `controlled-assurance-pack` / group `assurance-pack` |
| started / ended | `2026-12-03T14:07:10.662Z` / `2026-12-03T14:53:14.396Z` |
| lane wall time | 2763.734 s |
| attempts | 85/85 |
| verdict breakdown | `{"Pass": 85}` |
| observed attempt elapsed | 2761.267 s |
| completed proof cost | 2761.267 s |
| max observed proof RSS | 4031720 KiB |
| execution | Windows host から WSL2 Ubuntu 24.04、Rust `rustc 1.99.0 (b940084d7 2026-09-28)`、Kani `Kani Rust Verifier 0.68.0 (cargo plugin)`、CBMC `CBMC 6.11.0` |
| evidence | `cost-measurement.json`、`cost-measurement.md`、`kani/verdict.json`、`kani/kani-*.txt` |

結果: Pass。legacy inventory を除く canonical local Required proof 85 件を 1 回の controlled lane で実行し、85 件すべて Passだった。Fail/Timeout/NotRun attempt は 0 件。runner exit code は 0。

## 欠測と分類

補足: raw output file は commit 時の repository hook normalization（末尾空白・EOF newline・JSON formatting）を受ける。verdict、elapsed、RSS、runner metadata の値は変えていない。


- lane process tree peak RSS: unmeasured。proof ごとの max RSS を加算・転用しない。
- cache reuse: unknown。WSL mirror の `target/` は実行前に存在したが、どの artifact が reuse されたかは直接証明していない。
- rerun scenario lane wall time: unmeasured。scenario はまだ選択再実行していない。expected cost は controlled lane の同 member measured attempt elapsed 791.939 s。
- proptest、接続条件、Deferred、legacy whole-call proof: controlled Kani lane の cost に含めない。
- Property overall verdict: coverage matrix の値を参照しただけで、member Pass から引き上げていない。
- 旧 whole-call proof との比較: not-comparable。timeout/abort を完了時間に転記せず、速度比・メモリ削減率を計算しない。

## 検証コマンド

| command | result | evidence / note |
| --- | --- | --- |
| `mise run fmt` | exit 0 | cargo fmt check |
| `mise run check al-media` | exit 0 | 対象 crate check |
| `mise run lint al-media` | exit 0 | clippy `-D warnings` |
| `mise run test-formal` | exit 0 | WAV+MP4/AVI formal property suites |
| `mise run measure-formal-cost-smoke` | exit 0 | Kani 非実行の選択単位 validation。`errors: []` |
| `node --check tools/run-formal-kani.mjs` | exit 0 | syntax check |
| `node --check tools/measure-formal-cost.mjs` | exit 0 | syntax check |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | exit 0 | `PASS canonical=104 local=85 legacy=19 spike_excluded=12 proptest=13 deterministic=11 properties=30` |
| `mise exec -- prek run --all-files` | 1回目 exit 1 | biome hook が 1 ファイルを整形。最終結果は下記の再実行欄 |
| `mise exec -- prek run --all-files`（再実行） | exit 0 | 最終 sweep。全 hook Pass |

## Acceptance criteria mapping

- controlled assurance-pack measurement: Pass。1 回実行され、85/85 Pass、欠測が上記のとおり分類された。
- Property/pack aggregate: Pass。coverage matrix top-level `cost_matrix` に 30 Property aggregate と pack aggregate を記録し、member dedupe と Property view の重複計上禁止を明示した。
- rerun scenario: Pass。`rerun-mp4-extract-sample-bytes-v1` を定義し、2 member、選択根拠、expected cost 791.939 s、lane wall unmeasured を記録した。
- verdict/比較不能条件: Pass。既存 proof verdict は変更せず、comparison は `partial` / `not-comparable` の理由付きで記録した。

## 残件

- docs index は生成物であり、この slice では編集しない。Coordinator が統合時に整備する。
- AC7/AC13 と Issue #274 close は本 slice の非目標。

# AL#274 cost matrix completion verification

対象: `Refs #274` / current controlled assurance-pack measurement slice。ローカル検証は変更範囲の検証であり、統合検証は merge 後の対象 SHA に対する CI 証拠で確認する。

## Controlled measurement

| item | value |
| --- | --- |
| command | `mise run measure-formal-cost` |
| exit code | 0 |
| run id | `controlled-assurance-pack-2026-12-09T19-34-42-250Z` |
| lane | `controlled-assurance-pack` / group `assurance-pack` |
| measured SHA | `3d117bafbb2d69ddb78baa8f98c59bffa4664ed0` |
| started / ended | `2026-12-09T19:34:44.139Z` / `2026-12-09T20:26:43.572Z` |
| lane wall time | 3119.432 s |
| attempts | 106/106 |
| verdict breakdown | `{"Pass": 106}` |
| observed attempt elapsed | 3117.062 s |
| completed proof cost | 3117.062 s |
| max observed proof RSS | 4215860 KiB |
| execution | Windows host から WSL2 Ubuntu 24.04、Rust `rustc 1.99.0 (b940084d7 2026-09-28)`、Kani `Kani Rust Verifier 0.68.0 (cargo plugin)`、CBMC `CBMC 6.11.0` |
| evidence | `cost-measurement.json`、`cost-measurement.md`、`kani/verdict.json`、`kani/kani-*.txt` |

結果: Pass。legacy inventory を除く現行 canonical local Required proof 106 件を 1 回の controlled lane で実行し、106 件すべて Pass だった。Fail/Timeout/NotRun attempt は 0 件、missing/extra attempt も 0 件。runner exit code は 0。

過去の controlled measurement は当時の 85 member で、lane wall time 2763.734 s、observed attempt elapsed 2761.267 s、max observed proof RSS 4031720 KiB だった。今回は 106 member を測定したため集合が違い、cache/lane 条件も同じではない。wall time や RSS の差を速度比・メモリ削減率へ変換しない。

## Mutation-detection evidence

本 slice は production code、proof harness、oracle を変更していないため mutation lane は再実行していない。代わりに coverage matrix に記録済みの mutation-fail/revert 証跡を照合した。`canonical local` 106/106 row が `mutation_evidence.status = Pass` と evidence path を持ち、validator もこの項目を fail-closed で検査する。

照合コマンド:

```sh
node -e "const m=require('./evidence/al274-kani-coverage-matrix/coverage-matrix.json');const rows=m.harnesses.filter(r=>r.canonical_classification==='canonical local');const bad=rows.filter(r=>r.mutation_evidence?.status!=='Pass'||!r.mutation_evidence?.evidence_path);console.log('canonical local mutation evidence Pass:',rows.length-bad.length+'/'+rows.length);if(bad.length)process.exit(1)"
```

結果: exit 0、`canonical local mutation evidence Pass: 106/106`。

## 欠測と分類

補足: raw output file は commit 時の repository hook normalization（末尾空白・EOF newline・JSON formatting）を受ける。verdict、elapsed、RSS、runner metadata の値は変えていない。

- lane process tree peak RSS: unmeasured。proof ごとの max RSS を加算・転用しない。
- cache reuse: unknown。WSL mirror の `target/` は実行前に存在したが、どの artifact が reuse されたかは直接証明していない。
- rerun scenario lane wall time: unmeasured。`rerun-mp4-extract-sample-bytes-v1` の expected observed attempt elapsed は controlled lane の同 member measured cost 310.748 s、max observed RSS は 4003580 KiB。scenario 自体は選択再実行していないため lane wall time は null。
- proptest、接続条件、Deferred、legacy whole-call proof: controlled Kani lane の cost に含めない。
- Property overall verdict: coverage matrix の値を参照しただけで、member Pass から引き上げていない。`MP4-PCM-EXTRACT-007`、AVI stream/movi/time/PCM などの Property overall NotRun は残る。
- 旧 whole-call proof との比較: not-comparable。timeout/abort を完了時間に転記せず、速度比・メモリ削減率を計算しない。
- separate group cost との比較: partial。同じ proof population の attempt cost は参照できるが、cache/build reuse と lane boundary が違う。
- measured SHA は `3d117baf`、measurement 開始時の `origin/main` は `d2c9478a` だった。両者の差分は `Cargo.lock` の ruviform pin 更新のみであり、measurement evidence は実行時 SHAを正本として残す。
- measurement 開始後に作業 branch を `feature/al274-controlled-cost-refresh` へ切り替えた。Run/Attempt の対象 source SHA と mirror 内容は branch 名に依存しない。

## Reaggregation

controlled lane 完了後、`tools/measure-formal-cost.mjs` の separate group count 表示を hardcoded 34 から `coverage-matrix.group_costs` の実数へ修正し、`--reaggregate` を追加した。`mise exec -- node tools/measure-formal-cost.mjs --reaggregate` は Kani を再実行せず、保存済み Run/Attempt から Aggregate/Comparison/Markdown/coverage matrix `cost_matrix` を再生成した。証拠には `reaggregation.measurement_tool_revision` を記録し、Run/Attempt の測定値は変更していない。

## 検証コマンド

| command | result | evidence / note |
| --- | --- | --- |
| `mise run fmt` | exit 0 | cargo fmt check |
| `mise run check al-media` | exit 0 | 対象 crate check |
| `mise run lint al-media` | exit 0 | clippy `-D warnings` |
| `mise run test al-media` | exit 0 | 151 unit + integration/doc tests Pass |
| `mise run test-formal` | exit 0 | WAV+MP4/AVI formal property suites、22 tests Pass |
| `mise run measure-formal-cost` | exit 0 | controlled lane 106/106 Pass |
| `mise run measure-formal-cost-smoke` | exit 0 | Kani 非実行の選択単位 validation。`errors: []` |
| `mise exec -- node tools/measure-formal-cost.mjs --reaggregate` | exit 0 | Kani 非実行の aggregate 再生成 |
| `node --check tools/run-formal-kani.mjs` | exit 0 | syntax check |
| `node --check tools/measure-formal-cost.mjs` | exit 0 | syntax check |
| `node --check evidence/al274-kani-coverage-matrix/build-matrix.mjs` | exit 0 | syntax check |
| `node --check evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | exit 0 | syntax check |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | exit 0 | `PASS canonical=125 local=106 legacy=19 spike_excluded=12 proptest=14 deterministic=22 properties=30` |
| mutation evidence照合 | exit 0 | `canonical local mutation evidence Pass: 106/106` |
| `mise exec -- prek run --all-files` | exit 0 | 1回目は raw output/EOF/biome formatting で exit 1、修正後の再実行で全 hook Pass |

## Acceptance criteria mapping

- current controlled assurance-pack measurement: Pass。現行 106 member を 1 回実行し、106/106 Pass、欠測を分類した。
- Property/pack aggregate: Pass。coverage matrix top-level `cost_matrix` に 30 Property aggregate と pack aggregate を記録し、member dedupe と Property view の重複計上禁止を明示した。
- mutation detection evidence: Pass。106/106 canonical local row に Pass 状態の mutation evidence path があり、validator で強制する。
- rerun scenario: Pass。`rerun-mp4-extract-sample-bytes-v1` は 2 member、選択根拠、expected observed elapsed 310.748 s、lane wall unmeasured を記録した。
- verdict/比較不能条件: Pass。comparison は `partial` / `not-comparable` の理由付きで記録し、timeout を完了 cost にしない。

## 残件

- `MP4-PCM-EXTRACT-007` の arbitrary-length production connection、caller-loop composition、allocation/Vec growth、parser integration、compressed codec semantics は未証明で Property overall NotRun。
- AVI stream/movi/time/PCM は local proof Pass でも arbitrary walker、multi-packet invariant、stream interleaving、任意 frame/channel/format、parser integration が残り Property overall NotRun。
- partial ingest、round-trip、corruption、構造 Property の一部は proptest-backed で formal proof は Deferred。
- lane process tree peak RSS、cache reuse 確定、rerun scenario lane wall time は未計測。
- AC7/AC13 と Issue #274 close は本 slice の非目標。

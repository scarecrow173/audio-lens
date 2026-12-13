# ruviform `60519d02` frozen benchmark fingerprint drift 調査証跡

- 実施日: 2026-12-13
- 対象 Issue: `scarecrow173/audio-lens#127`（常設 tracker。本 slice では close しない）
- branch: `scarecrow173/al-frozen-fingerprint`
- slice 種別: frozen benchmark fingerprint drift の調査と harness 判定順修正。`Cargo.lock`、ruviform リポジトリ、production code は変更していない
- 結論: 11 件/cell のうち 9 件は provenance stamp drift、2 件は AL#388 / PR #389 で意図的に追加された cheap analysis feature rows に伴う artifact semantic drift と分類した。既存の measurement・decision path・lag・time map の差は reverse-check では残らなかった。coordinator は、この 2 件を意図的 additive change に対する baseline 追従として承認し、repin 続行を指示した。clean candidate を昇格し、昇格後 `mise run bench-frozen --test` は全 7 cell pass・exit 0 だった

## 対象 tuple と toolchain

| 項目 | 値 |
| --- | --- |
| base `origin/main` | `905e93d9870a0578152b03312cd8d82838ee770a` |
| 測定時 AudioLens HEAD | `905e93d9870a0578152b03312cd8d82838ee770a` |
| ruviform lockfile resolved SHA | `60519d022002566c737d53eb7994baef61b3cd4f` |
| ruviform package source 数 | 25、単一 SHA |
| OS/Arch | Windows / x86_64 |
| CPU | Intel64 Family 6 Model 158 Stepping 13, GenuineIntel、16 cores |
| rustc | `rustc 1.99.0 (b940084d7 2026-09-28)` |
| cargo | `cargo 1.99.0 (5f94df478 2026-08-27)` |
| mise | `2026.11.2 windows-x64` |
| Node.js | `v26.12.1` |

`mise run check-ruviform-lock` は exit 0 で `60519d02…`・25 packages を確認した。`mise run check-ruviform-rev` も exit 0 で、lockfile-primary・25 lockfile sources・単一 SHA を確認した。生出力は [lane-output/check-ruviform-lock.log.txt](lane-output/check-ruviform-lock.log.txt) と [lane-output/check-ruviform-rev.log.txt](lane-output/check-ruviform-rev.log.txt) に残した。

## lane 実走一覧

canonical lane は `mise run` 形で実行した。Python/Node script は artifact hash の attribution と review 集計を読み出す補助証拠であり、canonical lane の代替ではない。

| lane | exit | wall time | 実測結果 | verdict |
| --- | ---: | ---: | --- | --- |
| `mise run check-ruviform-lock` | 0 | 1s 未満 | ruviform `60519d02…`、25 packages、単一 SHA | Pass |
| `mise run check-ruviform-rev` | 0 | 1s 未満 | lockfile-primary、25 lockfile sources、単一 SHA | Pass |
| 修正前 `mise run bench-frozen --test` | 0 | 206,204ms | compile を含む。pipeline 3 cell で fingerprint pin diff 各 11、lag/stage/rep divergence 0。性能閾値超過の report_only が correctness fail を上書きし、gate verdict は pass になった | 契約違反の再現 |
| `mise run bench-frozen --write-baseline …`（snapshot 併走） | 0 | 1,071,798ms | candidate は生成されたが、e2e/MP4 で 1 rep ずつ `Export: アクセスが拒否されました。 (os error 5)`、errors=9。性能値は他ワークツリー由来の負荷と watcher 競合の影響を受けたため promotion 材料にしない | 観測記録（candidate 不適） |
| `mise run bench-frozen --write-baseline …` retry 1（watcher なし） | 0 | 670,520ms | errors は全 cell 0、lag/stage/rep divergence も 0 だったが、MP4 の後半 4 rep が wall 60.8-74.8s / locate 21.9-25.5s に跳ね、median norm ratio 28.845 となった。先頭 3 rep は wall 16.9-20.3s / locate 6.2-7.3s で、旧 pin 水準と整合するため、外部負荷で汚染された candidate と判断し昇格しない | 観測記録（performance 不適） |
| 最終 harness で修正前 pin に対する `mise run bench-frozen --test` | 1 | 52,617ms | kernel 4 cell pass、pipeline 3 cell で fingerprint pin diff 各 11、lag/stage/rep divergence 0、性能は旧 pin 閾値内。correctness fail が report_only に潰されず exit 1 になった | Fail（現 pin では期待どおり） |
| `mise run bench-frozen --write-baseline …` final | 0 | 347,503ms | kernel 4 cell・pipeline 3 cell とも errors=0、lag/stage/rep divergence 0。pipeline median norm ratio は e2e 6.281 / AVI 6.543 / MP4 10.260、locate norm ratio は 3.516 / 3.839 / 4.194。いずれも旧 pin 閾値内で、rep 系列に retry 1 のような後半全面崩壊はなかった | Pass（昇格 candidate） |
| 昇格後 `mise run bench-frozen --test` | 0 | 50,538ms | kernel 4 cell・pipeline 3 cell とも errors=0、fingerprint pin diff 0、lag/stage/rep divergence 0。gate verdict pass、exit 0 | Pass |
| `mise run fmt` | 0 | 2,783ms | cargo fmt check | Pass |
| `mise run check al-service` | 0 | 17,766ms | `--locked --all-targets` | Pass |
| `mise run lint al-service` | 0 | 7,668ms | warnings denied | Pass |
| `mise run test al-service` | 0 | 27,957ms | 11 passed、0 failed | Pass |

修正前 smoke で pipeline performance が旧 pin を外れたのは compile 直後かつ他ワークツリーの重い検証プロセスと並行した 1-rep 計測だった。最終 harness smoke では、e2e 6.343 / AVI 5.950 / MP4 8.658、locate norm 3.520 / 3.322 / 3.405 で、いずれも旧 pin の e2e上限 8.85 / 9.11 / 13.58 と locate 上限 4.97 / 5.07 / 5.40 に収まった。kernel 4 cell はすべて pass だった。

## harness 判定順の修正

修正前の `--test` では、cell verdict が correctness errors により一旦 `fail` になった後でも、性能閾値逸脱の report_only 処理が verdict を上書きできた。実際に修正前 smoke では pipeline 3 cell が `errors=11` を持ちながら report_only へ倒れ、gate verdict `pass`・exit 0 になった。

`crates/al-service/benches/frozen_pipeline.rs` では、kernel/pipeline 双方で `Mode::Test` の report_only 化を `verdict == Pass` の場合だけに限定した。correctness errors による fail は性能閾値処理で上書きせず、既に report_only になった performance-only cell が後続の performance 閾値でも fail へ倒れないようにした。これにより性能閾値は smoke で report_only のままだが、fingerprint diff・lag mismatch・stage failure など correctness errors は fail を保持する。最終 harness smoke が exit 1 になったことで、この判定順を実証した。

## pinned/candidate の measured_env 差分

| field | pinned baseline | candidate | 分類 |
| --- | --- | --- | --- |
| `measured_env.os` | windows | windows | 差分なし |
| `measured_env.arch` | x86_64 | x86_64 | 差分なし |
| `measured_env.cpu` | Intel64 Family 6 Model 158 Stepping 13, GenuineIntel | 同左 | 差分なし |
| `measured_env.cores` | 16 | 16 | 差分なし |
| `measured_env.rustc` | rustc 1.99.1 (58cf8f9c3 2026-10-13) | rustc 1.99.0 (b940084d7 2026-09-28) | toolchain pin drift |
| `measured_env.repo_sha` | `1ef0d4534afe8867f86d22343c26ce47a6ea266e` | `905e93d9870a0578152b03312cd8d82838ee770a` | AudioLens main 進行に伴う measured_env drift |
| `measured_env.ruviform_sha` | `36867defc8db395768ddf397bfe746466dcb8542` | `60519d022002566c737d53eb7994baef61b3cd4f` | ruviform pin 更新に伴う measured_env drift |

## file-level diff 分類

pipeline 3 cell とも、fingerprint map の added path と missing path は 0 件だった。value mismatch は cell 毎に同じ 11 file だった。cell 毎の内訳は 9 file が provenance stamp、2 file が intentional additive feature rows を含む behavioral drift である。全 33 行（3 cell × 11 file）の pin name・frozen hash・current hash・分類根拠は [fingerprint-diff-classification.md](fingerprint-diff-classification.md) と [fingerprint-diff-classification.json](fingerprint-diff-classification.json) に記録した。

| cell | added | missing | value mismatch | stamp | behavioral | artifact structure の判定 |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `pipeline/e2e` | 0 | 0 | 11 | 9 | 2 | 18 files の構成は不変 |
| `pipeline/avi` | 0 | 0 | 11 | 9 | 2 | 24 files の構成は不変 |
| `pipeline/mp4` | 0 | 0 | 11 | 9 | 2 | 18 files の構成は不変 |

1 cell 当たりの分類は次のとおりである。

| file group | 対象 file | 分類 | 根拠 |
| --- | --- | --- | --- |
| cheap feature records | `analysis/features/cheap/IN-#1.json`、`analysis/features/cheap/IN-#2.json` | behavioral | AL#388 / PR #389 / commit `50c4fecc9a0eab486fb8709392200f33b255fc72` で追加された 5 record（`input.valid_sample_count`、`input.nonfinite_missing_fraction`、`level.finite_sample_peak`、`level.finite_dc_offset`、`level.finite_rms_dbfs`）を含む。provenance stamp も含む |
| expensive/reference feature records | `analysis/features/expensive/IN-#1__r000.json`、`analysis/features/expensive/IN-#2__r000.json`、`analysis/features/reference/IN-#2__IN-#1.json` | stamp | `records[*].params.ruviform.rev` と `records[*].params.ruviform.crates` の provenance stamp drift |
| input metadata | `analysis/inputs/IN-#1.metadata.json`、`analysis/inputs/IN-#2.metadata.json`、`inputs/IN-#1/metadata.json`、`inputs/IN-#2/metadata.json` | stamp | `decoder.attempts[*].version`、`decoder.settings.ruviform.rev`、`decoder.version` |
| analysis/job manifest | `analysis/manifest.json`、`manifest.json` | stamp | artifact provenance 内の decoder/feature ruviform stamp drift |

## artifact hash reverse-check

この分類は file 名から推測したものではない。snapshot した job artifact に対し、harness と同じ record-only key 削除・ID canonical 化・path placeholder 化・float 量子化を evidence 内 script で再計算した。機械可読な結果は [lane-output/fingerprint-attribution.json](lane-output/fingerprint-attribution.json)、script は [lane-output/verify-fingerprint-attribution.py](lane-output/verify-fingerprint-attribution.py) と [lane-output/attribute-fingerprints.py](lane-output/attribute-fingerprints.py) に残した。

3 cell とも次を確認した。

1. snapshot artifact の normalized fingerprint が candidate fingerprintと全 file で一致した（`actual_vs_candidate.diff_count=0`）。
2. 現行 ruviform rev `60519d022002566c737d53eb7994baef61b3cd4f` だけを pinned rev `36867defc8db395768ddf397bfe746466dcb8542` へ置換した場合、input metadata 4 file は pinned baseline と一致したが、feature/manifest 7 file に差が残った（`rewritten_old_rev_vs_pinned.diff_count=7`）。
3. さらに、AL#388 で provenance stampへ追加された `ruviform-audio-core` crate entry と、cheap analysisへ追加された上記 5 feature record だけを逆変換で除いた場合、3 cell とも pinned baseline と全 file で一致した（`rewritten_rev_and_policy_drift_vs_pinned.diff_count=0`）。

したがって、既存 record の数値・validity・decision path・lag・time map・artifact 構造には未説明差が残らなかった。残る behavioral drift は、cheap feature JSON への 5 record追加という intentional な artifact semantic change に限定される。一方で、kickoff が baseline regenerate を許可した「version stamp だけの drift」という条件は、この 2 file/cell により厳密には満たさない。

## correctness と performance の観測

最終 harness smoke では、kernel 4 cell の `lag_mismatch`、`validity_reject`、`peak_deviation` はすべて 0、pipeline 3 cell の `stage_failed`、`lag_mismatch`、`fingerprint_rep_divergence` はすべて 0 だった。pipeline normalized ratio は e2e 6.343 / AVI 5.950 / MP4 8.658、locate norm ratio は 3.520 / 3.322 / 3.405 で、旧 pinned baseline の上限内だった。したがって性能回帰のシグナルはこの 1-rep smoke では観測されなかった。

snapshot 併走の `--write-baseline` は、e2e/MP4 の最初の rep が `Export: アクセスが拒否されました。 (os error 5)` で失敗した。candidate の fingerprint map は successful rep 由来で、clean smoke と digest が一致したため attribution には使えるが、errors>0 と性能負荷を含む candidate を baseline promotion に使うことはできない。

## final candidate review と昇格

final candidate は 7 reps の規定計測で生成した。kernel 4 cell は `validity_reject=0`、`lag_mismatch=0`、`peak_deviation=0`、pipeline 3 cell は `errors=0`、`stage_failed=0`、`lag_mismatch=0`、`fingerprint_rep_divergence=0` だった。pipeline file 数は e2e 18 / AVI 24 / MP4 18 で container 差を反映し、fingerprint map は attribution に使った candidate と 3 cell とも 0 diff だった。

性能 review では、pipeline median norm ratio が旧 pin の max_norm_ratio に対して e2e 6.281/8.85、AVI 6.543/9.11、MP4 10.260/13.58、locate norm ratio が 3.516/4.97、3.839/5.07、4.194/5.40 だった。kernel 4 cell も旧 pin の min_ratio を上回り、最低でも 1.56x の余裕があった。rep 系列では retry 1 のような後半全面崩壊はなく、MP4 wall は 15.0-18.7s、locate は 6.2-8.3s の範囲だった。したがって final candidate を representative な再測定と判断し、`approval` を記入して pin path へ昇格した。pin file は final candidate に approval を加えた内容と JSON 値として一致することを確認した。比較機械可読 evidence は [lane-output/baseline-compare-final.json](lane-output/baseline-compare-final.json) にある。

昇格後の `mise run bench-frozen --test` は 50,538ms・exit 0 で、kernel 4 cell と pipeline 3 cell の全 7 cell が pass だった。pipeline normalized ratio は e2e 6.886 / AVI 7.045 / MP4 9.413、locate norm ratio は 4.183 / 4.214 / 3.959 で、新 pin の上限 9.43 / 9.82 / 15.40 と 5.28 / 5.76 / 6.30 に収まった。full `mise run bench-frozen` は optional lane のため NotRun とし、7 reps の `--write-baseline` 実測と昇格後 smoke を受入証拠に使った。

## 承認判断

coordinator 承認（agent mail `msg_702b65aa8742`）では、2 file/cell の behavioral drift が AL#388 / PR #389 として設計・審査・マージされた意図的 additive change であり、reverse-check で既存 measurement/decision/lag/time map に差が残らない以上、consumer 回帰ではなく baseline が意図的な仕様進化に追従していないだけと判断された。frozen fingerprint は意図しない drift を検出するための gate であり、承認済みの意図的変更を取り込まなければ benchmark が常時 fail して無効化されるため、repin 続行が承認された。

承認条件は次の 3 点である。

1. 分類結果の全件表と「2 件の behavioral drift は PR #389 の意図的 additive であり reverse-check で既存内容に差がない」旨の承認根拠を evidence に記録する
2. regenerate 後に `mise run bench-frozen --test` が Pass する
3. stamp drift と intentional behavioral drift の分類→承認→repin の判断プロセスを baseline review 手順文書へ残し、次回以降は同じ手順を escalation なしで適用できるようにする

条件 1 は本節・[fingerprint-diff-classification.md](fingerprint-diff-classification.md)・[lane-output/fingerprint-attribution.json](lane-output/fingerprint-attribution.json) で記録した。条件 3 は `docs/test-specs/issue-257-frozen-bench.md` の repin runbook に追記した。条件 2 は昇格後 `mise run bench-frozen --test` の全 7 cell pass・exit 0 で満たした。route (b) の upstream escalation は不要と判断された。

## 参照

- `docs/test-specs/issue-257-frozen-bench.md`（repin runbook）
- `evidence/al133-reeval/bench-frozen-test.txt`（kickoff に指定された再現ログ）
- `evidence/al127/36867def-baseline-review/baseline-review.md`（前回 repin review）
- AL#388 / PR #389 / commit `50c4fecc9a0eab486fb8709392200f33b255fc72`（non-finite PCM policy seam）

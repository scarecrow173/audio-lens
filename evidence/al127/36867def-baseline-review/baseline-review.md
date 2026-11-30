# ruviform `36867def` frozen benchmark baseline review 証跡

- 実施日: 2026-11-30
- 対象 Issue: `scarecrow173/audio-lens#127`（常設 tracker。本 slice では close しない）
- branch: `chore/127-36867def-frozen-baseline-review`
- slice 種別: frozen benchmark baseline review。production code、test harness code、CI workflow、`Cargo.lock`、ruviform リポジトリは変更していない
- 結論: repin。`crates/al-service/benches/frozen/baseline.al257.json` を candidate 由来の内容へ更新し、`approval` を記入した

本記録は、PR #311 で ruviform pin が `36867defc8db395768ddf397bfe746466dcb8542` へ進んだ後の frozen benchmark baseline drift を、`docs/test-specs/issue-257-frozen-bench.md` の 2 段階 runbook に従って review した結果である。ローカル検証は変更範囲の検証であり、merge 後の対象 SHA に対する CI 証拠とは区別する。

## 対象 tuple と toolchain

| 項目 | 値 |
| --- | --- |
| base `origin/main` | `1ef0d4534afe8867f86d22343c26ce47a6ea266e` |
| AudioLens 測定 commit | `1ef0d4534afe8867f86d22343c26ce47a6ea266e` |
| ruviform lockfile resolved SHA | `36867defc8db395768ddf397bfe746466dcb8542` |
| ruviform package source 数 | 25、単一 SHA |
| OS/Arch | Windows / x86_64 (`MINGW64_NT-10.0-26300`) |
| CPU | Intel64 Family 6 Model 158 Stepping 13, GenuineIntel、16 cores |
| rustc | `rustc 1.99.1 (58cf8f9c3 2026-10-13)` |
| cargo | `cargo 1.99.1 (5f94df478 2026-08-27)` |
| mise | `2026.11.2 windows-x64` |
| Node.js | `v26.12.1` |

`mise run check-ruviform-lock` は exit 0 で `36867def…`・25 packages を確認した。`mise run check-ruviform-rev` も exit 0 で、lockfile-primary・25 lockfile sources・単一 SHA を確認した。pin の分裂・不一致はなかった。生出力は [lane-output/check-ruviform-lock.log.txt](lane-output/check-ruviform-lock.log.txt) と [lane-output/check-ruviform-rev.log.txt](lane-output/check-ruviform-rev.log.txt) に残した。

## lane 実走一覧

canonical lane は `mise run` 形で実行した。cargo を直接実行した lane はない。Python/Node script は artifact hash の attribution と review 集計を読み出す補助証拠であり、canonical lane の代替ではない。

| lane | exit | wall time | 実測結果 | verdict |
| --- | ---: | ---: | --- | --- |
| `mise run check-ruviform-lock` | 0 | 550ms | ruviform `36867def…`、25 packages、単一 SHA | Pass |
| `mise run check-ruviform-rev` | 0 | 514ms | lockfile-primary、25 lockfile sources、単一 SHA | Pass |
| `mise run bench-frozen --test` | 1 | 99,632ms | 1-rep smoke。repin前の pinned baseline に対し pipeline 3 cell で fingerprint pin diff 各 11。初回 bench compile を含む wall。artifact capture 方針の事前確認にも使用 | Fail（repin前の期待どおりの pin diff） |
| `mise run bench-frozen --write-baseline evidence/al127/36867def-baseline-review/baseline-candidate.json`（初回） | 0 | 318,403ms | candidate を生成したが、AVI 4 rep 目が `Export: アクセスが拒否されました。 (os error 5)` で `run_error`、AVI errors=9。promotion には採用しなかった | 観測記録（candidate 不適） |
| `mise run bench-frozen --write-baseline evidence/al127/36867def-baseline-review/baseline-candidate.json`（再実行） | 0 | 323,304ms | promotion に採用する candidate を生成。全 cell errors=0、rep divergence=0 | Pass |
| `mise run bench-frozen` | 0 | 295,026ms | repin後 gate。kernel 4 cell と pipeline 3 cell がすべて pass、fingerprint pin diff 0、lag/stage/rep divergence 0 | Pass |
| `mise run fmt` | 0 | 2,793ms | `cargo fmt --all -- --check` | Pass |
| `mise exec -- prek run --all-files` | 0 | 4,136ms | staged final tree で whitespace/YAML/TOML/private key/biome/actionlint/workflow contract checks pass | Pass |

初回 candidate の AVI cell は 4 rep 目で export stage が OS error 5 を返し、artifacts/fingerprint を得られなかった。初回には artifact capture watcher を併走させていたが、watcher 起因かホストの一時的なファイル競合かはこの証跡だけでは確定しない。いずれにせよ errors>0 の candidate は runbook の promotion 材料にしない。artifact snapshot は初回 run から確保できたため、再実行は watcher なしで計測し、AVI を含む全 cell errors=0 となった。promotion には再実行 candidate を使った。初回 candidate とログは `baseline-candidate-first.json` と `bench-frozen-write-baseline-first.*` に残した。

`--write-baseline` の指定相対 path は、cargo bench プロセスの working directory 規約により `crates/al-service/evidence/...` へ実体化した。生成物は lease 内の `evidence/al127/36867def-baseline-review/` へ移し、crate 側に残った空 directory は除去した。production code と harness code は変更していない。

## pinned/candidate の measured_env 差分

| field | pinned baseline | candidate | 分類 |
| --- | --- | --- | --- |
| `measured_env.os` | windows | windows | 差分なし |
| `measured_env.arch` | x86_64 | x86_64 | 差分なし |
| `measured_env.cpu` | Intel64 Family 6 Model 158 Stepping 13, GenuineIntel | 同左 | 差分なし |
| `measured_env.cores` | 16 | 16 | 差分なし |
| `measured_env.rustc` | rustc 1.99.1 (58cf8f9c3 2026-10-13) | 同左 | 差分なし |
| `measured_env.repo_sha` | `6b5c2e662c1ec450861fb9109d49ffce2dcf4209` | `1ef0d4534afe8867f86d22343c26ce47a6ea266e` | AudioLens main 進行に伴う measured_env drift |
| `measured_env.ruviform_sha` | `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` | `36867defc8db395768ddf397bfe746466dcb8542` | ruviform pin 更新に伴う measured_env drift |

## file-level diff 分類

pipeline 3 cell とも、fingerprint map の added path と missing path は 0 件だった。value mismatch は次の 11 file に一致し、cell 間で同一集合だった。機械可読な cell/file-level diff は [lane-output/baseline-compare-final.json](lane-output/baseline-compare-final.json) に残した。

| cell | added | missing | value mismatch | artifact structure の判定 |
| --- | ---: | ---: | ---: | --- |
| `pipeline/e2e` | 0 | 0 | 11 | 18 files の構成は不変 |
| `pipeline/avi` | 0 | 0 | 11 | 24 files の構成は不変 |
| `pipeline/mp4` | 0 | 0 | 11 | 18 files の構成は不変 |

value mismatch 11 file と JSON path レベルの帰属は次のとおりである。

| file group | 対象 file | rev/provenance stamp の JSON path | 分類 |
| --- | --- | --- | --- |
| feature records | `analysis/features/cheap/IN-#1.json`、`analysis/features/cheap/IN-#2.json`、`analysis/features/expensive/IN-#1__r000.json`、`analysis/features/expensive/IN-#2__r000.json`、`analysis/features/reference/IN-#2__IN-#1.json` | `records[*].params.ruviform.rev` | ruviform provenance rev stamp |
| input metadata | `analysis/inputs/IN-#1.metadata.json`、`analysis/inputs/IN-#2.metadata.json`、`inputs/IN-#1/metadata.json`、`inputs/IN-#2/metadata.json` | `decoder.attempts[*].version`、`decoder.settings.ruviform.rev`、`decoder.version` | decoder provenance rev stamp |
| analysis manifest | `analysis/manifest.json` | `artifacts[*].provenance.params.decoder.attempts[*].version`、`artifacts[*].provenance.params.decoder.settings.ruviform.rev`、`artifacts[*].provenance.params.decoder.version`、`artifacts[*].provenance.params.ruviform.rev` | decoder/feature provenance rev stamp |
| job manifest | `manifest.json` | `artifacts[*].params.decoder.attempts[*].version`、`artifacts[*].params.decoder.settings.ruviform.rev`、`artifacts[*].params.decoder.version`、`artifacts[*].params.ruviform.rev` | decoder/feature provenance rev stamp |

この帰属は file 名から推測したものではない。初回 `--write-baseline` run の job artifact を capture し、harness と同じ正規化を evidence 内 script で再計算して、次の 2 条件を 3 cell とも確認した。

1. 再計算した fingerprint が promotion 採用 candidate の fingerprint と全 file で一致した（`actual_vs_candidate.diff_count=0`）。
2. raw artifact JSON 内の `36867defc8db395768ddf397bfe746466dcb8542` だけを `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` へ置換して再計算すると、pinned baseline の fingerprint と全 file で一致した（`rewritten_old_rev_vs_pinned.diff_count=0`）。

snapshot には cell ごとに 7 job 分が残り、attribution script は container 別に candidate と 0 diff となる complete job を選択した（`snapshot_jobs=7`、`fingerprinted_jobs=1`）。初回 candidate と再実行 candidate の fingerprint map も 3 cell とも 0 diff だったため、初回 snapshot を再実行 candidate の attribution に使えることを確認している。機械可読な結果は [lane-output/fingerprint-attribution.json](lane-output/fingerprint-attribution.json)、再計算 script は [lane-output/verify-fingerprint-attribution.py](lane-output/verify-fingerprint-attribution.py) と [lane-output/attribute-fingerprints.py](lane-output/attribute-fingerprints.py) に残した。capture した artifact は巨大な metadata JSON を含むため、attribution 抽出後に削除した。

したがって、11 file の hash diff は rev stamp 以外の差分を残さない。`analysis/locate/IN-#2/IN-#1.json`、`locate/IN-#2/IN-#1/result.json`、`time_map.json`、`evidence.json`、`residual_IN-#2.json`、`analysis/inputs/declared.json`、AVI の `video_features.json` / `video_thumbs.json` は pinned/candidate で一致しており、decision path、lag、time map、artifact 構造の未説明差は観測されなかった。

### pipeline `work` 値の drift

pinned/candidate では pipeline `work` が e2e -3、AVI 0、MP4 0 だった。harness 上の pipeline `work` は artifacts 数と job directory の raw output byte 数を rep 分合計した context 値であり、gate 比較対象ではない。raw byte 数には fingerprint 正規化で落とす `duration_ms` や時刻など record-only field の十進桁数が含まれるため、fingerprint が一致していても数バイト変わりうる。artifact 件数は rep 内で一定であり、fingerprint file 構成と normalized content が一致しているため、この `work` drift は behavior diff と判断しなかった。

## 性能閾値と correctness 観測

promotion に採用した candidate の measured 値は、すべて旧 pinned baseline の閾値内だった。kernel ratio は大きいほうが速い指標であり、pipeline normalized ratio は小さいほうが速い指標である。

| cell | candidate measured | 旧 pinned threshold | 判定 |
| --- | ---: | ---: | --- |
| `kernel/full_ncc` | ratio 66.480 | min 35.484 | 閾値内 |
| `kernel/band_ncc` | ratio 12.406 | min 6.003 | 閾値内 |
| `kernel/gcc_phat` | ratio 58.686 | min 27.868 | 閾値内 |
| `kernel/spectral_envelope` | ratio 11.681 | min 6.589 | 閾値内 |
| `pipeline/e2e` | norm 5.897 / locate 3.312 | max 9.290 / 5.210 | 閾値内 |
| `pipeline/avi` | norm 6.073 / locate 3.378 | max 8.670 / 4.630 | 閾値内 |
| `pipeline/mp4` | norm 9.052 / locate 3.599 | max 13.170 / 5.540 | 閾値内 |

candidate 生成 run では、kernel 4 cell の `lag_mismatch`、`validity_reject`、`peak_deviation` がすべて 0、pipeline 3 cell の `stage_failed`、`lag_mismatch`、`fingerprint_rep_divergence` がすべて 0 だった。`--write-baseline` は pin を読まないため `fingerprint_pin_diffs` は 0 と表示されるが、これは gate を通過した意味ではない。pin 差分の実体は前節の file-level review で判定した。

pipeline stage wall の median は次のとおりだった。locate が支配的で、export が次点である。

| stage | `pipeline/e2e` | `pipeline/avi` | `pipeline/mp4` |
| --- | ---: | ---: | ---: |
| ingest | 0.126s | 0.137s | 1.934s |
| locate | 5.494s | 5.602s | 5.970s |
| cheap_analysis | 0.758s | 0.800s | 1.165s |
| reference_analysis | 0.429s | 0.437s | 0.445s |
| expensive_analysis | 0.761s | 0.758s | 1.077s |
| dataset | 0.068s | 0.084s | 0.718s |
| export | 2.055s | 2.127s | 3.400s |

## repin 判断と approval

runbook の review 条件を満たしたため repin した。判断根拠は次の 4 点である。

1. measured_env drift は同一機・同一 toolchain のまま、AudioLens repo SHA と ruviform SHA の更新だった。
2. fingerprint diff は 3 cell とも added/missing path 0、value mismatch 11 file で、rev/provenance stamp に完全帰属した。
3. lag/stage/rep divergence は 0 で、decision path・artifact 構造・数値結果の未説明差は残らなかった。
4. candidate measured は旧 pin の性能閾値内だった。初回 candidate の AVI error は再実行で持続せず、promotion には再実行 candidate を採用した。

`crates/al-service/benches/frozen/baseline.al257.json` には次の approval を記入した。

```json
{
  "kind": "repin",
  "issue": "https://github.com/scarecrow173/audio-lens/issues/127",
  "promoted_by": "Devin worker (chore/127-36867def-frozen-baseline-review)",
  "promoted_at": "2026-11-30",
  "note": "ruviform pin ef848f5c12a7b31a86c4c8a7196c22a1517a1f11 -> 36867defc8db395768ddf397bfe746466dcb8542 と AL repo 6b5c2e662c1ec450861fb9109d49ffce2dcf4209 -> 1ef0d4534afe8867f86d22343c26ce47a6ea266e の measured_env drift。11件/cell の fingerprint diff は decoder/feature provenance rev stamp に帰属すると artifact hash reverse-check で確認し、lag/stage/rep divergence 0、既存 pin 閾値内の performance review を満たしたため昇格"
}
```

## 最終 `bench-frozen` 実測

repin後の最終確認として、未変更の final tree で `mise run bench-frozen` を実行した。exit code は 0、wall time は 295,026ms だった。gate 出力は `PASS: 7 cells within thresholds (reps=7)` で、kernel 4 cell と pipeline 3 cell の全 cell pass だった。

| cell | final measured | repin後 threshold | errors | verdict |
| --- | ---: | ---: | ---: | --- |
| `kernel/full_ncc` | ratio 69.076 | min 33.740 | 0 | pass |
| `kernel/band_ncc` | ratio 12.718 | min 6.703 | 0 | pass |
| `kernel/gcc_phat` | ratio 54.846 | min 29.844 | 0 | pass |
| `kernel/spectral_envelope` | ratio 12.094 | min 6.341 | 0 | pass |
| `pipeline/e2e` | norm 5.526 / locate 3.001 | max 8.850 / 4.970 | 0 | pass |
| `pipeline/avi` | norm 5.530 / locate 3.012 | max 9.110 / 5.070 | 0 | pass |
| `pipeline/mp4` | norm 8.577 / locate 3.305 | max 13.580 / 5.400 | 0 | pass |

pipeline fingerprint pin diff は 3 cell とも 0、stage failure・lag mismatch・rep divergence も 0 だった。pipeline wall median は e2e 9.171s、AVI 9.177s、MP4 14.234s。raw output は [lane-output/bench-frozen-final.log.txt](lane-output/bench-frozen-final.log.txt)、cell 抽出は [lane-output/bench-frozen-final-summary.json](lane-output/bench-frozen-final-summary.json) に残した。

## pstack Verification

| 種別 | 結果 | 理由・根拠 |
| --- | --- | --- |
| Runtime Verification | Pass（ローカル Windows/headless） | `check-ruviform-lock`/`check-ruviform-rev`/`bench-frozen` を canonical `mise run` で実走。repin後 `bench-frozen` は exit 0、7 cells pass。GUI/pixel/EXT-L3 ではないため統合受入や real-GUI Pass へ昇格しない |
| Formal Verification | NotApplicable | 本 slice は baseline/evidence/docs の review・repinであり、production code、formal/property invariant、proof harness、fixture 生成 logic を変更していない。Kani/proptest の対象となる新規 proof obligation は追加していない |
| pstack subagent review/verification | NotRun | Coordinator directive と本 slice のユーザー指定に従い、worker は direct session で作業し subagent/swarm/poteto-agent を使わなかった。subagent verification の代わりに canonical mise lane、artifact hash reverse-check、prek を実走した。この NotRun を review panel Pass へ繰り上げない |

## 残 gate と follow-up

- 3OS CI、macOS/Linux OS-L1、merge 後 main SHA の CI 証拠は本 slice のローカル検証では代替しない。
- real GUI-L2、pixel/OS input、EXT-L3 は Deferred/NotRun のままである。
- cross-consumer exact verify は Deferred のままである。AudioLens 単独の Pass を Synvelis や cross-consumer tuple の Passへ昇格しない。
- 次回 pin bump は本 slice の完了条件にしない。
- media ingest silence fixture は本 slice の完了条件にしない。
- `docs/**/README.md` の index は本 worker の編集対象外である。Coordinator が統合時に整備する。

## 参照した runbook と evidence

- `docs/test-specs/issue-257-frozen-bench.md`（repin runbook）
- `evidence/al257/verification.md`（schema v2 と初期 pin の検証）
- `evidence/al127/36867def-verification.md`（PR #311 の pin追従・canonical 回帰）
- `evidence/al127/ef848f5c-baseline-review/baseline-review.md`（前回 repin review）
- `docs/evidence/ruviform-verification.md`
- `docs/evidence/performance-measurements.md`

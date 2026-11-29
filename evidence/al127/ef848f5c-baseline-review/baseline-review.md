# ruviform `ef848f5c` frozen benchmark baseline review 証跡

- 実施日: 2026-11-30
- 対象 Issue: `scarecrow173/audio-lens#127`（常設 tracker。本 slice では close しない）
- branch: `chore/127-frozen-baseline-review`
- slice 種別: frozen benchmark baseline review。production code、test harness code、CI workflow、`Cargo.lock`、ruviform リポジトリは変更していない
- 結論: repin。`crates/al-service/benches/frozen/baseline.al257.json` を candidate 由来の内容へ更新し、`approval` を記入した

本記録は、PR #308 が残した frozen benchmark の fingerprint gate fail を、`docs/test-specs/issue-257-frozen-bench.md` の 2 段階 runbook に従って review した結果である。ローカル検証は変更範囲の検証であり、merge 後の対象 SHA に対する CI 証拠とは区別する。

## 対象 tuple と toolchain

| 項目 | 値 |
| --- | --- |
| base `origin/main` | `6b5c2e662c1ec450861fb9109d49ffce2dcf4209` |
| AudioLens 測定 commit | `6b5c2e662c1ec450861fb9109d49ffce2dcf4209` |
| ruviform lockfile resolved SHA | `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` |
| ruviform package source 数 | 25、単一 SHA |
| OS/Arch | Windows / x86_64 (`MINGW64_NT-10.0-26300`) |
| CPU | Intel64 Family 6 Model 158 Stepping 13, GenuineIntel、16 cores |
| rustc | `rustc 1.99.1 (58cf8f9c3 2026-10-13)` |
| cargo | `cargo 1.99.1 (5f94df478 2026-08-27)` |
| mise | `2026.11.2 windows-x64` |
| Node.js | `v26.12.1` |

`mise run check-ruviform-lock` は exit 0 で `ef848f5c…`・25 packages を確認した。`mise run check-ruviform-rev` も exit 0 で、lockfile-primary・25 lockfile sources・単一 SHA を確認した。pin の分裂・不一致はなかった。生出力は [lane-output/check-ruviform-lock.log.txt](lane-output/check-ruviform-lock.log.txt) と [lane-output/check-ruviform-rev.log.txt](lane-output/check-ruviform-rev.log.txt) に残した。

## lane 実走一覧

canonical lane は `mise run` 形で実行した。cargo を直接実行した lane はない。Python/Node script は artifact hash の attribution を読み出す補助証拠であり、canonical lane の代替ではない。

| lane | exit | wall time | 実測結果 | verdict |
| --- | ---: | ---: | --- | --- |
| `mise run check-ruviform-lock` | 0 | 1s | ruviform `ef848f5c…`、25 packages、単一 SHA | Pass |
| `mise run check-ruviform-rev` | 0 | 1s | lockfile-primary、25 lockfile sources、単一 SHA | Pass |
| `mise run bench-frozen --write-baseline evidence/al127/ef848f5c-baseline-review/baseline-candidate.json`（初回） | 0 | 444s | candidate を生成。AVI cell の wall 分散が大きく、promotion には採用しなかった | 観測記録 |
| `mise run bench-frozen --test` | 1 | 50s | 1-rep smoke。repin前の pinned baseline に対し pipeline 3 cell で fingerprint pin diff 各 11。artifact capture の補助に使用 | Fail（repin前の期待どおりの pin diff） |
| `mise run bench-frozen pipeline/avi` | 1 | 94s | AVI の 7-rep probe。fingerprint pin diff 11 で fail だが、性能は norm 6.116/max 7.96、locate norm 3.390/max 4.69 | Fail（repin前の期待どおりの pin diff。性能は旧 pin 閾値内） |
| `mise run bench-frozen --write-baseline evidence/al127/ef848f5c-baseline-review/baseline-candidate.json`（再実行） | 0 | 317s | promotion に採用する candidate を生成。全 cell errors=0、rep divergence=0 | Pass |
| `mise run bench-frozen` | 0 | 339s | kernel 4 cell と pipeline 3 cell がすべて pass。pipeline fingerprint pin diff は 3 cell とも 0 | Pass |
| `mise exec -- prek run --all-files` | 0 | 8s | 全 hook pass。actionlint/changed workflows、CI workflow 検査、biome、YAML/TOML、private key 検出を含む | Pass |

初回 candidate の AVI cell は wall median 18.880s、最大 30.837s で、direct oracle 時点の 9.748s から大きく外れていた。しかし filtered probe では median 10.394s、再実行 candidate では 9.632s だった。初回値を持続的な退行と断定する根拠はなく、かといって閾値へ織り込む理由にもならないため、promotion には再実行 candidate を使った。初回 candidate とログは `baseline-candidate-first.json` と `bench-frozen-write-baseline-first.*` に残した。

`--write-baseline` の指定相対 path は、cargo bench プロセスの working directory 規約により `crates/al-service/evidence/...` へ実体化した。生成物は lease 内の `evidence/al127/ef848f5c-baseline-review/baseline-candidate.json` へ移し、crate 側に残った空 directory は除去した。production code と harness code は変更していない。

## pinned/candidate の measured_env 差分

| field | pinned baseline | candidate | 分類 |
| --- | --- | --- | --- |
| `measured_env.os` | windows | windows | 差分なし |
| `measured_env.arch` | x86_64 | x86_64 | 差分なし |
| `measured_env.cpu` | Intel64 Family 6 Model 158 Stepping 13, GenuineIntel | 同左 | 差分なし |
| `measured_env.cores` | 16 | 16 | 差分なし |
| `measured_env.rustc` | rustc 1.99.1 (58cf8f9c3 2026-10-13) | 同左 | 差分なし |
| `measured_env.repo_sha` | `7423546f754a7267a057bb125f61cc2f649f38eb` | `6b5c2e662c1ec450861fb9109d49ffce2dcf4209` | AudioLens main 進行に伴う measured_env drift |
| `measured_env.ruviform_sha` | `e4c9f6f0715da3ac479f8c437d21a021327e51da` | `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` | ruviform pin 更新に伴う measured_env drift |

## file-level diff 分類

pipeline 3 cell とも、fingerprint map の added path と missing path は 0 件だった。value mismatch は次の 11 file に一致し、cell 間で同一集合だった。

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

この帰属は file 名から推測したものではない。`--test` smoke の job artifact を capture し、harness と同じ正規化を evidence 内 script で再計算して、次の 2 条件を 3 cell とも確認した。

1. 再計算した fingerprint が candidate の fingerprint と全 file で一致した（`actual_vs_candidate.diff_count=0`）。
2. raw artifact JSON 内の `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` だけを `e4c9f6f0715da3ac479f8c437d21a021327e51da` へ置換して再計算すると、pinned baseline の fingerprint と全 file で一致した（`rewritten_old_rev_vs_pinned.diff_count=0`）。

したがって、11 file の hash diff は rev stamp 以外の差分を残さない。`analysis/locate/IN-#2/IN-#1.json`、`locate/IN-#2/IN-#1/result.json`、`time_map.json`、`evidence.json`、`residual_IN-#2.json`、`analysis/inputs/declared.json`、AVI の `video_features.json` / `video_thumbs.json` は pinned/candidate で一致しており、decision path、lag、time map、artifact 構造の未説明差は観測されなかった。機械可読な結果は [lane-output/fingerprint-attribution.json](lane-output/fingerprint-attribution.json)、再計算 script は [lane-output/verify-fingerprint-attribution.py](lane-output/verify-fingerprint-attribution.py) と [lane-output/attribute-fingerprints.py](lane-output/attribute-fingerprints.py) に残した。capture した artifact は巨大な metadata JSON を含むため、attribution 抽出後に削除した。

### pipeline `work` 値の drift

pinned/candidate では pipeline `work` も e2e +3、AVI -1、MP4 -1 変化した。harness 上の pipeline `work` は artifacts 数と job directory の raw output byte 数を rep 分合計した context 値であり、gate 比較対象ではない。raw byte 数には fingerprint 正規化で落とす `duration_ms` や時刻など record-only field の十進桁数が含まれるため、fingerprint が一致していても数バイト変わりうる。実際、repin後の最終 run では candidate/pin の `work` から AVI +6、MP4 +1 だった。artifact 件数は rep 内で一定であり、fingerprint file 構成と normalized content が一致しているため、この `work` drift は behavior diff と判断しなかった。

## 性能閾値と correctness 観測

promotion に採用した candidate の measured 値は、すべて旧 pinned baseline の閾値内だった。kernel ratio は大きいほうが速い指標であり、pipeline normalized ratio は小さいほうが速い指標である。

| cell | candidate measured | 旧 pinned threshold | 判定 |
| --- | ---: | ---: | --- |
| `kernel/full_ncc` | ratio 69.967 | min 32.186 | 閾値内 |
| `kernel/band_ncc` | ratio 11.005 | min 6.627 | 閾値内 |
| `kernel/gcc_phat` | ratio 54.734 | min 23.649 | 閾値内 |
| `kernel/spectral_envelope` | ratio 12.176 | min 6.322 | 閾値内 |
| `pipeline/e2e` | norm 6.190 / locate 3.469 | max 7.930 / 4.640 | 閾値内 |
| `pipeline/avi` | norm 5.779 / locate 3.085 | max 7.960 / 4.690 | 閾値内 |
| `pipeline/mp4` | norm 8.779 / locate 3.693 | max 13.050 / 5.670 | 閾値内 |

candidate 生成 run では、kernel 4 cell の `lag_mismatch`、`validity_reject`、`peak_deviation` がすべて 0、pipeline 3 cell の `stage_failed`、`lag_mismatch`、`fingerprint_rep_divergence` がすべて 0 だった。`--write-baseline` は pin を読まないため `fingerprint_pin_diffs` は 0 と表示されるが、これは gate を通過した意味ではない。pin 差分の実体は前節の file-level review で判定した。

pipeline stage wall の median は次のとおりだった。locate が支配的で、export が次点である。

| stage | `pipeline/e2e` | `pipeline/avi` | `pipeline/mp4` |
| --- | ---: | ---: | ---: |
| ingest | 0.126s | 0.134s | 1.944s |
| locate | 5.782s | 5.142s | 6.155s |
| cheap_analysis | 0.891s | 0.749s | 1.224s |
| reference_analysis | 0.450s | 0.423s | 0.449s |
| expensive_analysis | 0.877s | 0.750s | 1.095s |
| dataset | 0.073s | 0.080s | 0.729s |
| export | 2.126s | 2.045s | 3.260s |

## repin 判断と approval

runbook の review 条件を満たしたため repin した。判断根拠は次の 4 点である。

1. measured_env drift は同一機・同一 toolchain のまま、AudioLens repo SHA と ruviform SHA の更新だった。
2. fingerprint diff は 3 cell とも added/missing path 0、value mismatch 11 file で、rev/provenance stamp に完全帰属した。
3. lag/stage/rep divergence は 0 で、decision path・artifact 構造・数値結果の未説明差は残らなかった。
4. candidate measured は旧 pin の性能閾値内だった。初回 candidate の AVI 分散は filtered probe と再実行で持続しないことを確認し、再実行 candidate を採用した。

`crates/al-service/benches/frozen/baseline.al257.json` には次の approval を記入した。

```json
{
  "kind": "repin",
  "issue": "https://github.com/scarecrow173/audio-lens/issues/127",
  "promoted_by": "Devin worker (chore/127-frozen-baseline-review)",
  "promoted_at": "2026-11-30",
  "note": "ruviform pin e4c9f6f0715da3ac479f8c437d21a021327e51da -> ef848f5c12a7b31a86c4c8a7196c22a1517a1f11 と AL repo 7423546f754a7267a057bb125f61cc2f649f38eb -> 6b5c2e662c1ec450861fb9109d49ffce2dcf4209 の measured_env drift。11件/cell の fingerprint diff は decoder/feature provenance rev stamp に帰属すると artifact hash reverse-check で確認し、lag/stage/rep divergence 0、既存 pin 閾値内の performance review を満たしたため昇格"
}
```

## 最終 `bench-frozen` 実測

repin 後に `mise run bench-frozen` を実行した。exit 0、wall time 339,222ms、gate verdict は pass、最終行は `PASS: 7 cells within thresholds (reps=7)` だった。生出力は [lane-output/bench-frozen-final.log.txt](lane-output/bench-frozen-final.log.txt)、抽出 summary は [lane-output/bench-frozen-final-summary.json](lane-output/bench-frozen-final-summary.json)、実行 metadata は [lane-output/bench-frozen-final.meta](lane-output/bench-frozen-final.meta) に残した。

| cell | verdict | errors | fingerprint pin diff | 主な数値 |
| --- | --- | ---: | ---: | --- |
| `kernel/full_ncc` | pass | 0 | - | ratio 66.789（min 35.484）、production median 24.802ms |
| `kernel/band_ncc` | pass | 0 | - | ratio 13.651（min 6.003）、production median 121.159ms |
| `kernel/gcc_phat` | pass | 0 | - | ratio 62.204（min 27.868）、production median 26.558ms |
| `kernel/spectral_envelope` | pass | 0 | - | ratio 11.711（min 6.589）、production median 141.445ms |
| `pipeline/e2e` | pass | 0 | 0 | wall median 9.938s、norm 6.005（max 9.29）、locate norm 3.295（max 5.21） |
| `pipeline/avi` | pass | 0 | 0 | wall median 10.644s、norm 6.431（max 8.67）、locate norm 3.551（max 4.63） |
| `pipeline/mp4` | pass | 0 | 0 | wall median 16.078s、norm 9.714（max 13.17）、locate norm 3.454（max 5.54） |

pipeline 3 cell とも `stage_failed=0`、`lag_mismatch=0`、`fingerprint_rep_divergence=0` だった。AVI と MP4 の一部 rep では wall が最大 20.854s / 16.868s まで増えたが、median と normalized ratio は新 pin 閾値内であり、7-cell gate は pass だった。初回 candidate の AVI 分散と同じく、単発の wall 増加を production 退行と断定はしない。一方で、この最終 run は repin 後 pin に対する fingerprint/performance/correctness gate を通過したという本 slice の最終確認である。

## pstack Verification

| 種別 | 結果 | 理由・根拠 |
| --- | --- | --- |
| Runtime Verification | Pass | `mise run bench-frozen` が production `al run` と同じ `JobService::run` 経路・既定 plan を通る actual benchmark lane として exit 0、7 cells pass だった |
| Formal Verification | NotApplicable | 本 slice は baseline/evidence/docs の review・repinであり、production code、formal/property invariant、proof harness、fixture 生成 logic を変更していない。Kani/proptest の対象となる新規 proof obligation は追加していない |
| pstack subagent review/verification | NotRun | Coordinator directive と本 slice のユーザー指定に従い、worker は direct session で作業し subagent/swarm/poteto-agent を使わなかった。subagent verification の代わりに canonical mise lane、artifact hash reverse-check、prek を実走した。この NotRun を review panel Pass へ繰り上げない |

## 残 gate と follow-up

- 3OS CI、macOS/Linux OS-L1、merge 後 main SHA の CI 証拠は本 slice のローカル検証では代替しない。
- real GUI-L2、pixel/OS input、EXT-L3 は Deferred/NotRun のままである。
- cross-consumer exact verify は Deferred のままである。AudioLens 単独の Pass を Synvelis や cross-consumer tuple の Passへ昇格しない。
- 次回 pin bump は本 slice の完了条件にしない。探索前提では upstream main `2d5a99f3` と記録されていたが、本 slice 中の GitHub API 照会では `6dff97d7e67239375905de06a7bd6c2d134be411` だった。いずれにせよ target pin は `ef848f5c` で固定し、pin-follow は後続 slice で評価する。
- `docs/**/README.md` の index は本 worker の編集対象外である。Coordinator が統合時に整備する。

## 参照した runbook と evidence

- `docs/test-specs/issue-257-frozen-bench.md`（repin runbook）
- `evidence/al257/verification.md`（schema v2 と初期 pin の検証）
- `evidence/al127/ef848f5c-headless-oracle/headless-oracle.md`（PR #308 の direct oracle と repin前 bench-frozen fail）
- `docs/evidence/ruviform-verification.md`
- `docs/evidence/performance-measurements.md`

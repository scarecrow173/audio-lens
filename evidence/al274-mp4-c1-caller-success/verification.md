# MP4 C1 caller accepted ordered concatenation verification

対象 Issue: `Refs #274`。対象 base / Production Sync Commit は `77a3300e70c8b743bbfbdb8660b2c91f7ece60e7`。この記録は fixed finite local proof の evidence であり、C1 arbitrary-length production connection、production caller loop 全体、Property overall Pass ではない。ローカル検証は変更範囲の検証であり、統合検証は merge 後の対象 main SHA に対する CI 証拠で判定する。

検証した `crates/al-media/src/mp4.rs` の Git blob は `7e8e0ecc440e95dec10b5d80275a67729ef646c1`、working tree SHA-256 は `c4e044a50d64b242f4e197e64cffaa5445fc311582196d04b128d0a65234cc15`。production 関数本体・公開 API・parser 契約・error 優先順・sample 生成順は変更していない。差分は `#[cfg(kani)]` proof、runner/matrix/docs/evidence である。Ruviform resolved SHA は `15a2d0ca618cfb6d5f28aea81c753982590a8a1d` で変更なし。

## Boundary

新規 implementation subboundary は production `build_chunk_map` を直接呼ぶ 1 proof `mp4_c1_build_chunk_map_accepted_ordered_concat_bounded_exact` である。sizes len=3 exact、2 chunk、fixed valid stsc `(1,2,1),(2,1,2)`、size/base とも `u8` 由来 scalar、sd は control-flow に影響しない固定 distinct nonzero representativeに限定する。accepted output tuple列を production functionを呼ばない independent finite oracle と照合し、`chunk_offsets[chunk_i]` index 対応、chunk 内/cross-chunk ordered concatenation、exact consumptionを検査する。既存 fixed-shape materializationや proof-local shell compositionの再包装ではなく、direct production caller の accepted success seamを対象にする。詳細は [boundary-analysis.md](boundary-analysis.md)。

## Canonical proof

| item | result |
| --- | --- |
| command | `AL_KANI_HARNESS_GROUP=mp4-c1-caller-success AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-caller-success/kani-canonical-post-revert mise run test-formal-kani` |
| OS/runtime | Windows host / WSL2 Ubuntu 24.04.4 / Kani 0.68.0 / CBMC 6.11.0 |
| lane exit | 0 |
| runner verdict | pass |
| Kani result | `VERIFICATION:- SUCCESSFUL` |
| cost | 18696 ms / 425044 KiB、lane total 18696 ms / max RSS 425044 KiB |
| evidence | `kani-canonical-post-revert/verdict.json`, `kani-canonical-post-revert/kani-*.txt` |

pre-mutation canonical run も 33477 ms / 364956 KiB / lane total 33477 ms / max RSS 364956 KiB で 1/1 Pass だった。timeout/resource limit は Pass に転用していない。最終 canonical lane は `cargo fmt` 後の対象 blob で再実行した。

## Mutation / revert

| mutation | detection | cost | revert |
| --- | --- | --- | --- |
| `c1-caller-first-chunk-index`: caller が `table.chunk_offsets[chunk_i]` ではなく常に `table.chunk_offsets[0]` を使う | lane exit 1、runner `fail`、Kani `VERIFICATION:- FAILED`、failed check `assertion failed: map.samples[i] == expected[i]` | target 22524 ms / 348444 KiB、lane 22524 ms / 348444 KiB | SHA-256 `3c2e0abe4696a9a4448f78e5d1f3083c6b13d4d8ebc84e8ff5b35ee376c04da7` 一致、`cmp` exit 0 |

mutation/revert 時の byte-for-byte baseline は rustfmt 前の `3c2e0abe4696a9a4448f78e5d1f3083c6b13d4d8ebc84e8ff5b35ee376c04da7` であり、revert 自体は byte-for-byte に確認した。その後 `cargo fmt` が新規 proof内の空白だけを正規化したため、最終 blob SHA-256 は `c4e044a50d64b242f4e197e64cffaa5445fc311582196d04b128d0a65234cc15` である。semantic mutation は残っていない。runner error、compile error、timeout、unwinding assertionは検出証拠に使っていない。詳細は [mutation-summary.md](mutation-summary.md)。

## Regression

| group | lane exit | verdict | proofs | cost |
| --- | ---: | --- | ---: | --- |
| `mp4-c1-caller-loop` | 0 | pass | 2/2 | 32718 ms / 421520 KiB |
| `mp4-c1-size-exhaustion` | 0 | pass | 1/1 | 10469 ms / 392480 KiB |
| `mp4-c1-chunk-loop` | 0 | pass | 1/1 | 11375 ms / 395104 KiB |
| `mp4-c1-production-seam` | 0 | pass | 1/1 | 13951 ms / 459312 KiB |
| `mp4-pcm-connection` | 0 | pass | 4/4 | 242356 ms / 3116676 KiB |
| `mp4-table-chunk-map` | 0 | pass | 14/14 | 223883 ms / 2595696 KiB |

いずれも canonical command は `AL_KANI_HARNESS_GROUP=<group> AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-caller-success/regression-<group> mise run test-formal-kani`。これらは最終 rustfmt 後の source で再実行した。raw log、runner JSON、lane exit code は `regression-<group>/` と `regression-<group>.exitcode` に保存した。

## Boundary verdict

| boundary | verdict | 根拠 |
| --- | --- | --- |
| C1 caller accepted ordered concatenation/index correspondence finite seam | Required / Pass（Bounded Exhaustive, implementation） | post-revert canonical `mp4-c1-caller-success` 1/1 Pass、mutation/revert evidence |
| production caller loop 全体 / C1 arbitrary-length production connection | Required / NotRun | fixed 2 chunk/3 sample proofを任意長へ読み替えない |
| error/accept exact complement の任意順序合成 | Required / NotRun | 本 slice は accepted success seamに限定する |
| cross-language oracle equivalence | Required / NotRun | SMT artifactとRust oracleの machine equivalenceは対象外 |
| MP4-PCM-EXTRACT-007 Property overall | NotRun | C1/C2/C5 production arbitrary-length connection、parser whole-call、dynamic allocation 等が残る |

## Matrix / cost

`evidence/al274-kani-coverage-matrix/build-matrix.mjs` は `mp4-c1-caller-success` を canonical local proof として登録し、post-revert verdict を group cost source に使う。matrix build/validate の結果は `evidence/al274-kani-coverage-matrix/build-matrix-run.txt` / `validate-matrix-run.txt`。controlled assurance-pack 全体は現行 99 member で未測定であり、85 member の過去実測へ補間しない。matrix validate は `validate-matrix: PASS canonical=118 local=99 legacy=19 spike_excluded=12 proptest=14 deterministic=22 properties=30`。

## Validation lanes

| lane | exit | result |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass（264 passed） |
| `mise run test-formal` | 0 | Pass |
| `node --check tools/run-formal-kani.mjs` / matrix scripts | 0 | Pass |
| `node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass |
| `node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass |
| `mise run measure-formal-cost-smoke` | 0 | Pass（`errors: []`） |
| `prek run --all-files` | 0 | Pass |

ログと exit code は `validation/`、matrix build/validate は `evidence/al274-kani-coverage-matrix/build-matrix-run.txt` / `validate-matrix-run.txt` に保存した。

## NotRun / Unsupported / NotApplicable

- production caller loop 全体、C1 arbitrary-length production connection、任意長 accepted ordered concatenation/index refinement、error/accept complement の任意順序合成、cross-language oracle equivalence: Required / NotRun。
- 未選択 Kani group、legacy timeout proof を含む全件 lane、現行 99 member controlled assurance-pack 実測: NotRun。この slice の必須検証ではない。
- 統合 CI: NotRun。merge 後の main SHA に対する CI 証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- docs index: NotApplicable/未同期。生成物は Coordinator が統合時に整備する。

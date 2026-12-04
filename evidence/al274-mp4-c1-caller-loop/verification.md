# MP4 C1 caller-loop finite connection verification

対象 Issue: `Refs #274`。対象 base / Production Sync Commit は `433aab844a87e792aa4f4a63adf30cb93666ee3e`。この記録は finite local proof の evidence であり、C1 arbitrary-length production connection、production caller loop 全体、Property overall Pass ではない。ローカル検証は変更範囲の検証であり、統合検証は merge 後の対象 main SHA に対する CI 証拠で判定する。

検証した `crates/al-media/src/mp4.rs` の Git blob は `224cb248163e594e84a07d130f691b414d65ebb0`、working tree SHA-256 は `1d7d5b63a04c2c4e09f881a4617f4a3683dd586215698d9a07c45f3384b7bd61`。production 関数本体・公開 API・parser 契約・error 優先順・sample 生成順は変更していない。差分は `#[cfg(kani)]` proof、runner/matrix/docs/evidence である。Ruviform resolved SHA は `15a2d0ca618cfb6d5f28aea81c753982590a8a1d` で変更なし。

## Boundary

新規 implementation subboundary は production `build_chunk_map` を直接呼ぶ 2 proof である。`mp4_c1_build_chunk_map_first_error_stop_bounded_exact` は sizes len=1、spc 1+1、第 1 chunk base `u64::MAX`、size 1..=256、第 2 chunk base 0..=255 で first-error stop と map non-return を検査する。`mp4_c1_build_chunk_map_trailing_overlong_bounded_exact` は sizes len=2、spc 1、size/base とも `u8` 由来で、append 成功後の trailing `idx != sizes.len()` rejection と map non-return を検査する。stsc は固定 valid shape、sd は control-flow に影響しない固定 distinct nonzero representative に限る。詳細は [boundary-analysis.md](boundary-analysis.md)。

## Canonical proof

| item | result |
| --- | --- |
| command | `AL_KANI_HARNESS_GROUP=mp4-c1-caller-loop AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-caller-loop/kani-canonical-post-revert mise run test-formal-kani` |
| OS/runtime | Windows host / WSL2 Ubuntu 24.04.4 / Kani 0.68.0 / CBMC 6.11.0 |
| lane exit | 0 |
| runner verdict | pass |
| Kani result | 2 proof とも `VERIFICATION:- SUCCESSFUL` |
| cost | first-error 14861 ms / 420216 KiB、trailing 10755 ms / 421052 KiB、lane total 25616 ms / max RSS 421052 KiB |
| evidence | `kani-canonical-post-revert/verdict.json`, `kani-canonical-post-revert/kani-*.txt` |

pre-mutation canonical run も 132763 ms / max RSS 421872 KiB で 2/2 Pass だった。timeout/resource limit は Pass に転用していない。最終 canonical lane は `cargo fmt` 後の対象 blob で再実行した。

## Mutation / revert

| mutation | detection | cost | revert |
| --- | --- | --- | --- |
| `c1-first-error-continues`: caller の `append_chunk_samples(...)?` で error を捨てて続行 | lane exit 1、runner `fail`、first-error proof のみ Kani `VERIFICATION:- FAILED`、failed check `assertion failed: actual.is_err()` | target 15034 ms / 421256 KiB、lane 26753 ms / 421256 KiB | SHA-256 `12f1218a55c62fec169b39fb4ffbb9bad980c2e3ecdffe8c5a399c18ed06b536` 一致、`cmp` exit 0 |
| `c1-trailing-check-disabled`: trailing check を `idx > sizes.len()` へ変更 | lane exit 1、runner `fail`、trailing proof のみ Kani `VERIFICATION:- FAILED`、failed check `assertion failed: actual.is_err()` | target 10903 ms / 420428 KiB、lane 23903 ms / 421976 KiB | SHA-256 `12f1218a55c62fec169b39fb4ffbb9bad980c2e3ecdffe8c5a399c18ed06b536` 一致、`cmp` exit 0 |

mutation/revert 時の byte-for-byte baseline は rustfmt 前の `12f1218a...` であり、revert 自体は byte-for-byte に確認した。その後 `cargo fmt` が新規 proof の空白だけを正規化したため、最終 blob SHA-256 は `1d7d5b63...` である。semantic mutation は残っていない。詳細は [mutation-summary.md](mutation-summary.md)。

## Regression

| group | lane exit | verdict | proofs | cost |
| --- | ---: | --- | ---: | --- |
| `mp4-c1-size-exhaustion` | 0 | pass | 1/1 | 9154 ms / 391220 KiB |
| `mp4-c1-chunk-loop` | 0 | pass | 1/1 | 11058 ms / 394056 KiB |
| `mp4-c1-production-seam` | 0 | pass | 1/1 | 13675 ms / 458876 KiB |
| `mp4-pcm-connection` | 0 | pass | 4/4 | 225560 ms / 3112884 KiB |
| `mp4-table-chunk-map` | 0 | pass | 14/14 | 134855 ms / 2597452 KiB |

いずれも canonical command は `AL_KANI_HARNESS_GROUP=<group> AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-caller-loop/regression-<group> mise run test-formal-kani`。これらは最終 rustfmt 後の source で再実行した。raw log、runner JSON、lane exit code は `regression-<group>/` と `regression-<group>.exitcode` に保存した。

## Boundary verdict

| boundary | verdict | 根拠 |
| --- | --- | --- |
| C1 caller first-error finite witness | Required / Pass（Bounded Exhaustive, implementation） | post-revert canonical `mp4-c1-caller-loop` 2/2 のうち first-error proof Pass、mutation/revert evidence |
| C1 caller trailing overlong finite witness | Required / Pass（Bounded Exhaustive, implementation） | post-revert canonical `mp4-c1-caller-loop` 2/2 のうち trailing proof Pass、mutation/revert evidence |
| accepted ordered concatenation/index correspondence の独立 seam | Required / NotRun | 本 slice は error/rejection witness に限定し、accepted finite materialization の独立 refinement は既存 table proofへ転用しない |
| production caller loop 全体 / C1 arbitrary-length production connection | Required / NotRun | finite proof を任意長へ読み替えない |
| MP4-PCM-EXTRACT-007 Property overall | NotRun | C1/C2/C5 production arbitrary-length connection、parser whole-call、dynamic allocation 等が残る |

## Matrix / cost

`evidence/al274-kani-coverage-matrix/build-matrix.mjs` は `mp4-c1-caller-loop` を canonical local proof として登録し、post-revert verdict を group cost source に使う。matrix build/validate の結果は `evidence/al274-kani-coverage-matrix/build-matrix-run.txt` / `validate-matrix-run.txt`。controlled assurance-pack 全体は現行 98 member で未測定であり、85 member の過去実測へ補間しない。matrix validate は `PASS canonical=117 local=98 legacy=19 spike_excluded=12 proptest=14 deterministic=22 properties=30`。

## Validation lanes

| lane | exit | result |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass（264 passed） |
| `mise run test-formal` | 0 | Pass（22 passed） |
| `node --check tools/run-formal-kani.mjs` / matrix scripts | 0 | Pass |
| `node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass |
| `node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass |
| `mise run measure-formal-cost-smoke` | 0 | Pass（`errors: []`） |
| `prek run --all-files` | 0 | Pass（最終 run。先行 run では biome が JS formatting を正規化した） |

ログと exit code は `validation/`、matrix build/validate は `evidence/al274-kani-coverage-matrix/build-matrix-run.txt` / `validate-matrix-run.txt` に保存した。

## NotRun / Unsupported / NotApplicable

- accepted ordered concatenation/index correspondence、production caller loop 全体、C1 arbitrary-length production connection、B2b/B2c、arbitrary trailing、cross-language oracle equivalence: Required / NotRun。
- 未選択 Kani group、legacy timeout proof を含む全件 lane、現行 98 member controlled assurance-pack 実測: NotRun。この slice の必須検証ではない。
- 統合 CI: NotRun。merge 後の main SHA に対する CI 証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- docs index: NotApplicable/未同期。生成物は Coordinator が統合時に整備する。

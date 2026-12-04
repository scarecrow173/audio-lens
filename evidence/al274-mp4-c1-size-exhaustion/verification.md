# MP4 C1 size-exhaustion / first-error ordering verification

対象 Issue: `Refs #274`。対象 base / Production Sync Commit は `dff9f2f4f1ea2f545c3ba4714e447001fb9b83d3`。この記録は finite local proof の evidence であり、C1 arbitrary-length production connection や Property overall Pass ではない。ローカル検証は変更範囲の検証であり、統合検証は merge 後の対象 main SHA に対する CI 証拠で判定する。

検証した `crates/al-media/src/mp4.rs` の Git blob は `58411a8f69bcfe6b9624365ad03565ceb1bd291d`、working tree SHA-256 は `6db4ef0722aa30690ebbb9ab564044a408bdb6b18a817f4df41637c3ce0b9752`。production 関数本体・公開 API・parser 契約・error 優先順・samples 生成順は変更していない。差分は `#[cfg(kani)]` proof と runner/matrix/docs/evidence である。Ruviform resolved SHA は `15a2d0ca618cfb6d5f28aea81c753982590a8a1d` で変更なし。

## Boundary

証明した implementation subboundary は `mp4_c1_second_chunk_missing_size_first_error_bounded_exact` である。production `append_chunk_samples` を proof-local shell で 2 回 `?` 合成し、empty prefix、idx=0、exact sizes len=1、spc 1+1、full u32 size 1 件、full u64 chunk base 2 件を検査する。sd は control-flow に影響しない data payload の固定 distinct nonzero representative `[1,2]` に限る。詳細は [boundary-analysis.md](boundary-analysis.md)。

## Canonical proof

| item | result |
| --- | --- |
| command | `AL_KANI_HARNESS_GROUP=mp4-c1-size-exhaustion AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-size-exhaustion/kani-canonical-post-revert mise run test-formal-kani` |
| OS/runtime | Windows host / WSL2 Ubuntu 24.04.4 / Kani 0.68.0 / CBMC 6.11.0 |
| lane exit | 0 |
| runner verdict | pass |
| Kani result | `VERIFICATION:- SUCCESSFUL` |
| cost | 8307 ms / max RSS 344132 KiB |
| evidence | `kani-canonical-post-revert/verdict.json`, `kani-canonical-post-revert/kani-mp4_c1_second_chunk_missing_size_first_error_bounded_exact.txt` |

pre-mutation canonical run も 12110 ms / max RSS 391268 KiB で 1/1 Pass だった。timeout/resource limit は Pass に転用していない。

## Mutation / revert

| item | result |
| --- | --- |
| mutation | missing size を `unwrap_or(0)` の zero-sized sample へ置き換える production semantic mutation |
| command | `AL_KANI_HARNESS_GROUP=mp4-c1-size-exhaustion AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-size-exhaustion/mutations/c1-missing-size-as-zero/kani mise run test-formal-kani` |
| detection | lane exit 1、runner verdict `fail`、Kani `VERIFICATION:- FAILED` |
| failed check | `assertion failed: actual.is_err()` |
| mutation cost | 7981 ms / max RSS 351064 KiB |
| byte-for-byte revert | SHA-256 `6db4ef0722aa30690ebbb9ab564044a408bdb6b18a817f4df41637c3ce0b9752` 一致、`cmp` exit 0 |
| post-revert canonical | lane exit 0、runner verdict `pass`、Kani `VERIFICATION:- SUCCESSFUL` |
| post-revert cost | 8307 ms / max RSS 344132 KiB |
| evidence | [mutation-summary.md](mutation-summary.md), `mutations/c1-missing-size-as-zero/`, `kani-canonical-post-revert/verdict.json` |

## Regression

| group | lane exit | verdict | proofs | cost |
| --- | ---: | --- | ---: | --- |
| `mp4-c1-production-seam` | 0 | pass | 1/1 | 12192 ms / 246964 KiB |
| `mp4-c1-chunk-loop` | 0 | pass | 1/1 | 13216 ms / 175332 KiB |
| `mp4-pcm-connection` | 0 | pass | 4/4 | 269790 ms / 3316576 KiB |
| `mp4-table-chunk-map` | 0 | pass | 14/14 | 303973 ms / 2595668 KiB |

いずれも canonical command は `AL_KANI_HARNESS_GROUP=<group> AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-size-exhaustion/regression-<group> mise run test-formal-kani`。raw log、runner JSON、lane exit code は `regression-<group>/` と `regression-<group>.exitcode` に保存した。

## Boundary verdict

| boundary | verdict | 根拠 |
| --- | --- | --- |
| B3a-second + B3a-priority finite 2 chunk seam | Required / Pass（Bounded Exhaustive, implementation） | post-revert canonical `mp4-c1-size-exhaustion` 1/1 Pass、mutation/revert evidence |
| B3a-first | Required / NotRun | missing が idempotent で、現行 state observation だけでは first-error stop を区別できない |
| B3b trailing `idx != sizes.len()` | Required / NotRun | caller loop 全体と map non-return を含む別境界 |
| caller connection / production `build_chunk_map` loop 全体 | Required / NotRun | proof shell は 2 boundary 分だけを再現する。caller loop refinement ではない |
| C1 arbitrary-length production connection | Required / NotRun | finite proof を任意長へ読み替えない |
| MP4-PCM-EXTRACT-007 Property overall | NotRun | C1/C2/C5 production arbitrary-length connection、parser whole-call、dynamic allocation 等が残る |

## Matrix / cost

`evidence/al274-kani-coverage-matrix/build-matrix.mjs` は `mp4-c1-size-exhaustion` を canonical local proof として登録し、post-revert verdict を group cost source に使う。matrix build/validate の結果は `evidence/al274-kani-coverage-matrix/build-matrix-run.txt` / `validate-matrix-run.txt`。controlled assurance-pack 全体は現行 96 member で未測定であり、85 member の過去実測へ補間しない。

## Validation lanes

| lane | exit | result |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass（264 passed） |
| `mise run test-formal` | 0 | Pass（22 passed） |
| `node --check tools/run-formal-kani.mjs` / matrix scripts | 0 | Pass |
| `node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass（canonical 115 / local 96 / legacy 19 / spike 12 / proptest 14） |
| `node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass |
| `mise run measure-formal-cost-smoke` | 0 | Pass（`errors: []`） |
| `prek run --all-files` | 0 | Pass（evidence 追跡後の最終 run。先行 run/commit hook では biome が JSON formatting、whitespace hook が raw evidence の trailing whitespace/EOF を正規化した） |

ログと exit code は `validation/`、matrix build/validate は `evidence/al274-kani-coverage-matrix/build-matrix-run.txt` / `validate-matrix-run.txt` に保存した。

## NotRun / Unsupported / NotApplicable

- B3a-first、B3b trailing、caller connection、C1 arbitrary-length production connection、B2/B3 arbitrary composition: Required / NotRun。
- SMT artifact と Rust oracle の cross-language machine equivalence: NotRun。
- 未選択 Kani group、legacy timeout proof を含む全件 lane、現行 96 member controlled assurance-pack 実測: NotRun。この slice の必須検証ではない。
- 統合 CI: NotRun。merge 後の main SHA に対する CI 証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- docs index: NotApplicable/未同期。生成物は Coordinator が統合時に整備する。

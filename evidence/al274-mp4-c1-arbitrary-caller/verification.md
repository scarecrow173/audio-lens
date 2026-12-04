# MP4 C1 arbitrary caller connection verification

対象 Issue: `Refs #274`。対象 base / Production Sync Commit は `65a2b8c3cbcffea015874fa65053a30c02b3449e`。この記録は arbitrary-length production connection へ進む最小 subboundary の evidence であり、production caller loop 全体、cross-language oracle equivalence、C1/C2/C5 production arbitrary-length connection、Property overall Pass ではない。ローカル検証は変更範囲の検証であり、統合検証は merge 後の対象 main SHA に対する CI 証拠で判定する。

検証した `crates/al-media/src/mp4.rs` の Git blob は `c5ccd7137fa3b3b4c18fdcd207736644c1c249be`、working tree SHA-256 は `d9e81d07fb067f28993f46b7433d57738f2b10b98870c71cfa83e693b120dd00`。production 関数本体・公開 API・parser 契約・error 優先順・sample 生成順は変更していない。差分は `#[cfg(kani)]` proof、runner/matrix/docs/evidence である。

## Boundary

新規 implementation subboundaryは production `append_chunk_samples` を直接呼ぶ 1 proof `mp4_c1_append_unit_step_arbitrary_prefix_exact` である。Kani allocation model 上で任意長・任意内容の prefix、`idx <= sizes.len()`、任意長/任意 u32 `sizes`、full u64 `chunk_offset`、full u32 `sd` を使い、spc=1 transition の tuple append、missing/exact complement、overflow partial push、idx 非対称、任意 witness位置の prefix保存を検査する。len は `2^40` 以下の object-layout boundaryで、allocation/reallocation 自体は含まない。

補助 machine-checked artifact `c1-caller-induction.smt2` は cvc5 structural inductionにより、per-chunk sd を持つ unit-chunk arbitrary finite list の singleton transition shape、ordered concatenation、exact consumption、index correspondenceを Passした。`c1-domain-witness.smt2` は nonempty valid domain witnessを `sat` で示す。Rust Vec/memory modelとの cross-language machine equivalenceは証明していない。詳細は [boundary-analysis.md](boundary-analysis.md)。

## Canonical proof

| item | result |
| --- | --- |
| command | `AL_KANI_HARNESS_GROUP=mp4-c1-arbitrary-caller AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-arbitrary-caller/kani-canonical-post-revert mise run test-formal-kani` |
| OS/runtime | Windows host / WSL2 Ubuntu 24.04.4 / Kani 0.68.0 / CBMC 6.11.0 / cvc5 1.3.4 |
| lane exit | 0 |
| runner verdict | pass |
| Kani result | `VERIFICATION:- SUCCESSFUL` |
| post-revert cost | 54783 ms / 4212860 KiB、1/1 verified |
| pre-mutation canonical cost | 52628 ms / 4214692 KiB、1/1 verified |
| evidence | `kani-canonical-post-revert/verdict.json`, `kani-canonical-post-revert/kani-*.txt` |

timeout/resource limit は Pass に転用していない。max RSS 4212860 KiB（約 4.02 GiB）は高costとしてそのまま記録し、caller loop 全体や allocation model の改善へ補間しない。

## cvc5 artifact

| item | result |
| --- | --- |
| command | `sh evidence/al274-mp4-c1-arbitrary-caller/check-c1-caller-induction.sh` |
| exit | 0 |
| theorem queries | `singleton-production-step-shape`, `ordered-concatenation`, `exact-consumption-length`, `index-correspondence` がすべて `unsat` |
| non-vacuity witness | `accepted-domain-witness` が `sat` |
| measured cost | 0.06 s / 24192 KiB（`/usr/bin/time`、補助証拠） |
| evidence | `model-smoke.txt`, `model-smoke.exitcode` |

cvc5 artifact は補助 machine-checked modelであり、canonical Rust proof laneではない。finite-model-find が必要な witness queryと induction queryを分離した理由は boundary-analysis.md に記録した。

## Mutation / revert

| mutation | detection | cost | revert |
| --- | --- | --- | --- |
| `c1-append-offset`: production tuple offset を `offset.wrapping_add(1)` へ変更 | lane exit 1、runner `fail`、Kani `VERIFICATION:- FAILED`、failed check `assertion failed: samples[old_len] == (chunk_offset, size, sd)` | target 48023 ms / 4213004 KiB、lane 48023 ms / 4213004 KiB | SHA-256 `d9e81d07fb067f28993f46b7433d57738f2b10b98870c71cfa83e693b120dd00` が pre-image `d9e81d07fb067f28993f46b7433d57738f2b10b98870c71cfa83e693b120dd00` と一致、byte-for-byte revert true |

runner error、compile error、timeout、unwinding assertionは検出証拠に使っていない。詳細は [mutation-summary.md](mutation-summary.md)。

## Regression

| group | lane exit | verdict | proofs | cost |
| --- | ---: | --- | ---: | --- |
| `mp4-c1-caller-loop` | 0 | pass | 2/2 | 21378 ms / 423684 KiB |
| `mp4-c1-caller-success` | 0 | pass | 1/1 | 13950 ms / 427660 KiB |
| `mp4-c1-chunk-loop` | 0 | pass | 1/1 | 10372 ms / 397704 KiB |
| `mp4-c1-production-seam` | 0 | pass | 1/1 | 13094 ms / 462008 KiB |
| `mp4-c1-size-exhaustion` | 0 | pass | 1/1 | 9362 ms / 394652 KiB |
| `mp4-pcm-connection` | 0 | pass | 4/4 | 236135 ms / 3074928 KiB |
| `mp4-table-chunk-map` | 0 | pass | 14/14 | 197317 ms / 2595852 KiB |

canonical command は `AL_KANI_HARNESS_GROUP=<group> AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-arbitrary-caller/regressions/<group>/kani mise run test-formal-kani`。raw log、runner JSON、lane exit code は `regressions/<group>/` に保存した。

## Boundary verdict

| boundary | verdict | 根拠 |
| --- | --- | --- |
| C1 arbitrary-prefix unit append transition refinement | Required / Pass（Bounded Exhaustive, implementation） | post-revert canonical `mp4-c1-arbitrary-caller` 1/1 Pass、mutation/revert evidence |
| unit-chunk arbitrary finite list induction model | Required / Pass（Model、補助証拠） | cvc5 structural induction 4 query `unsat`、domain witness `sat` |
| production caller loop 全体 / spc!=1 / stsc expansion | Required / NotRun | unit append transitionを caller loop 全体へ読み替えない |
| missing/trailing/error-accept complement の任意順序合成 | Required / NotRun | 本 slice は append 1 transitionに限定する |
| cross-language oracle/memory-model equivalence | Required / NotRun | SMT artifactとRust Vecの machine equivalenceは未接続 |
| C1/C2/C5 production arbitrary-length connection・MP4-PCM-EXTRACT-007 Property overall | Required / NotRun | parser whole-call、dynamic allocation、C2/C5 production接続等が残る |

## Matrix / cost

`evidence/al274-kani-coverage-matrix/build-matrix.mjs` は `mp4-c1-arbitrary-caller` を canonical local proof として登録し、post-revert verdict を group cost source に使う。matrix build/validate は `wrote matrix: harnesses=119, local=100, legacy=19, spike=12, proptest=14` と `validate-matrix: PASS canonical=119 local=100 legacy=19 spike_excluded=12 proptest=14 deterministic=22 properties=30` を記録した。現行 100 member controlled assurance-pack全体は未測定であり、85 memberの過去実測へ補間しない。

## Validation lanes

| lane | exit | result |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass |
| `mise run test-formal` | 0 | Pass |
| `mise run measure-formal-cost-smoke` | 0 | Pass（`errors: []`） |
| `node --check tools/run-formal-kani.mjs` / matrix scripts | 0 | Pass |
| `node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass |
| `node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass |
| `prek run --all-files` | 0 | Pass |

ログと exit code は `validation/`、matrix build/validate は `evidence/al274-kani-coverage-matrix/build-matrix-run.txt` / `validate-matrix-run.txt` に保存した。

## NotRun / Unsupported / NotApplicable

- production caller loop 全体、spc!=1、stsc expansion、C1/C2/C5 production arbitrary-length connection、cross-language oracle equivalence: Required / NotRun。
- 未選択 Kani group、legacy timeout proof を含む全件 lane、現行 100 member controlled assurance-pack 実測: NotRun。この slice の必須検証ではない。
- 統合 CI: NotRun。merge 後の main SHA に対する CI 証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- docs index: NotApplicable/未同期。生成物は Coordinator が統合時に整備する。

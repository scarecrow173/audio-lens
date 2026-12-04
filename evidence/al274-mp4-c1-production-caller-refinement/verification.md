# MP4 C1 production caller refinement verification

対象 Issue: `Refs #274`。対象 base / Production Sync Commit は `5c05516488fe82b2b0d28ddf61dd615678e05ddf`。この記録は production caller adapter refinement の evidence であり、production caller loop 全体、cross-language oracle equivalence、C1/C2/C5 production arbitrary-length connection、Property overall Pass ではない。ローカル検証は変更範囲の検証であり、統合検証は merge 後の対象 main SHA に対する CI 証拠で判定する。

検証した `crates/al-media/src/mp4.rs` の working tree SHA-256 は `a900d0781572bdbd3930fa594edafe203fb48e8ff5fdc5ba33e7442e2192aac0`。production の sample 生成順・公開 API・error precedence は変更していない。差分は `build_chunk_map` 内部状態を consuming `ChunkMapBuilder` へ集約する refactor、`#[cfg(kani)]` proof、runner/matrix/docs/evidence である。

## Boundary

新規 implementation subboundaryは production `ChunkMapBuilder` を直接呼ぶ 2 proof である。

- `mp4_c1_caller_adapter_step_arbitrary_prefix_exact`: Kani allocation model 上の任意長・任意内容 prefix、`idx <= sizes.len()`、任意長/任意 u32 `sizes`、full u64 `chunk_offset`、full u32 `sd` で、spc=1 adapter transition の accepted/rejected exact complement、tuple append、idx 進行、任意 witness位置の prefix保存を検査する。len は `2^40` 以下の object-layout boundaryで、allocation/reallocation 自体は含まない。
- `mp4_c1_caller_adapter_terminal_contract_bounded_exact`: representative finite scalar witness で overflow error の absorbing state、accepted exact finish、trailing rejection、empty success を検査する。

補助 regression として独立 cvc5 caller-loop induction model を再実行した。SMT list modelとRust Vec/memory modelの cross-language machine equivalenceは証明していない。詳細は [boundary-analysis.md](boundary-analysis.md)。

## Canonical proof

| item | result |
| --- | --- |
| command | `AL_KANI_HARNESS_GROUP=mp4-c1-caller-adapter AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-production-caller-refinement/kani-canonical-post-revert mise run test-formal-kani` |
| OS/runtime | Windows host / WSL2 Ubuntu 24.04.4 / Kani 0.68.0 / CBMC 6.11.0 / cvc5 1.3.4 |
| lane exit | 0 |
| runner verdict | pass |
| Kani result | both harnesses `VERIFICATION:- SUCCESSFUL` |
| post-revert cost | 150963 ms / 5080012 KiB、2/2 verified |
| step cost | 126982 ms / 5080012 KiB |
| terminal cost | 23981 ms / 2374376 KiB |
| pre-mutation canonical cost | 130715 ms / 5082392 KiB、2/2 verified |
| evidence | `kani-canonical-post-revert/verdict.json`, `kani-canonical-post-revert/kani-*.txt` |

timeout/resource limit は Pass に転用していない。step proof の max RSS 5080012 KiB（約 4.84 GiB）は高costとしてそのまま記録し、caller loop 全体や allocation model の改善へ補間しない。terminal proof は固定 error message comparison の unwind が必要で 2374376 KiB だった。

## cvc5 artifact regression

| item | result |
| --- | --- |
| command | `wsl.exe -d Ubuntu -- bash -lc 'cd /mnt/g/orca/workspaces/audio-lens/al274-mp4-c1-caller-refine && sh evidence/al274-mp4-c1-caller-loop-induction/check-c1-caller-loop-induction.sh'` |
| exit | 0 |
| result | theorem queries `unsat`、domain witnesses `sat`、counterexample injections `unsat`、final output `C1 caller-loop induction model: Pass` |
| evidence | `regressions/c1-caller-loop-induction.txt`, `.exitcode` |

`sh` を Windows host から直接実行すると cvc5 は PATH に無く exit 1 だった。canonical solver 環境は WSL2 のため、上記 WSL コマンドを正規 regression として記録する。失敗した host 実行は Pass に使っていない。

## Mutation / revert

| mutation | detection | cost | revert |
| --- | --- | --- | --- |
| `c1-adapter-rejection-not-sticky`: append error を `Rejected` へ collapse せず `Building` のまま継続 | lane exit 1、runner `fail`、両 harness `VERIFICATION:- FAILED`。step は `assertion failed: advanced == expected_advance`、terminal は sticky first-error assertion | lane 66151 ms / 4220476 KiB | SHA-256 `a900d0781572bdbd3930fa594edafe203fb48e8ff5fdc5ba33e7442e2192aac0` が pre/post で一致、`cmp` exit 0、byte-for-byte revert true |

runner error、compile error、timeout、unwinding assertionは検出証拠に使っていない。詳細は [mutation-summary.md](mutation-summary.md)。

## Regression

| group | lane exit | verdict | proofs | cost |
| --- | ---: | --- | ---: | --- |
| `mp4-c1-caller-loop` | 0 | pass | 2/2 | 23618 ms / 649968 KiB |
| `mp4-c1-caller-success` | 0 | pass | 1/1 | 24529 ms / 2216396 KiB |
| `mp4-c1-chunk-loop` | 0 | pass | 1/1 | 10229 ms / 395020 KiB |
| `mp4-c1-production-seam` | 0 | pass | 1/1 | 14182 ms / 459256 KiB |
| `mp4-c1-size-exhaustion` | 0 | pass | 1/1 | 9665 ms / 392692 KiB |
| `mp4-pcm-connection` | 0 | pass | 4/4 | 542728 ms / 3080248 KiB |
| `mp4-table-chunk-map` | 0 | pass | 14/14 | 812389 ms / 2583104 KiB |

canonical command は `AL_KANI_HARNESS_GROUP=<group> AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-production-caller-refinement/regressions/<group>/kani mise run test-formal-kani`。raw log、runner JSON、lane exit code は `regressions/<group>/` に保存した。

最終的に `origin/main` `5c05516488fe82b2b0d28ddf61dd615678e05ddf`（Ruviform pin/docs index 更新）へ rebase した後、同じ working-tree `mp4.rs` SHA-256 に対して canonical adapter lane、`check`/`lint`/`test`/`test-formal` を再実行して Pass を確認した。表の selective regression も同じ rebase 後ソースで再実行したものへ同期する。

`mp4-c1-caller-success` は旧 evidence の約 428 MiB から今回の 2216396 KiB へ増えた。これは adapter enum/state move が finite caller proof の symex cost を増やすことを示す。post-rebase selective regression では `mp4-pcm-connection` が 542728 ms / 3080248 KiB、`mp4-table-chunk-map` が 812389 ms / 2583104 KiB だった。これらは Pass した実測 cost であり、cache/環境差を速度比や任意長 proof の cost へ転用しない。新旧は同一 runner/environment の selective regression であり、旧 timeout whole-call proof との速度比ではない。

## Direct Kani loop contract feasibility

`kani-caller-proto.rs` を WSL2 Kani 0.68.0 で `timeout 60s kani ...` 実行した結果、exit 124 で verification verdict に到達しなかった。log は dynamic Vec allocation/reallocation path の大量 symex を示し、Pass として扱わない。`push-one-nosolver.rs` は raw-pointer layout hack を必要とする最小 probe であり、sound な frame 表現として採用していない。raw output は `kani-loop-contract-prototype/` に保存し、canonical proof から分離する。

## Boundary verdict

| boundary | verdict | 根拠 |
| --- | --- | --- |
| C1 spc=1 production caller adapter step refinement | Required / Pass（Bounded Exhaustive, implementation） | post-revert canonical `mp4-c1-caller-adapter` 2/2 Pass、mutation/revert evidence |
| C1 production adapter terminal contract | Required / Pass（Bounded representative finite witness） | sticky/accepted/trailing/empty representative witness Pass |
| production caller loop 全体 / spc!=1 / stsc expansion | Required / NotRun | adapter 1 transition/terminal witnessを caller loop 全体へ読み替えない |
| direct Kani outer-loop frame/invariant contract | Required / NotRun | dynamic Vec frame/allocation/symex cost。timeout/compile failureは Passにしない |
| cross-language oracle/memory-model equivalence | Required / NotRun | SMT artifactとRust Vecの machine equivalenceは未接続 |
| C1/C2/C5 production arbitrary-length connection・MP4-PCM-EXTRACT-007 Property overall | Required / NotRun | parser whole-call、dynamic allocation、C2/C5 production接続等が残る |

## Matrix / cost

`evidence/al274-kani-coverage-matrix/build-matrix.mjs` は `mp4-c1-caller-adapter` を canonical local proof として登録し、post-revert verdict を group cost source に使う。本 sliceで production caller 実装が変わったため、関連 7 group の cost source も今回の selective regression verdict へ更新した。matrix build は `wrote matrix: harnesses=121, local=102, legacy=19, spike=12, proptest=14` を記録した。現行 102 member controlled assurance-pack全体は未測定であり、過去の 85 member実測へ補間しない。

## Validation lanes

| lane | exit | result |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass |
| `mise run test-formal` | 0 | Pass |
| `node --check tools/run-formal-kani.mjs` / matrix scripts | 0 | Pass |
| `node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass |
| `node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass |
| `mise run measure-formal-cost-smoke` | 0 | Pass |
| `mise exec -- prek run --all-files` | 0 | Pass |

ログと exit code は `validation/` に保存する。最終 rebase 後に差分が出た場合は該当 laneを再実行し、この表を更新する。

## NotRun / Unsupported / NotApplicable

- production caller loop 全体、spc!=1、stsc expansion、C1/C2/C5 production arbitrary-length connection、cross-language oracle equivalence: Required / NotRun。
- 未選択 Kani group、legacy timeout proof を含む全件 lane、現行 102 member controlled assurance-pack 実測: NotRun。この slice の必須検証ではない。
- 統合 CI: NotRun。merge 後の main SHA に対する CI 証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- docs index: NotApplicable/未同期。生成物は Coordinator が統合時に整備する。

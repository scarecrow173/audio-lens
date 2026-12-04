# 検証結果: MP4 PCM C1 production seam

基点は `f8be2bd98caaa37d9145aaa8cd52fbd388d0b41b`（PR #361 merge 済み `origin/main`）。検証対象はこの slice の working tree であり、commit 後の SHA と merge 後 CI は PR 本文・Coordinator が確認する。ローカル検証は変更範囲の検証であり、統合検証は merge 後の対象 main SHA に対する CI 証拠で判定する。

Production Sync Commit は `f8be2bd98caaa37d9145aaa8cd52fbd388d0b41b` である。base の `crates/al-media/src/mp4.rs` Git blob は `57db62e03831ccc8b2490a9b6313e32e794616a9`、検証後 blob は `085a984f7ac1f667aeb340a58ccfb0c247f732fb`、working tree SHA-256 は `9bc89a55063d48c33f6e4c54597b85154b2555a7fedc476fbf7ce60b69fc6e83`。差分は `#[cfg(kani)]` proof/oracle 追加だけで、production 関数本体・公開 API・parser 契約・error 優先順・samples 生成順は変更していない。Ruviform の解決済み SHA は `15a2d0ca618cfb6d5f28aea81c753982590a8a1d`（`Cargo.lock` 既存 pin、変更なし）。

[境界分析](boundary-analysis.md) で C1 refinement gap を B1 `append_chunk_samples` finite-prefix seam、B2 chunk loop composition、B3 size exhaustion/first-error ordering に分解した。本 slice で Pass にするのは B1 の 1 chunk/2 sample finite-prefix subboundaryだけである。C1 arbitrary-length production connection、B2/B3 の任意長合成、MP4-PCM-EXTRACT-007 Property overall は Required / NotRun のままである。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2、Node.js v26.12.1 で実行した。出力と exit code は `native/` に保存した。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass。lib 151 件、`tests/mp4.rs` 46 件、registry/testkit/ruviform/NaN suite を含む対象 package |
| `mise run test-formal` | 0 | Pass。`formal_wav` 11 件、`formal_containers` 8 件、`pcm_nan_classification` 3 件 |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass |
| `mise exec -- node --check evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass |
| `mise exec -- node --check evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass |
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass。canonical 113 / local 94 / legacy 19 / spike 12 / proptest 14 / deterministic 22 / properties 30 |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。`canonical=113 local=94 legacy=19 spike_excluded=12 proptest=14 deterministic=22 properties=30` |
| `mise run measure-formal-cost-smoke` | 0 | Pass。assurance-pack selection が 94 member、新規 group を含むことを static validation で確認 |
| `mise exec -- prek run --all-files` | 0 | Pass。biome/EOF formatting が生成 evidence を正規化した後、最終再実行で全 hook Pass。verdict 行と計測値は変更していない |

## Formal Verification

Ubuntu 24.04.4 / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更していない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag はなく、新規 proof には `kani::assume`、fmt/alloc/IO stub、proof-only production 置換がない。

### Required proof group

post-revert canonical command:

```bash
AL_KANI_HARNESS_GROUP=mp4-c1-production-seam AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-production-seam/kani-canonical-post-revert mise run test-formal-kani
```

exit 0、lane verdict `pass`。raw log に `VERIFICATION:- SUCCESSFUL` がある。これを final canonical evidence とする。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_c1_append_chunk_model_refinement_bounded_exact` | SUCCESSFUL | 13.483 s | 406032 KiB |

pre-mutation canonical run も `kani-canonical/` にあり、1/1 pass、17.770 s / 456756 KiB だったが、既定どおり revert 後 lane を正本にする。どちらも timeout ではなく proof 完了である。設計予算の 1 proof 600 秒以内・peak RSS 4 GiB 未満を満たす。

### Regression groups

最終 source に対して、production seam が共有する隣接 group を再実行した。raw log と verdict は `kani-regression-*/` にある。

| group | exit / verdict | proofs | elapsed | max RSS |
| --- | --- | ---: | ---: | ---: |
| `mp4-pcm-connection` | 0 / pass | 4/4 | 249.993 s | 3087544 KiB |
| `mp4-table-chunk-map` | 0 / pass | 14/14 | 234.072 s | 2600432 KiB |

`mp4-pcm-connection` の max RSS は 3087544 KiB（約 2.94 GiB）、`mp4-table-chunk-map` は 2600432 KiB（約 2.48 GiB）で、いずれも 4 GiB 未満の完了 Pass である。cache condition が過去の canonical run と異なるため、過去 lane との速度比は計算しない。

## Mutation detection と byte-for-byte revert

semantic mutation は 2 件である。diagnostic-only mutation ではない。diff は `mutation/*.diff` に保存した。

| mutation | production semantic change | target harness | exit / lane | raw Kani result | elapsed / max RSS |
| --- | --- | --- | --- | --- | --- |
| `c1-idx-before-checked-add` | tuple push 直後に `idx` を進め、その後に checked-add overflow を判定する | `mp4_c1_append_chunk_model_refinement_bounded_exact` | 1 / fail | `VERIFICATION:- FAILED`、failed check は `idx == expected_idx` | 13.641 s / 380080 KiB |
| `c1-chunk-cursor-reset` | 各 sample 開始時に offset cursor を chunk base へ戻し、2 個目以降の sample offset に consumed size を反映しない | `mp4_c1_append_chunk_model_refinement_bounded_exact` | 1 / fail | `VERIFICATION:- FAILED`、failed check は accept/reject complement | 15.286 s / 457540 KiB |

runner stdout には raw `VERIFICATION` 行が常に含まれないため、検出判定は lane exit code、lane verdict `fail`、raw Kani log の `VERIFICATION:- FAILED`、failed check 名から行った。timeout、runner/compile error、unwinding assertion を mutation 検出証拠には使っていない。集計は `mutation-summary.json`、詳細 log は `kani-mutation-c1-*/` にある。

復元は mutation ごとに保存した byte-for-byte copy で行った。両回とも `cmp` exit 0、pre/post SHA-256 は `9bc89a55063d48c33f6e4c54597b85154b2555a7fedc476fbf7ce60b69fc6e83` で一致した。記録は `mutation/revert-check.txt` と `mutation/cursor-revert-check.txt`。post-revert canonical lane は上記のとおり exit 0 / verdict `pass` で、これを canonical evidence とする。

## Production connection と保証範囲

- 新規 harness は production `append_chunk_samples` を直接呼ぶ。proof-local `c1_append_finite_prefix_model` は sample offset を `chunk_base + consumed` の u128 wide independent arithmetic で計算し、production cursor chain を oracle として再利用しない。
- 入力領域は、full scalar tuple prefix 2 件、full u32 current sizes 2 件、full u64 chunk base、full u32 sd、`sizes.len()==3/4` の exact finite reparameterization、`spc==2`、初期 `idx==2` である。
- accept/reject exact complement、prefix 保存、追加 tuple、map length、idx advancement、missing size、checked-add overflow 時の partial push/`idx` 非進行を照合する。
- この Pass は 1 chunk/2 sample finite-prefix subboundaryだけの implementation assurance である。任意長 production connection、任意 prefix length、`spc!=2`、3+ remaining sizes、multi-chunk composition、size exhaustion trailing mismatch、capacity/usize/allocator、parser whole-call、diagnostics/I/O、公開 API 全体 no-panic は保証しない。
- SMT artifact `c1-table-map.smt2` と proof-local Rust oracle の語彙対応は boundary-analysis に記録したが、cross-language 等価性そのものは machine proof ではない。独立モデルの Pass を production proof と読み替えない。

## Cost と Sync Commit

新規 proof の canonical post-revert cost は 13.483 s / 406032 KiB、mutation detection cost は 13.641 s / 380080 KiB と 15.286 s / 457540 KiB。cost matrix では同じ WSL/Kani/CBMC/runner 条件の選択 lane 内だけ `comparable-within-group` とし、旧 whole-call timeout や controlled assurance-pack 完了時間へ補間しない。既存 controlled assurance-pack は当時 85 member の実測であり、現行 94 member pack の wall time は未測定 / NotRun である。`measure-formal-cost-smoke` は static plan validation であり Kani を実行しない。

Sync Commit は上記の `f8be2bd98caaa37d9145aaa8cd52fbd388d0b41b` で、production semantic は同 commit のままである。proof artifact は working tree blob `085a984f7ac1f667aeb340a58ccfb0c247f732fb` に対して検証した。commit 後 SHA はこのファイルへ埋め込めないため、PR と merge 後 CI が最終 SHA を固定する。

## Boundary verdict

| boundary | verdict | 根拠 |
| --- | --- | --- |
| B1 `append_chunk_samples` finite-prefix append seam | Required / Pass（Bounded Exhaustive, implementation） | post-revert canonical `mp4-c1-production-seam` 1/1 Pass、mutation/revert evidence |
| B2 chunk loop composition | Required / NotRun | empty/single/count mismatch と finite representative は既存 Pass。任意 finite chunk 列から production `build_chunk_map` への machine-checked refinement は未取得 |
| B3 size exhaustion / first-error ordering | Required / NotRun | B1 の missing/overflow local ordering と既存 trailing representative は Pass。任意長 exhaustion/error stop exact complement は未取得 |
| C1 arbitrary-length production connection | Required / NotRun | B1 Pass を任意長へ読み替えない |
| MP4-PCM-EXTRACT-007 Property overall | NotRun | C1/C2/C5 production arbitrary-length connection、parser whole-call、dynamic allocation 等が残る |

## NotRun / Unsupported / NotApplicable

- C1 arbitrary-length production connection、B2/B3 arbitrary composition: Required / NotRun。
- SMT artifact と Rust oracle の cross-language machine equivalence: NotRun。語彙対応表はあるが machine proof ではない。
- 未選択 Kani group、legacy timeout proof を含む全件 lane、現行 94 member controlled assurance-pack 実測: NotRun。この slice の必須検証ではない。
- 統合 CI: NotRun。merge 後の main SHA に対する CI 証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- docs index: NotApplicable/未同期。生成物は Coordinator が統合時に整備する。

# 検証結果: MP4 PCM bounded sample-stream materialization/copy

基点は `52ffd8dd22f852b531312bc50e609e55c361db91`（作業開始時・最終確認時の `origin/main`）。追加 merge はなかった。[境界分析](boundary-analysis.md) を実装前に確定した。ローカル検証は変更範囲の検証であり、統合検証は merge 後の対象 main SHA に対する CI 証拠で判定する。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2、node v26.12.1 で実行した。生ログは `native/` にある。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass（`native/fmt-final.txt`） |
| `mise run check al-media` | 0 | Pass（`native/check-final.txt`） |
| `mise run lint al-media` | 0 | Pass（`native/lint-final.txt`） |
| `mise run test al-media` | 0 | Pass。lib 132 件、MP4 integration 32 件を含む全対象テスト（`native/test-final.txt`） |
| `mise run test-formal` | 0 | Pass。`formal_containers` 7 件、`formal_wav` 7 件（`native/test-formal-final.txt`） |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass（`native/node-check-final.txt`） |

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions 有効。新規 proof に `kani::assume`、fmt/alloc/IO stub、proof-only production 置換はない。

### Required proof group: canonical

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-stream-copy AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-stream-copy-proof/kani-canonical mise run test-formal-kani
```

exit 0、lane verdict `pass`。各 raw log に `VERIFICATION:- SUCCESSFUL` がある。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_extract_sample_bytes_copy_order_bounded_exact` | SUCCESSFUL | 73.657 s | 1270248 KiB |
| `mp4_extract_sample_bytes_first_error_bounded_exact` | SUCCESSFUL | 180.752 s | 3525628 KiB |

合計 254.409 s、最大観測 RSS 3525628 KiB。設計予算の 1 proof 600 秒以内・4 GiB 未満を満たす。

初回実走は harness 側 `array.map` の loop overhead、第 2 実走は slice/string equality の `memcmp` loop overhead で unwinding assertion に失敗した。production counterexample や oracle assertion failure ではない。raw log は `kani-initial-unwind-failure/` と `kani-memcmp-unwind-failure/` に保存し、入力 domain・oracle・production code を弱めず harness 比較実装だけを loop-free にした。

### Regression proof groups

| group | lane verdict | verified | total elapsed | max RSS |
| --- | --- | ---: | ---: | ---: |
| `mp4-pcm-extraction` | pass | 5/5 | 42.013 s | 431984 KiB |
| `mp4-table-chunk-map` | pass | 14/14 | 209.337 s | 2597104 KiB |
| `mp4-scan` | pass | 1/1 | 23.835 s | 324880 KiB |
| `mp4-avi-boundary` | pass | 2/2 | 17.296 s | 322608 KiB |
| `mp4-pcm-declaration` | pass | 2/2 | 12.741 s | 322816 KiB |

### Mutation detection

primary mutation は production `extract_sample_bytes` の `sd != sd_index` filter を外す変更である。保存した pre-mutation bytes/hash、exact semantic diff は `mp4.rs.before-mutation`、`native/pre-mutation-sha256.txt`、`mutation.diff` にある。

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-stream-copy AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-stream-copy-proof/kani-mutation mise run test-formal-kani
```

exit 1、lane verdict `fail`。両 proof が `VERIFICATION:- FAILED` となり、copy-order proof は byte-exact output oracle、first-error proof は unselected invalid ignore / exact error / output oracle の assertion failure を返した。これは意図した検出証拠である。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_extract_sample_bytes_copy_order_bounded_exact` | FAILED | 92.132 s | 1225944 KiB |
| `mp4_extract_sample_bytes_first_error_bounded_exact` | FAILED | 163.715 s | 3351364 KiB |

mutation 後は保存 bytes で復元した。`native/post-revert-byte-check.txt` は両ファイルの sha256 `b825de67f75edce67060ab1723717cda9133f354b48ad87db24db6c6ec048672` と `cmp` exit 0 を記録する。

### Required proof group: post-revert canonical

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-stream-copy AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-stream-copy-proof/kani-post-revert mise run test-formal-kani
```

exit 0、lane verdict `pass`。各 raw log に `VERIFICATION:- SUCCESSFUL` がある。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_extract_sample_bytes_copy_order_bounded_exact` | SUCCESSFUL | 123.779 s | 1270032 KiB |
| `mp4_extract_sample_bytes_first_error_bounded_exact` | SUCCESSFUL | 259.420 s | 3526920 KiB |

合計 383.199 s、最大観測 RSS 3526920 KiB。

evidence の text file は staged pre-commit hook が trailing whitespace と JSON formatting を正規化した。proof verdict、elapsed、RSS、mutation 検出の意味は変わらない。

## Runtime/hygiene の最終確認

`mise exec -- prek run --all-files` は exit 0 で Pass。結果は `native/prek-final.txt` に記録する。

## Branch CI / integrated CI

branch CI は NotApplicable/NotRun。`ci.yml` は workflow_dispatch-only で、push 後の `gh run list --branch feature/274-mp4-pcm-stream-copy-proof --limit 5` は空だった。手動 dispatch は開始していない。空の checks を CI pass とみなさない。integrated CI は merge 後の対象 main SHA に対する Coordinator 側検証であり、この slice では NotRunである。

## Completion Gate correction

needs-fix 指摘に対し、design の mutation 記述を実測どおり production `extract_sample_bytes` の sample-description filter removal へ修正し、PR 本文へ実測 mutation、byte-for-byte revert、production mutation 不在、canonical/post-revert 結果、residual scope、workflow_dispatch-only branch CI の理由を追記した。再照合指摘に対し、PR 本文へ independent oracle、assume/stub 方針、per-proof verdict/elapsed/max RSS、Coordinator-owned docs index 非編集、stale draft PR #281 非接触、local/post-merge integrated verification 分離を追加した。production `crates/al-media/src/mp4.rs` はこれらの修正で変更していない。docs-only verification として `mise exec -- prek run --all-files` を実行し、exit 0 で Pass した（初回 `native/prek-completion-gate.txt`、再照合後 `native/prek-completion-gate-recheck.txt`）。

## NotRun / residual scope

MP4-PCM-EXTRACT-007 Property 全体、4+ entries、任意長/大容量 stream、任意 byte alphabet、multi-chunk end-to-end materialization、float conversion、frame alignment/interleaving、parser integration、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic は未証明のまま残す。全件 Kani lane もこの slice の Required evidence ではない。

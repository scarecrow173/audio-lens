# 検証結果: MP4 PCM decode validation/order proof

基点は `1ef0d4534afe8867f86d22343c26ce47a6ea266e`（作業開始時の `origin/main`）。最終確認時には `origin/main` が `dd7430babd5ee8afe604a3b9baab6737be9fb703` へ進んでいたため merge commit `a3bce2f` で取り込んだ。upstream diff は al127 baseline/docs/evidence で、lease 内ファイルの pre/post-merge diff は空だった。`git merge-base --is-ancestor 1ef0d4534afe8867f86d22343c26ce47a6ea266e origin/main` は exit 0。run id は Dispatch preamble/探索 JSON に無く `unspecified` と記録する。[境界分析](boundary-analysis.md) を実装前に確定した。ローカル検証は変更範囲の検証であり、統合検証は merge 後の対象 main SHA に対する CI 証拠で判定する。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2、node v26.12.1 で実行した。生ログは `native/` にある。cargo 直接実行は canonical verification として使っていない。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass（`native/fmt.txt`） |
| `mise run check al-media` | 0 | Pass（`native/check-final.txt`） |
| `mise run lint al-media` | 0 | Pass（`native/lint-final.txt`） |
| `mise run test al-media` | 0 | Pass。lib 134 件、MP4 integration 32 件を含む全対象テスト（`native/test-final.txt`） |
| `mise run test-formal` | 0 | Pass。`formal_containers` 7 件、`formal_wav` 7 件（`native/test-formal-final.txt`） |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass（`native/node-check-final.txt`） |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。`validate-matrix: PASS canonical=68 local=49 legacy=19 spike_excluded=12 proptest=13 deterministic=1 properties=30`（`native/validate-matrix-final.txt`） |
| `mise exec -- prek run --all-files` | 0 | Pass。初回/第2回と Branch CI evidence 更新後の1回は hook formatting のため exit 1、最終再実行で fixpoint を確認（`native/prek-final.txt`） |

final-sync Runtime Verification（merge 後）: `mise run fmt`、`mise run check al-media`、`mise run lint al-media`、`mise run test al-media`、`mise run test-formal`、runner syntax、matrix validator はすべて exit 0。生ログは `native/*-final-sync.txt`。

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions 有効。新規 proof に `kani::assume`、fmt/alloc/IO stub、proof-only production 置換はない。peak memory は `/usr/bin/time -v` の max RSS。

### Required proof group: canonical

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-decode AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-decode-proof/kani-canonical mise run test-formal-kani
```

exit 0、lane verdict `pass`。各 raw log に `VERIFICATION:- SUCCESSFUL` がある。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_decode_pcm_validation_bounded_exact` | SUCCESSFUL | 12.826 s | 315760 KiB |
| `mp4_decode_pcm_integer_stream_order_width8_bounded_exact` | SUCCESSFUL | 10.824 s | 292004 KiB |
| `mp4_decode_pcm_integer_stream_order_width16_bounded_exact` | SUCCESSFUL | 18.440 s | 507296 KiB |
| `mp4_decode_pcm_integer_stream_order_width24_bounded_exact` | SUCCESSFUL | 19.906 s | 505744 KiB |
| `mp4_decode_pcm_integer_stream_order_width32_bounded_exact` | SUCCESSFUL | 22.798 s | 507316 KiB |

合計 84.794 s、最大観測 RSS 507316 KiB。1 proof 600 秒以内・4 GiB 未満を満たす。

初期補助 probe では 1/2 channel・1/2 frame symbolic shape selector を持つ width8 stream proof が 5 分時点でも完了せず、CBMC RSS が 5.1 GiB を超えた。製品反例ではなく solver resource boundary として abort し、fixed stereo/two-frame へ structural split した。入力 narrowing `assume` や oracle weakening はしていない。abort 記録は `actions.jsonl`、固定形状 probe は `kani-probe-width8-fixed/` にある。

### Regression proof groups

| group | lane verdict | verified | total elapsed | max RSS |
| --- | --- | ---: | ---: | ---: |
| `mp4-pcm-extraction` | pass | 5/5 | 38.005 s | 432664 KiB |
| `mp4-pcm-stream-copy` | pass | 2/2 | 192.814 s | 3526952 KiB |

### Mutation detection

primary mutation は production `pcm_decode_validation` の frame stride を `width * channels` から `width` へ縮める変更である。保存した pre-mutation bytes/hash は `mutation-revert/mp4.rs.before`、`mutation-revert/before.sha256` にある。

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-decode AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-decode-proof/kani-mutation mise run test-formal-kani
```

exit 1、lane verdict `fail`。`mp4_decode_pcm_validation_bounded_exact` が `VERIFICATION:- FAILED`（6.327 s、315984 KiB）となり、意図した accept/reject complement 破壊を検出した。4 件の stream ordering proof は aligned input のみを使うため Pass したが、無関係 proof の Pass は検出証拠に使っていない。

mutation 後は保存 bytes で復元した。`mutation-revert/post-revert.sha256` は両ファイルの sha256 `c895c0499be8bbbd7e0db80d60574d2050cfd8ca16fc6c88c2f0f143087a999b` を、`mutation-revert/post-revert.cmp.exitcode` は cmp exit 0 を記録する。

### Required proof group: post-revert canonical

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-decode AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-decode-proof/kani-post-revert mise run test-formal-kani
```

exit 0、lane verdict `pass`。各 raw log に `VERIFICATION:- SUCCESSFUL` がある。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_decode_pcm_validation_bounded_exact` | SUCCESSFUL | 14.090 s | 315848 KiB |
| `mp4_decode_pcm_integer_stream_order_width8_bounded_exact` | SUCCESSFUL | 13.682 s | 505692 KiB |
| `mp4_decode_pcm_integer_stream_order_width16_bounded_exact` | SUCCESSFUL | 18.165 s | 507396 KiB |
| `mp4_decode_pcm_integer_stream_order_width24_bounded_exact` | SUCCESSFUL | 20.573 s | 507660 KiB |
| `mp4_decode_pcm_integer_stream_order_width32_bounded_exact` | SUCCESSFUL | 22.611 s | 507660 KiB |

合計 89.121 s、最大観測 RSS 507660 KiB。

### Final-sync proof group after latest-main merge

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-decode AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-decode-proof/kani-final-sync mise run test-formal-kani
```

exit 0、lane verdict `pass`、5/5 `VERIFICATION:- SUCCESSFUL`。total 73.226 s、max RSS 409900 KiB。per-proof elapsed/RSS は validation 11.568 s/111912 KiB、width8 10.215 s/291756 KiB、width16 13.808 s/331696 KiB、width24 16.812 s/370480 KiB、width32 20.823 s/409900 KiB。これは latest main merge 後の追加確認であり、mutation/revert canonical evidence は post-revert lane のままである。

## Branch CI / integrated CI

Branch CI は NotApplicable/NotRun。push 後の `gh run list --branch feature/274-mp4-pcm-decode-proof --limit 5` は空だった。`.github/workflows/ci.yml` は workflow_dispatch-only で、PR/push では起動しない。手動 dispatch は開始していないため、空の checks を CI pass とみなさない。post-merge integrated CI/Daily は Coordinator が確認する統合証拠であり、この slice では NotRunである。

## NotRun / residual scope

MP4-PCM-EXTRACT-007 Property 全体、mono/3+ channel、1/3+ frame、任意長/大容量 stream、任意 byte alphabet の ordering、4+ entry stream-copy、multi-chunk end-to-end materialization、float32/float64 conversion bit-exactness、parser integration、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic、runner/Daily tactical redesign、WAV/AVI residual、完全 cost matrix、Issue close は未対応のまま残す。全件 Kani lane もこの slice の Required evidence ではない。docs index（`docs/**/README.md`）は Coordinator-owned のため編集していない。

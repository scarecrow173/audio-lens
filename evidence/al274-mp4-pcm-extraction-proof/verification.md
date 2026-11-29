# 検証結果: MP4 PCM scalar extraction / integer conversion

基点は `1425a28ee25b131019886c2d200f387c385845e8`（作業開始時・最終確認時の `origin/main`）。`git merge-base --is-ancestor origin/main HEAD` は exit 0 で、最新 main との間に追加 merge はなかった。検証対象 SHA は `b9326012061c3a012d93d99a95ca03e9fb98da2c`。この後の evidence metadata 更新は製品コード・検証対象ドキュメントを変えない記録同期である。

[境界分析](boundary-analysis.md) を実装前に確定した。`.devin/dispatch-specs/al274-next-after-pr304.explore.json` はこの worktree に存在しないため、Dispatch Spec に転記された slice を operative input とした。ローカル検証は変更範囲の検証であり、統合検証は merge 後の対象 main SHA に対する CI 証拠で判定する。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2 で実行した。生ログは `native/` にある。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass（`native/fmt.txt`） |
| `mise run check al-media` | 0 | Pass（`native/check-initial.txt`） |
| `mise run lint al-media` | 0 | Pass（`native/lint-after-unit-fix.txt`） |
| `mise run test al-media` | 0 | Pass。lib 132 件、MP4 integration 32 件を含む全対象テスト（`native/test-after-unit-fix.txt`） |
| `mise run test-formal` | 0 | Pass。`formal_wav` 7 件、`formal_containers` 7 件（`native/test-formal.txt`） |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass（`native/node-check.txt`） |
| `mise exec -- prek run --all-files` | 0 | Pass（最終 staged 証拠込みは `native/prek-final-staged.txt`） |

最初の unit test 実走では、追加した boundary unit test 側の期待値が `u64::MAX - 3 + 4` の overflow caseを誤って accept としていたため exit 1 だった。production ではなく test oracle を修正し、最終 `mise run test al-media` は exit 0である。Kani harness の初回 compile では `usize` から `u128` への `From` を使った oracle がcompile errorとなり、`as u128` castへ修正した。いずれも canonical evidence とは区別し、最終 clean treeの結果だけを Pass evidence とした。

## Formal Verification

evidence の text file は repository hygiene hook が trailing whitespace と JSON formatting を正規化した。proof verdict、elapsed、RSS の意味は変わらない。初回 staged prek はこの正規化で files-modified exit 1 となり、restage 後の最終 runは exit 0である。

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更していない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag はなく、新規 proof には `kani::assume`、fmt/alloc/IO stub、proof-only production 置換がない。

### Required proof group

post-revert canonical コマンド:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-extraction AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-extraction-proof/kani-canonical mise run test-formal-kani
```

exit 0、lane verdict `pass`。各 raw log に `VERIFICATION:- SUCCESSFUL` がある。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_sample_byte_range_exact` | SUCCESSFUL | 25.404 s | 314208 KiB |
| `mp4_pcm_integer_sample_width8_exact` | SUCCESSFUL | 31.172 s | 429548 KiB |
| `mp4_pcm_integer_sample_width16_exact` | SUCCESSFUL | 36.959 s | 429248 KiB |
| `mp4_pcm_integer_sample_width24_exact` | SUCCESSFUL | 41.714 s | 428720 KiB |
| `mp4_pcm_integer_sample_width32_exact` | SUCCESSFUL | 44.638 s | 428564 KiB |

合計 179.887 s、最大観測 RSS 429548 KiB。設計予算の 1 proof 600 秒以内・4 GiB 未満を満たす。

### Regression proof groups

| group | exit / verdict | proofs | total elapsed | max RSS |
| --- | --- | ---: | ---: | ---: |
| `mp4-table-chunk-map` | 0 / pass | 14/14 | 384.924 s | 2600988 KiB |
| `mp4-pcm-declaration` | 0 / pass | 2/2 | 13.526 s | 322000 KiB |
| `mp4-scan` | 0 / pass | 1/1 | 27.911 s | 323488 KiB |
| `mp4-avi-boundary` | 0 / pass | 2/2 | 20.777 s | 321488 KiB |

raw log と verdict は `kani-mp4-table-chunk-map-regression/`、`kani-mp4-pcm-declaration-regression/`、`kani-mp4-scan-regression/`、`kani-mp4-avi-boundary-regression/` にある。`mp4-table-chunk-map` の最大 RSS は既存 proof `mp4_stsc_chunk_samples_len2_chunks3_bounded_exact` の 2600988 KiB であり、4 GiB 未満である。

## Mutation detection と byte-for-byte revert

semantic mutation として、production `decode_pcm_integer_sample` の unsigned centering subtraction `raw as f64 - (1u64 << (bits - 1)) as f64` を `raw as f64` へ変更した。対象は unsigned PCM の native-scale 写像であり、diagnostic-only mutation ではない。

- mutation lane: exit 1、lane verdict `fail`。
- `mp4_pcm_integer_sample_width8_exact` / `width16` / `width24` / `width32`: すべて `VERIFICATION:- FAILED`。
- `mp4_sample_byte_range_exact`: `VERIFICATION:- SUCCESSFUL`（centering mutation は range proof の対象外）。
- mutation raw log: `kani-mutation/`。
- 復元前後 SHA-256: `392e221c82ddeb43e37da473b4e1b6b9fdfb917876d671e861a0472358ffd25c`。
- `cmp` exit 0。byte-for-byte copy `mp4.rs.before-mutation` で復元した。

post-revert canonical lane は上記 Required proof group のとおり exit 0 / verdict `pass` であり、mutation 後証拠を canonical evidence として使っていない。

## Production seam と保証範囲

proof harness は production `mp4_sample_byte_range` と production `decode_pcm_integer_sample` を直接呼ぶ。production `extract_sample_bytes` は同じ error 文言へ map し、production `decode_pcm_bytes` の integer loop は同じ seamを呼ぶ。proof-only implementation で本物の判定を迂回していない。

証明範囲は full u64 sample offset・full u32 sample size・full usize data length に対する byte range accept/reject complement、および 8/16/24/32 bit・LE/BE・signed/unsigned-offset の fixed scalar integer conversionに限る。dynamic Vec concatenation、複数 sample ordering/copy、float32/float64 conversion、frame alignment/interleaving、parser integration、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic は証明していない。MP4-PCM-EXTRACT-007 Property 全体 verdict は NotRun のままである。

## Cost comparison

限定比較は [cost-comparison.md](cost-comparison.md) に記録した。今回の 5 proof は post-revert 合計 179.887 s、最大 RSS 429548 KiB。旧 whole-call/container proof の timeout costと直接の速度比は計測方法と保証範囲が違うため計算しない。

## NotRun / Unsupported / NotApplicable

- 未選択 Kani group、legacy timeout proof を含む全件 lane: NotRun。この slice の必須検証ではない。
- MP4-PCM-EXTRACT-007 の residual scope（dynamic Vec concatenation、複数 sample ordering/copy、float conversion、frame alignment/interleaving、parser integration、compressed codec semantics）: NotRun。`docs/specs/formal-verification-boundary.md` と境界分析で管理する。
- branch CI: NotRun。PR 作成後の branch push で起動する workflow があるかどうかは GitHub 側の証拠で確認する。ローカル検証は統合受入の成功ではない。
- 統合 CI: NotRun。merge 後の main SHA に対する CI 証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- Windows `os error 206`: 発生せず。
- `/usr/bin/time -v`: WSL Ubuntu で利用可能であり、全 Kani proof で max RSS を測定した。

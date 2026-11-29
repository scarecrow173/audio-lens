# 検証結果: MP4 PCM scalar extraction / integer conversion

基点は `1425a28ee25b131019886c2d200f387c385845e8`（作業開始時・最終確認時の `origin/main`）。`git merge-base --is-ancestor origin/main HEAD` は exit 0 で、最新 main との間に追加 merge はなかった。初回実装の検証対象 SHA は `b9326012061c3a012d93d99a95ca03e9fb98da2c`、evidence 追加後の PR head は `38d703ecbfae889409b372e0eef1a003eb19c58d` だった。Completion Gate 修正では production code と Kani harness を変更せず、dirty worktree に残っていた mutation を復元したうえで evidence・`mise.toml`・PR本文を同期した。

[境界分析](boundary-analysis.md) を実装前に確定した。`.devin/dispatch-specs/al274-next-after-pr304.explore.json` はこの worktree に存在しないため、Dispatch Spec に転記された slice を operative input とした。ローカル検証は変更範囲の検証であり、統合検証は merge 後の対象 main SHA に対する CI 証拠で判定する。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2、node v26.12.1 で実行した。生ログは `native/` にある。Completion Gate 修正後の最終結果は次である。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass（`native/fmt-final.txt`） |
| `mise run check al-media` | 0 | Pass（`native/check-final.txt`） |
| `mise run lint al-media` | 0 | Pass（`native/lint-final.txt`） |
| `mise run test al-media` | 0 | Pass。lib 132 件、MP4 integration 32 件を含む全対象テスト（`native/test-final.txt`） |
| `mise run test-formal` | 0 | Pass。`formal_containers` 7 件、`formal_wav` 7 件（`native/test-formal-final.txt`） |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass（`native/node-check-final.txt`） |

`mise exec -- prek run --all-files` の最終結果は [Runtime/hygiene の最終確認](#runtimehygiene-の最終確認) に記録する。初回 unit test 実走では、追加した boundary unit test 側の期待値が `u64::MAX - 3 + 4` の overflow caseを誤って accept としていたため exit 1 だった。production ではなく test oracle を修正し、最終 `mise run test al-media` は exit 0である。Kani harness の初回 compile では `usize` から `u128` への `From` を使った oracle がcompile errorとなり、`as u128` castへ修正した。いずれも canonical evidence とは区別し、最終 clean treeの結果だけを Pass evidence とした。

## Formal Verification

Ubuntu / WSL2（Ubuntu 24.04.4 LTS）、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更していない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag はなく、新規 proof には `kani::assume`、fmt/alloc/IO stub、proof-only production 置換がない。

evidence の text file は repository hygiene hook が trailing whitespace と JSON formatting を正規化した。proof verdict、elapsed、RSS の意味は変わらない。staged prek の正規化は 3 回 files-modified exit 1 となり（`native/prek-staged-normalize-first.txt`、`native/prek-staged-biome-second.txt`、`native/prek-staged-biome-third.txt`）、restage 後の最終 runは exit 0である。

### Required proof group: 初回 canonical

初回 canonical コマンド:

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

### Required proof group: post-revert canonical

Completion Gate 修正開始時、worktree の `crates/al-media/src/mp4.rs` には unsigned centering subtraction を除く mutation が未コミットで残っていた。差分を `dirty-worktree-20261129/mp4-rs-residual-mutation.diff` に保存し、HEAD へ復元した。復元後 `git diff -- crates/al-media/src/mp4.rs` と `git diff -- evidence/al274-mp4-pcm-extraction-proof/kani-canonical` が空であることを `native/post-restore-check.txt` に記録した。

post-revert canonical コマンド:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-extraction AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-extraction-proof/kani-post-revert mise run test-formal-kani
```

exit 0、lane verdict `pass`。各 raw log に `VERIFICATION:- SUCCESSFUL` がある。raw log と verdict は `kani-post-revert/`、実行 transcript は `native/kani-post-revert-run.txt` にある。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_sample_byte_range_exact` | SUCCESSFUL | 8.140 s | 311596 KiB |
| `mp4_pcm_integer_sample_width8_exact` | SUCCESSFUL | 7.444 s | 428588 KiB |
| `mp4_pcm_integer_sample_width16_exact` | SUCCESSFUL | 7.614 s | 429060 KiB |
| `mp4_pcm_integer_sample_width24_exact` | SUCCESSFUL | 8.023 s | 428608 KiB |
| `mp4_pcm_integer_sample_width32_exact` | SUCCESSFUL | 8.776 s | 429148 KiB |

合計 39.997 s、最大観測 RSS 429148 KiB。cached build の影響で初回 canonical より短いが、proof verdict と対象範囲は同じである。Completion Gate 修正後はこの post-revert lane を canonical evidence の正本とする。`dirty-worktree-20261129/kani-canonical-cached-rerun/` は未コミットで残っていた cached pass logs を保存したものであり、canonical evidence として使わない。

### Regression proof groups

| group | exit / verdict | proofs | total elapsed | max RSS |
| --- | --- | ---: | ---: | ---: |
| `mp4-table-chunk-map` | 0 / pass | 14/14 | 384.924 s | 2600988 KiB |
| `mp4-pcm-declaration` | 0 / pass | 2/2 | 13.526 s | 322000 KiB |
| `mp4-scan` | 0 / pass | 1/1 | 27.911 s | 323488 KiB |
| `mp4-avi-boundary` | 0 / pass | 2/2 | 20.777 s | 321488 KiB |

raw log と verdict は `kani-mp4-table-chunk-map-regression/`、`kani-mp4-pcm-declaration-regression/`、`kani-mp4-scan-regression/`、`kani-mp4-avi-boundary-regression/` にある。`mp4-table-chunk-map` の最大 RSS は既存 proof `mp4_stsc_chunk_samples_len2_chunks3_bounded_exact` の 2600988 KiB であり、4 GiB 未満である。

これらは PR head committed evidence で既に Pass であるため、Completion Gate 修正では再実行していない。Gate 修正は production code・runner semantics・proof code を変更せず、`mise.toml` の説明同期と evidence 補完に閉じる。再実行しない判断は `actions.jsonl` に記録した。失敗・timeout・not_run を Pass に読み替えていない。

## Mutation detection と byte-for-byte/full revert

semantic mutation として、production `decode_pcm_integer_sample` の unsigned centering subtraction `raw as f64 - (1u64 << (bits - 1)) as f64` を `raw as f64` へ変更した。対象は unsigned PCM の native-scale 写像であり、diagnostic-only mutation ではない。

- mutation lane: exit 1、lane verdict `fail`。
- `mp4_pcm_integer_sample_width8_exact` / `width16` / `width24` / `width32`: すべて `VERIFICATION:- FAILED`。
- `mp4_sample_byte_range_exact`: `VERIFICATION:- SUCCESSFUL`（centering mutation は range proof の対象外）。
- mutation raw log: `kani-mutation/`。
- supplemental mutation rerun: `kani-mutation-rerun/`。dirty worktree に残っていた同じ mutation を分類した際の再確認であり、同じく integer conversion 4 proof が fail、range proof は passだった。canonical evidence としては使わない。
- 初回復元前後 SHA-256（CRLF worktree 表現）: `392e221c82ddeb43e37da473b4e1b6b9fdfb917876d671e861a0472358ffd25c`。
- 初回復元は byte-for-byte copy `mp4.rs.before-mutation` で行い、`cmp` exit 0 を確認した。
- Gate 修正開始時の残留 mutation は `cdb5c2431fbb44249c11ee01ada243f2f105bf8b7d3f159ee5b76981efa7b58b` で、committed `mp4.rs.mutated.sha256` と一致した。差分保存後に HEAD へ復元し、`git diff -- crates/al-media/src/mp4.rs` が空であることを確認した。

post-revert canonical lane は上記のとおり exit 0 / verdict `pass` であり、mutation 後証拠を canonical evidence として使っていない。

## Production seam、assume/stub 方針、exact complement

proof harness は production `mp4_sample_byte_range` と production `decode_pcm_integer_sample` を直接呼ぶ。production `extract_sample_bytes` は同じ error 文言へ map し、production `decode_pcm_bytes` の integer loop は同じ seamを呼ぶ。proof-only implementation で本物の判定を迂回していない。

sample byte range proof は full u64 sample offset・full u32 sample size・full usize data length に対し、u128 widened oracle で `offset + size` overflow、`usize` range 写像、`end <= data_len` の exact accept/reject complement を検査する。`kani::assume` はない。zero-length sample、file end 境界、usize conversion も同じ full scalar domain に含まれる。

integer conversion proof は 8/16/24/32 bit × LE/BE × signed/unsigned-offset の 16 組合せを width ごとの 4 proofに structural split し、fixed symbolic byte storage と positional-weight u128 oracleで exact に照合する。`kani::assume`、fmt/alloc/IO stub、proof 専用の production 置換、function contract はない。`#[kani::unwind(2..5)]` は width+1 の fixed structural loop bound であり、input narrowing ではない。

証明範囲は上記 scalar boundaryに限る。dynamic Vec concatenation、複数 sample ordering/copy、float32/float64 conversion、frame alignment/interleaving、parser integration、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic は証明していない。MP4-PCM-EXTRACT-007 Property 全体 verdict は NotRun のままである。

## Cost comparison

限定比較は [cost-comparison.md](cost-comparison.md) に記録した。初回 canonical 5 proof は合計 179.887 s、最大 RSS 429548 KiB。post-revert canonical 5 proof は合計 39.997 s、最大 RSS 429148 KiB。旧 whole-call/container proof の timeout costと直接の速度比は計測方法と保証範囲が違うため計算しない。

## Branch CI / integration CI

Branch CI: NotApplicable/NotRun。`gh run list --repo scarecrow173/audio-lens --branch feature/274-mp4-pcm-extraction-proof --workflow ci.yml --limit 10 --json databaseId,status,conclusion,event,workflowName,headSha` は exit 0 で `[]`、`gh pr checks 305 --repo scarecrow173/audio-lens` は no checks reported で exit 1 だった（`native/gh-run-list.txt`）。`.github/workflows/ci.yml` の trigger は workflow_dispatch-only であり、branch push・PR 作成では起動しない（read-only 確認: `native/ci-workflow-trigger.txt`）。manual dispatch は起こしていない。empty checks を CI pass とみなしていない。

統合 CI: NotRun。merge 後の main SHA に対する CI 証拠は Coordinator が確認する。GUI/hardware/audio-device gate はこの slice では NotApplicableである。

## PR #281 と Ruviform 引き継ぎ

PR #281 は read-only で状態確認だけを行った（`native/pr281-readonly-check.txt`）。checkout・更新・push・close・comment・merge・rebase はしていない。

fixed-width PCM byte conversion は形式的には reusable な候補だが、現行 Ruviform 側には byte decode helper の責務がなく、AudioLens の WAV pre-normalization integer-scale contract に結び付く。本 slice では Ruviform 側ファイルや Issue を変更しない。真に reusable な契約が独立していると判明した場合は、重複実装で隠さず RF issue 候補として Coordinator へ引き継ぐ。現時点で Ruviform から引き継いだ新規検証資産はなく、既存の検証方針・cost 記録の知見を参照したに留まる。

## Runtime/hygiene の最終確認

`mise exec -- prek run --all-files` は exit 0 で Pass だった（`native/prek-final.txt`）。Windows 全体 fmt の `os error 206` は発生しなかった。

## NotRun / Unsupported / NotApplicable

- 未選択 Kani group、legacy timeout proof を含む全件 lane: NotRun。この slice の必須検証ではない。
- MP4-PCM-EXTRACT-007 の residual scope（dynamic Vec concatenation、複数 sample ordering/copy、float conversion、frame alignment/interleaving、parser integration、compressed codec semantics）: NotRun。`docs/specs/formal-verification-boundary.md` と境界分析で管理する。
- branch CI: NotApplicable/NotRun。理由は上記のとおり workflow_dispatch-only で、manual dispatch を行わないため。
- 統合 CI: NotRun。merge 後の main SHA に対する CI 証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- Windows `os error 206`: 発生せず。
- `/usr/bin/time -v`: WSL Ubuntu で利用可能であり、全 Kani proof で max RSS を測定した。

# WAV PCM float conversion scalar exact/classification proof verification

対象: WAV-PCM-CONV-007 float32/float64 decode conversion subboundary slice。base は `365053ba2f44b655e7a1b19572635ac5951a1ab6`、run id は `task_0a6ac730742a`。検証は 2026-11-30 に Windows host で実施し、Kani は runner が検出した WSL2 Ubuntu で実行した。ローカル検証は変更範囲の検証であり、merge 後統合検証は対象 SHA の CI 証拠で Coordinator が確認する。

## verdict summary

- Runtime Verification: Pass。fmt/check/lint/test/test-formal、runner syntax、matrix validator はすべて exit 0。
- Formal Verification: Pass。canonical final `wav-pcm-float-conversion` lane は 2/2 `VERIFICATION:- SUCCESSFUL`、14.427 s、max RSS 317700 KiB。
- solver-cost trial: Pass as spike。f32 solver 0.45607886 s / wall 6.92 s / 320296 KiB、f64 solver 0.15849112 s / wall 8.93 s / 313784 KiB。timeout/OOM はなく canonical 採用条件を満たした。
- Mutation detection: Pass。f32 endianness reversal mutation を float32 proof が `VERIFICATION:- FAILED` で検出し、lane exit 1。
- Revert: Pass。byte-for-byte copy、SHA256一致、cmp exit 0。post-revert lane は再 Pass。
- neighboring regression: Pass。`wav-pcm-conversion` 4/4、`wav-pcm-layout` 1/1。
- matrix validation: Pass。`validate-matrix: PASS canonical=76 local=57 legacy=19 spike_excluded=12 proptest=13 deterministic=1 properties=30`。
- pre-commit hygiene: Pass。`mise exec -- prek run --all-files` は初回が lease 内 evidence の line ending/formatting を修正して exit 1、修正後の再実行で全 hook Pass / exit 0。

## Runtime Verification

| 検証 | コマンド | exit | verdict | evidence |
| --- | --- | ---: | --- | --- |
| fmt | `mise run fmt` | 0 | Pass | `native/runtime-verification-final.txt` |
| check | `mise run check al-media` | 0 | Pass | 同上 |
| lint | `mise run lint al-media` | 0 | Pass | 同上 |
| crate regression | `mise run test al-media` | 0 | Pass | 同上 |
| formal property lane | `mise run test-formal` | 0 | Pass | 同上 |
| runner syntax | `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass | 同上 |
| matrix validation | `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass | 同上 |

`mise run test al-media` は unit 142 件を含む対象 crate 回帰で全件 Passし、新しい float conversion helper regression を含む。`mise run test-formal` は `formal_wav` 7/7、`formal_containers` 7/7 が Passした。公開 API、error kind/message、sample format/codec 名、正常/異常系の振る舞いを変えていないことの regression evidence である。

初回 `mise run test al-media` は exit 101 で、新規 unit regression の smallest-subnormal f32 期待値 hex literal が 1 nibble ずれていたことを検出した。production helper と Kani oracle は変えず、unit test の期待値だけを `0x36a0_0000_0000_0000` へ修正し、最終 laneで 142/142 Pass を確認した。初回失敗 log は `native/runtime-verification.txt` に残す。

## Solver-cost spike

正式登録前に evidence-local spike として 2 proof を実行した。これは canonical registry や coverage 集計へ混ぜない cost 判定 evidence である。

| harness | solver verification time | wall clock | max RSS | raw result | exit |
| --- | ---: | ---: | ---: | --- | ---: |
| `wav_pcm_float32_sample_exact` | 0.45607886 s | 6.92 s | 320296 KiB | `VERIFICATION:- SUCCESSFUL` | 0 |
| `wav_pcm_float64_sample_exact` | 0.15849112 s | 8.93 s | 313784 KiB | `VERIFICATION:- SUCCESSFUL` | 0 |

両方が 1 proof 5 分以内・4 GiB 未満の目標と 10 分以内・4 GiB 未満の共通予算を満たした。timeout/OOM/environment missing はなく、input narrowing や assume 追加なしに canonical 採用可と判定した。

## Formal Verification

| lane | exit | verdict | cost | evidence |
| --- | ---: | --- | --- | --- |
| pre-mutation canonical | 0 | pass 2/2 | 5.683 s / 91324 KiB | `kani-pre-mutation/` |
| mutation | 1 | fail 1/2 verified | 12.841 s / 314172 KiB | `kani-mutation/` |
| post-revert | 0 | pass 2/2 | 17.262 s / 319908 KiB | `kani-post-revert/` |
| canonical final | 0 | pass 2/2 | 14.427 s / 317700 KiB | `kani-canonical/` |
| regression `wav-pcm-conversion` | 0 | pass 4/4 | 29.093 s / 319856 KiB | `kani-neighbor-wav-pcm-conversion/` |
| regression `wav-pcm-layout` | 0 | pass 1/1 | 15.236 s / 326172 KiB | `kani-neighbor-wav-pcm-layout/` |

コマンドはすべて `AL_KANI_HARNESS_GROUP=<group> AL_KANI_TIMEOUT_MS=600000 [AL_KANI_LOG_DIR=<dir>] mise run test-formal-kani`。Pass 判定は runner verdict だけでなく raw log の `VERIFICATION:- SUCCESSFUL` に基づく。timeout はない。unwinding assertions を無効化せず、`prove_safety_only` も使っていない。canonical final raw solver verification time は f32 0.55804914 s、f64 0.15265377 sだった。

## Mutation と revert

production `decode_wav_pcm_f32_sample` の little-endian byte order を反転する mutation を入れた。`kani-mutation/kani-wav_pcm_float32_sample_exact.txt` は endianness-dependent assertions の failure と `VERIFICATION:- FAILED` を示す。float64 proof は Pass したままであり、float32 byte-order ownership を持つ検出 evidence である。

revert は `mutation-revert/wav.rs.before-mutation` の byte-for-byte copyで行った。pre/post SHA256 はいずれも `51c6b8002a0979d6bc49eea858d5edd22ee1215b603a43c8584ecadc249907f6`、cmp exit は 0。post-revert laneが再 Passした。その後に変更したのは unit test の期待値だけであり、canonical final lane は最終 source で再実行済みである。

## guarantee scope と residual NotRun

証明済みなのは、f32/f64 fixed byte storage の全 bit patternについて、production float conversion helper が宣言した oracle と一致することである。f64 は NaN payload/sign を含む exact wire bit equality。f32 は非 NaN input で exact widened output bit equality、NaN input で NaN classification である。`kani::assume`、stub、input narrowing、proof-only production 置換はない。

未証明のまま残す範囲は f32 NaN sign/quiet bit/payload exactness、writer encode clamp/round/cast、data length/frame alignment、frame interleaving、sample loop ordering、Vec decode、chunk scan、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic、WAV-FMT-005、WAV-WRITER-009、MP4/AVI residual、完全 cost matrix、Issue close である。float subboundary local proof Pass を WAV-PCM-CONV-007 Property 全体 Pass へ転用しない。

## CI

branch push evidence は要求しない。workflow_dispatch-only のため manual dispatch は行わず、merge 後対象 SHA の Daily/CI を統合証拠として Coordinator が確認する。

## Pre-commit hygiene

`mise exec -- prek run --all-files` の初回は `mixed-line-ending` と `biome check --write` が lease 内 evidence/matrix 生成物を修正して exit 1。修正後の再実行は trim trailing whitespace、end-of-file、mixed line ending、UTF-8 BOM、YAML/TOML、private key、biome、workflow hook を含めてすべて Pass、exit 0。logs は `native/prek.txt` / `native/prek-rerun.txt`。修正後の `node --check` と matrix validator も exit 0。

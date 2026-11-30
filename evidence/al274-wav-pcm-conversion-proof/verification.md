# WAV PCM integer conversion scalar exact proof verification

対象: WAV-PCM-CONV-007 integer conversion subboundary slice。base は `d4ffe7fc6e1c00a297ac58495577076eb2e26dec`、run id は `task_fd406507fba0`。検証は 2026-11-30 に Windows host 上で実施し、Kani は runner が検出した WSL2 Ubuntu 環境で実行した。ローカル検証は変更範囲の検証であり、merge 後統合検証は対象 SHA の CI 証拠で Coordinator が確認する。

## verdict summary

- Runtime Verification: Pass。fmt/check/lint/test/test-formal、runner syntax、matrix validator はすべて exit 0。
- Formal Verification: Pass。post-revert canonical `wav-pcm-conversion` lane は 4/4 proof `VERIFICATION:- SUCCESSFUL`、25.610 s、max RSS 320196 KiB。
- Mutation detection: Pass。24-bit sign extension 除去 mutation を width24 proof が `VERIFICATION:- FAILED` で検出し、lane exit 1。
- Revert: Pass。byte-for-byte copy、SHA256一致、cmp exit 0。post-revert lane は再 Pass。
- neighboring regression: Pass。`wav-pcm-layout` 1/1、`wav-range` 2/2。
- matrix validation: Pass。`validate-matrix: PASS canonical=74 local=55 legacy=19 spike_excluded=12 proptest=13 deterministic=1 properties=30`。
- pre-commit hygiene: Pass。`mise exec -- prek run --all-files` exit 0。初回は biome が lease内 evidence/matrix 生成物を formatting し exit 1、修正後の再実行で全 hook Pass。

## Runtime Verification

| 検証 | コマンド | exit | verdict | evidence |
| --- | --- | ---: | --- | --- |
| fmt | `mise run fmt` | 0 | Pass | `native/fmt.txt` |
| check | `mise run check al-media` | 0 | Pass | `native/check-al-media.txt` |
| lint | `mise run lint al-media` | 0 | Pass | `native/lint-al-media.txt` |
| crate regression | `mise run test al-media` | 0 | Pass | `native/test-al-media.txt` |
| formal property lane | `mise run test-formal` | 0 | Pass | `native/test-formal.txt` |
| runner syntax | `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass | `native/node-check.txt` |
| matrix validation | `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass | `native/validate-matrix.txt` |

`mise run test al-media` は unit 140 件を含む対象 crate 回帰で全件 Passし、新しい integer conversion helper regression を含む。`mise run test-formal` は `formal_wav` 7/7、`formal_containers` 7/7 が Passした。公開 API、error kind/message、sample format/codec 名、正常/異常系の振る舞いを変えていないことの regression evidence である。

## Formal Verification

| lane | コマンド | exit | verdict | cost | evidence |
| --- | --- | ---: | --- | --- | --- |
| pre-mutation canonical | `AL_KANI_HARNESS_GROUP=wav-pcm-conversion AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-pcm-conversion-proof/kani-pre-mutation mise run test-formal-kani` | 0 | pass 4/4 | 31.093 s / 320680 KiB | `kani-pre-mutation/` |
| mutation | `AL_KANI_HARNESS_GROUP=wav-pcm-conversion AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-pcm-conversion-proof/kani-mutation mise run test-formal-kani` | 1 | fail 3/4 verified | 24.961 s / 319748 KiB | `kani-mutation/` |
| post-revert canonical | `AL_KANI_HARNESS_GROUP=wav-pcm-conversion AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-pcm-conversion-proof/kani-canonical mise run test-formal-kani` | 0 | pass 4/4 | 25.610 s / 320196 KiB | `kani-canonical/` |
| regression | `AL_KANI_HARNESS_GROUP=wav-pcm-layout AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani` | 0 | pass 1/1 | 21.987 s / 323168 KiB | `regression-wav-pcm-layout.txt` |
| regression | `AL_KANI_HARNESS_GROUP=wav-range AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani` | 0 | pass 2/2 | 16.022 s / 316332 KiB | `regression-wav-range.txt` |

Pass 判定は runner verdict だけでなく raw log の `VERIFICATION:- SUCCESSFUL` に基づく。timeout はない。unwinding assertions を無効化せず、`prove_safety_only` も使っていない。各 proof は 1 proof 5 分以内・4 GiB 未満の目標を満たす。

## Mutation と revert

production `decode_wav_pcm_s24_sample` で sign bit が立つ場合の上位 bit 拡張を除去し、負の 24-bit 値を正値として扱う mutation を入れた。`kani-mutation/kani-wav_pcm_integer_sample_width24_exact.txt` は `Failed Checks: assertion failed: decode_wav_pcm_s24_sample(bytes) == expected_wav_pcm_signed_le_sample(bytes)` と `VERIFICATION:- FAILED` を示す。width8/16/32 proof は Pass したままであり、24-bit conversion ownership を持つ検出 evidence である。

revert は `mutation-revert/wav.rs.before-mutation` の byte-for-byte copyで行った。pre/post SHA256 はいずれも `6cf1f4d22acb65a55aa989ac6575fdb9079328d09993b2923c6d7f91d828adc1`、cmp exit は 0。post-revert canonical laneが再 Passした。

## guarantee scope と residual NotRun

証明済みなのは u8 unsigned offset binary と s16/s24/s32 little-endian signed integer conversionについて、fixed byte width ごとの全 bit pattern が独立 oracle と exact `f64` equality で一致することである。`kani::assume`、stub、input narrowing、proof-only production 置換はない。

未証明のまま残す範囲は float32/float64 conversion、writer encode clamp/round/cast、data length/frame alignment、frame interleaving、sample loop ordering、Vec decode、chunk scan、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic、WAV-FMT-005、WAV-WRITER-009、MP4/AVI residual、完全 cost matrix、Issue close である。integer subboundary local proof Pass を WAV-PCM-CONV-007 Property 全体 Pass へ転用しない。

## CI

branch push evidence は要求しない。workflow_dispatch-only のため manual dispatch は行わず、merge 後対象 SHA の Daily/CI を統合証拠として Coordinator が確認する。

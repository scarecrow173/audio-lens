# WAV PCM layout scalar validation proof verification

対象: WAV-PCM-LAYOUT-006 scalar validation slice。base は `fadd09be1631114f476208099d7e1f2b6dd9990d`、run id は `task_2742dfb88b54`。検証は 2026-11-30 に Windows host 上で実施し、Kani は runner が検出した WSL2 Ubuntu 環境で実行した。ローカル検証は変更範囲の検証であり、merge 後統合検証は対象 SHA の CI 証拠で Coordinator が確認する。

## verdict summary

- Runtime Verification: Pass。fmt/check/lint/test/test-formal、runner syntax、matrix validator はすべて exit 0。
- Formal Verification: Pass。post-revert canonical `wav-pcm-layout` lane は 1/1 proof `VERIFICATION:- SUCCESSFUL`、12.699 s、max RSS 259864 KiB。
- Mutation detection: Pass。byte_rate equality 判定反転 mutation を同 proof が `VERIFICATION:- FAILED` で検出し、lane exit 1。
- Revert: Pass。byte-for-byte copy、SHA256一致、cmp exit 0。post-revert lane は再 Pass。
- neighboring regression: Pass。`wav-riff` 1/1、`wav-chunk-scan` 2/2、`wav-range` 2/2。
- matrix validation: Pass。`validate-matrix: PASS canonical=70 local=51 legacy=19 spike_excluded=12 proptest=13 deterministic=1 properties=30`。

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
| pre-commit hooks | `mise exec -- prek run --all-files` | 0 | Pass（最終再実行） | `native/prek.txt` |

`mise run test al-media` は unit 138 件と integration 系を含む対象 crate 回帰で全件 Passし、新しい `validate_wav_sample_layout` unit regression を含む。`mise run test-formal` は `formal_wav` 7/7、`formal_containers` 7/7 が Passした。これらは製品契約、error kind/message、正常/異常系を変えていないことの regression evidence である。

`prek` の初回実行では自分の matrix evidence の EOF newline、mixed line ending、biome formatting が検出され exit 1 だったため、hook による lease 内 evidence/script の修正を受け入れて再実行した。最終再実行では全 hook が Pass した。

## Formal Verification

| lane | コマンド | exit | verdict | cost | evidence |
| --- | --- | ---: | --- | --- | --- |
| pre-mutation canonical | `AL_KANI_HARNESS_GROUP=wav-pcm-layout AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-pcm-layout-proof/kani-canonical mise run test-formal-kani` | 0 | pass 1/1 | 16.574 s / 337520 KiB | `kani-pre-mutation/` |
| mutation | `AL_KANI_HARNESS_GROUP=wav-pcm-layout AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-pcm-layout-proof/kani-mutation mise run test-formal-kani` | 1 | fail 0/1 verified | 11.205 s / 260188 KiB | `kani-mutation/` |
| post-revert canonical | 同じ canonical コマンドを完全 revert 後に再実行 | 0 | pass 1/1 | 12.699 s / 259864 KiB | `kani-canonical/` |
| regression | `AL_KANI_HARNESS_GROUP=wav-riff AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani` | 0 | pass 1/1 | 14.907 s / 311200 KiB | `regression-wav-riff.txt` |
| regression | `AL_KANI_HARNESS_GROUP=wav-chunk-scan AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani` | 0 | pass 2/2 | 39.254 s / 330124 KiB | `regression-wav-chunk-scan.txt` |
| regression | `AL_KANI_HARNESS_GROUP=wav-range AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani` | 0 | pass 2/2 | 21.797 s / 315432 KiB | `regression-wav-range.txt` |

Pass 判定は runner verdict だけでなく raw log の `VERIFICATION:- SUCCESSFUL` に基づく。timeout はない。unwinding assertions を無効化せず、`prove_safety_only` も使っていない。proof は 1 proof 5 分以内・4 GiB 未満の目標を満たす。

## Mutation と revert

production helper の byte_rate equality 判定を反転し、正しい入力を `ByteRateMismatch` として reject する mutation を入れた。`kani-mutation/kani-wav_pcm_layout_validation_exact.txt` は `Failed Checks: assertion failed: actual == expected` と `VERIFICATION:- FAILED` を示す。これは exact complement oracle が production mutation を検出した evidence である。

revert は `mutation-revert/wav.rs.before-mutation` の byte-for-byte copyで行った。pre/post SHA256 はいずれも `1340a08034dafcb28c4a0a82a0862f2d4ad322e82e75be0fa716d55423d2b6d3`、cmp exit は 0。post-revert canonical laneが再 Passした。

## guarantee scope と residual NotRun

証明済みなのは full scalar input domain に対する supported matrix、zero gate、block_align equality、byte_rate equality、error precedence、accept 側 exact matrix、widening arithmetic で評価した byte_rate product の accept/reject exact complementである。`kani::assume`、stub、input narrowing、proof-only production 置換はない。

未証明のまま残す範囲は data length/frame alignment、PCM conversion、Vec decode、chunk scan、fmt/data presence/order、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic、writer round-trip、WAV-FMT-005、WAV-PCM-CONV-007、WAV-WRITER-009、MP4/AVI residual、完全 cost matrix、Issue close である。local proof Pass をこれらへ転用しない。

## CI

branch push evidence は要求しない。workflow_dispatch-only のため manual dispatch は行わず、merge 後対象 SHA の Daily/CI を統合証拠として Coordinator が確認する。

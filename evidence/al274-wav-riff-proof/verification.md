# WAV RIFF size/input length proof verification

対象: WAV-RIFF-002 scalar helper slice。base は `19cde3dac6468dd189fe242d533edddfc7dae9e8`、run id は `task_a8a59a775071`。検証は 2026-11-30 に Windows host 上で実施し、Kani は runner が検出した WSL2 Ubuntu 環境で実行した。ローカル検証は変更範囲の検証であり、merge 後統合検証は対象 SHA の CI 証拠で Coordinator が確認する。

## verdict summary

- Runtime Verification: Pass。fmt/check/lint/test/test-formal、runner syntax、matrix validator、prek はすべて exit 0。
- Formal Verification: Pass。post-revert canonical `wav-riff` lane は 1/1 proof `VERIFICATION:- SUCCESSFUL`、5.867 s、max RSS 257712 KiB。
- Mutation detection: Pass。subtraction offset `8 -> 7` mutation を同 proof が `VERIFICATION:- FAILED` で検出し、lane exit 1。
- Revert: Pass。byte-for-byte copy、SHA256一致、cmp exit 0。post-revert lane は再 Pass。
- neighboring regression: Pass。`wav-chunk-scan` 2/2、`wav-range` 2/2。
- matrix validation: Pass。`validate-matrix: PASS canonical=69 local=50 legacy=19 spike_excluded=12 proptest=13 deterministic=1 properties=30`。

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
| pre-commit hooks | `mise exec -- prek run --all-files` | 0 | Pass | `native/prek.txt` |

`mise run test al-media` は 135 unit tests を含む対象 crate 回帰で全件 Passし、新しい `riff_size_matches_file_len_exact_boundaries` を含む。`mise run test-formal` は WAV/MP4/AVI property suite 14 件が Passした。これらは製品契約、error message、正常/異常系を変えていないことの regression evidence である。

## Formal Verification

| lane | コマンド | exit | verdict | cost | evidence |
| --- | --- | ---: | --- | --- | --- |
| pre-mutation canonical | `AL_KANI_HARNESS_GROUP=wav-riff AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-riff-proof/kani-canonical mise run test-formal-kani` | 0 | pass 1/1 | 8.795 s / 311532 KiB | `kani-pre-mutation/` |
| mutation | `AL_KANI_HARNESS_GROUP=wav-riff AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-riff-proof/kani-mutation mise run test-formal-kani` | 1 | fail 0/1 verified | 6.101 s / 258132 KiB | `kani-mutation/` |
| post-revert canonical | 同じ canonical コマンドを完全 revert 後に再実行 | 0 | pass 1/1 | 5.867 s / 257712 KiB | `kani-canonical/` |
| regression | `AL_KANI_HARNESS_GROUP=wav-chunk-scan AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani` | 0 | pass 2/2 | 16.425 s / 328900 KiB | `regression-wav-chunk-scan.txt` |
| regression | `AL_KANI_HARNESS_GROUP=wav-range AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani` | 0 | pass 2/2 | 18.745 s / 313952 KiB | `regression-wav-range.txt` |

Pass 判定は runner verdict だけでなく raw log の `VERIFICATION:- SUCCESSFUL` に基づく。timeout はない。unwinding assertions を無効化せず、`prove_safety_only` も使っていない。proof は 1 proof 5 分以内・4 GiB 未満の目標を満たす。

## Mutation と revert

production helper の subtraction offset を `file_len - 8` から `file_len - 7` へ変更した。`kani-mutation/kani-wav_riff_size_file_len_exact.txt` は `Failed Checks: assertion failed: actual == expected` と `VERIFICATION:- FAILED` を示す。これは exact complement oracle が production mutation を検出した evidence である。

revert は `mutation-revert/wav.rs.before-mutation` の byte-for-byte copyで行った。pre/post SHA256 はいずれも `72bd87a8d00e8d63e3359466a9ddf52d6fbe1bf74e5aee4817b9407cdeb6df0b`、cmp exit は 0。post-revert canonical laneが再 Passした。

## guarantee scope と residual NotRun

証明済みなのは full u32 RIFF size/full u64 file length に対する accept/reject exact complement、minimum header length、checked subtraction の安全性、accept 時の `riff_size == file_len - 8`、reject 側 complementである。`kani::assume`、stub、input narrowing、proof-only production 置換はない。

未証明のまま残す範囲は signature/read/seek、chunk scan、fmt/data chunk semantics、PCM layout/conversion/decode、diagnostics、I/O、allocation、公開 API 全体 no-panic、dynamic arbitrary length parser integration、WAV-FMT-005、WAV-PCM-LAYOUT-006、WAV-PCM-CONV-007、WAV-WRITER-009、MP4/AVI residual、完全 cost matrix、Issue close である。local proof Pass をこれらへ転用しない。

## CI

branch push evidence は要求しない。workflow_dispatch-only のため manual dispatch は行わず、merge 後対象 SHA の Daily/CI を統合証拠として Coordinator が確認する。

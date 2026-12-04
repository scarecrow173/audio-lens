# MP4 C1 chunk-loop composition verification

対象 Issue: `Refs #274`。対象 base/sync commit は `56ca5e83be93a2c97a3b4ba56acf87add7af806c`。この記録は finite local proof の evidence であり、C1 arbitrary-length production connection や Property overall Pass ではない。

## Boundary

証明した implementation subboundary は `mp4_c1_two_chunk_append_composition_bounded_exact` である。production `append_chunk_samples` を proof-local shell で 2 回 `?` 合成し、empty prefix、idx=0、exact sizes len=2、spc 1+1、full u32 size 2 件、full u64 chunk base 2 件を検査する。sd は control-flow に影響しない data payload の固定 distinct nonzero representative `[1,2]` に限る。詳細は [boundary-analysis.md](boundary-analysis.md)。

## Canonical proof

| item | result |
| --- | --- |
| command | `AL_KANI_HARNESS_GROUP=mp4-c1-chunk-loop AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-chunk-loop/kani-canonical mise run test-formal-kani` |
| OS/runtime | Windows host / WSL2 Ubuntu Kani mirror |
| lane exit | 0 |
| runner verdict | pass |
| Kani result | `VERIFICATION:- SUCCESSFUL` |
| cost | 45653 ms / max RSS 347568 KiB |
| evidence | `kani-canonical/verdict.json`, `kani-canonical/kani-mp4_c1_two_chunk_append_composition_bounded_exact.txt` |

`/usr/bin/time -v` の max RSS を使う。timeout/resource limit は Pass に転用していない。

## Resource-limit decomposition

広い shape は Pass にせず NotRun として分けた。

| shape | result | cost | evidence |
| --- | --- | --- | --- |
| spc 1+2、full symbolic sd、exact/missing sizes | runner verdict `not_run`、harness exit 143 | 182902 ms / max RSS 未記録 | `kani-resource-spc1plus2/verdict.json` |
| spc 1+1、full symbolic sd、exact/missing sizes | runner verdict `not_run`、harness exit 143 | 98507 ms / max RSS 未記録 | `kani-resource-variable-shape-full-sd/verdict.json` |

これらは証明失敗ではなく resource-limit diagnostic である。支配因と narrowed boundary は [boundary-analysis.md](boundary-analysis.md) に記録した。

## Mutation / revert

| item | result |
| --- | --- |
| mutation | `append_chunk_samples` で `*idx += 1` を checked add 前へ移動し、overflow 時にも idx が進む不正状態にした |
| command | `AL_KANI_HARNESS_GROUP=mp4-c1-chunk-loop AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-chunk-loop/mutations/c1-idx-before-overflow-check/kani mise run test-formal-kani` |
| detection | lane exit 1、runner verdict `fail`、Kani `VERIFICATION:- FAILED` |
| failed check | `assertion failed: idx == expected_idx` |
| mutation cost | 40297 ms / max RSS 323580 KiB |
| byte-for-byte revert | SHA-256 `f138be23c5f785c43f30d803f55286a2e57d9c9c7c03a9df77ba0f041da0f737` 一致、`cmp` exit 0 |
| post-revert canonical | lane exit 0、runner verdict `pass`、Kani `VERIFICATION:- SUCCESSFUL` |
| post-revert cost | 42596 ms / max RSS 323256 KiB |
| evidence | [mutation-summary.md](mutation-summary.md), `mutations/c1-idx-before-overflow-check/`, `kani-canonical-post-revert/verdict.json` |

## Regression

| group | command | exit | verdict | cost |
| --- | --- | ---: | --- | --- |
| `mp4-c1-production-seam` | `AL_KANI_HARNESS_GROUP=mp4-c1-production-seam AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-chunk-loop/regression-mp4-c1-production-seam mise run test-formal-kani` | 0 | pass 1/1 | 15510 ms / 458488 KiB |
| `mp4-pcm-connection` | `AL_KANI_HARNESS_GROUP=mp4-pcm-connection AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-chunk-loop/regression-mp4-pcm-connection mise run test-formal-kani` | 0 | pass 4/4 | 303036 ms / 3312312 KiB |
| `mp4-table-chunk-map` | `AL_KANI_HARNESS_GROUP=mp4-table-chunk-map AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-chunk-loop/regression-mp4-table-chunk-map mise run test-formal-kani` | 0 | pass 14/14 | 208982 ms / 2599364 KiB |

## Matrix / cost

`evidence/al274-kani-coverage-matrix/build-matrix.mjs` は `mp4-c1-chunk-loop` を canonical local proof として登録し、post-revert verdict を group cost source に使う。matrix build/validate の結果は `evidence/al274-kani-coverage-matrix/build-matrix-run.txt` / `validate-matrix-run.txt`。controlled assurance-pack 全体は現行 95 member で未測定であり、85 member の過去実測へ補間しない。

## Validation lanes

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2、Node.js v26.12.1。`git fetch origin main` 後、origin/main が sync commit `56ca5e83be93a2c97a3b4ba56acf87add7af806c` のままであることを確認した。

| lane | command | exit | result |
| --- | --- | ---: | --- |
| fmt | `mise run fmt` | 0 | Pass |
| check | `mise run check al-media` | 0 | Pass |
| lint | `mise run lint al-media` | 0 | Pass |
| unit/integration tests | `mise run test al-media` | 0 | Pass、264 tests |
| native formal tests | `mise run test-formal` | 0 | Pass、22 tests |
| matrix build | `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass、canonical 114 / local 95 |
| matrix validate | `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass |
| cost smoke | `mise run measure-formal-cost-smoke` | 0 | Pass。static plan validation、Kani 実行なし |
| JS syntax | `mise exec -- node --check tools/run-formal-kani.mjs` ほか matrix script 2 件 | 0 | Pass |
| diff hygiene | `git diff --check` | 0 | Pass |
| prek | `mise exec -- prek run --all-files` | 0 | Pass |

初回 prek は biome が JS formatting を修正したため exit 1 だった。staged evidence を対象にした初回実行では trailing whitespace/EOF/JSON formatting も正規化され、hook 修正後に同コマンドを再実行して exit 0 を確認した。verdict 行と計測値は変更していない。証拠は `validation/*.txt` / `*.exitcode`、matrix validator output は `../al274-kani-coverage-matrix/validate-matrix-run.txt`。

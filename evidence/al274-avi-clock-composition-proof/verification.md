# verification — AVI-TIME-004 stream clock state composition

## 環境

`environment.txt` を参照。Kani lane は WSL2 Ubuntu 24.04.4 LTS x86_64、Kani 0.68.0、CBMC 6.11.0、bitwuzla 0.9.1。Windows host は Windows 10.0.26300.9974、mise 2026.11.2、Node v26.12.1、rustc/cargo 1.99.1。

## canonical target lane

command:

```sh
AL_KANI_HARNESS_GROUP=avi-clock-composition AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-avi-clock-composition-proof/avi-clock-composition mise run test-formal-kani
```

result: Pass / exit 0。raw verdict: `avi-clock-composition/verdict.json`。

| harness | result | elapsed ms | max RSS KiB |
| --- | --- | ---: | ---: |
| `avi_stream_clock_initial_exact` | Pass | 43575 | 319232 |
| `avi_stream_clock_step_sampled_exact` | Pass | 13248 | 322788 |
| `avi_stream_clock_step_unsampled_exact` | Pass | 10117 | 321820 |

cost summary: 3/3 verified, total elapsed 66940 ms, max observed RSS 322788 KiB。全件が 600 秒以内かつ 4 GiB 未満。初回 harness は mirror compile を含み後続より長いが budget 内。

## mutation lane

mutation: `avi_stream_clock_step` の post-state 更新で `checked_add(advance).ok_or(ClockAdd)?` を `wrapping_add(advance)` に置き換え、`i64` overflow を wrapping で受理する semantic mutation。mutation 後に `cargo fmt` を実行した。

command:

```sh
AL_KANI_HARNESS_GROUP=avi-clock-composition AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-avi-clock-composition-proof/mutation mise run test-formal-kani
```

result: Fail / exit 1。raw verdict: `mutation/verdict.json`。

| harness | result | elapsed ms | max RSS KiB |
| --- | --- | ---: | ---: |
| `avi_stream_clock_initial_exact` | Pass | 65078 | 319396 |
| `avi_stream_clock_step_sampled_exact` | Fail | 17906 | 322580 |
| `avi_stream_clock_step_unsampled_exact` | Fail | 21013 | 321772 |

sampled/unsampled の両 step proof が overflow 受理を検出し、検出能力を確認した。initial proof は mutation 対象外算術なので Pass のままである。

## byte-for-byte revert と post-revert lane

pre-mutation SHA-256:

```text
0fa53fec6a8cff0b3878770a3908ba20c93ad63e3135f867f97f46429f974ef8
```

post-revert SHA-256:

```text
0fa53fec6a8cff0b3878770a3908ba20c93ad63e3135f867f97f46429f974ef8
```

両者は一致する。記録は `pre-mutation.sha256` と `post-revert.sha256`。

command:

```sh
AL_KANI_HARNESS_GROUP=avi-clock-composition AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-avi-clock-composition-proof/post-revert mise run test-formal-kani
```

result: Pass / exit 0。raw verdict: `post-revert/verdict.json`。

| harness | result | elapsed ms | max RSS KiB |
| --- | --- | ---: | ---: |
| `avi_stream_clock_initial_exact` | Pass | 33002 | 319128 |
| `avi_stream_clock_step_sampled_exact` | Pass | 7217 | 323176 |
| `avi_stream_clock_step_unsampled_exact` | Pass | 6918 | 321852 |

cost summary: 3/3 verified, total elapsed 47137 ms, max observed RSS 323176 KiB。全件が 600 秒以内かつ 4 GiB 未満。

## 近傍 Kani regression

全 lane で `AL_KANI_TIMEOUT_MS=600000`、raw verdict/log は `neighbors/<group>/`。

| group | command env | result | cost |
| --- | --- | --- | --- |
| `avi-clock-start` | `AL_KANI_HARNESS_GROUP=avi-clock-start` | Pass / exit 0 | 1/1, 15754 ms, max RSS 318064 KiB |
| `avi-clock-advance` | `AL_KANI_HARNESS_GROUP=avi-clock-advance` | Pass / exit 0 | 2/2, 13158 ms, max RSS 319760 KiB |
| `avi-stream-kind` | `AL_KANI_HARNESS_GROUP=avi-stream-kind` | Pass / exit 0 | 1/1, 20664 ms, max RSS 500264 KiB |
| `avi-movi-scan` | `AL_KANI_HARNESS_GROUP=avi-movi-scan` | Pass / exit 0 | 1/1, 13073 ms, max RSS 335288 KiB |

## Rust / Property Test

raw output と exit code は `rust/`。

| verification | command | result |
| --- | --- | --- |
| fmt | `mise run fmt` | Pass / exit 0 |
| check | `mise run check al-media` | Pass / exit 0 |
| lint | `mise run lint al-media` | Pass / exit 0 |
| unit/regression test | `mise run test al-media` | Pass / exit 0 |
| 正規 Property Test | `mise run test-formal` | Pass / exit 0 |

lint 初回は enum variant 共通 postfix で fail したが、`#[allow]` ではなく variant 命名を修正し、最終コードで Pass を確認した。修正後に canonical/mutation/post-revert lane を再実行している。

## runner / matrix

raw output は `matrix/final-validation.txt`。

| verification | command | result |
| --- | --- | --- |
| coverage matrix build | `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | Pass / exit 0, harnesses=90 local=71 legacy=19 spike=12 proptest=13 |
| coverage matrix validate | `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | Pass / exit 0, `validate-matrix: PASS canonical=90 local=71 legacy=19 spike_excluded=12 proptest=13 deterministic=1 properties=30` |
| runner syntax | `mise exec -- node --check tools/run-formal-kani.mjs` | Pass / exit 0 |

## solver 実測と判断

sampled step は `u128` numerator を `u32` の全 symbolic 変数除数で Euclidean division する。これは PR #333 の B4 調査で既定 solver が solver-bound となった算術と同型であり、今回は入力領域・assume・oracle・境界を変えずに bitwuzla のみを実行技術として採用した。default solver の再測定は今回の slice では NotRun。採用後の sampled proof は canonical 13248 ms / mutation 17906 ms / post-revert 7217 ms で、memory は最大 323176 KiB と 4 GiB 未満だった。solver 選択による保証 weakening はない。

## pre-commit

command: `mise exec -- prek run --all-files`。初回は end-of-file-fixer / biome-check が lease 内ファイルを整形して exit 1、整形後の再実行は Pass / exit 0。raw output は `prek.txt`、exit code は `prek.exitcode`。

## 未証明領域

この slice は初期 state と 1 packet composition のみを証明する。任意長・任意回数の packet accumulation、termination、長い packet 列 invariant、stream separation/interleaving、parser integration、PCM decode、video frame extraction、diagnostics、I/O、allocation、公開 API 全体 no-panic は NotRun/未証明のまま。AVI-TIME-004 Property overall は Pass にせず `local proof Pass / Property overall NotRun` を維持する。

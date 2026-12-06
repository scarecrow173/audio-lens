# MP4-TABLE-005 finite-shape proof-cost verification

このファイルは canonical / auxiliary verification、mutation、revert、retry/orphan cleanup を集約する。timeout/inconclusive solver record は coverage に数えない。canonical Kani verdict は mise runner 経由だけとし、direct solver や短時間 profiling は補助証拠とする。

## Runtime / environment

- Host: Windows + WSL2 Ubuntu。runner は WSL mirror `~/.cache/al-formal-kani/src` で `cargo kani` を逐次実行する。
- Kani: Rust Verifier 0.68.0。CBMC: 6.11.0。環境詳細は `environment.txt`。
- 並列度: すべて `KANI_JOBS=1`。複数 lane を parallel に起動せず、1 lane ずつ逐次実行した。
- timeout 上限: `AL_KANI_TIMEOUT_MS=600000`。
- retry/orphan cleanup: この slice の canonical lane で verdict なしの exit 1/15、OOM、WSL orphan、runner timeout は発生しなかった。したがって `wsl --shutdown` retry は NotApplicable。短時間 profiling の timeout は coverage に使わない補助 run であり、canonical verdict ではない。

## Proof-cost profiling evidence

補助 profiling の raw log は `profiling/` 配下にある。45 s / 60 s の短時間 run は coverage ではなく、compile/cache warmup と state-space milestone 到達の確認だけに使った。60 s retry log は timeout だが、post-change state space 128707 steps / 5989 VCC / 858 remaining VCC を示した。支配因と採用/不採用案は `cost-analysis.md` と `decomposition-design.md` に記録する。

## Canonical target measurement

```text
KANI_JOBS=1 AL_KANI_HARNESSES=mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-finite-shape-cost/kani-target-post-refactor mise run test-formal-kani
```

結果: lane verdict `pass`、exit code 0。target harness は `VERIFICATION:- SUCCESSFUL`、47.657 s、max RSS 3514068 KiB。raw log は `kani-target-post-refactor/kani-mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact.txt`。

## Canonical finite-shape regression lane

```text
KANI_JOBS=1 AL_KANI_HARNESS_GROUP=mp4-table-finite-shape AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-finite-shape-cost/regressions/mp4-table-finite-shape mise run test-formal-kani
```

結果: lane verdict `pass`、exit code 0、6/6 verified。total 247.893 s、max RSS 3511388 KiB。target harness は group 内で 160.363 s / 3511388 KiB。600 s/proof・4 GiB 未満の target budget 内である。

## Post-revert canonical finite-shape lane

mutation 後に SHA-256/`cmp` で byte-for-byte revert を確認し、次を実行した。

```text
KANI_JOBS=1 AL_KANI_HARNESS_GROUP=mp4-table-finite-shape AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-finite-shape-cost/kani-finite-shape-final mise run test-formal-kani
```

結果: lane verdict `pass`、exit code 0、6/6 verified。total 92.355 s、max RSS 3512872 KiB。target harness は 39.410 s / 3512872 KiB。raw log と runner JSON は `kani-finite-shape-final/`。lane 総時間は cache 条件の影響を受けるため、速度比は保証差として扱わない。

## Regression lanes

逐次実行スクリプトは `run-regression-lanes.sh`、集計は `regressions/summary.tsv` と `regression-summary.md` にある。各 lane の raw log と verdict JSON は `regressions/<group>/` 配下にある。

| group | lane exit | verdict | proofs | total elapsed ms | max RSS KiB |
| --- | ---: | --- | --- | ---: | ---: |
| `mp4-table-finite-shape` | 0 | pass | 6/6 | 247893 | 3511388 |
| `mp4-table-chunk-map` | 0 | pass | 14/14 | 480221 | 2595048 |
| `mp4-table-time` | 0 | pass | 3/3 | 34360 | 408076 |
| `mp4-pcm-connection` | 0 | pass | 4/4 | 264471 | 3081532 |
| `mp4-c1-production-seam` | 0 | pass | 1/1 | 13765 | 460060 |
| `mp4-c1-chunk-loop` | 0 | pass | 1/1 | 10582 | 398084 |
| `mp4-c1-size-exhaustion` | 0 | pass | 1/1 | 9125 | 396132 |
| `mp4-c1-caller-loop` | 0 | pass | 2/2 | 21320 | 423568 |
| `mp4-c1-caller-success` | 0 | pass | 1/1 | 14265 | 423804 |
| `mp4-c1-arbitrary-caller` | 0 | pass | 1/1 | 51158 | 4208720 |
| `mp4-c1-caller-adapter` | 0 | pass | 2/2 | 83282 | 4217712 |
| `mp4-c1-spc2-outer-seam` | 0 | pass | 4/4 | 42017 | 394084 |

`mp4-c1-arbitrary-caller` / `mp4-c1-caller-adapter` は 4 GiB 境界を超える高 cost regression だが、対象の finite-shape target budget とは別 lane として実測値を記録する。cost を Pass の根拠へ読み替えない。

## Mutation verification

詳細は `mutation-analysis.md`。第一候補に近い update-base mutation は固定 shape の spc=2 までしかないため検出不能で、検出証拠に使わなかった。有効 mutation として `samples.push((offset, size, sd))` を `samples.push((chunk_offset, size, sd))` へ変え、chunk base へ固定する cursor/order 破壊を実施した。

結果: target harness lane は verdict `fail` / lane exit 1。raw log は `VERIFICATION:- FAILED` で、`Failed Checks: assertion failed: map.samples[i] == expected[i]` を示す。timeout、unwinding assertion、runner/compile error、infrastructure error ではない。mutation lane cost は 62.379 s / 6415176 KiB。

byte-for-byte revert:

```text
before:   98e2b93ff4bdb1f81ac0a7e292c2fc500433a9d093173fc5dcf03f91f7ceef7c
mutated:  68d1b64c93b55533a46db8ce74f1f4ae66662f76feb47519b6ab45b70d8acc95
reverted: 98e2b93ff4bdb1f81ac0a7e292c2fc500433a9d093173fc5dcf03f91f7ceef7c
cmp exit: 0
```

post-revert canonical finite-shape lane は上記のとおり 6/6 Pass。

## Coverage matrix validation

```text
node evidence/al274-kani-coverage-matrix/build-matrix.mjs
node evidence/al274-kani-coverage-matrix/validate-matrix.mjs
```

結果: build exit 0、validate exit 0。`validate-matrix: PASS canonical=125 local=106 legacy=19 spike_excluded=12 proptest=14 deterministic=22 properties=30`。generated matrix では MP4-TABLE-005 finite-shape current fresh verdict が Pass、historical pre-refactor evidence と分離され、任意長/full integer table/parser whole-call は Deferred/NotRun のままである。

## Runtime Verification / Formal Verification / pstack review 分類

- Runtime Verification: native/mise/proptest 系。`mise run fmt` exit 0、`mise run check al-media` exit 0、`mise run lint al-media` exit 0、`mise run test al-media` exit 0、`mise run test-formal` exit 0、`mise run measure-formal-cost-smoke` exit 0、`git diff --check` exit 0。`mise exec -- prek run --all-files` は biome 自動整形による intermediate exit 1 を挟み、整形後の最終実行が exit 0 / all hooks Passed。ログは `native/` 配下。
- Formal Verification: 上記 Kani canonical lanes、mutation/revert、coverage matrix validationが Pass。solver direct execution は canonical coverage に使っていない。
- pstack subagent review/verification: direct session 指定により NotRun。subagent review は実施しない。

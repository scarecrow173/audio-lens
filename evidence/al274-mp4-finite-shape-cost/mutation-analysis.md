# mutation verification — MP4-TABLE-005 finite shape

## 対象と判定基準

mutation は production `append_chunk_samples` の intra-chunk cursor arithmetic を壊し、canonical target harness `mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact` が assertion failure で検出するかを確認した。runner error、compile error、timeout、unwinding assertion、infrastructure error は検出証拠にしない。

## 試行 1: update base のみを chunk base へ戻す mutation（不検出）

`offset = offset.checked_add(size)` を `offset = chunk_offset.checked_add(size)` へ変える mutation を試した。この mutation は 3 sample 以上を同一 chunk へ置く場合だけ cursor 累積を壊す。固定 shape の stsc は `(1,1,1), (2,2,2), (3,1,1)` であり、multi-sample chunk は spc=2 までなので、sample 2 までは正しい cursor と一致する。そのため target harness は Pass し、検出証拠にならなかった。

- script: `run-mutation-cursor.sh`
- lane exit: 0（`mutation-cursor-arithmetic/lane.exitcode`）
- cost: 40.671 s / 3511948 KiB
- 結論: 固定 shape では検出力を持たない mutation。失敗ではなく検出不能な mutation候補として記録し、検出証拠には使わない。

## 試行 2: push される tuple offset を chunk base へ固定する mutation（検出）

`samples.push((offset, size, sd))` を `samples.push((chunk_offset, size, sd))` へ変える mutation を実施した。これは spc=2 chunk の 2 件目でも ordered concatenation/cursor oracle を直接壊す。

```text
KANI_JOBS=1 AL_KANI_HARNESSES=mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-finite-shape-cost/mutation-cursor-push-base/lane mise run test-formal-kani
```

結果は lane verdict `fail` / lane exit 1 で、raw log は `VERIFICATION:- FAILED`、`Failed Checks: assertion failed: map.samples[i] == expected[i]` を示す。失敗は 1035 checks 中 1 件の assertion failure であり、timeout、unwinding assertion、runner/compile error、infrastructure error ではない。

- script: `run-mutation-cursor-push-base.sh`
- lane exit: 1（`mutation-cursor-push-base/lane.exitcode`）
- cost: 62.379 s / 6415176 KiB
- failing assertion: `map.samples[i] == expected[i]`
- verdict JSON: `mutation-cursor-push-base/lane/verdict.json`

mutation lane は反例探索のため pass lane より高 cost だった。timeout/resource limit には到達していないが、この cost を pass coverage の根拠へ読み替えない。

## byte-for-byte revert

mutation 前後の SHA-256 は次のとおりである。

```text
before:   98e2b93ff4bdb1f81ac0a7e292c2fc500433a9d093173fc5dcf03f91f7ceef7c
mutated:  68d1b64c93b55533a46db8ce74f1f4ae66662f76feb47519b6ab45b70d8acc95
reverted: 98e2b93ff4bdb1f81ac0a7e292c2fc500433a9d093173fc5dcf03f91f7ceef7c
```

`cmp` exit code は 0（`mutation-cursor-push-base/cmp.exitcode`）で、revert 後ファイルは mutation 前と byte-for-byte で一致する。post-revert canonical finite-shape group lane の結果は `verification.md` と `kani-finite-shape-final/` に記録する。

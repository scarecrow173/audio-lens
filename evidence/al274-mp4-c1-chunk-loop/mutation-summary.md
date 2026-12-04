# Mutation summary

## c1-idx-before-overflow-check

- production mutation: `append_chunk_samples` で `*idx += 1` を `offset.checked_add(...)` 成功後から checked add 前へ移動し、overflow 時にも `idx` が進む不正な状態遷移へ変えた。
- patch: `mutations/c1-idx-before-overflow-check/mutation.patch`
- detection command: `AL_KANI_HARNESS_GROUP=mp4-c1-chunk-loop AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-chunk-loop/mutations/c1-idx-before-overflow-check/kani mise run test-formal-kani`
- result: canonical lane exit 1、runner verdict `fail`、Kani `VERIFICATION:- FAILED`。失敗した check は `assertion failed: idx == expected_idx`。
- cost: 40297 ms、max RSS 323580 KiB。
- revert: `preimage-mp4.rs` を `crates/al-media/src/mp4.rs` へ byte-for-byte restore。SHA-256 は両方 `f138be23c5f785c43f30d803f55286a2e57d9c9c7c03a9df77ba0f041da0f737`、`cmp` exit 0。
- post-revert canonical: exit 0、runner verdict `pass`、Kani `VERIFICATION:- SUCCESSFUL`、42596 ms、max RSS 323256 KiB。

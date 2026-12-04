# Mutation summary

## c1-missing-size-as-zero

- production mutation: `append_chunk_samples` の missing size branch を除去し、`sizes.get(*idx).copied().unwrap_or(0)` で missing size を zero-sized sample へ置き換えた。
- patch: `mutations/c1-missing-size-as-zero/mutation.patch`
- detection command: `AL_KANI_HARNESS_GROUP=mp4-c1-size-exhaustion AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-size-exhaustion/mutations/c1-missing-size-as-zero/kani mise run test-formal-kani`
- result: canonical lane exit 1、runner verdict `fail`、Kani `VERIFICATION:- FAILED`。failed check は `assertion failed: actual.is_err()`。
- cost: 7981 ms、max RSS 351064 KiB。
- revert: `preimage-mp4.rs` を `crates/al-media/src/mp4.rs` へ byte-for-byte restore。SHA-256 は pre/post とも `6db4ef0722aa30690ebbb9ab564044a408bdb6b18a817f4df41637c3ce0b9752`、`cmp` exit 0。
- post-revert canonical: exit 0、runner verdict `pass`、Kani `VERIFICATION:- SUCCESSFUL`、8307 ms、max RSS 344132 KiB。

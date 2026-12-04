# Mutation summary: MP4 C1 caller accepted ordered concatenation

## c1-caller-first-chunk-index

- semantic mutation: production `build_chunk_map` が `table.chunk_offsets[chunk_i]` ではなく常に `table.chunk_offsets[0]` を `append_chunk_samples` へ渡す。
- detection: lane exit 1、runner verdict `fail`、target harness `mp4_c1_build_chunk_map_accepted_ordered_concat_bounded_exact` status 1、raw Kani `VERIFICATION:- FAILED`。
- failed check: `assertion failed: map.samples[i] == expected[i]`。これは index 対応/ordered concatenation oracle の検出であり、runner error、compile error、timeout、unwinding assertionではない。
- cost: target 22524 ms / 348444 KiB、lane total 22524 ms / max RSS 348444 KiB。
- artifacts: `mutations/c1-caller-first-chunk-index/mutation.patch`、`preimage-mp4.rs`、`mutant-mp4.rs`、`kani/verdict.json`、`kani/kani-*.txt`。
- revert: preimage SHA-256 `3c2e0abe4696a9a4448f78e5d1f3083c6b13d4d8ebc84e8ff5b35ee376c04da7`、post-revert SHA-256 `3c2e0abe4696a9a4448f78e5d1f3083c6b13d4d8ebc84e8ff5b35ee376c04da7`、`cmp` exit 0。byte-for-byte一致を確認した。

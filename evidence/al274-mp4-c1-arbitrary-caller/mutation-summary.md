# Mutation summary

| mutation | detection | cost | revert |
| --- | --- | --- | --- |
| `c1-append-offset`: production tuple offset を `offset.wrapping_add(1)` へ変更 | lane exit 1、runner `fail`、Kani `VERIFICATION:- FAILED`、failed check `assertion failed: samples[old_len] == (chunk_offset, size, sd)` | target 48023 ms / 4213004 KiB、lane 48023 ms / 4213004 KiB | SHA-256 `d9e81d07fb067f28993f46b7433d57738f2b10b98870c71cfa83e693b120dd00` が pre-image `d9e81d07fb067f28993f46b7433d57738f2b10b98870c71cfa83e693b120dd00` と一致、byte-for-byte revert true |

runner error、compile error、timeout、unwinding assertion は検出証拠に使っていない。raw log は `mutations/c1-append-offset/kani/kani-mp4_c1_append_unit_step_arbitrary_prefix_exact.txt`。

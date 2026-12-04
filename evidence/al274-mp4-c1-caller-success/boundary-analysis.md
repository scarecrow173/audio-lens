# MP4-PCM-EXTRACT-007 C1 caller success boundary analysis

対象 Issue は `Refs #274`。base / Production Sync Commit は `77a3300e70c8b743bbfbdb8660b2c91f7ece60e7`（PR #366 merge 済み `origin/main`）である。この evidence は finite production seam の記録であり、C1 arbitrary-length production connection、production caller loop 全体、Property overall の Pass ではない。

## 1. 既存 coverage の audit

`mp4-table-chunk-map` は stsc len 0..2 / chunks 0..3 の assignment、1 chunk append、single-sample end-to-end、short/overlong representative を持つ。`mp4-table-finite-shape` は fixed stsc 3 entry / 4 chunk / 5 sample / u8 scalar witness で direct `build_chunk_map` の tuple materializationを持つ。`mp4-c1-chunk-loop` は production `append_chunk_samples` の 2 回合成を proof-local shell で full scalar に検査するが、production caller loop は呼ばない。`mp4-c1-caller-loop` は first-error stop と trailing overlong rejectionの error witnessで、accepted success seamではない。

したがって、既存 finite materialization Pass をそのまま新規成果として再包装しない。この slice が新たに machine-check する差分は、accepted caller success に限定した independent finite oracleとの refinementである。具体的には、fixed valid stsc assignmentについて `chunk_samples` expansion 順、`chunk_offsets[chunk_i]` の index 対応、chunk 内と cross-chunk の ordered concatenation、exact consumptionを direct production `build_chunk_map` で同時に検査する。fixed table materializationの一般化や arbitrary-length proof とは主張しない。

## 2. 採用した proof boundary

runner group は `mp4-c1-caller-success`、harness は `mp4_c1_build_chunk_map_accepted_ordered_concat_bounded_exact` とする。production `build_chunk_map` を直接呼ぶ。proof-local shell の再証明ではなく、production caller の `chunk_samples` 呼出し、`per_chunk.iter().enumerate()` 順、`table.chunk_offsets[chunk_i]`、loop 後 trailing exact-consumption checkを通る。

入力 domain:

- `sizes.len() = 3` exact、各 size は `u8` 由来 0..=255 を `u32` へ widened した有限 scalar。
- `chunk_offsets.len() = 2`、各 chunk base は `u8` 由来 0..=255 を `u64` へ widened した有限 scalar。
- `stsc = [(1,2,1),(2,1,2)]` の fixed valid shape。
- sd は control-flowに影響しない固定 distinct nonzero representative 1/2。
- small scalar なので intra-chunk offset end overflow は発生せず、table は常に accepted である。

検査する independent oracle は production functionを呼ばない `c1_accepted_ordered_concat_model` である。fixed shapeの要求 tuple列を直接構成し、`build_chunk_map` の visible result と比較する。検査内容は次の通りである。

1. chunk 0 の 2 sampleが `(offset0,size0,sd1)`, `(offset0+size0,size1,sd1)` の順に連結され、chunk 1 の sampleがその後に来る。
2. 各 chunk の先頭 offsetは `chunk_offsets[chunk_i]` に対応する。
3. `map.samples.len() == sizes.len() == 3` であり、accepted exact consumptionを外部観測で確認する。

`kani::assume`、fmt/alloc/IO stub、proof-only production置換は使わない。unwinding assertionsを無効化しない。`#[kani::unwind(5)]` は最大3回の fixed assertion loopと最大2回の production loopをカバーする finite boundである。入力を u8 scalar に限定するのは caller ordering/index seam を offset arithmeticの full scalar costから分離する境界設定であり、契約弱化ではない。full u64/u32 scalar、任意長 chunk/stsc/sizes domain はこの Passに含めない。

## 3. 接続条件と未証明領域

この finite seamを C1 caller-loop connection全体へ接続するには、少なくとも次が残る。

- 3+ chunk、任意 `spc`、nonempty prefix、任意 stsc/sizes shape、full u64/u32 scalar domain。
- missing size、overflow、trailing exhaustion を含む accept/error exact complementの任意順序合成。
- append 1 transition proof、finite shell composition、この caller success proofを arbitrary-length tableへ接続する machine-checked induction/refinement。
- allocation/capacity/usize変換、parser integration whole-call symbolic proof、diagnostic文言、I/O。
- SMT artifactとRust oracleの cross-language machine equivalence。

したがって、この sliceの Passは次を意味しない。

- C1 arbitrary-length production connection。
- production caller loop全体の refinement。
- cross-language oracle equivalence。
- MP4-PCM-EXTRACT-007 Property overall。

## 4. Mutation plan

検出能力は production semantic mutationで確認する。callerが `table.chunk_offsets[chunk_i]` ではなく常に `table.chunk_offsets[0]` を使う mutationを入れる。2 chunk baseが異なる inputで index対応が壊れるため、proofは失敗するはずである。

期待は lane exit 1、runner verdict `fail`、raw Kani logの `VERIFICATION:- FAILED` である。runner error、compile error、timeout、unwinding assertionは検出証拠にしない。確認後は保存した byte-for-byte copyで `crates/al-media/src/mp4.rs` を完全 revertし、`cmp` exit 0とSHA-256一致を記録する。post-revert canonical laneを再実行し、その結果だけを canonical evidenceとする。

## 5. Cost と regression 方針

設計予算は 1 proof 600秒以内・peak RSS 4 GiB未満とする。full scalar direct caller shapeは本 sliceの必須境界ではなく、ordering/index seamを確認する最小 finite domainへ分離した。timeout/resource limitは Passにしない。

必要な regression groupは `mp4-c1-caller-loop`、`mp4-c1-size-exhaustion`、`mp4-c1-chunk-loop`、`mp4-c1-production-seam`、`mp4-pcm-connection`、`mp4-table-chunk-map` とする。cost・Sync Commit・mutation/revertは verification.mdとcoverage matrixへ同期する。

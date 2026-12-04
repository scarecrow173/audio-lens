# MP4-PCM-EXTRACT-007 C1 chunk-loop composition boundary

## 目的

Issue #274 の継続 slice として、C1 refinement gap のうち B2 chunk loop composition を任意長のまま証明せず、現行 production state transition に沿って検証可能な最小の 2 chunk seam へ再分解する。この evidence は finite proof であり、arbitrary-length production connection や Property overall Pass を意味しない。

## 観測した production transition

対象は `crates/al-media/src/mp4.rs` の `append_chunk_samples` / `build_chunk_map` である。

- `build_chunk_map` は `stsc` を per-chunk `(spc, sd)` へ展開し、`samples` prefix と `idx` を mutable state として各 chunk に渡す。
- 各 `append_chunk_samples` は `spc` sample について、`sizes[idx]` の欠如を先に確認し、sample tuple `(offset,size,sd)` を push し、`offset + size` の overflow を検査し、成功時だけ `idx` を進める。
- overflow では tuple は既に push 済み、`idx` は進まず、caller の `?` により後続 chunk は実行されない。
- loop 後の `idx != sizes.len()` は trailing size-exhaustion mismatch である。この slice の proof は exact sizes len=2 だけなので、この trailing mismatch は未証明に残る。

## 再分解

B2/B3 は次へ分けた。

1. B2a: 2 chunk の append composition。空 prefix、`idx=0`、exact sizes、各 chunk 1 sample。
2. B2b: multi-sample chunk 内の cursor advance と跨 chunk carry の合成。
3. B2c: 3+ chunk / arbitrary length / nonzero initial prefix。
4. B3a: missing size と first-error ordering。
5. B3b: trailing `idx != sizes.len()` size-exhaustion mismatch。
6. caller connection: `chunk_samples` expansion と `build_chunk_map` loop が同じ transition を同じ順で実行すること。

この slice が machine-check したのは B2a のみである。B2b/B2c/B3a/B3b/caller connection は Required / NotRun のまま残る。

## 採用した proof boundary

`mp4_c1_two_chunk_append_composition_bounded_exact` は production `append_chunk_samples` を proof-local shell で 2 回、`?` による first-error stop で合成する。production loop 全体を呼ぶのではなく、2 boundary 分の transition だけを再現する。

入力 domain:

- `size_storage[0..2]`: full `u32` ×2
- `chunk_offsets[0..2]`: full `u64` ×2
- `sds`: 固定 distinct nonzero representative `[1,2]`
- `sizes.len() = 2` exact
- initial `samples` は empty、`Vec::with_capacity(sizes.len())`
- initial `idx = 0`
- shape は `spc=1 + spc=1`

保証:

- accept/error complement
- cross-chunk `idx` と `samples.len()` の状態遷移
- tuple 列 `(offset,size,sd)` の順序と内容
- offset/end overflow を含む first-error stop
- accept 時の exact consumption (`idx == sizes.len()`)

proof-local independent oracle は `u128` wide arithmetic で sample end を計算し、production の wrapping/truncating 解釈を前提にしない。`kani::assume`、fmt/alloc/IO stub、proof-only production 置換は使わない。

## resource-limit decomposition record

初期に試した広い shape は Pass せず、resource limit として分解した。これらは失敗を Pass に転用しない。

- `spc=1 + spc=2`、full symbolic sd、exact/missing sizes を含む shape: canonical runner で exit 143、182902 ms、`max_rss_kb` は `/usr/bin/time` 未取得。実行中観測では CBMC RSS が 5 GiB を超えた。evidence は `kani-resource-spc1plus2/verdict.json`。
- `spc=1 + spc=1` でも exact/missing sizes と full symbolic sd を含む shape: canonical runner で exit 143、98507 ms、`max_rss_kb` 未取得。evidence は `kani-resource-variable-shape-full-sd/verdict.json`。

支配因は、2 回の stateful Vec append composition に full-width scalar、shape 分岐、sd payload の symbolic bit vector が重なり、solver formula が 4 GiB 目標を超えたことである。そこで次検証可能な最小 seam として exact len=2、spc 1+1、固定 distinct sd representative へ分けた。これは契約弱化ではなく boundary narrowing であり、除外した domain は未証明として残す。

## 接続条件と未証明領域

接続条件:

- `build_chunk_map` が proof shell と同じ `append_chunk_samples` transition を同じ chunk 順で呼ぶこと。
- caller の `?` が最初の error で後続 chunk を止めること。
- `chunk_samples` expansion と `chunk_offsets` の index 対応が正しいこと。
- SMT independent model との語彙対応は evidence 上の coupling であって、cross-language machine proof ではない。

未証明:

- arbitrary-length production connection / Property overall
- 3+ chunk、任意 `spc`、nonempty prefix、`sizes.len()!=2`
- full symbolic sd domain
- missing size、trailing size exhaustion、caller 全体の error ordering
- `chunk_samples` expansion と production `build_chunk_map` loop の直接 refinement
- parser integration、dynamic allocation、usize/capacity overflow、diagnostics/I/O、公開 API 全体 no-panic

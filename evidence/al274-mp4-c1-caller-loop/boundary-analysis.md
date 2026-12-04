# MP4-PCM-EXTRACT-007 C1 caller-loop connection boundary

対象 Issue は `Refs #274`。base / Production Sync Commit は `433aab84`（PR #364 merge 済み `origin/main`）である。この evidence は finite production seam の記録であり、C1 arbitrary-length production connection、production caller loop 全体、Property overall の Pass ではない。

## 1. production caller の観測

対象は `crates/al-media/src/mp4.rs` の `chunk_samples` / `append_chunk_samples` / `build_chunk_map` である。観測した制御フローは次の通りである。

1. `build_chunk_map` は `chunk_samples(&table.stsc, table.chunk_offsets.len())?` を最初に呼ぶ。
2. `chunk_samples` は `stsc` run を chunk 順の `(spc, sd)` 列へ展開し、列長が `chunk_offsets.len()` と一致しない入力を拒否する。
3. caller は `samples = Vec::with_capacity(table.sizes.len())` と `idx = 0` から始め、`per_chunk.iter().enumerate()` の順で各 chunk を処理する。
4. 各反復は `table.chunk_offsets[chunk_i]` とその chunk の `(spc, sd)` を同じ production `append_chunk_samples` へ渡す。
5. `?` があるため、missing size または checked-add overflow の最初の error で後続 chunk は実行されず、map も返らない。
6. 全 chunk が成功した後にだけ、`idx != table.sizes.len()` の trailing mismatch を拒否する。これも map non-return である。
7. 全境界が成功し `idx == sizes.len()` のときだけ `ChunkMap { samples }` を返す。

既存の `mp4-table-chunk-map` / `mp4-table-finite-shape` proof は、representative finite shape で direct `build_chunk_map` の materialization を含む。しかし、caller の first-error stop と trailing mismatch を区別する isolated seam、および proof-local shell から caller への明示的な接続境界は未整備だった。したがって、既存 finite materialization Pass を caller-loop connection Pass と読み替えない。

## 2. 最小 subboundary への分解

caller connection を次へ分解する。

1. C1-call-success: 有効な stsc 展開、chunk 順、`chunk_offsets[chunk_i]` の index 対応、exact consumption の accepted map。
2. C1-call-first-error: 最初の append error で後続 chunk を実行せず map を返さない。
3. C1-call-trailing: append loop 成功後の `idx != sizes.len()` を拒否し map を返さない。
4. C1-call-arbitrary: 任意長 chunk 列、任意 `spc`、任意 sizes/stsc shape、allocation/capacity/usize まで含む caller loop 全体。

この slice が新たに machine-check するのは C1-call-first-error と C1-call-trailing の 2 つの finite seam である。C1-call-success の representative finite materialization は既存 proof が持つが、arbitrary refinement ではない。C1-call-arbitrary は Required / NotRun のまま残す。

## 3. 採用した proof boundary

runner group は `mp4-c1-caller-loop` とする。いずれの harness も production `build_chunk_map` を直接呼ぶ。proof-local shell の再証明ではなく、production caller 側の `?` first-error stop、loop 後 trailing check、map non-return を対象に含める。`kani::assume`、fmt/alloc/IO stub、proof-only production 置換は使わない。unwinding assertions を無効化しない。

### `mp4_c1_build_chunk_map_first_error_stop_bounded_exact`

入力 domain:

- `sizes.len() = 1`、`sizes[0] = 1 + u8`（1..=256）。
- `chunk_offsets.len() = 2`、第 1 chunk base は `u64::MAX`、第 2 chunk base は `u8`（0..=255）。
- `stsc = [(1,1,1),(2,1,2)]` の固定 valid shape、spc 1+1。
- initial caller state は production `build_chunk_map` 内部の empty map / `idx=0`。

検査する性質は `build_chunk_map` が常に error を返すことである。第 1 chunk は必ず tuple push 後に checked-add overflow する。もし caller が `?` で止まらず後続 chunk を実行すると、第 2 chunk は同じ `sizes[0]` を small offset で消費し、`idx == sizes.len()` まで進むため、trailing check も通って `Ok(ChunkMap)` を返し得る。この witness class では、最終的な `Err` が first-error stop と map non-return を区別する。

これは overflow error を発生させる extremal finite witness であり、full u64 offset domain の証明ではない。第 2 chunk の missing size composition は `mp4-c1-size-exhaustion` が別境界で持つ。

### `mp4_c1_build_chunk_map_trailing_overlong_bounded_exact`

入力 domain:

- `sizes.len() = 2`、各 size は `u8` 由来（0..=255）。
- `chunk_offsets.len() = 1`、chunk base は `u8` 由来（0..=255）。
- `stsc = [(1,1,1)]` の固定 valid shape、spc 1。
- initial caller state は production `build_chunk_map` 内部の empty map / `idx=0`。

検査する性質は `build_chunk_map` が常に error を返すことである。stsc は valid で size も存在し、small scalar 構成では offset end overflow も起きない。したがって append loop は成功して `idx=1` で終了し、残る唯一の拒否点は trailing `idx != sizes.len()` である。trailing check がなければ exact consumption を装って `Ok(ChunkMap)` を返し得るため、この finite seam は trailing rejection と map non-return を区別する。

これは 1 chunk/1 sample の trailing isolated witness であり、任意長 trailing exhaustion の証明ではない。

## 4. 接続条件と未証明領域

この finite seam を C1 caller-loop connection 全体へ接続するには、少なくとも次が残る。

- accepted finite shape における `(spc, sd)` expansion と `chunk_offsets` index 対応の明示的な ordered concatenation refinement。
- 2+ chunk、任意 `spc`、nonempty prefix、sizes/stsc shape の任意長合成。
- missing size、overflow、trailing exhaustion の任意順序に対する first-error exact complement。
- allocation/capacity/usize 変換、diagnostic 文言、parser integration、dynamic arbitrary length Vec。
- SMT artifact と Rust oracle の cross-language machine equivalence。

したがって、この slice の Pass は次を意味しない。

- C1 arbitrary-length production connection。
- production caller loop 全体の refinement。
- B2b/B2c、B3b arbitrary trailing、cross-language oracle equivalence。
- MP4-PCM-EXTRACT-007 Property overall。

## 5. Mutation plan

検出能力は production semantic mutation で確認する。少なくとも次の mutation を使う。

1. caller の `append_chunk_samples(...)?` を error を無視して続行する形へ変える。C1-call-first-error は `Ok` を返し得るため proof が失敗するはずである。
2. trailing condition `idx != table.sizes.len()` を実効的に成立しない条件へ変える。C1-call-trailing は `Ok` を返すため proof が失敗するはずである。

期待は lane exit 1、runner verdict `fail`、raw Kani log の `VERIFICATION:- FAILED` である。runner error、compile error、timeout、unwinding assertion は検出証拠にしない。確認後は保存した byte-for-byte copy で `crates/al-media/src/mp4.rs` を完全 revert し、`cmp` exit 0 と SHA-256 一致を記録する。post-revert canonical lane を再実行し、その結果だけを canonical evidence とする。

## 6. Cost と regression 方針

設計予算は 1 proof 600 秒以内・peak RSS 4 GiB 未満とする。small scalar witness は cost 支配の full-width stateful Vec composition を避けるための boundary narrowing であり、契約弱化ではない。除外した full-width/任意長 domain は Pass に含めない。

必要な regression group は `mp4-c1-size-exhaustion`、`mp4-c1-chunk-loop`、`mp4-c1-production-seam`、`mp4-pcm-connection`、`mp4-table-chunk-map` とする。timeout/resource limit は Pass にしない。cost・Sync Commit・mutation/revert は verification.md と coverage matrix へ同期する。

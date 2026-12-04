# MP4-PCM-EXTRACT-007 C1 size exhaustion / first-error ordering boundary

対象 Issue は `Refs #274`。base / Production Sync Commit は `dff9f2f4f1ea2f545c3ba4714e447001fb9b83d3`（PR #363 merged `origin/main`）である。この evidence は finite local proof の記録であり、C1 arbitrary-length production connection、production caller loop 全体、Property overall の Pass ではない。

## 状態遷移の観測

production `append_chunk_samples` は各 sample で次の順序を取る。

1. `sizes.get(*idx)` が無ければ missing size error を返す。tuple push も `idx` 進行もしない。
2. `(offset, size, sd)` を push する。
3. `offset + size` を checked add する。overflow なら error を返し、tuple は残るが `idx` は進まない。
4. 成功時だけ `idx` を進める。

production `build_chunk_map` はこの transition を chunk 順に `?` で合成し、最初の error で後続 chunk を止める。loop 後に `idx != sizes.len()` なら trailing mismatch error を返す。

## B3 の再分解

B3 size exhaustion / first-error ordering を次へ分けた。

1. B3a-first: 最初の chunk で `sizes[idx]` が欠ける。
2. B3a-second: 最初の chunk が成功し、2 回目の chunk で `sizes[idx]` が欠ける。
3. B3a-priority: 最初の chunk の overflow と後続 missing size の優先順。overflow error では `idx` が進まず、caller の first-error stop が後続 append を防ぐ。
4. B3b-trailing: loop 完了後の `idx != sizes.len()`。
5. caller connection: `build_chunk_map` が同じ transition を同じ順序と `?` で呼ぶこと。

この slice が machine-check したのは B3a-second と B3a-priority を結ぶ最小 seam だけである。B3a-first、B3b-trailing、caller connection 全体、任意長合成は Required / NotRun のまま残す。

## 採用した proof boundary

`mp4_c1_second_chunk_missing_size_first_error_bounded_exact` は production `append_chunk_samples` を proof-local shell で 2 回 `?` 合成する。入力 domain は次の通りである。

- initial `samples` は empty、`Vec::with_capacity(sizes.len())`、initial `idx = 0`
- exact `sizes.len() = 1`
- `spc = 1 + 1`
- `sizes[0]`: full `u32`
- `chunk_offsets[0..2]`: full `u64`
- `sd`: control-flow に影響しない data payload の固定 distinct nonzero representative `[1,2]`

検査する性質は次である。

- 結果は常に error である。
- 最初の sample tuple `(chunk_offsets[0], sizes[0], 1)` は push される。
- 最初の sample end が overflow するとき、`idx` は 0 のままで、2 回目の append は実行されない。もし caller が止めなければ同じ `sizes[0]` を使って 2 個目の tuple を追加し得るため、最終 state は stop を区別する。
- 最初の sample end が overflow しないときだけ `idx` は 1 へ進み、2 回目の chunk は `sizes[1]` が無いため missing size error で tuple を追加しない。
- どちらの場合も 2 個目の tuple は存在しない。

proof-local oracle は `u128` wide arithmetic で first sample end を計算する。`kani::assume`、fmt/alloc/IO stub、proof-only production 置換は使わない。unwinding assertions を無効化しない。

## 境界外

- 最初の chunk での missing size。`idx` が進まない限り同じ missing が続くため、最終 state だけでは first-error stop を区別できない。
- trailing `idx != sizes.len()`。caller loop 全体と map non-return を含む別境界。
- exact len 以外、len 0/2+、nonempty prefix、`spc != 1`、3+ chunk、任意長 chunk 列。
- full symbolic sd。sd は data payload であり control-flow を変えないため固定 distinct representative に限定した。
- `chunk_samples` expansion と `build_chunk_map` caller loop の直接 refinement。
- capacity/usize/allocation、diagnostic文言、parser integration、compressed codec、I/O、公開 API 全体 no-panic。
- SMT artifact と Rust oracle の cross-language machine equivalence。

この boundary narrowing は契約弱化ではない。除外した領域は Pass に含めず Required / NotRun として残す。

## Mutation plan

missing size を zero-sized sample として扱う production mutation を使う。具体的には `sizes.get(*idx)` の missing branch を除去し、`unwrap_or(0)` で size 0 の tuple を追加する。正しい production では第2 chunk missing で error になり tuple は増えないが、mutation では第2 chunkが成功して `Ok` を返し得る。期待は lane exit 1、runner verdict `fail`、Kani `VERIFICATION:- FAILED` である。runner error、compile error、timeout、unwinding assertion は検出証拠にしない。

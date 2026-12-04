# MP4-PCM-EXTRACT-007 C1 production caller refinement boundary analysis

対象 Issue は `Refs #274`。base は `5c05516488fe82b2b0d28ddf61dd615678e05ddf`（PR #368/#369/#371/#372/#373 統合済み `origin/main`）である。この evidence は production `build_chunk_map` caller の state-transition seam を machine-check する最小 subboundary の記録であり、production caller loop 全体の arbitrary-length theorem、cross-language oracle equivalence、Property overall の Pass ではない。

## 1. 既存 coverage と残っていた gap

PR #368 は production `append_chunk_samples` の spc=1 arbitrary-prefix unit transition を Kani で Pass した。PR #369 は zipped unit-chunk caller list の result-level induction を独立 cvc5 model として Pass した。しかし、production caller は mutable `samples`/`idx`、outer loop、`?` による early return、final trailing check を直接持ち、SMT model の result collapse と Rust implementation の間に direct refinement がなかった。

finite witness をさらに増やすのではなく、この slice では production caller の状態遷移を `ChunkMapBuilder` へ集約した。

- `Building { samples, idx }`: 受理継続中の prefix と sample cursor。
- `Rejected(MediaError)`: 最初の append error 確定後の absorbing state。
- `append_chunk`: production `append_chunk_samples` を 1 回呼び、成功なら `Building` を継続し、error なら `Rejected` へ遷移する。`Rejected` では後続 chunk を処理しない。
- `finish`: `idx == sizes_len` なら map を返し、不一致なら従来と同じ trailing malformed error を返す。`Rejected` では最初の error を返す。

`build_chunk_map` はこの adapter を outer loop で回す。旧実装は error 時に `?` で即時 return していた。新実装は後続 iteration を形式的には回るが、`Rejected` が absorbing no-op なので externally visible result、最初の error、sample 生成順、公開 API、error precedence を変えない。error 後に `chunk_samples` 由来の残り chunk を読むだけで、sample push・idx advance・error 上書きは起きない。

## 2. Kani production boundary

runner group は `mp4-c1-caller-adapter`、正式 harness は次の 2 件である。両方とも production `ChunkMapBuilder` / `append_chunk_samples` を直接呼び、proof-local shell だけの再証明ではない。

### 2.1 `mp4_c1_caller_adapter_step_arbitrary_prefix_exact`

入力 domain:

- `samples`: Kani allocation model 上で任意長・任意内容の `(u64,u32,u32)` prefix。len は object layout を表現できる `2^40` 以下、capacity は len+1。
- `sizes`: 任意長・任意 `u32` 内容。len は同じく `2^40` 以下。
- `idx`: `0..=sizes.len()` の全位置。`idx == sizes.len()` の missing-size 境界を含む。
- `chunk_offset`: full `u64`。`sd`: full `u32`。`spc=1` 固定。
- witness position は任意 `usize` で、live range のとき既処理 tuple の保存を検査する。

検査内容:

- `sizes.get(idx)` の有無と `Building` 継続/`Rejected` 遷移の exact complement。
- checked end overflow では advance しない。
- accepted advance では `idx` が 1 進み、len が 1 増え、append tuple が `(chunk_offset,size,sd)` に一致する。
- 任意 live witness位置の既処理 prefix tuple が保存される。

### 2.2 `mp4_c1_caller_adapter_terminal_contract_bounded_exact`

representative finite scalar witness で次を検査する。

- overflow error の後に valid chunk を渡しても `Rejected` が保持され、最初の `"chunk offset overflows"` が `finish` から返る。
- 1 sample exact consumption では accepted map が `(0,size,sd)` だけを持つ。
- 未消費の trailing size があると `"stsz declares more samples than stsc maps"` で拒否される。
- empty input / empty builder は empty map を返す。

error message は production contract の一部なので照合する。固定長 message comparison の memcmp 展開に必要な unwind だけを使い、任意長 caller loop unwinding ではない。

## 3. 保証しないもの

この slice が Pass にするのは adapter の 1 transition と finite terminal contract だけである。次は Required / NotRun のまま残す。

- production `build_chunk_map` outer loop 全体の arbitrary-length refinement。
- `spc != 1`、複数 sample/chunk、`chunk_samples` の stsc expansion。
- missing/overflow/trailing/accepted の任意順序合成。
- allocation/reallocation/capacity/usize object limit `2^40` 超。
- direct Kani outer-loop invariant/frame contract。
- table parser whole-call symbolic proof、diagnostics、I/O、公開 API 全体 no-panic。
- SMT artifactとRust oracle/memory modelの cross-language machine equivalence。
- C2/C5 production arbitrary-length connection、Property overall。

`kani::assume` は allocation model の object-layout boundと `idx <= sizes.len()` の入力整形だけである。fmt/IO stub、proof-only production 置換、oracle weakening、timeout/resource limit/unknown の Pass 化はない。

## 4. direct Kani loop contract が残る理由

`evidence/al274-mp4-c1-caller-loop-induction/kani-loop-contract-prototype/notes.md` の探索では、direct production caller-loop induction は次の複合要因で Required proof として成立しなかった。

1. 動的 Vec length/content frame を safe Rust の loop invariant で表現できない。
2. raw memory predicate/layout hack が必要になり、sound な frame 表現にならない。
3. allocation/reallocation path の symex 爆発により resource 完了しない。
4. arbitrary-length quantification は CBMC SAT backend では bounded であり、独立 induction theorem に代替されない。

本 slice でも `kani-caller-proto.rs` / `push-one-nosolver.rs` を `kani-loop-contract-prototype/` に残し、再現結果を canonical Pass とは分離する。direct loop contract の失敗・compile failure・resource failureは Pass にしない。正式採用した adapter step proof は loop invariant ではなく、production state machine の 1 transition と terminal contractに境界を限定したものである。

## 5. Mutation と regression plan

検出能力は production semantic mutationで確認する。`ChunkMapBuilder::append_chunk` が append error を `Rejected` へ collapse せず `Building` のまま継続する mutationは、terminal proof の sticky first-error assertionだけでなく、step proof の rejected exact complement でも `VERIFICATION:- FAILED` となるはずである。runner error、compile error、timeout、unwinding assertionは検出証拠にしない。確認後は byte-for-byte revertし、SHA-256 と `cmp` exit 0を記録し、post-revert canonical laneを再実行する。

必要な regression groupは `mp4-c1-caller-success`、`mp4-c1-caller-loop`、`mp4-c1-size-exhaustion`、`mp4-c1-chunk-loop`、`mp4-c1-production-seam`、`mp4-pcm-connection`、`mp4-table-chunk-map` とする。cvc5 caller-loop induction regressionも実行する。cost・Sync Commit・mutation/revertは verification.mdとcoverage matrixへ同期する。

# MP4-PCM-EXTRACT-007 C1 arbitrary caller connection boundary analysis

対象 Issue は `Refs #274`。base は `65a2b8c3cbcffea015874fa65053a30c02b3449e`（PR #367 merge 済み `origin/main`）である。この evidence は arbitrary-length production connection へ進む最小 subboundary の記録であり、production caller loop 全体、cross-language oracle equivalence、Property overall の Pass ではない。

## 1. 既存 coverage と今回の差分

既存の C1 proof は次の通り production に近づいたが、いずれも finite/bounded shape である。

- `mp4-c1-production-seam`: production `append_chunk_samples` の 1 step。ただし prefix は既処理 2 tuple、spc=2、残り sizes len は 1/2。
- `mp4-c1-chunk-loop` / `mp4-c1-size-exhaustion`: production append を proof-local shell で 2 回合成する finite composition。
- `mp4-c1-caller-loop` / `mp4-c1-caller-success`: production `build_chunk_map` を直接呼ぶが、first-error/trailing/accepted ordered concatenation は固定 chunk・固定 stsc・小さい有限 witness。

したがって、有限 witness をさらに増やすのではなく、任意長接続へ必要な最小差分を次の 2 層に分解した。

1. production `append_chunk_samples` の 1 transition を、任意長・任意内容の既処理 prefix と任意 idx/scalar に対して直接 machine-check する。
2. unit-chunk caller sequence について、任意有限 list の ordered concatenation・exact consumption・index correspondence を structural induction で machine-check し、その singleton transition shape が production transition に対応することを 1. で固定する。

この decomposition は caller loop 全体の完了ではない。spc=1 の unit transition に限定し、`chunk_samples` の stsc expansion、`build_chunk_map` の loop 全体、missing/trailing error と accepted path の任意順序合成、parser integration を残す。

## 2. Kani production boundary

runner group は `mp4-c1-arbitrary-caller`、harness は `mp4_c1_append_unit_step_arbitrary_prefix_exact` とする。proof は production `append_chunk_samples` を直接呼ぶ。proof-local shell だけの再証明ではない。

入力 domain:

- `samples`: Kani allocation model 上で任意長・任意内容の `(u64,u32,u32)` prefix。len は object layout を表現できる `2^40` 以下に制限し、capacity は len+1（spare 1）とする。
- `sizes`: 任意長・任意 `u32` 内容。len は同じく `2^40` 以下。
- `idx`: `0..=sizes.len()` の全位置。`idx == sizes.len()` の missing-size 境界を含む。
- `chunk_offset`: full `u64`。`sd`: full `u32`。`spc=1` 固定。
- witness position は任意 `usize` で、live range のとき既処理 tuple の保存を検査する。

検査内容:

- `sizes.get(idx)` の有無と accept/reject の exact complement。
- size がある場合、`(chunk_offset,size,sd)` が append される。
- checked end overflow では partial tuple が残り `idx` が進まない。
- no-overflow では `idx` が 1 進む。
- missing size では tuple と `idx` が変わらない。
- 任意 live witness位置の既処理 prefix tuple が保存される。

`kani::assume` は allocation model の object-layout bound、`idx <= sizes.len`、非 null allocation に限定する。fmt/IO stub、proof-only production 置換、production semantic 変更はない。`2^40` 超の object、allocation/reallocation 自体、allocator failure はこの subboundary に含めない。`spc=1` 固定は契約弱化ではなく、caller induction を unit-chunk shape へ分解する境界設定である。spc!=1 は未接続のまま Required / NotRun に残す。

## 3. cvc5 induction artifact（補助 machine-checked model）

`c1-caller-induction.smt2` は unit-chunk input を arbitrary finite datatype list として定義し、cvc5 `--dt-stc-ind` で次を machine-check する。

- singleton transition shape: 1 chunk `(base,size)` が 1 tuple `(base,size,sd)` になる。
- ordered concatenation: `build(catC pre post) == catT(build pre, build post)`。
- exact consumption: 受理 input chunk 数と output tuple 数が一致する。
- index correspondence: 任意 valid index で offset/size/sd が input chunk と一致する。

`c1-domain-witness.smt2` は empty でない valid input domain の model witnessを別 query で `sat` 確認する。finite-model-find が必要な witness queryと structural induction queryを分けるのは、finite-model-find を有効にしたままでは induction queryが実用上 `unknown` になるためである。

この artifact は Rust production compiler artifact ではない。対応づけは、singleton transition shape と Kani production transition proof の符号対応、tuple field/domain 表、両方の machine-checked outputで固定する。SMT list memory modelと Rust Vec memory modelの cross-language machine equivalenceは証明していない。したがって独立 model Pass を production arbitrary-length caller-loop Passへ読み替えない。

## 4. 残る未証明領域

この slice で Pass するのは「arbitrary-prefix unit append transition」と、その unit transitionに対応する arbitrary finite list induction の最小 coupling だけである。次は Required / NotRun のまま残す。

- `spc != 1`、複数 sample/chunk、`chunk_samples` の stsc expansion。
- production `build_chunk_map` caller loop 全体の arbitrary-length refinement。
- missing size、overflow、trailing exhaustion と accepted path の任意順序合成。
- allocation/reallocation/capacity/usize object limit `2^40` 超。
- table parser whole-call symbolic proof、diagnostics、I/O、公開 API 全体 no-panic。
- SMT artifactとRust oracle/memory modelの cross-language machine equivalence。
- C2/C5 production arbitrary-length connection、Property overall。

## 5. Mutation と regression plan

検出能力は production semantic mutationで確認する。`append_chunk_samples` が push する tuple offsetを `offset.wrapping_add(1)` へ変える mutationは、success/missing/overflow に関係なく appended tuple contentを壊す。proofは `VERIFICATION:- FAILED` で検出するはずである。runner error、compile error、timeout、unwinding assertionは検出証拠にしない。確認後は byte-for-byte revertし、SHA-256 と `cmp` exit 0を記録し、post-revert canonical laneを再実行する。

必要な regression groupは `mp4-c1-caller-success`、`mp4-c1-caller-loop`、`mp4-c1-size-exhaustion`、`mp4-c1-chunk-loop`、`mp4-c1-production-seam`、`mp4-pcm-connection`、`mp4-table-chunk-map` とする。cost・Sync Commit・mutation/revertは verification.mdとcoverage matrixへ同期する。

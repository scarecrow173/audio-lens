# MP4-PCM-EXTRACT-007 C1 spc=1 caller-loop induction boundary

## 目的と位置づけ

この slice は PR #368 の2つの artifact の間にある接続欠落を分解する。

- Kani artifact `mp4_c1_append_unit_step_arbitrary_prefix_exact` は、production `append_chunk_samples` を直接呼び、任意長・任意内容 prefix と任意 idx/scalar の下で spc=1 の 1 transition を証明した。
- cvc5 artifact `c1-caller-induction.smt2` は unit chunk の任意有限 list について ordered concatenation / exact consumption / index correspondence を証明した。
- 未接続だったのは、production `build_chunk_map` の caller loop が任意有限入力に対して accepted/error の exact complement、ordered concatenation、index correspondence、trailing exactness を result-level で満たすという帰納的な制御境界である。

この slice で追加する `c1-caller-loop-induction.smt2` は、spc=1 に限定した zipped unit-chunk caller input を任意有限 list として扱い、次を cvc5 structural induction で machine-check する。

1. `build` が success を返すことと、すべての unit step が size 存在・nonzero sd・scalar range・end no-overflow を満たすことの exact complement。
2. trailing size entry が残る場合は success ではないこと、および accepted input かつ trailing 0 のときだけ success になる exact complement。
3. 成功時の tuple 数と chunk 数の一致。
4. result collapse 前の ordered tuple stream との一致。
5. accepted prefix/postfix concatenation で ordered concatenation が保たれること。
6. 成功時 index の `(offset,size,sd)` が入力 chunk の `(base,size,sd)` に対応すること。

## 入力 domain と excluded domain

対象 domain:

- 任意有限 `ChunkList`。
- 各 chunk は caller が現在処理する chunk base、現在 `idx` に対応する size entry（存在または exhaustion）、sample description `sd` を zip した result-level input fact として表す。`NoSize` の後に再び `SomeSize` が来る列は実 zip では起きないが、受理側では `NoSize` を含む列が常に拒否されるため、この過剰包含は accepted domain を広げない。
- base は `u64`、size/sd は `u32`、sd は nonzero。end overflow は拒否条件として扱う。
- trailing size count は追加 scalar として表し、0 のときだけ accepted になりうる。

除外:

- `spc != 1`、stsc expansion、複数 sample/chunk の cursor arithmetic。
- Rust `Vec` の容量・reallocation・allocator 失敗、`usize` object layout、実メモリモデル。
- production `build_chunk_map` の mutable outer loop / `idx` increment / `?` early return への direct refinement。
- parser integration、cross-language oracle equivalence、Property overall。
- timeout/resource limit/unknown を Pass とみなすこと。

## 直接 production proof を今回採用しなかった理由

Kani loop contracts を production caller loop に直接適用する経路を prototype したが、現時点では assurance artifact として採用できない。原因は単なる timeout ではなく、表現力・メモリモデル・cost が複合している。

- Kani の loop invariant/frame で動的 `Vec` の長さと content を扱うには、upstream example が使う raw-pointer layout hack に依存する必要がある。これは Rust object layout 依存であり、production assurance artifact に不適切である。
- `tmp-orca/push_one_nosolver.rs` 相当の最小 Vec push prototype では raw pointer hack が `not enough arguments, inserting non-deterministic value` となり、sound な frame 表現として採用できなかった。ログは `kani-loop-contract-prototype/push-nosolver.log`。
- 同じ最小 prototype でも RawVec growth/deallocation と `same_allocation` の大量の symex path が現れ、35,916 program steps / 1,502 VCCs（simplification 後 433）まで展開された。caller loop の tuple push、checked add、idx progression、outer loop を加えるとさらに増える。
- 初期 caller-loop prototype は探索目的で 10.6 GiB RSS 超まで成長し、計測用に停止した。この失敗は Pass ではなく、direct proof 未達の resource evidence である。
- CBMC SAT backend の quantifier は constant-bounded quantification に制限され、動的長 Vec content の arbitrary-length invariant を直接表す経路にならない。

したがって、今回 Pass させた artifact は independent SMT model であり、proof-local shell の再証明ではない。production seam との接続は次の通り限定する。

- singleton transition shape と ordered concatenation vocabulary は既存 `mp4_c1_append_unit_step_arbitrary_prefix_exact` / finite caller-loop proofs と同じ `(offset,size,sd)`、exact consumption、first-error/reject non-return を使う。
- ただしこの SMT artifact と Rust implementation の cross-language equivalence は machine proof ではない。
- direct production caller-loop induction は引き続き Required / NotRun である。

## mutation / counterexample injection

concrete counterexample injection では trailing/missing/overflow input を accepted と主張する assertion がそれぞれ `unsat` であることを確認した。さらに `c1-trailing-counterexample` では、`trailing-exact-complement` の右辺から `(= extra 0)` を除去し、trailing size entry が残っていても accepted と主張する偽 theorem に置換した。cvc5 は反例を `sat` と確定せず `unknown` を返したが、canonical checker は exact output `unsat` を要求するため `unknown` を拒否し、Pass にしない。mutant bytes から pre-image bytes への復元は SHA-256 で byte-for-byte に確認した。post-revert canonical run は Pass。

## 残る接続欠落

- production `build_chunk_map` outer loop / `idx` mutation / Vec growth を direct refinement する Required subboundary は未達。
- `spc != 1` と stsc expansion。
- finite local proofs・unit-step proof・この SMT model を結合する cross-language machine proof。
- parser integration、Property overall。
